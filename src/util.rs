//! Small helpers shared by the core and the UI: time formatting, byte sizes,
//! and a timeout-aware command runner (so a stuck `adb` call can never freeze
//! the worker thread forever).

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const MONTHS_ID: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn local(ts_ms: i64) -> chrono::DateTime<chrono::Local> {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_millis_opt(ts_ms)
        .single()
        .unwrap_or_else(|| chrono::Local.timestamp_millis_opt(0).unwrap())
}

/// "baru saja", "5 mnt lalu", "3 jam lalu", "kemarin", or "28 Des".
pub fn fmt_relative(ts_ms: i64) -> String {
    if ts_ms <= 0 {
        return "-".into();
    }
    let diff = now_ms() - ts_ms;
    if diff < 0 {
        return "baru saja".into();
    }
    let secs = diff / 1000;
    if secs < 45 {
        "baru saja".into()
    } else if secs < 3600 {
        format!("{} mnt lalu", (secs / 60).max(1))
    } else if secs < 86_400 {
        format!("{} jam lalu", secs / 3600)
    } else if secs < 172_800 {
        "kemarin".into()
    } else {
        let d = local(ts_ms);
        format!("{} {}", d.format("%-d"), MONTHS_ID[d.format("%m").to_string().parse::<usize>().unwrap_or(1) - 1])
    }
}

/// "28 Des 00.54"
pub fn fmt_day_time(ts_ms: i64) -> String {
    let d = local(ts_ms);
    format!(
        "{} {} {}",
        d.format("%-d"),
        MONTHS_ID[d.format("%m").to_string().parse::<usize>().unwrap_or(1) - 1],
        d.format("%H.%M")
    )
}

/// "28 Des 2026 · 09.41"
pub fn fmt_datetime(ts_ms: i64) -> String {
    let d = local(ts_ms);
    format!(
        "{} {} {} · {}",
        d.format("%-d"),
        MONTHS_ID[d.format("%m").to_string().parse::<usize>().unwrap_or(1) - 1],
        d.format("%Y"),
        d.format("%H.%M")
    )
}

/// "09.41.07"
pub fn fmt_clock(ts_ms: i64) -> String {
    local(ts_ms).format("%H.%M.%S").to_string()
}

/// 1234567 -> "1,2 MB"
pub fn fmt_bytes(n: u64) -> String {
    if n < 1024 {
        return format!("{} B", n);
    }
    let units = ["KB", "MB", "GB", "TB"];
    let mut v = n as f64 / 1024.0;
    let mut i = 0usize;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    let s = if v >= 100.0 { format!("{:.0}", v) } else { format!("{:.1}", v) };
    format!("{} {}", s.replace('.', ","), units[i])
}

pub fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' => '_',
            c if (c as u32) < 32 => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').trim();
    if trimmed.is_empty() {
        "berkas".into()
    } else {
        trimmed.chars().take(120).collect()
    }
}

/// Append " (1)", " (2)", ... before the extension until `dir/name` is free.
pub fn unique_path(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    for n in 1..10_000 {
        let candidate = dir.join(format!("{} ({}){}", stem, n, ext));
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{}-{}{}", stem, now_ms(), ext))
}

/// Quote a value for a POSIX shell (used inside `adb shell "..."`).
pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn hide_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

pub struct CmdResult {
    pub ok: bool,
    pub timed_out: bool,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl CmdResult {
    pub fn stdout_lossy(&self) -> String {
        String::from_utf8_lossy(&self.stdout).to_string()
    }
    pub fn stderr_lossy(&self) -> String {
        String::from_utf8_lossy(&self.stderr).to_string()
    }
}

/// Run a command to completion with a timeout. Stdout/stderr are captured as
/// raw bytes (binary-safe for `adb exec-out screencap`), stdin can be fed.
pub fn run_command(mut cmd: Command, stdin_data: Option<Vec<u8>>, timeout: Duration) -> Result<CmdResult, String> {
    cmd.stdin(if stdin_data.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_window(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("gagal menjalankan perintah: {}", e))?;

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let stdin_pipe = child.stdin.take();

    let out_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = stdout_pipe {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let err_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = stderr_pipe {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let in_thread = stdin_data.map(|data| {
        std::thread::spawn(move || {
            if let Some(mut p) = stdin_pipe {
                let _ = p.write_all(&data);
            }
        })
    });

    let start = Instant::now();
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(12));
            }
            Err(_) => break None,
        }
    };
    if let Some(t) = in_thread {
        let _ = t.join();
    }
    let stdout = out_thread.join().unwrap_or_default();
    let stderr = err_thread.join().unwrap_or_default();
    Ok(CmdResult {
        ok: !timed_out && status.map(|s| s.success()).unwrap_or(false),
        timed_out,
        stdout,
        stderr,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_human() {
        assert_eq!(fmt_bytes(512), "512 B");
        assert_eq!(fmt_bytes(1536), "1,5 KB");
        assert_eq!(fmt_bytes(118_u64 * 1024 * 1024 * 1024), "118 GB");
        assert_eq!(fmt_bytes(3_400_000), "3,2 MB");
    }

    #[test]
    fn unique_names_and_sanitize() {
        let dir = std::env::temp_dir().join(format!("hpb-util-test-{}", now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("foto.jpg"), b"x").unwrap();
        let p = unique_path(&dir, "foto.jpg");
        assert_eq!(p.file_name().unwrap().to_string_lossy(), "foto (1).jpg");
        std::fs::write(&p, b"y").unwrap();
        assert_eq!(unique_path(&dir, "foto.jpg").file_name().unwrap().to_string_lossy(), "foto (2).jpg");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(sanitize_file_name("a/b\\c:d*e?.txt"), "a_b_c_d_e_.txt");
        assert_eq!(sanitize_file_name("   "), "berkas");
    }

    #[test]
    fn command_runner_captures_and_times_out() {
        #[cfg(windows)]
        {
            let mut c = Command::new("cmd");
            c.args(["/C", "echo halo"]);
            let r = run_command(c, None, Duration::from_secs(5)).unwrap();
            assert!(r.ok);
            assert!(r.stdout_lossy().contains("halo"));

            let mut c = Command::new("cmd");
            c.args(["/C", "ping -n 6 127.0.0.1 > nul"]);
            let r = run_command(c, None, Duration::from_millis(300)).unwrap();
            assert!(r.timed_out);
            assert!(!r.ok);
        }
    }

    #[test]
    fn relative_dates() {
        let now = now_ms();
        assert_eq!(fmt_relative(now - 5_000), "baru saja");
        assert_eq!(fmt_relative(now - 5 * 60_000), "5 mnt lalu");
        assert_eq!(fmt_relative(now - 3 * 3_600_000), "3 jam lalu");
        assert_eq!(fmt_relative(now - 30 * 3_600_000), "kemarin");
        let long_ago = now - 10 * 86_400_000;
        assert!(fmt_relative(long_ago).chars().any(|c| c.is_ascii_digit()));
    }
}
