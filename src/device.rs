//! Types shared by the real (adb) and demo phone implementations.

/// Folders scanned for photos during a backup, in this order.
pub const PHOTO_SOURCES: [&str; 2] = ["/sdcard/DCIM/Camera", "/sdcard/Pictures/Screenshots"];

#[derive(Clone, Debug, PartialEq)]
pub struct BatteryInfo {
    pub level: u8,
    pub charging: bool,
    pub temperature: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StorageInfo {
    pub used_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceInfo {
    pub serial: String,
    pub model: String,
    pub android: String,
    pub battery: Option<BatteryInfo>,
    pub storage: Option<StorageInfo>,
    pub connection: String, // "usb" | "wifi" | "demo"
    pub demo: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub mtime_ms: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClipboardRead {
    pub text: String,
    pub supported: bool,
    pub source: String,
}

pub fn is_image_name(name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "heic" | "heif")
}

/// `/sdcard/DCIM/Camera/foto.jpg` -> `foto.jpg`
pub fn base_name(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}

/// Join a directory and a child name with a single slash.
pub fn join_path(dir: &str, name: &str) -> String {
    if dir.ends_with('/') {
        format!("{}{}", dir, name)
    } else {
        format!("{}/{}", dir, name)
    }
}

/// Parent of a phone path. The `/sdcard` root has no parent.
pub fn parent_path(path: &str) -> Option<String> {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "/sdcard" {
        return None;
    }
    match trimmed.rfind('/') {
        Some(0) => Some("/".into()),
        Some(i) => {
            let parent = &trimmed[..i];
            if parent.is_empty() || parent == "/sdcard" {
                if parent == "/sdcard" {
                    Some("/sdcard".into())
                } else {
                    None
                }
            } else {
                Some(parent.to_string())
            }
        }
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_helpers() {
        assert_eq!(base_name("/sdcard/DCIM/Camera/foto.jpg"), "foto.jpg");
        assert_eq!(join_path("/sdcard", "DCIM"), "/sdcard/DCIM");
        assert_eq!(join_path("/sdcard/", "DCIM"), "/sdcard/DCIM");
        assert_eq!(parent_path("/sdcard/DCIM/Camera"), Some("/sdcard/DCIM".into()));
        assert_eq!(parent_path("/sdcard/DCIM"), Some("/sdcard".into()));
        assert_eq!(parent_path("/sdcard"), None);
        assert_eq!(parent_path("/sdcard/"), None);
    }

    #[test]
    fn image_detection() {
        assert!(is_image_name("a.JPG"));
        assert!(is_image_name("b.webp"));
        assert!(is_image_name("c.heic"));
        assert!(!is_image_name("d.mp4"));
        assert!(!is_image_name("noext"));
    }
}
