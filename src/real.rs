//! Real Android device access through adb.

use crate::adb::{Adb, LONG_TIMEOUT, SHORT_TIMEOUT};
use crate::device::{BatteryInfo, ClipboardRead, DeviceInfo, FileEntry, StorageInfo};
use crate::notify::{parse_dumpsys, ParsedNotification};
use crate::util::sh_quote;
use chrono::{Local, NaiveDateTime, TimeZone};

#[derive(Clone)]
pub struct RealPhone {
    pub adb: Adb,
    pub serial: String,
}

impl RealPhone {
    pub fn new(adb: Adb, serial: String) -> Self {
        Self { adb, serial }
    }

    fn sh(&self, cmd: &str) -> Result<String, String> {
        self.adb.run(&["-s", &self.serial, "shell", cmd])
    }

    pub fn info(&self) -> Result<DeviceInfo, String> {
        let model = self
            .sh("getprop ro.product.model")
            .map(|s| s.trim().to_string())
            .ok()
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.sh("getprop ro.product.marketname")
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or_else(|| "Android".into());
        let android = self
            .sh("getprop ro.build.version.release")
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let battery = self
            .sh("dumpsys battery")
            .ok()
            .and_then(|out| parse_battery(&out));
        let storage = self.sh("df -k /data").ok().and_then(|out| parse_df(&out));
        let connection = if self.serial.contains(':') || self.serial.contains("_adb-tls-connect") || self.serial.contains(".adb") {
            "wifi"
        } else {
            "usb"
        };
        Ok(DeviceInfo {
            serial: self.serial.clone(),
            model,
            android: if android.is_empty() { "?".into() } else { android },
            battery,
            storage,
            connection: connection.into(),
            demo: false,
        })
    }

    pub fn notifications(&self) -> Result<Vec<ParsedNotification>, String> {
        match self.sh("dumpsys notification --noredact") {
            Ok(out) => {
                if out.contains("Unknown option") || out.contains("Bad argument") || out.to_lowercase().contains("usage: dumpsys") {
                    let out2 = self.sh("dumpsys notification")?;
                    Ok(parse_dumpsys(&out2))
                } else {
                    Ok(parse_dumpsys(&out))
                }
            }
            Err(e) => Err(e),
        }
    }

    /// Turn the display on from the PC with the WAKEUP key (KEYCODE_WAKEUP).
    /// Note: do NOT follow it with `wm dismiss-keyguard` — on the tested
    /// Infinix/XOS Android 12 phone that leaves the display black to
    /// `screenrecord` even though `mWakefulness=Awake` (capture turns fully
    /// black). The lock screen itself is unlocked by the user from the
    /// preview (tap PIN digits + Enter) or on the phone.
    pub fn wake_screen(&self) -> Result<(), String> {
        self.keyevent(224)
    }

    /// Physical display size from `wm size` (prefers "Override size").
    pub fn screen_size(&self) -> Result<(u32, u32), String> {
        let out = self.sh("wm size 2>&1")?;
        parse_wm_size(&out).ok_or_else(|| format!("Ukuran layar tidak terbaca: {}", out.trim()))
    }

    /// Grab a screenshot PNG. `exec-out screencap -p` can occasionally come
    /// back empty or truncated over Wi-Fi/adb, so retry a few times and only
    /// accept a complete PNG (signature + IEND chunk).
    pub fn screenshot(&self) -> Result<Vec<u8>, String> {
        let mut last_err = String::from("tidak ada data");
        for attempt in 0..3 {
            match self.adb.run_bytes(&["-s", &self.serial, "exec-out", "screencap", "-p"], SHORT_TIMEOUT) {
                Ok(bytes) => match extract_png(&bytes) {
                    Some(png) if is_complete_png(&png) => return Ok(png),
                    Some(png) => last_err = format!("PNG tidak lengkap ({} byte)", png.len()),
                    None => last_err = "data bukan PNG".to_string(),
                },
                Err(e) => last_err = e,
            }
            if attempt < 2 {
                std::thread::sleep(std::time::Duration::from_millis(140));
            }
        }
        Err(format!("Tangkapan layar dari HP gagal: {}", last_err))
    }

    pub fn list_dir(&self, path: &str) -> Result<Vec<FileEntry>, String> {
        // `/sdcard` is a symlink on Android; the trailing slash makes ls list
        // the folder contents instead of the symlink itself.
        let target = if path == "/sdcard" { "/sdcard/" } else { path };
        let out = self.sh(&format!("ls -l {} 2>&1", sh_quote(target)))?;
        parse_ls(&out, path)
    }

    pub fn read_file(&self, path: &str) -> Result<Vec<u8>, String> {
        let cmd = format!("cat {} 2>/dev/null", sh_quote(path));
        let bytes = self.adb.run_bytes(&["-s", &self.serial, "exec-out", "sh", "-c", &cmd], LONG_TIMEOUT)?;
        Ok(bytes)
    }

    pub fn write_file(&self, local: &std::path::Path, remote_dir: &str, name: &str) -> Result<(), String> {
        let remote = crate::device::join_path(remote_dir, name);
        let local_s = local.to_string_lossy().to_string();
        let remote_s = remote.to_string();
        let out = self.adb.run(&["-s", &self.serial, "push", &local_s, &remote_s])?;
        let lower = out.to_lowercase();
        if lower.contains("error") || lower.contains("failed") || lower.contains("no such file") {
            return Err(out.trim().to_string());
        }
        Ok(())
    }

    pub fn mkdir(&self, path: &str) -> Result<(), String> {
        let out = self.sh(&format!("mkdir -p {} 2>&1", sh_quote(path)))?;
        let lower = out.to_lowercase();
        if lower.contains("read-only") || lower.contains("permission denied") || lower.contains("no such file") {
            return Err(out.trim().to_string());
        }
        Ok(())
    }

    pub fn delete(&self, path: &str) -> Result<(), String> {
        let out = self.sh(&format!("rm -rf {} 2>&1", sh_quote(path)))?;
        let lower = out.to_lowercase();
        if lower.contains("permission denied") || lower.contains("read-only") || lower.contains("no such file") {
            return Err(out.trim().to_string());
        }
        Ok(())
    }

    pub fn clipboard_get(&self) -> ClipboardRead {
        let out = self.sh("cmd clipboard get-text 2>&1").unwrap_or_default();
        parse_clipboard_output(&out)
    }

    pub fn clipboard_set(&self, text: &str) -> bool {
        let out = self
            .sh(&format!("cmd clipboard set-text {} 2>&1", sh_quote(text)))
            .unwrap_or_default();
        let lower = out.to_lowercase();
        !clipboard_unavailable(&lower)
    }

    // ------------------------------------------------------------ remote input
    /// Single tap at device pixels.
    pub fn tap(&self, x: u32, y: u32) -> Result<(), String> {
        let out = self.sh(&format!("input tap {} {} 2>&1", x, y))?;
        input_result(&out)
    }

    /// Swipe / drag / long-press (same start and end point with a duration).
    pub fn swipe(&self, x1: u32, y1: u32, x2: u32, y2: u32, duration_ms: u32) -> Result<(), String> {
        let ms = duration_ms.clamp(20, 5000);
        let out = self.sh(&format!("input swipe {} {} {} {} {} 2>&1", x1, y1, x2, y2, ms))?;
        input_result(&out)
    }

    /// Hardware / navigation key by numeric Android keycode (BACK=4, HOME=3, …).
    pub fn keyevent(&self, code: u32) -> Result<(), String> {
        let out = self.sh(&format!("input keyevent {} 2>&1", code))?;
        input_result(&out)
    }

    /// Type ASCII text into the focused field via `input text`.
    pub fn input_text(&self, text: &str) -> Result<(), String> {
        let cleaned = sanitize_input_text(text);
        if cleaned.is_empty() {
            return Err("Teks kosong — hanya huruf, angka, dan simbol ASCII yang bisa dikirim".into());
        }
        let out = self.sh(&format!("input text {} 2>&1", sh_quote(&cleaned)))?;
        input_result(&out)
    }
}

/// Parse `wm size` output:
///   Physical size: 1080x2460
///   Override size: 720x1600   ← preferred when present
pub fn parse_wm_size(out: &str) -> Option<(u32, u32)> {
    let mut physical = None;
    let mut over = None;
    for line in out.lines() {
        let lower = line.to_lowercase();
        let Some(idx) = lower.find("size:") else { continue };
        let rest = line[idx + 5..].trim();
        let mut parts = rest.split(['x', 'X']);
        let (Some(w), Some(h)) = (parts.next(), parts.next()) else { continue };
        let w = w.trim().parse::<u32>().ok();
        let h = h.trim().split_whitespace().next().and_then(|s| s.parse::<u32>().ok());
        let (Some(w), Some(h)) = (w, h) else { continue };
        if w == 0 || h == 0 {
            continue;
        }
        if lower.contains("override") {
            over = Some((w, h));
        } else if lower.contains("physical") {
            physical = Some((w, h));
        }
    }
    over.or(physical)
}

/// `input` prints nothing on success; any "Error"/"Exception" means it failed.
fn input_result(out: &str) -> Result<(), String> {
    let lower = out.to_lowercase();
    if lower.contains("exception") || lower.contains("error") || lower.contains("unknown command") || lower.contains("usage:") {
        Err(out.trim().to_string())
    } else {
        Ok(())
    }
}

/// Prepare text for `input text`: spaces become `%s` (the command's own space
/// escape), tabs/newlines become spaces, non-ASCII characters are dropped
/// (KeyCharacterMap cannot inject them via adb). The result is shell-quoted by
/// the caller.
pub fn sanitize_input_text(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c == ' ' || c == '\t' || c == '\n' || c == '\r' {
            out.push_str("%s");
        } else if c.is_ascii_graphic() {
            out.push(c);
        }
        // control and non-ASCII characters cannot be injected by `input text`
    }
    out
}

fn extract_png(bytes: &[u8]) -> Option<Vec<u8>> {
    const SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.len() < 8 {
        return None;
    }
    let pos = bytes.windows(8).position(|w| w == SIG)?;
    Some(bytes[pos..].to_vec())
}

/// A screenshot PNG is only usable if the IEND chunk made it to the end;
/// truncated reads are retried in `screenshot`.
fn is_complete_png(png: &[u8]) -> bool {
    png.len() > 200 && png[png.len().saturating_sub(12)..].windows(4).any(|w| w == b"IEND")
}

/// Parse `dumpsys battery` output.
pub fn parse_battery(out: &str) -> Option<BatteryInfo> {
    let mut level: Option<u8> = None;
    let mut status: Option<u8> = None;
    let mut temperature: Option<f32> = None;
    for line in out.lines() {
        let line = line.trim();
        if let Some(v) = line.strip_prefix("level:") {
            level = v.trim().parse::<u8>().ok();
        } else if let Some(v) = line.strip_prefix("status:") {
            status = v.trim().parse::<u8>().ok();
        } else if let Some(v) = line.strip_prefix("temperature:") {
            temperature = v.trim().parse::<f32>().ok().map(|t| t / 10.0);
        }
    }
    let level = level?;
    let charging = matches!(status, Some(2) | Some(5)); // CHARGING | FULL
    Some(BatteryInfo { level: level.min(100), charging, temperature })
}

/// Parse `df -k /data` output.
pub fn parse_df(out: &str) -> Option<StorageInfo> {
    for line in out.lines().rev() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 4 {
            continue;
        }
        let (total_k, used_k) = match (tokens[1].parse::<u64>(), tokens[2].parse::<u64>()) {
            (Ok(t), Ok(u)) if t > 0 => (t, u),
            _ => continue,
        };
        return Some(StorageInfo { used_bytes: used_k.saturating_mul(1024), total_bytes: total_k.saturating_mul(1024) });
    }
    None
}

fn is_date_token(t: &str) -> bool {
    // 2026-12-28
    t.len() == 10
        && t.as_bytes()[4] == b'-'
        && t.as_bytes()[7] == b'-'
        && t[0..4].chars().all(|c| c.is_ascii_digit())
        && t[5..7].chars().all(|c| c.is_ascii_digit())
        && t[8..10].chars().all(|c| c.is_ascii_digit())
}

fn is_time_token(t: &str) -> bool {
    // 09:41
    let mut parts = t.split(':');
    let (Some(h), Some(m), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    h.len() == 2 && m.len() == 2 && t.chars().all(|c| c.is_ascii_digit() || c == ':')
}

fn parse_ls_time(date: &str, time: &str) -> i64 {
    let dt = NaiveDateTime::parse_from_str(&format!("{} {}", date, time), "%Y-%m-%d %H:%M").ok();
    if let Some(dt) = dt {
        if let Some(local) = Local.from_local_datetime(&dt).single() {
            return local.timestamp_millis();
        }
        return dt.and_utc().timestamp_millis();
    }
    0
}

/// Parse `ls -l` output from the phone. Returns an error for missing folders
/// or permission problems (those come back on the first lines of output).
pub fn parse_ls(out: &str, path: &str) -> Result<Vec<FileEntry>, String> {
    let mut entries: Vec<FileEntry> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    for line in out.lines() {
        let line = line.trim_end();
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("total ") {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("ls: ") {
            errors.push(rest.to_string());
            continue;
        }
        if trimmed.starts_with("ls:") || trimmed.to_lowercase().contains("no such file or directory") || trimmed.to_lowercase().starts_with("opendir failed") {
            errors.push(trimmed.to_string());
            continue;
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if tokens.len() < 7 {
            continue;
        }
        let perms = tokens[0];
        let first = perms.as_bytes().first().copied().unwrap_or(b'-');
        if !matches!(first, b'-' | b'd' | b'l') {
            continue;
        }
        // Locate the date token: YYYY-MM-DD (toybox) at index >= 4.
        let date_idx = tokens
            .iter()
            .enumerate()
            .skip(4)
            .find(|(_, t)| is_date_token(t))
            .map(|(i, _)| i);
        let Some(date_idx) = date_idx else { continue };
        if tokens.len() <= date_idx + 2 {
            continue;
        }
        let time_tok = tokens[date_idx + 1];
        if !is_time_token(time_tok) {
            continue;
        }
        let size = tokens.get(4).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        let name = tokens[date_idx + 2..].join(" ");
        let name = match name.find(" -> ") {
            Some(i) if first == b'l' => name[..i].trim().to_string(),
            _ => name,
        };
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        entries.push(FileEntry {
            name,
            is_dir: first == b'd',
            size,
            mtime_ms: parse_ls_time(tokens[date_idx], time_tok),
        });
    }
    if entries.is_empty() {
        if let Some(e) = errors.first() {
            return Err(format!("Tidak bisa membuka {}: {}", path, e));
        }
        return Err(format!("Folder tidak ditemukan atau kosong: {}", path));
    }
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(entries)
}

/// Output of `cmd clipboard ...` that means the ROM does not implement the
/// clipboard shell service (stock Android 12, e.g. Infinix XOS:
/// "No shell command implementation.").
fn clipboard_unavailable(lower: &str) -> bool {
    lower.contains("can't find service")
        || lower.contains("unknown command")
        || lower.contains("unknown service")
        || lower.contains("usage:")
        || lower.contains("inaccessible")
        || lower.contains("not found")
        || lower.contains("exception")
        || lower.contains("error:")
        || lower.contains("no shell command implementation")
        || lower.contains("not implemented")
        || lower.contains("unsupported")
        || lower.contains("permission denial")
        || lower.contains("securityexception")
}

/// Interpret `cmd clipboard get-text 2>&1` output.
pub fn parse_clipboard_output(out: &str) -> ClipboardRead {
    let trimmed = out.trim();
    if trimmed.is_empty() {
        return ClipboardRead { text: String::new(), supported: true, source: "adb".into() };
    }
    let lower = trimmed.to_lowercase();
    if clipboard_unavailable(&lower) {
        return ClipboardRead { text: String::new(), supported: false, source: "adb".into() };
    }
    // Some ROMs print ClipData { text/plain {T: "..."} }; extract the quoted text.
    if let Some(pos) = trimmed.find("T: \"") {
        let rest = &trimmed[pos + 4..];
        if let Some(end) = rest.rfind("\"}") {
            let inner = &rest[..end];
            let unescaped = inner.replace("\\\"", "\"").replace("\\n", "\n").replace("\\\\", "\\");
            return ClipboardRead { text: unescaped, supported: true, source: "adb".into() };
        }
    }
    ClipboardRead { text: trimmed.to_string(), supported: true, source: "adb".into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Datelike;

    #[test]
    fn battery_parsing() {
        let out = "Current Battery Service state:\n  AC powered: false\n  USB powered: true\n  status: 2\n  health: 2\n  level: 78\n  temperature: 310\n  voltage: 4123\n";
        let b = parse_battery(out).unwrap();
        assert_eq!(b.level, 78);
        assert!(b.charging);
        assert_eq!(b.temperature, Some(31.0));

        let b2 = parse_battery("  status: 3\n  level: 45\n").unwrap();
        assert!(!b2.charging);
        assert_eq!(b2.level, 45);
        assert_eq!(parse_battery("garbage"), None);
    }

    #[test]
    fn df_parsing() {
        let out = "Filesystem      1K-blocks       Used Available Use% Mounted on\n/dev/block/dm-5  123456789  56789012  66667777  46% /data\n";
        let s = parse_df(out).unwrap();
        assert_eq!(s.total_bytes, 123456789 * 1024);
        assert_eq!(s.used_bytes, 56789012 * 1024);
        assert!(parse_df("Filesystem 1K-blocks Used\n").is_none());
    }

    #[test]
    fn ls_parsing() {
        let out = "total 24\n\
drwxrwx--x 2 u0_a123 media_rw 3452 2026-12-27 20:41 Camera\n\
drwxrwx--x 2 u0_a123 media_rw 3452 2026-12-26 18:33 Documents\n\
-rw-rw---- 1 u0_a123 media_rw 48211 2026-12-27 20:41 IMG_20261227_204112.jpg\n\
-rw-rw---- 1 u0_a123 media_rw 1204 2026-12-20 08:05 catatan ide.txt\n\
lrwxrwxrwx 1 root root 21 2026-12-01 00:00 link -> /storage/emulated/0\n";
        let list = parse_ls(out, "/sdcard").unwrap();
        assert_eq!(list.len(), 5);
        assert!(list[0].is_dir);
        assert_eq!(list[0].name, "Camera");
        let file = list.iter().find(|e| e.name == "IMG_20261227_204112.jpg").unwrap();
        assert!(!file.is_dir);
        assert_eq!(file.size, 48211);
        let dt = Local.timestamp_millis_opt(file.mtime_ms).single().unwrap();
        assert_eq!(dt.year(), 2026);
        assert!(list.iter().any(|e| e.name == "catatan ide.txt"));
        let link = list.iter().find(|e| e.name == "link").unwrap();
        assert_eq!(link.name, "link");

        let err = parse_ls("ls: /sdcard/Nope: No such file or directory\n", "/sdcard/Nope").unwrap_err();
        assert!(err.contains("No such file"), "{}", err);
        let empty = parse_ls("total 0\n", "/sdcard/Empty").unwrap_err();
        assert!(empty.contains("kosong") || empty.contains("tidak ditemukan"));
    }

    #[test]
    fn clipboard_outputs() {
        let r = parse_clipboard_output("Halo dari HP\n");
        assert!(r.supported);
        assert_eq!(r.text, "Halo dari HP");
        let r = parse_clipboard_output("cmd: Can't find service: clipboard\n");
        assert!(!r.supported);
        let r = parse_clipboard_output("ClipData { text/plain {T: \"isi \\\"kutip\\\"\"} }\n");
        assert!(r.supported);
        assert_eq!(r.text, "isi \"kutip\"");
        // Real Infinix HOT 20S / Android 12 response
        let r = parse_clipboard_output("No shell command implementation.\r\n");
        assert!(!r.supported);
        assert!(r.text.is_empty());
        assert!(clipboard_unavailable(&"no shell command implementation.".to_string()));
    }

    #[test]
    fn wm_size_parsing() {
        assert_eq!(parse_wm_size("Physical size: 1080x2460\n"), Some((1080, 2460)));
        // Infinix HOT 20S sample with trailing prompt text
        assert_eq!(
            parse_wm_size("Physical size: 1080x2460\r\n"),
            Some((1080, 2460))
        );
        assert_eq!(
            parse_wm_size("Physical size: 1080x2460\nOverride size: 720x1600\n"),
            Some((720, 1600))
        );
        assert_eq!(parse_wm_size("garbage"), None);
        assert_eq!(parse_wm_size("Physical size: 0x0"), None);
    }

    #[test]
    fn remote_input_escaping() {
        assert_eq!(sanitize_input_text("halo dunia"), "halo%sdunia");
        assert_eq!(sanitize_input_text("  spasi\nbaris\ttab  "), "%s%sspasi%sbaris%stab%s%s");
        assert_eq!(sanitize_input_text("café 日本語 ok"), "caf%s%sok");
        assert_eq!(sanitize_input_text("id=abc_123-!@#"), "id=abc_123-!@#");
        // non-ASCII characters are dropped (input text can't inject them)
        assert_eq!(sanitize_input_text("A\u{1f600}B"), "AB");
        // shell quoting keeps quotes and $ literal
        assert_eq!(sh_quote("it's $5"), "'it'\\''s $5'");
        // input command output handling
        assert!(input_result("").is_ok());
        assert!(input_result("Exception occurred while executing 'tap':\njava.lang.SecurityException").is_err());
        assert!(input_result("Error: Invalid arguments for command: text").is_err());
        assert!(input_result("Unknown command: foo").is_err());
    }

    #[test]
    fn png_extraction_strips_prefix() {
        let mut data = b"\r\njunk".to_vec();
        data.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3]);
        let out = extract_png(&data).unwrap();
        assert_eq!(&out[..4], &[0x89, b'P', b'N', b'G']);
        assert_eq!(out.len(), 11);
        assert!(extract_png(b"not a png").is_none());

        // A complete PNG ends with the IEND chunk; truncated reads are rejected.
        let mut full = vec![0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        full.extend(std::iter::repeat_n(0x11u8, 400));
        full.extend_from_slice(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]);
        assert!(is_complete_png(&full));
        assert!(!is_complete_png(&full[..full.len() - 8]), "truncated must be rejected");
        assert!(!is_complete_png(&full[..100]));
    }
}
