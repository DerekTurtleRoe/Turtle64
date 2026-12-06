//! Per-user application data directory, a small append-only log file and a
//! panic hook that records crashes there, so bug reports can include
//! something actionable. Nothing is ever sent anywhere.

use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

/// Log files larger than this are rotated to `turtle64.log.old` at startup.
const MAX_LOG_BYTES: u64 = 512 * 1024;

static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();

/// Per-user directory for settings and logs (`%APPDATA%\Turtle64`,
/// `~/Library/Application Support/Turtle64`, or `$XDG_CONFIG_HOME/turtle64`).
pub fn app_data_dir() -> PathBuf {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let dir = if cfg!(windows) {
        var("APPDATA").map(|p| p.join("Turtle64"))
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|p| p.join("Library").join("Application Support").join("Turtle64"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config"))).map(|p| p.join("turtle64"))
    };
    dir.unwrap_or_else(|| std::env::temp_dir().join("turtle64"))
}

pub fn log_path() -> PathBuf {
    LOG_PATH.get().cloned().unwrap_or_else(|| app_data_dir().join("turtle64.log"))
}

/// Seconds since the Unix epoch formatted as `YYYY-MM-DD HH:MM:SS` (UTC).
pub fn timestamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format_unix_utc(secs)
}

fn format_unix_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Appends one line to the log file. Failures are ignored on purpose: logging
/// must never be the reason the app misbehaves.
pub fn log(level: &str, msg: &str) {
    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{}] {level}: {msg}", timestamp());
    }
}

/// The last `max_bytes` of the log file (on a line boundary), for display.
pub fn read_tail(max_bytes: u64) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(log_path()) else { return String::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(max_bytes);
    if f.seek(SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    let mut buf = Vec::new();
    if f.take(max_bytes).read_to_end(&mut buf).is_err() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&buf).into_owned();
    if start > 0 {
        text.split_once('\n').map(|(_, rest)| rest.to_string()).unwrap_or_default()
    } else {
        text
    }
}

/// Empties the log file.
pub fn clear() -> std::io::Result<()> {
    std::fs::write(log_path(), b"")
}

pub fn info(msg: &str) {
    log("INFO", msg);
}

pub fn error(msg: &str) {
    log("ERROR", msg);
}

/// Sets up the log file (rotating it when large), records a start-up line and
/// installs a panic hook that writes the panic message, location and a
/// backtrace to the log before deferring to the default hook.
pub fn init() {
    let path = app_data_dir().join("turtle64.log");
    let _ = LOG_PATH.set(path.clone());
    let _ = std::fs::create_dir_all(app_data_dir());
    if std::fs::metadata(&path).map(|m| m.len() > MAX_LOG_BYTES).unwrap_or(false) {
        let _ = std::fs::rename(&path, path.with_extension("log.old"));
    }
    info(&format!("Turtle64 {} starting on {} {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH));

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let msg = payload.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| payload.downcast_ref::<String>().cloned());
        let location = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_else(|| "unknown location".to_string());
        let thread = std::thread::current();
        let backtrace = std::backtrace::Backtrace::force_capture();
        error(&format!(
            "PANIC in thread '{}' at {location}: {}\n{backtrace}",
            thread.name().unwrap_or("<unnamed>"),
            msg.unwrap_or_else(|| "(non-string payload)".to_string())
        ));
        default_hook(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_unix_time() {
        assert_eq!(format_unix_utc(0), "1970-01-01 00:00:00");
        assert_eq!(format_unix_utc(1_709_210_096), "2024-02-29 12:34:56");
    }
}
