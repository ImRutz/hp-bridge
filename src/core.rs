//! The backend "brain": owns the store, picks the active phone (real via adb
//! or the demo phone), and implements every operation the UI can trigger.
//! All methods here are blocking and are only called from the worker thread.

use crate::adb::{Adb, AdbDevice};
use crate::demo::DemoPhone;
use crate::device::{
    base_name, is_image_name, join_path, parent_path, ClipboardRead, DeviceInfo, FileEntry, PHOTO_SOURCES,
};
use crate::notify::ParsedNotification;
use crate::real::RealPhone;
use crate::store::{
    AppNotification, BackupEntry, ClipItem, MutedApp, Note, Settings, Store,
};
use crate::util::{now_ms, sanitize_file_name, unique_path};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};


#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActiveMode {
    None,
    Real,
    Demo,
}

#[derive(Clone, Debug)]
pub struct BackupSummary {
    pub scanned: usize,
    pub copied: usize,
    pub skipped: usize,
    pub failed: usize,
    pub bytes: u64,
}

pub struct RefreshOutcome {
    #[allow(dead_code)]
    pub mode_changed: bool,
    pub fresh: Vec<AppNotification>,
    pub had_previous: bool,
    pub backup: Option<Result<BackupSummary, String>>,
}

#[derive(Debug)]
pub enum ClipPull {
    Added(ClipItem),
    Duplicate,
    Empty,
}

/// Read-only view handed to the UI after every change.
#[derive(Clone)]
pub struct Snapshot {
    pub data_dir: String,
    pub adb_path: Option<String>,
    pub adb_error: Option<String>,
    pub devices: Vec<AdbDevice>,
    pub device: Option<DeviceInfo>,
    pub active_mode: ActiveMode,
    pub active_serial: Option<String>,
    pub notifications: Vec<AppNotification>,
    pub muted: Vec<MutedApp>,
    pub clipboard: Vec<ClipItem>,
    pub notes: Vec<Note>,
    pub backups: Vec<BackupEntry>,
    pub settings: Settings,
    pub backup_dir: String,
    /// Latest read of the phone's clipboard (for the preview card).
    pub clipboard_phone: Option<ClipboardRead>,
}

impl Snapshot {
    #[allow(dead_code)]
    pub fn is_muted(&self, pkg: &str) -> bool {
        self.muted.iter().any(|m| m.pkg == pkg)
    }

    #[allow(dead_code)]
    pub fn notif_muted(&self, n: &AppNotification) -> bool {
        self.is_muted(&n.pkg)
    }
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot {
            data_dir: String::new(),
            adb_path: None,
            adb_error: None,
            devices: Vec::new(),
            device: None,
            active_mode: ActiveMode::None,
            active_serial: None,
            notifications: Vec::new(),
            muted: Vec::new(),
            clipboard: Vec::new(),
            notes: Vec::new(),
            backups: Vec::new(),
            settings: Settings::default(),
            backup_dir: String::new(),
            clipboard_phone: None,
        }
    }
}

pub struct Core {
    pub data_dir: PathBuf,
    pub store: Store,
    pub adb: Adb,
    pub devices: Vec<AdbDevice>,
    pub adb_error: Option<String>,
    pub active_mode: ActiveMode,
    pub active_serial: Option<String>,
    pub device: Option<DeviceInfo>,
    pub demo: DemoPhone,
    /// Set by `--demo` on the command line (not persisted).
    pub force_demo_cli: bool,
    pub clip_preview: Option<ClipboardRead>,
    last_info_at: Option<Instant>,
    last_auto_backup: Instant,
}

const INFO_REFRESH_EVERY: Duration = Duration::from_secs(8);

impl Core {
    pub fn new(data_dir: PathBuf, force_demo_cli: bool) -> Core {
        let store = Store::load(&data_dir);
        let mut extra: Vec<PathBuf> = vec![data_dir.clone()];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(d) = exe.parent() {
                extra.push(d.to_path_buf());
            }
        }
        let adb = Adb::locate(&extra);
        let demo = DemoPhone::new(now_ms());
        Core {
            data_dir,
            store,
            adb,
            devices: Vec::new(),
            adb_error: None,
            active_mode: ActiveMode::None,
            active_serial: None,
            device: None,
            demo,
            force_demo_cli,
            clip_preview: None,
            last_info_at: None,
            last_auto_backup: Instant::now(),
        }
    }

    fn wants_demo(&self) -> bool {
        self.force_demo_cli || self.store.data.settings.force_demo
    }

    pub(crate) fn real(&self) -> Option<RealPhone> {
        if self.active_mode == ActiveMode::Real {
            self.active_serial.clone().map(|s| RealPhone::new(self.adb.clone(), s))
        } else {
            None
        }
    }

    // ------------------------------------------------------------- detection
    /// Refresh the adb device list and pick the active phone.
    /// Returns true when the active device (mode or serial) changed.
    pub fn detect(&mut self) -> bool {
        let (devices, err) = match self.adb.devices() {
            Ok(d) => (d, None),
            Err(e) => (Vec::new(), Some(e)),
        };
        self.devices = devices;
        self.adb_error = err;

        let prev_mode = self.active_mode;
        let prev_serial = self.active_serial.clone();

        if self.wants_demo() {
            self.active_mode = ActiveMode::Demo;
            self.active_serial = Some("demo-0001".into());
        } else if let Some(d) = self.devices.iter().find(|d| d.state == "device") {
            self.active_mode = ActiveMode::Real;
            self.active_serial = Some(d.serial.clone());
        } else if self.store.data.settings.keep_demo_when_disconnected {
            self.active_mode = ActiveMode::Demo;
            self.active_serial = Some("demo-0001".into());
        } else {
            self.active_mode = ActiveMode::None;
            self.active_serial = None;
        }

        let changed = prev_mode != self.active_mode || prev_serial != self.active_serial;
        if changed {
            self.device = None;
            self.last_info_at = None;
        }
        changed
    }

    /// Periodic maintenance: pick up device changes, refresh info (battery,
    /// storage) and mirror notifications. Runs auto-backup when due.
    pub fn refresh(&mut self) -> RefreshOutcome {
        let mode_changed = self.detect();
        let mut backup_result = None;

        let need_info = mode_changed
            || self.device.is_none()
            || self.last_info_at.map(|t| t.elapsed() >= INFO_REFRESH_EVERY).unwrap_or(true);
        if need_info {
            self.device = self.query_info().ok();
            self.last_info_at = Some(Instant::now());
        }

        let had_previous = self.store.data.notifications.iter().any(|n| n.received_at > 0);
        let mut fresh: Vec<AppNotification> = Vec::new();
        if let Ok(active) = self.query_notifications() {
            let now = now_ms();
            fresh = self.store.sync_notifications(&active, now);
            self.store.save_if_dirty();
        }
        self.clip_preview = if self.active_mode == ActiveMode::None {
            None
        } else {
            self.phone_clipboard_get().ok()
        };

        // Auto backup photos when enabled and due.
        let mins = self.store.data.settings.auto_backup_minutes.max(1) as u64;
        if self.store.data.settings.auto_backup
            && self.active_mode != ActiveMode::None
            && self.last_auto_backup.elapsed() >= Duration::from_secs(mins * 60)
        {
            self.last_auto_backup = Instant::now();
            backup_result = Some(self.backup_photos());
        }

        RefreshOutcome { mode_changed, fresh, had_previous, backup: backup_result }
    }

    // ------------------------------------------------------ phone dispatch
    fn query_info(&mut self) -> Result<DeviceInfo, String> {
        match self.active_mode {
            ActiveMode::Real => match self.real() {
                Some(r) => r.info(),
                None => Err("Perangkat tidak aktif".into()),
            },
            ActiveMode::Demo => Ok(self.demo.info()),
            ActiveMode::None => Err("Tidak ada perangkat terhubung. Sambungkan HP lewat USB atau Wi-Fi.".into()),
        }
    }

    fn query_notifications(&mut self) -> Result<Vec<ParsedNotification>, String> {
        match self.active_mode {
            ActiveMode::Real => match self.real() {
                Some(r) => r.notifications(),
                None => Err("Perangkat tidak aktif".into()),
            },
            ActiveMode::Demo => Ok(self.demo.notifications(now_ms())),
            ActiveMode::None => Err("Tidak ada perangkat terhubung".into()),
        }
    }

    pub fn screenshot(&mut self) -> Result<Vec<u8>, String> {
        match self.active_mode {
            ActiveMode::Real => match self.real() {
                Some(r) => r.screenshot(),
                None => Err("Perangkat tidak aktif".into()),
            },
            ActiveMode::Demo => Ok(self.demo.screenshot()),
            ActiveMode::None => Err("Tidak ada perangkat terhubung".into()),
        }
    }

    pub fn list_dir(&mut self, path: &str) -> Result<Vec<FileEntry>, String> {
        match self.active_mode {
            ActiveMode::Real => match self.real() {
                Some(r) => r.list_dir(path),
                None => Err("Perangkat tidak aktif".into()),
            },
            ActiveMode::Demo => self.demo.list_dir(path),
            ActiveMode::None => Err("Tidak ada perangkat terhubung".into()),
        }
    }

    fn read_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        match self.active_mode {
            ActiveMode::Real => match self.real() {
                Some(r) => r.read_file(path),
                None => Err("Perangkat tidak aktif".into()),
            },
            ActiveMode::Demo => self.demo.read_file(path),
            ActiveMode::None => Err("Tidak ada perangkat terhubung".into()),
        }
    }

    fn write_file(&mut self, local: &Path, remote_dir: &str, name: &str) -> Result<(), String> {
        match self.active_mode {
            ActiveMode::Real => match self.real() {
                Some(r) => r.write_file(local, remote_dir, name),
                None => Err("Perangkat tidak aktif".into()),
            },
            ActiveMode::Demo => {
                let bytes = fs::read(local).map_err(|e| format!("Gagal membaca berkas: {}", e))?;
                self.demo.write_file(remote_dir, name, bytes, now_ms())
            }
            ActiveMode::None => Err("Tidak ada perangkat terhubung".into()),
        }
    }

    pub fn mkdir(&mut self, path: &str) -> Result<(), String> {
        match self.active_mode {
            ActiveMode::Real => match self.real() {
                Some(r) => r.mkdir(path),
                None => Err("Perangkat tidak aktif".into()),
            },
            ActiveMode::Demo => self.demo.mkdir(path, now_ms()),
            ActiveMode::None => Err("Tidak ada perangkat terhubung".into()),
        }
    }

    pub fn delete(&mut self, path: &str) -> Result<(), String> {
        if base_name(path) == "sdcard" {
            return Err("Folder akar /sdcard tidak boleh dihapus".into());
        }
        match self.active_mode {
            ActiveMode::Real => match self.real() {
                Some(r) => r.delete(path),
                None => Err("Perangkat tidak aktif".into()),
            },
            ActiveMode::Demo => self.demo.delete(path),
            ActiveMode::None => Err("Tidak ada perangkat terhubung".into()),
        }
    }

    /// Pick a non-conflicting name inside a phone folder.
    pub fn unique_remote_name(&mut self, dir: &str, name: &str) -> String {
        let existing: Vec<String> = self
            .list_dir(dir)
            .map(|v| v.into_iter().map(|e| e.name).collect())
            .unwrap_or_default();
        if !existing.iter().any(|n| n == name) {
            return name.to_string();
        }
        let (stem, ext) = match name.rfind('.') {
            Some(i) if i > 0 => (&name[..i], &name[i..]),
            _ => (name, ""),
        };
        for i in 1..1000 {
            let cand = format!("{} ({}){}", stem, i, ext);
            if !existing.iter().any(|n| n == &cand) {
                return cand;
            }
        }
        format!("{}-{}{}", stem, now_ms(), ext)
    }

    // ------------------------------------------------------------ files
    pub fn pull_file(&mut self, remote: &str) -> Result<PathBuf, String> {
        let bytes = self.read_file(remote)?;
        let dir = self.downloads_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("Tidak bisa membuat folder unduhan: {}", e))?;
        let name = sanitize_file_name(base_name(remote));
        let path = unique_path(&dir, &name);
        fs::write(&path, &bytes).map_err(|e| format!("Gagal menyimpan berkas: {}", e))?;
        Ok(path)
    }

    pub fn push_file(&mut self, local: &Path, dest_dir: &str) -> Result<String, String> {
        if !local.is_file() {
            return Err("Berkas lokal tidak ditemukan".into());
        }
        let raw_name = local.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "berkas".into());
        let name = sanitize_file_name(&raw_name);
        let final_name = self.unique_remote_name(dest_dir, &name);
        self.write_file(local, dest_dir, &final_name)?;
        Ok(join_path(dest_dir, &final_name))
    }

    // ------------------------------------------------------------ clipboard
    fn phone_clipboard_get(&mut self) -> Result<ClipboardRead, String> {
        match self.active_mode {
            ActiveMode::Real => match self.real() {
                Some(r) => Ok(r.clipboard_get()),
                None => Err("Perangkat tidak aktif".into()),
            },
            ActiveMode::Demo => Ok(self.demo.clipboard_get()),
            ActiveMode::None => Err("Tidak ada perangkat terhubung".into()),
        }
    }

    fn phone_clipboard_set(&mut self, text: &str) -> Result<bool, String> {
        match self.active_mode {
            ActiveMode::Real => match self.real() {
                Some(r) => Ok(r.clipboard_set(text)),
                None => Err("Perangkat tidak aktif".into()),
            },
            ActiveMode::Demo => Ok(self.demo.clipboard_set(text)),
            ActiveMode::None => Err("Tidak ada perangkat terhubung".into()),
        }
    }

    /// Read the phone's clipboard and store it in the history when new.
    pub fn clipboard_pull(&mut self) -> Result<ClipPull, String> {
        let read = self.phone_clipboard_get()?;
        if !read.supported {
            return Err("ROM ini tidak mengizinkan membaca clipboard lewat adb".into());
        }
        if read.text.trim().is_empty() {
            return Ok(ClipPull::Empty);
        }
        self.clip_preview = Some(read.clone());
        match self.store.add_clipboard("phone", &read.text) {
            Some(item) => {
                self.store.save_if_dirty();
                Ok(ClipPull::Added(item))
            }
            None => Ok(ClipPull::Duplicate),
        }
    }

    /// Send text to the phone clipboard and store it in the history.
    pub fn clipboard_send(&mut self, text: &str) -> Result<Option<ClipItem>, String> {
        let clean = text.trim_end_matches(['\r', '\n']);
        if clean.trim().is_empty() {
            return Err("Tulis dulu teks yang mau dikirim ke HP".into());
        }
        let ok = self.phone_clipboard_set(clean)?;
        if !ok {
            return Err("ROM ini tidak mengizinkan menulis clipboard lewat adb".into());
        }
        let item = self.store.add_clipboard("pc", clean);
        self.store.save_if_dirty();
        self.clip_preview = self.phone_clipboard_get().ok();
        Ok(item)
    }

    pub fn clear_clipboard(&mut self) {
        self.store.clear_clipboard();
        self.store.save_if_dirty();
    }

    // ----------------------------------------------------------- remote input
    fn real_phone(&self) -> Result<RealPhone, String> {
        match self.active_mode {
            ActiveMode::Real => match self.real() {
                Some(r) => Ok(r),
                None => Err("Perangkat tidak aktif".into()),
            },
            ActiveMode::Demo => Err("Kontrol jarak jauh butuh perangkat fisik — mode demo hanya menampilkan layar contoh".into()),
            ActiveMode::None => Err("Tidak ada perangkat terhubung".into()),
        }
    }

    pub fn tap(&mut self, x: u32, y: u32) -> Result<(), String> {
        self.real_phone()?.tap(x, y)
    }

    pub fn swipe(&mut self, x1: u32, y1: u32, x2: u32, y2: u32, duration_ms: u32) -> Result<(), String> {
        self.real_phone()?.swipe(x1, y1, x2, y2, duration_ms)
    }

    pub fn keyevent(&mut self, code: u32) -> Result<(), String> {
        self.real_phone()?.keyevent(code)
    }

    pub fn wake_screen(&mut self) -> Result<(), String> {
        self.real_phone()?.wake_screen()
    }

    pub fn input_text(&mut self, text: &str) -> Result<(), String> {
        self.real_phone()?.input_text(text)
    }

    // ------------------------------------------------------------- notes
    pub fn save_note(&mut self, text: &str) -> Result<Note, String> {
        match self.store.add_note(text) {
            Some(n) => {
                self.store.save_if_dirty();
                Ok(n)
            }
            None => Err("Catatan masih kosong".into()),
        }
    }

    pub fn delete_note(&mut self, id: u64) {
        self.store.delete_note(id);
        self.store.save_if_dirty();
    }

    pub fn toggle_pin_note(&mut self, id: u64) {
        self.store.toggle_pin_note(id);
        self.store.save_if_dirty();
    }

    // ------------------------------------------------------- notifications
    pub fn set_muted(&mut self, pkg: &str, name: &str, muted: bool) {
        self.store.set_muted(pkg, name, muted);
        self.store.save_if_dirty();
    }

    pub fn clear_notifications(&mut self) {
        self.store.clear_notifications();
        if self.active_mode == ActiveMode::Demo {
            self.demo.clear();
        }
        self.store.save_if_dirty();
    }

    pub fn dismiss_notification(&mut self, key: &str) -> Result<(), String> {
        if self.active_mode != ActiveMode::Demo {
            return Err("Hapus notifikasi hanya tersedia di mode demo — notifikasi HP asli dikelola dari perangkatnya".into());
        }
        if !self.demo.dismiss(key) {
            return Err("Notifikasi berjalan tidak bisa dihapus, atau sudah hilang".into());
        }
        self.store.dismiss_notification(key, now_ms());
        self.store.save_if_dirty();
        Ok(())
    }

    // ------------------------------------------------------------ backups
    pub fn backup_dir(&self) -> PathBuf {
        let custom = self.store.data.settings.backup_dir.trim();
        if custom.is_empty() {
            self.data_dir.join("backups").join("photos")
        } else {
            PathBuf::from(custom)
        }
    }

    pub fn downloads_dir(&self) -> PathBuf {
        self.data_dir.join("downloads")
    }

    pub fn backup_photos(&mut self) -> Result<BackupSummary, String> {
        if self.active_mode == ActiveMode::None {
            return Err("Tidak ada perangkat terhubung".into());
        }
        let dir = self.backup_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("Tidak bisa membuat folder cadangan {}: {}", dir.display(), e))?;

        let mut summary = BackupSummary { scanned: 0, copied: 0, skipped: 0, failed: 0, bytes: 0 };
        for source in PHOTO_SOURCES {
            let entries = match self.list_dir(source) {
                Ok(e) => e,
                Err(_) => continue, // folder tidak ada di perangkat ini
            };
            for e in entries.iter().filter(|e| !e.is_dir && is_image_name(&e.name)) {
                summary.scanned += 1;
                let phone_path = join_path(source, &e.name);
                if self.store.backup_exists(&phone_path, e.size) {
                    summary.skipped += 1;
                    continue;
                }
                match self.read_file(&phone_path) {
                    Ok(bytes) => {
                        let safe = sanitize_file_name(&e.name);
                        let target = unique_path(&dir, &safe);
                        let saved_name = target.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or(safe);
                        match fs::write(&target, &bytes) {
                            Ok(()) => {
                                summary.copied += 1;
                                summary.bytes += bytes.len() as u64;
                                self.store.record_backup(BackupEntry {
                                    saved_name,
                                    phone_path,
                                    size: bytes.len() as u64,
                                    mtime_ms: e.mtime_ms,
                                    saved_at: now_ms(),
                                });
                            }
                            Err(_) => summary.failed += 1,
                        }
                    }
                    Err(_) => summary.failed += 1,
                }
            }
        }
        self.store.save_if_dirty();
        Ok(summary)
    }

    // ---------------------------------------------------------- device mgmt
    pub fn connect(&mut self, address: &str) -> Result<String, String> {
        let trimmed = address.trim();
        if trimmed.is_empty() {
            return Err("Isi alamat IP HP dulu".into());
        }
        let target = if trimmed.contains(':') {
            trimmed.to_string()
        } else {
            format!("{}:5555", trimmed)
        };
        let out = self.adb.connect(&target)?;
        // give adbd a moment to come online, then re-detect
        std::thread::sleep(Duration::from_millis(350));
        self.detect();
        if self.active_mode == ActiveMode::Real {
            self.device = self.query_info().ok();
            self.last_info_at = Some(Instant::now());
        }
        Ok(out)
    }

    pub fn disconnect(&mut self, serial: &str) -> Result<String, String> {
        let out = self.adb.disconnect(serial)?;
        self.detect();
        self.device = self.query_info().ok();
        Ok(out)
    }

    pub fn set_force_demo(&mut self, force: bool) {
        self.store.settings_mut().force_demo = force;
        self.store.save_if_dirty();
        self.detect();
        self.device = self.query_info().ok();
        self.last_info_at = Some(Instant::now());
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            data_dir: self.data_dir.to_string_lossy().to_string(),
            adb_path: self.adb.path.as_ref().map(|p| p.to_string_lossy().to_string()),
            adb_error: self.adb_error.clone(),
            devices: self.devices.clone(),
            device: self.device.clone(),
            active_mode: self.active_mode,
            active_serial: self.active_serial.clone(),
            notifications: self.store.data.notifications.clone(),
            muted: self.store.data.muted.clone(),
            clipboard: self.store.data.clipboard.clone(),
            notes: self.store.sorted_notes(),
            backups: self.store.data.backups.clone(),
            settings: self.store.data.settings.clone(),
            backup_dir: self.backup_dir().to_string_lossy().to_string(),
            clipboard_phone: self.clip_preview.clone(),
        }
    }
}

/// Parent folder for a remote path (always `/sdcard` at the top).
pub fn parent_or_root(path: &str) -> String {
    parent_path(path).unwrap_or_else(|| "/sdcard".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_core(tag: &str) -> Core {
        let dir = std::env::temp_dir().join(format!("hpb-core-test-{}-{}", tag, now_ms()));
        let _ = fs::remove_dir_all(&dir);
        let mut core = Core::new(dir, true); // force demo, don't depend on adb
        core.demo.synth_enabled = false;
        core
    }

    #[test]
    fn demo_refresh_mirrors_notifications() {
        let mut core = tmp_core("refresh");
        let out = core.refresh();
        assert!(out.mode_changed);
        assert!(!out.had_previous, "first sync must not toast the initial batch");
        assert_eq!(out.fresh.len(), 6);
        let snap = core.snapshot();
        assert_eq!(snap.active_mode, ActiveMode::Demo);
        assert_eq!(snap.notifications.iter().filter(|n| n.active()).count(), 6);
        assert_eq!(snap.device.as_ref().unwrap().model, "Xiaomi 15 (Demo)");

        // Second refresh: nothing new.
        let out = core.refresh();
        assert!(out.fresh.is_empty());
        assert!(!out.mode_changed);

        // Dismiss removes the active record and the next refresh keeps it removed.
        let key = snap.notifications.iter().find(|n| n.active() && !n.ongoing).unwrap().key.clone();
        core.dismiss_notification(&key).unwrap();
        core.refresh();
        let snap = core.snapshot();
        let rec = snap.notifications.iter().find(|n| n.key == key).unwrap();
        assert!(!rec.active());
        assert!(core.dismiss_notification("demo|spotify|1").is_err(), "ongoing can't be dismissed");
    }

    #[test]
    fn backup_copies_once_then_skips() {
        let mut core = tmp_core("backup");
        core.refresh();
        let first = core.backup_photos().unwrap();
        assert_eq!(first.scanned, 5);
        assert_eq!(first.copied, 5);
        assert_eq!(first.skipped, 0);
        assert!(first.bytes > 100_000);
        let files: Vec<_> = fs::read_dir(core.backup_dir()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        assert_eq!(files.len(), 5);
        assert!(files.iter().any(|f| f == "IMG_20261227_204112.jpg"));
        assert!(files.iter().any(|f| f == "Screenshot_20261228-091502.png"));

        let second = core.backup_photos().unwrap();
        assert_eq!(second.copied, 0);
        assert_eq!(second.skipped, 5);
        assert_eq!(second.scanned, 5);
        let _ = fs::remove_dir_all(&core.data_dir);
    }

    #[test]
    fn file_ops_and_downloads() {
        let mut core = tmp_core("files");
        core.refresh();
        let pulled = core.pull_file("/sdcard/Documents/catatan-ide.txt").unwrap();
        assert!(pulled.exists());
        let txt = fs::read_to_string(&pulled).unwrap();
        assert!(txt.contains("Ide proyek"));
        // pulling again gives a unique name instead of overwriting
        let pulled2 = core.pull_file("/sdcard/Documents/catatan-ide.txt").unwrap();
        assert_ne!(pulled, pulled2);
        assert!(pulled2.file_name().unwrap().to_string_lossy().contains("(1)"));

        // upload conflict gets renamed
        assert_eq!(core.unique_remote_name("/sdcard/Download", "panduan-hpbridge.txt"), "panduan-hpbridge (1).txt");
        let local = pulled.clone();
        let remote = core.push_file(&local, "/sdcard/Download").unwrap();
        assert_eq!(remote, "/sdcard/Download/catatan-ide.txt");
        let remote2 = core.push_file(&local, "/sdcard/Download").unwrap();
        assert_eq!(remote2, "/sdcard/Download/catatan-ide (1).txt");

        core.mkdir("/sdcard/Download/Folder QA").unwrap();
        assert!(core.list_dir("/sdcard/Download").unwrap().iter().any(|e| e.name == "Folder QA" && e.is_dir));
        core.delete("/sdcard/Download/Folder QA").unwrap();
        assert!(core.delete("/sdcard").is_err());
        let _ = fs::remove_dir_all(&core.data_dir);
    }

    #[test]
    fn clipboard_notes_and_mute() {
        let mut core = tmp_core("clip");
        core.refresh();
        match core.clipboard_pull().unwrap() {
            ClipPull::Added(item) => assert_eq!(item.direction, "phone"),
            _ => panic!("expected first pull to add"),
        }
        assert!(matches!(core.clipboard_pull().unwrap(), ClipPull::Duplicate));
        let sent = core.clipboard_send("Halo dari PC").unwrap();
        assert!(sent.is_some());
        assert_eq!(core.demo.clipboard, "Halo dari PC");
        assert!(core.clipboard_send("   ").is_err());
        let items = core.snapshot().clipboard;
        assert_eq!(items[0].direction, "pc");
        assert_eq!(items[1].direction, "phone");

        let note = core.save_note("Belanja: kopi").unwrap();
        assert!(core.save_note("  ").is_err());
        core.toggle_pin_note(note.id);
        assert!(core.snapshot().notes[0].pinned);
        core.delete_note(note.id);
        assert!(core.snapshot().notes.is_empty());

        core.set_muted("com.whatsapp", "WhatsApp", true);
        assert!(core.snapshot().notif_muted(core.snapshot().notifications.iter().find(|n| n.pkg == "com.whatsapp").unwrap()));
        core.set_muted("com.whatsapp", "WhatsApp", false);
        assert!(!core.snapshot().is_muted("com.whatsapp"));
        let _ = fs::remove_dir_all(&core.data_dir);
    }
}
