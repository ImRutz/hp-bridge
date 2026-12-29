//! Thin wrapper around the `adb` command line tool. The binary is looked up
//! next to the app (bundled `platform-tools`), in the project `tools` folder,
//! through `ADB_PATH`, or on `PATH`.

use crate::util::run_command;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

pub const SHORT_TIMEOUT: Duration = Duration::from_secs(15);
/// `adb connect` can wait on TCP for a while when the phone is unreachable.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(25);
pub const LONG_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Clone)]
pub struct Adb {
    pub path: Option<PathBuf>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdbDevice {
    pub serial: String,
    pub state: String,
    pub model: Option<String>,
    pub connection: String, // "usb" | "wifi"
}

impl Adb {
    pub fn locate(extra_dirs: &[PathBuf]) -> Adb {
        let file_name = if cfg!(windows) { "adb.exe" } else { "adb" };

        if let Ok(p) = std::env::var("ADB_PATH") {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Adb { path: Some(pb), error: None };
            }
        }

        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("platform-tools").join(file_name));
                candidates.push(dir.join("tools").join("platform-tools").join(file_name));
                candidates.push(dir.join(file_name));
                // When running from `target\debug` or `target\release` inside the
                // project, also look at the project root a few levels up.
                let mut anc = dir.parent();
                for _ in 0..4 {
                    let Some(a) = anc else { break };
                    candidates.push(a.join("tools").join("platform-tools").join(file_name));
                    candidates.push(a.join("platform-tools").join(file_name));
                    anc = a.parent();
                }
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("tools").join("platform-tools").join(file_name));
            candidates.push(cwd.join("platform-tools").join(file_name));
            candidates.push(cwd.join(file_name));
        }
        for d in extra_dirs {
            candidates.push(d.join("platform-tools").join(file_name));
            candidates.push(d.join(file_name));
        }
        if let Ok(path_var) = std::env::var("PATH") {
            for dir in std::env::split_paths(&path_var) {
                candidates.push(dir.join(file_name));
            }
        }
        for c in candidates {
            if c.is_file() {
                return Adb { path: Some(c), error: None };
            }
        }
        Adb {
            path: None,
            error: Some(
                "adb.exe tidak ditemukan. Letakkan platform-tools di folder aplikasi atau tambahkan adb ke PATH."
                    .into(),
            ),
        }
    }

    fn command(&self, args: &[&str]) -> Result<Command, String> {
        let path = self.path.as_ref().ok_or_else(|| {
            self.error
                .clone()
                .unwrap_or_else(|| "adb.exe tidak ditemukan".to_string())
        })?;
        let mut cmd = Command::new(path);
        cmd.args(args);
        Ok(cmd)
    }

    /// A prepared `Command` for long-running child processes (e.g. the
    /// `exec-out screenrecord` stream) where the caller wires up the pipes.
    /// The child is created without a console window (CREATE_NO_WINDOW) so
    /// no black cmd window flashes up from the GUI app.
    pub fn std_command(&self, args: &[&str]) -> Result<Command, String> {
        let mut cmd = self.command(args)?;
        crate::util::hide_window(&mut cmd);
        Ok(cmd)
    }

    /// Run adb and return stdout as text. Errors when adb is missing, times
    /// out, or exits non-zero without any stdout.
    pub fn run(&self, args: &[&str]) -> Result<String, String> {
        self.run_timeout(args, SHORT_TIMEOUT)
    }

    pub fn run_timeout(&self, args: &[&str], timeout: Duration) -> Result<String, String> {
        let cmd = self.command(args)?;
        let res = run_command(cmd, None, timeout)?;
        if res.timed_out {
            return Err("adb tidak merespons (timeout)".into());
        }
        let out = res.stdout_lossy();
        if !res.ok && out.trim().is_empty() {
            let err = res.stderr_lossy();
            let msg = if err.trim().is_empty() { "perintah adb gagal".to_string() } else { err.trim().to_string() };
            return Err(msg);
        }
        Ok(out)
    }

    /// Run adb and capture raw stdout bytes (binary safe).
    pub fn run_bytes(&self, args: &[&str], timeout: Duration) -> Result<Vec<u8>, String> {
        let cmd = self.command(args)?;
        let res = run_command(cmd, None, timeout)?;
        if res.timed_out {
            return Err("adb tidak merespons (timeout)".into());
        }
        if !res.ok {
            let err = res.stderr_lossy();
            let out = res.stdout_lossy();
            let msg = if !err.trim().is_empty() {
                err.trim().to_string()
            } else if !out.trim().is_empty() {
                out.trim().to_string()
            } else {
                "perintah adb gagal".to_string()
            };
            return Err(msg);
        }
        Ok(res.stdout)
    }

    pub fn devices(&self) -> Result<Vec<AdbDevice>, String> {
        let out = self.run(&["devices", "-l"])?;
        Ok(parse_devices(&out))
    }

    pub fn connect(&self, address: &str) -> Result<String, String> {
        let out = self.run_timeout(&["connect", address.trim()], CONNECT_TIMEOUT)?;
        // `adb connect` prints errors on stdout while still exiting 0.
        let lower = out.to_lowercase();
        if lower.contains("failed") || lower.contains("cannot") || lower.contains("unable") || lower.contains("refused") {
            return Err(out.trim().to_string());
        }
        Ok(out.trim().to_string())
    }

    pub fn disconnect(&self, serial: &str) -> Result<String, String> {
        let out = self.run_timeout(&["disconnect", serial], CONNECT_TIMEOUT)?;
        Ok(out.trim().to_string())
    }
}

/// Parse the output of `adb devices -l`.
pub fn parse_devices(output: &str) -> Vec<AdbDevice> {
    let mut out = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("List of devices") || line.starts_with('*') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(serial) = parts.next() else { continue };
        let Some(state) = parts.next() else { continue };
        let mut model = None;
        for tok in parts {
            if let Some(m) = tok.strip_prefix("model:") {
                model = Some(m.replace('_', " "));
            }
        }
        let connection = if serial.contains(':') || serial.contains("_adb-tls-connect") || serial.contains(".adb") {
            "wifi"
        } else {
            "usb"
        };
        out.push(AdbDevice {
            serial: serial.to_string(),
            state: state.to_string(),
            model,
            connection: connection.into(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_devices_list() {
        let out = "* daemon not running; starting now at tcp:5037\n\
* daemon started successfully\n\
List of devices attached\n\
R5CT1234ABC            device product:b0q model:SM_S908E device:b0q transport_id:1\n\
192.168.1.25:5555      device product:b0q model:SM_S908E device:b0q transport_id:2\n\
emulator-5554          offline transport_id:3\n\
4A1B2C3D               unauthorized usb:1-2 transport_id:4\n";
        let d = parse_devices(out);
        assert_eq!(d.len(), 4);
        assert_eq!(d[0].serial, "R5CT1234ABC");
        assert_eq!(d[0].state, "device");
        assert_eq!(d[0].model.as_deref(), Some("SM S908E"));
        assert_eq!(d[0].connection, "usb");
        assert_eq!(d[1].connection, "wifi");
        assert_eq!(d[2].state, "offline");
        assert_eq!(d[3].state, "unauthorized");
        assert_eq!(d[3].connection, "usb");
    }

    #[test]
    fn locate_finds_bundled_adb() {
        let dir = std::env::temp_dir().join(format!("hpb-adb-test-{}", crate::util::now_ms()));
        let pt = dir.join("tools").join("platform-tools");
        std::fs::create_dir_all(&pt).unwrap();
        let name = if cfg!(windows) { "adb.exe" } else { "adb" };
        std::fs::write(pt.join(name), b"stub").unwrap();
        let adb = Adb::locate(&[dir.clone()]);
        assert!(adb.path.is_some(), "bundled adb should be found: {:?}", adb.error);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
