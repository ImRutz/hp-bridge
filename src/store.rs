//! Persistent JSON store (kept in the app's data directory):
//! notifications history, muted apps, clipboard history, notes, photo backup
//! index and settings. Writes are atomic (temp file + rename).

use crate::notify::{app_meta, ParsedNotification};
use crate::util::now_ms;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Use the simulated phone whenever no real device is connected.
    pub keep_demo_when_disconnected: bool,
    /// Always use the simulated phone (ignores connected devices).
    pub force_demo: bool,
    /// Where photo backups are written. Empty = `<data dir>/backups/photos`.
    pub backup_dir: String,
    pub auto_backup: bool,
    pub auto_backup_minutes: u32,
    pub poll_seconds: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            keep_demo_when_disconnected: true,
            force_demo: false,
            backup_dir: String::new(),
            auto_backup: false,
            auto_backup_minutes: 15,
            poll_seconds: 4,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppNotification {
    pub id: u64,
    pub key: String,
    pub pkg: String,
    pub app_name: String,
    pub app_short: String,
    pub app_color: [u8; 3],
    pub title: String,
    pub body: String,
    pub when_ms: i64,
    pub received_at: i64,
    pub removed_at: Option<i64>,
    pub ongoing: bool,
}

impl AppNotification {
    pub fn active(&self) -> bool {
        self.removed_at.is_none()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClipItem {
    pub id: u64,
    pub direction: String, // "pc" (PC -> HP) | "phone" (HP -> PC)
    pub text: String,
    pub created_at: i64,
}

impl ClipItem {
    pub fn from_phone(&self) -> bool {
        self.direction == "phone"
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Note {
    pub id: u64,
    pub text: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub pinned: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MutedApp {
    pub pkg: String,
    pub name: String,
    pub muted_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupEntry {
    pub saved_name: String,
    pub phone_path: String,
    pub size: u64,
    pub mtime_ms: i64,
    pub saved_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct StoreData {
    pub notifications: Vec<AppNotification>,
    pub muted: Vec<MutedApp>,
    pub clipboard: Vec<ClipItem>,
    pub notes: Vec<Note>,
    pub backups: Vec<BackupEntry>,
    pub settings: Settings,
    pub next_id: u64,
}

pub const MAX_NOTIFICATIONS: usize = 400;
pub const MAX_CLIPBOARD: usize = 100;
pub const MAX_NOTES: usize = 200;
pub const MAX_BACKUPS: usize = 5000;

pub struct Store {
    pub dir: PathBuf,
    pub data: StoreData,
    dirty: bool,
}

impl Store {
    pub fn path(dir: &Path) -> PathBuf {
        dir.join("store.json")
    }

    pub fn load(dir: &Path) -> Store {
        let _ = fs::create_dir_all(dir);
        let path = Self::path(dir);
        let data = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<StoreData>(&s).ok())
            .unwrap_or_default();
        Store { dir: dir.to_path_buf(), data, dirty: false }
    }

    pub fn save(&mut self) {
        let _ = fs::create_dir_all(&self.dir);
        let path = Self::path(&self.dir);
        if let Ok(json) = serde_json::to_string_pretty(&self.data) {
            let tmp = self.dir.join("store.json.tmp");
            if fs::write(&tmp, json.as_bytes()).is_ok() {
                // rename over the existing file can fail briefly on Windows
                // (antivirus / indexer); retry once after removing the target.
                if fs::rename(&tmp, &path).is_err() {
                    let _ = fs::remove_file(&path);
                    let _ = fs::rename(&tmp, &path);
                }
            }
        }
        self.dirty = false;
    }

    pub fn save_if_dirty(&mut self) {
        if self.dirty {
            self.save();
        }
    }

    fn next_id(&mut self) -> u64 {
        self.data.next_id = self.data.next_id.saturating_add(1);
        self.data.next_id
    }

    // ---------------------------------------------------------------- settings
    pub fn settings_mut(&mut self) -> &mut Settings {
        self.dirty = true;
        &mut self.data.settings
    }

    // -------------------------------------------------------------- muting
    pub fn is_muted(&self, pkg: &str) -> bool {
        self.data.muted.iter().any(|m| m.pkg == pkg)
    }

    pub fn set_muted(&mut self, pkg: &str, name: &str, muted: bool) {
        self.data.muted.retain(|m| m.pkg != pkg);
        if muted {
            self.data.muted.push(MutedApp { pkg: pkg.to_string(), name: name.to_string(), muted_at: now_ms() });
        }
        self.dirty = true;
    }

    // ------------------------------------------------------- notifications
    /// Merge the phone's currently active notifications into the store.
    /// Returns the freshly discovered records (for arrival toasts).
    pub fn sync_notifications(&mut self, active: &[ParsedNotification], now: i64) -> Vec<AppNotification> {
        let mut seen: Vec<String> = Vec::with_capacity(active.len());
        let mut fresh: Vec<AppNotification> = Vec::new();

        for p in active {
            if p.key.is_empty() || p.pkg.is_empty() {
                continue;
            }
            if seen.iter().any(|k| k == &p.key) {
                continue;
            }
            seen.push(p.key.clone());
            let meta = app_meta(&p.pkg);
            if let Some(existing) = self
                .data
                .notifications
                .iter_mut()
                .find(|n| n.key == p.key && n.removed_at.is_none())
            {
                // The same notification can be updated by its app (or be
                // re-parsed better after an upgrade) → persist any change.
                if existing.title != p.title
                    || existing.body != p.body
                    || existing.ongoing != p.ongoing
                    || existing.app_name != meta.name
                    || existing.app_short != meta.short
                    || existing.app_color != meta.color
                    || (p.when_ms > 0 && existing.when_ms != p.when_ms)
                {
                    self.dirty = true;
                }
                existing.title = p.title.clone();
                existing.body = p.body.clone();
                existing.ongoing = p.ongoing;
                existing.app_name = meta.name.clone();
                existing.app_short = meta.short.clone();
                existing.app_color = meta.color;
                if p.when_ms > 0 {
                    existing.when_ms = p.when_ms;
                }
            } else {
                let id = {
                    self.data.next_id = self.data.next_id.saturating_add(1);
                    self.data.next_id
                };
                let rec = AppNotification {
                    id,
                    key: p.key.clone(),
                    pkg: p.pkg.clone(),
                    app_name: meta.name,
                    app_short: meta.short,
                    app_color: meta.color,
                    title: p.title.clone(),
                    body: p.body.clone(),
                    when_ms: p.when_ms,
                    received_at: now,
                    removed_at: None,
                    ongoing: p.ongoing,
                };
                fresh.push(rec.clone());
                self.data.notifications.push(rec);
            }
        }

        // Anything that used to be active but is no longer listed disappeared
        // from the phone (dismissed, swiped away, or app cleared it).
        for n in self.data.notifications.iter_mut() {
            if n.removed_at.is_none() && !seen.iter().any(|k| k == &n.key) {
                n.removed_at = Some(now);
                self.dirty = true;
            }
        }
        if !fresh.is_empty() {
            self.dirty = true;
        }
        self.sort_and_trim_notifications();
        fresh
    }

    fn sort_and_trim_notifications(&mut self) {
        self.data.notifications.sort_by(|a, b| {
            b.received_at.cmp(&a.received_at).then(b.id.cmp(&a.id))
        });
        if self.data.notifications.len() > MAX_NOTIFICATIONS {
            self.data.notifications.truncate(MAX_NOTIFICATIONS);
        }
    }

    /// Mark a single notification as removed (demo dismiss / manual hide).
    pub fn dismiss_notification(&mut self, key: &str, now: i64) -> bool {
        let mut changed = false;
        for n in self.data.notifications.iter_mut() {
            if n.key == key && n.removed_at.is_none() {
                n.removed_at = Some(now);
                changed = true;
            }
        }
        if changed {
            self.dirty = true;
        }
        changed
    }

    pub fn clear_notifications(&mut self) {
        self.data.notifications.clear();
        self.dirty = true;
    }

    // ---------------------------------------------------------- clipboard
    /// Add a clipboard entry unless it duplicates the latest one. Returns the
    /// new item, or `None` when it was a duplicate / empty.
    pub fn add_clipboard(&mut self, direction: &str, text: &str) -> Option<ClipItem> {
        let clean = text.trim_end_matches(['\r', '\n']);
        if clean.trim().is_empty() {
            return None;
        }
        if let Some(last) = self.data.clipboard.first() {
            if last.text == clean && last.direction == direction {
                return None;
            }
            if last.text == clean {
                return None;
            }
        }
        let id = {
            self.data.next_id = self.data.next_id.saturating_add(1);
            self.data.next_id
        };
        let item = ClipItem { id, direction: direction.to_string(), text: clean.to_string(), created_at: now_ms() };
        self.data.clipboard.insert(0, item.clone());
        if self.data.clipboard.len() > MAX_CLIPBOARD {
            self.data.clipboard.truncate(MAX_CLIPBOARD);
        }
        self.dirty = true;
        Some(item)
    }

    pub fn clear_clipboard(&mut self) {
        self.data.clipboard.clear();
        self.dirty = true;
    }

    // -------------------------------------------------------------- notes
    pub fn add_note(&mut self, text: &str) -> Option<Note> {
        let clean = text.trim().to_string();
        if clean.is_empty() {
            return None;
        }
        let now = now_ms();
        let id = self.next_id();
        let note = Note { id, text: clean, created_at: now, updated_at: now, pinned: false };
        self.data.notes.insert(0, note.clone());
        if self.data.notes.len() > MAX_NOTES {
            self.data.notes.truncate(MAX_NOTES);
        }
        self.dirty = true;
        Some(note)
    }

    pub fn delete_note(&mut self, id: u64) -> bool {
        let before = self.data.notes.len();
        self.data.notes.retain(|n| n.id != id);
        let changed = before != self.data.notes.len();
        if changed {
            self.dirty = true;
        }
        changed
    }

    pub fn toggle_pin_note(&mut self, id: u64) {
        if let Some(n) = self.data.notes.iter_mut().find(|n| n.id == id) {
            n.pinned = !n.pinned;
            self.dirty = true;
        }
    }

    /// Pinned notes first, then newest first.
    pub fn sorted_notes(&self) -> Vec<Note> {
        let mut v = self.data.notes.clone();
        v.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.updated_at.cmp(&a.updated_at)).then(b.id.cmp(&a.id)));
        v
    }

    // ------------------------------------------------------------ backups
    pub fn backup_exists(&self, phone_path: &str, size: u64) -> bool {
        self.data.backups.iter().any(|b| b.phone_path == phone_path && b.size == size)
    }

    pub fn record_backup(&mut self, entry: BackupEntry) {
        self.data.backups.push(entry);
        if self.data.backups.len() > MAX_BACKUPS {
            let overflow = self.data.backups.len() - MAX_BACKUPS;
            self.data.backups.drain(0..overflow);
        }
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hpb-store-test-{}-{}", tag, now_ms()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn pn(key: &str, pkg: &str, title: &str, ongoing: bool) -> ParsedNotification {
        ParsedNotification {
            key: key.into(),
            pkg: pkg.into(),
            title: title.into(),
            body: "isi".into(),
            when_ms: 0,
            ongoing,
        }
    }

    #[test]
    fn sync_tracks_arrivals_and_removals() {
        let dir = tmp_dir("sync");
        let mut store = Store::load(&dir);
        let fresh = store.sync_notifications(&[pn("k1", "com.whatsapp", "Dina", false), pn("k2", "com.spotify.music", "Lagu", true)], 1000);
        assert_eq!(fresh.len(), 2);
        assert!(fresh[1].ongoing);
        assert_eq!(fresh[0].app_name, "WhatsApp");
        assert_eq!(fresh[0].app_color, [37, 211, 102]);

        // Second poll with same items: nothing new, still active.
        let fresh = store.sync_notifications(&[pn("k1", "com.whatsapp", "Dina", false), pn("k2", "com.spotify.music", "Lagu", true)], 2000);
        assert!(fresh.is_empty());
        assert_eq!(store.data.notifications.iter().filter(|n| n.active()).count(), 2);

        // k1 disappears, k3 appears.
        let fresh = store.sync_notifications(&[pn("k2", "com.spotify.music", "Lagu", true), pn("k3", "com.instagram.android", "rendi", false)], 3000);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].key, "k3");
        let k1 = store.data.notifications.iter().find(|n| n.key == "k1").unwrap();
        assert_eq!(k1.removed_at, Some(3000));
        assert_eq!(store.data.notifications.iter().filter(|n| n.active()).count(), 2);
        // history kept
        assert_eq!(store.data.notifications.len(), 3);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mute_clipboard_notes_backups() {
        let dir = tmp_dir("misc");
        let mut store = Store::load(&dir);
        store.set_muted("com.whatsapp", "WhatsApp", true);
        assert!(store.is_muted("com.whatsapp"));
        store.set_muted("com.whatsapp", "WhatsApp", false);
        assert!(!store.is_muted("com.whatsapp"));

        assert!(store.add_clipboard("phone", "halo").is_some());
        assert!(store.add_clipboard("phone", "halo").is_none(), "duplicate ignored");
        assert!(store.add_clipboard("pc", "dari pc").is_some());
        assert_eq!(store.data.clipboard.len(), 2);
        assert!(store.add_clipboard("phone", "   ").is_none());

        let n = store.add_note("  Beli kopi  ").unwrap();
        assert_eq!(n.text, "Beli kopi");
        assert!(store.add_note("   ").is_none());
        let n2 = store.add_note("Kedua").unwrap();
        store.toggle_pin_note(n.id);
        let sorted = store.sorted_notes();
        assert_eq!(sorted[0].id, n.id, "pinned first");
        assert!(store.delete_note(n2.id));
        assert!(!store.delete_note(999_999));

        store.record_backup(BackupEntry {
            saved_name: "a.jpg".into(),
            phone_path: "/sdcard/DCIM/Camera/a.jpg".into(),
            size: 10,
            mtime_ms: 0,
            saved_at: 5,
        });
        assert!(store.backup_exists("/sdcard/DCIM/Camera/a.jpg", 10));
        assert!(!store.backup_exists("/sdcard/DCIM/Camera/a.jpg", 11));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn removals_and_edits_are_persisted() {
        let dir = tmp_dir("dirty");
        {
            let mut store = Store::load(&dir);
            store.sync_notifications(&[pn("k1", "com.whatsapp", "Dina", false), pn("k2", "org.telegram.messenger", "Bot", false)], 1000);
            store.save();
        }
        {
            let mut store = Store::load(&dir);
            // k2 disappeared → removal must mark the store dirty and persist
            store.sync_notifications(&[pn("k1", "com.whatsapp", "Dina", false)], 2000);
            assert!(store.dirty, "removal alone must dirty the store");
            store.save_if_dirty();
        }
        {
            let mut store = Store::load(&dir);
            assert_eq!(store.data.notifications.iter().find(|n| n.key == "k2").unwrap().removed_at, Some(2000));
            // k1 was edited by its app → dirty as well
            store.sync_notifications(&[pn("k1", "com.whatsapp", "Dina (edit)", false)], 3000);
            assert!(store.dirty, "edited title must dirty the store");
            assert_eq!(store.data.notifications.iter().find(|n| n.key == "k1").unwrap().title, "Dina (edit)");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn persistence_roundtrip() {
        let dir = tmp_dir("persist");
        {
            let mut store = Store::load(&dir);
            store.add_note("Catatan tersimpan");
            store.add_clipboard("pc", "teks");
            store.settings_mut().auto_backup = true;
            store.sync_notifications(&[pn("k1", "com.whatsapp", "Halo", false)], 1234);
            store.save();
        }
        let store = Store::load(&dir);
        assert_eq!(store.data.notes.len(), 1);
        assert_eq!(store.data.clipboard.len(), 1);
        assert!(store.data.settings.auto_backup);
        assert_eq!(store.data.notifications.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
