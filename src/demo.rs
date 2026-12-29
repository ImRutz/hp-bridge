//! Simulated Android phone used in demo mode (no device required). It keeps a
//! small in-memory file system, a notification list that can dismiss/arrive,
//! and a clipboard — everything the real adb backend offers.

use crate::device::{parent_path, BatteryInfo, ClipboardRead, DeviceInfo, FileEntry, StorageInfo};
use crate::notify::ParsedNotification;
use std::collections::BTreeMap;

const SCREEN_PNG: &[u8] = include_bytes!("../assets/demo/screen.png");
const PHOTO_1: &[u8] = include_bytes!("../assets/demo/photo-1.jpg");
const PHOTO_2: &[u8] = include_bytes!("../assets/demo/photo-2.jpg");
const PHOTO_3: &[u8] = include_bytes!("../assets/demo/photo-3.jpg");
const PHOTO_4: &[u8] = include_bytes!("../assets/demo/photo-4.jpg");
const PHOTO_5: &[u8] = include_bytes!("../assets/demo/photo-5.jpg");

const SYNTH_EVERY_MS: i64 = 45_000;

#[derive(Clone)]
struct DemoNode {
    is_dir: bool,
    size: u64,
    mtime_ms: i64,
    content: Vec<u8>,
}

pub struct DemoPhone {
    nodes: BTreeMap<String, DemoNode>,
    pub active: Vec<ParsedNotification>,
    pub clipboard: String,
    seq: u64,
    synth: usize,
    last_synth_ms: i64,
    pub synth_enabled: bool,
}

impl DemoPhone {
    pub fn new(now: i64) -> DemoPhone {
        let mut d = DemoPhone {
            nodes: BTreeMap::new(),
            active: Vec::new(),
            clipboard: "https://contoh.test/undangan?acara=rapat-19.30".into(),
            seq: 100,
            synth: 0,
            last_synth_ms: now,
            synth_enabled: true,
        };
        for dir in [
            "/sdcard",
            "/sdcard/DCIM",
            "/sdcard/DCIM/Camera",
            "/sdcard/Documents",
            "/sdcard/Download",
            "/sdcard/Music",
            "/sdcard/Pictures",
            "/sdcard/Pictures/Screenshots",
        ] {
            d.add_dir(dir, now);
        }
        d.add_bytes("/sdcard/DCIM/Camera/IMG_20261227_204112.jpg", PHOTO_1, now - 3_600_000);
        d.add_bytes("/sdcard/DCIM/Camera/IMG_20261226_183355.jpg", PHOTO_2, now - 25 * 3_600_000);
        d.add_bytes("/sdcard/DCIM/Camera/IMG_20261225_221040.jpg", PHOTO_3, now - 49 * 3_600_000);
        d.add_bytes("/sdcard/Pictures/Screenshots/Screenshot_20261228-091502.png", PHOTO_4, now - 2 * 3_600_000);
        d.add_bytes("/sdcard/Pictures/Screenshots/Screenshot_20261227-174422.png", PHOTO_5, now - 7 * 3_600_000);

        d.add_text(
            "/sdcard/Documents/catatan-ide.txt",
            "Ide proyek akhir pekan:\n1. Backup foto otomatis dari HP\n2. Rapikan arsip nota bulanan\n3. Coba resep kopi tubruk\n",
            now - 5 * 3_600_000,
        );
        d.add_text(
            "/sdcard/Documents/TODO.txt",
            "- Bayar listrik\n- Telepon kurir paket\n- Kirim laporan mingguan\n",
            now - 26 * 3_600_000,
        );
        d.add_text(
            "/sdcard/Download/panduan-hpbridge.txt",
            "HPBridge Desktop\n\n1. Aktifkan Opsi Pengembang + Debugging USB di HP.\n2. Sambungkan kabel data, lalu izinkan sidik jari RSA.\n3. Atau sambungkan lewat Wi-Fi: adb tcpip 5555 lalu adb connect IP:5555.\n\nSemua fitur berjalan lokal di PC ini.\n",
            now - 2 * 86_400_000,
        );
        d.add_text(
            "/sdcard/Download/invoice-2026-12.pdf",
            "%PDF-1.4\n% demo invoice\n1 0 obj << /Type /Catalog >> endobj\ntrailer << /Root 1 0 R >>\n%%EOF\n",
            now - 4 * 86_400_000,
        );

        d.active = vec![
            ParsedNotification {
                key: "demo|spotify|1".into(),
                pkg: "com.spotify.music".into(),
                title: "Lagu Malam".into(),
                body: "Sedang diputar · Midnight City — M83".into(),
                when_ms: now - 120_000,
                ongoing: true,
            },
            ParsedNotification {
                key: "demo|instagram|2".into(),
                pkg: "com.instagram.android".into(),
                title: "rendi.pratama".into(),
                body: "mulai mengikuti kamu".into(),
                when_ms: now - 600_000,
                ongoing: false,
            },
            ParsedNotification {
                key: "demo|gmail|3".into(),
                pkg: "com.google.android.gm".into(),
                title: "Tokopedia".into(),
                body: "Pesanan kamu sedang dikirim".into(),
                when_ms: now - 900_000,
                ongoing: false,
            },
            ParsedNotification {
                key: "demo|gojek|4".into(),
                pkg: "com.gojek.app".into(),
                title: "Driver sedang menuju lokasi".into(),
                body: "3 menit lagi sampai · B 4821 KJT".into(),
                when_ms: now - 1_500_000,
                ongoing: false,
            },
            ParsedNotification {
                key: "demo|telegram|5".into(),
                pkg: "org.telegram.messenger".into(),
                title: "DevOps Bot".into(),
                body: "Deploy #482 selesai — semua service sehat".into(),
                when_ms: now - 2_400_000,
                ongoing: false,
            },
            ParsedNotification {
                key: "demo|whatsapp|6".into(),
                pkg: "com.whatsapp".into(),
                title: "Dina".into(),
                body: "Nanti malam jadi main? Aku di kafe depan stasiun".into(),
                when_ms: now - 3_000_000,
                ongoing: false,
            },
        ];
        d
    }

    fn add_dir(&mut self, path: &str, now: i64) {
        self.nodes.insert(
            path.to_string(),
            DemoNode { is_dir: true, size: 0, mtime_ms: now - 6 * 3_600_000, content: Vec::new() },
        );
    }

    fn add_bytes(&mut self, path: &str, bytes: &[u8], mtime: i64) {
        self.nodes.insert(
            path.to_string(),
            DemoNode { is_dir: false, size: bytes.len() as u64, mtime_ms: mtime, content: bytes.to_vec() },
        );
    }

    fn add_text(&mut self, path: &str, text: &str, mtime: i64) {
        self.add_bytes(path, text.as_bytes(), mtime);
    }

    pub fn info(&self) -> DeviceInfo {
        DeviceInfo {
            serial: "demo-0001".into(),
            model: "Xiaomi 15 (Demo)".into(),
            android: "15".into(),
            battery: Some(BatteryInfo { level: 78, charging: true, temperature: Some(31.0) }),
            storage: Some(StorageInfo {
                used_bytes: 118_u64 * 1024 * 1024 * 1024,
                total_bytes: 256_u64 * 1024 * 1024 * 1024,
            }),
            connection: "demo".into(),
            demo: true,
        }
    }

    pub fn screenshot(&self) -> Vec<u8> {
        SCREEN_PNG.to_vec()
    }

    pub fn list_dir(&self, path: &str) -> Result<Vec<FileEntry>, String> {
        let key = if path.is_empty() { "/sdcard" } else { path };
        let trimmed = key.trim_end_matches('/');
        let base = if trimmed.is_empty() { "/sdcard" } else { trimmed };
        match self.nodes.get(base) {
            Some(n) if n.is_dir => {}
            Some(_) => return Err(format!("{} bukan folder", base)),
            None => return Err(format!("Folder tidak ditemukan: {}", base)),
        }
        let mut entries: Vec<FileEntry> = Vec::new();
        for (p, n) in self.nodes.iter() {
            if p == base {
                continue;
            }
            if parent_path(p).as_deref() == Some(base) {
                let name = p.rsplit('/').next().unwrap_or(p).to_string();
                entries.push(FileEntry { name, is_dir: n.is_dir, size: n.size, mtime_ms: n.mtime_ms });
            }
        }
        entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        if entries.is_empty() {
            // A real empty folder lists no entries; reflection keeps the empty vec.
            return Ok(entries);
        }
        Ok(entries)
    }

    pub fn read_file(&self, path: &str) -> Result<Vec<u8>, String> {
        match self.nodes.get(path) {
            Some(n) if !n.is_dir => Ok(n.content.clone()),
            Some(_) => Err(format!("{} adalah folder", path)),
            None => Err(format!("Berkas tidak ditemukan: {}", path)),
        }
    }

    pub fn write_file(&mut self, remote_dir: &str, name: &str, bytes: Vec<u8>, now: i64) -> Result<(), String> {
        let dir = remote_dir.trim_end_matches('/');
        match self.nodes.get(dir) {
            Some(n) if n.is_dir => {}
            _ => return Err(format!("Folder tujuan tidak ditemukan: {}", remote_dir)),
        }
        let path = format!("{}/{}", dir, name);
        let size = bytes.len() as u64;
        self.nodes.insert(
            path,
            DemoNode { is_dir: false, size, mtime_ms: now, content: bytes },
        );
        Ok(())
    }

    pub fn mkdir(&mut self, path: &str, now: i64) -> Result<(), String> {
        let clean = path.trim_end_matches('/');
        if !clean.starts_with("/sdcard") {
            return Err("Hanya bisa membuat folder di /sdcard".into());
        }
        if self.nodes.contains_key(clean) {
            return Err(format!("Folder sudah ada: {}", clean));
        }
        let mut acc = String::new();
        for (i, part) in clean.split('/').enumerate() {
            if i == 0 || part.is_empty() {
                continue;
            }
            acc.push('/');
            acc.push_str(part);
            if !self.nodes.contains_key(&acc) {
                self.add_dir(&acc, now);
            }
        }
        Ok(())
    }

    pub fn delete(&mut self, path: &str) -> Result<(), String> {
        let clean = path.trim_end_matches('/');
        if clean == "/sdcard" || clean.is_empty() || clean == "/sdcard/DCIM" || clean == "/sdcard/Pictures" {
            return Err("Folder sistem ini tidak boleh dihapus di mode demo".into());
        }
        if !self.nodes.contains_key(clean) {
            return Err(format!("Tidak ditemukan: {}", clean));
        }
        let prefix = format!("{}/", clean);
        self.nodes.retain(|k, _| k != clean && !k.starts_with(&prefix));
        Ok(())
    }

    pub fn clipboard_get(&self) -> ClipboardRead {
        ClipboardRead { text: self.clipboard.clone(), supported: true, source: "demo".into() }
    }

    pub fn clipboard_set(&mut self, text: &str) -> bool {
        self.clipboard = text.to_string();
        true
    }

    /// Current active notifications. In demo mode a new synthetic notification
    /// arrives every ~45 seconds so the live feed can be seen working.
    pub fn notifications(&mut self, now: i64) -> Vec<ParsedNotification> {
        if self.synth_enabled && now - self.last_synth_ms >= SYNTH_EVERY_MS {
            self.last_synth_ms = now;
            self.seq += 1;
            let templates: [(&str, &str, &str); 4] = [
                ("com.whatsapp", "Raka", "Oke, nanti aku kabari kalau udah sampai rumah"),
                ("com.instagram.android", "sinta.dewi", "mulai mengikuti kamu"),
                ("com.google.android.calendar", "Rapat mingguan", "Dimulai 10 menit lagi · Ruang Audio"),
                ("com.shopee.id", "Kurir Paket", "Paket kamu sedang dalam perjalanan ke alamat tujuan"),
            ];
            let (pkg, title, body) = templates[self.synth % templates.len()];
            self.synth += 1;
            let key = format!("demo|synth|{}", self.seq);
            self.active.insert(
                0,
                ParsedNotification {
                    key,
                    pkg: pkg.into(),
                    title: title.into(),
                    body: body.into(),
                    when_ms: now,
                    ongoing: false,
                },
            );
            // Keep the list bounded: drop the oldest non-ongoing notification.
            if self.active.len() >= 12 {
                if let Some(pos) = self.active.iter().rposition(|n| !n.ongoing) {
                    self.active.remove(pos);
                }
            }
        }
        self.active.clone()
    }

    pub fn dismiss(&mut self, key: &str) -> bool {
        match self.active.iter().position(|n| n.key == key) {
            Some(i) if !self.active[i].ongoing => {
                self.active.remove(i);
                true
            }
            _ => false,
        }
    }

    pub fn clear(&mut self) {
        self.active.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::now_ms;

    #[test]
    fn demo_filesystem_ops() {
        let now = now_ms();
        let mut d = DemoPhone::new(now);
        d.synth_enabled = false;
        let root = d.list_dir("/sdcard").unwrap();
        let names: Vec<&str> = root.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["DCIM", "Documents", "Download", "Music", "Pictures"]);

        let cam = d.list_dir("/sdcard/DCIM/Camera").unwrap();
        assert_eq!(cam.len(), 3);
        assert!(cam.iter().all(|e| !e.is_dir && e.size > 0));
        let bytes = d.read_file("/sdcard/DCIM/Camera/IMG_20261227_204112.jpg").unwrap();
        assert!(bytes.len() > 10_000);

        assert!(d.list_dir("/sdcard/Nope").is_err());

        d.mkdir("/sdcard/Download/Arsip/2026", now).unwrap();
        assert!(d.list_dir("/sdcard/Download").unwrap().iter().any(|e| e.name == "Arsip" && e.is_dir));
        assert!(d.mkdir("/sdcard/Download", now).is_err());

        d.write_file("/sdcard/Download/Arsip", "uji.txt", b"halo".to_vec(), now).unwrap();
        assert_eq!(d.read_file("/sdcard/Download/Arsip/uji.txt").unwrap(), b"halo");

        d.delete("/sdcard/Download/Arsip").unwrap();
        assert!(!d.list_dir("/sdcard/Download").unwrap().iter().any(|e| e.name == "Arsip"));
        assert!(d.read_file("/sdcard/Download/Arsip/uji.txt").is_err());
        assert!(d.delete("/sdcard").is_err());
    }

    #[test]
    fn demo_notifications_arrive_and_dismiss() {
        let now = now_ms();
        let mut d = DemoPhone::new(now);
        d.synth_enabled = false;
        let list = d.notifications(now);
        assert_eq!(list.len(), 6);
        assert!(list[0].ongoing);
        assert!(!d.dismiss("demo|spotify|1"), "ongoing cannot be dismissed");
        assert!(d.dismiss("demo|whatsapp|6"));
        assert_eq!(d.notifications(now).len(), 5);

        d.synth_enabled = true;
        d.last_synth_ms = now - SYNTH_EVERY_MS - 1;
        let list = d.notifications(now);
        assert_eq!(list.len(), 6);
        assert_eq!(list[0].pkg, "com.whatsapp");
        assert_eq!(list[0].title, "Raka");
        assert!(list[0].key.starts_with("demo|synth|"));

        d.clear();
        assert!(d.notifications(now).is_empty());
    }

    #[test]
    fn demo_clipboard_and_info() {
        let now = now_ms();
        let mut d = DemoPhone::new(now);
        d.synth_enabled = false;
        let info = d.info();
        assert!(info.demo);
        assert_eq!(info.model, "Xiaomi 15 (Demo)");
        assert_eq!(info.battery.as_ref().unwrap().level, 78);
        let c = d.clipboard_get();
        assert!(c.supported);
        assert!(d.clipboard_set("halo"));
        assert_eq!(d.clipboard_get().text, "halo");
    }
}
