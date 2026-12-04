use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;
static AUDIT_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

#[derive(Serialize)]
struct AuditEvent<'a> {
    timestamp_unix_ms: u128,
    device_ref: String,
    operation: &'a str,
    outcome: &'a str,
}

fn audit_path() -> PathBuf {
    std::env::var_os("ACB_AUDIT_LOG")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data/audit.jsonl"))
}

pub(crate) fn device_reference_for_error(serial: &str) -> String {
    let digest = Sha256::digest(serial.as_bytes());
    digest[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(crate) fn record_adb_operation(serial: &str, operation: &str, outcome: &str) {
    let lock = AUDIT_LOCK.get_or_init(|| Mutex::new(()));
    let Ok(_guard) = lock.lock() else {
        eprintln!("ACB audit warning: audit mutex poisoned");
        return;
    };

    let path = audit_path();
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        if let Err(error) = fs::create_dir_all(parent) {
            eprintln!("ACB audit warning: cannot create audit directory: {error}");
            return;
        }
    }

    if fs::metadata(&path)
        .map(|m| m.len() > MAX_LOG_BYTES)
        .unwrap_or(false)
    {
        let previous = path.with_extension("jsonl.1");
        let _ = fs::remove_file(&previous);
        if let Err(error) = fs::rename(&path, &previous) {
            eprintln!("ACB audit warning: cannot rotate audit log: {error}");
            return;
        }
    }

    let timestamp_unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    let event = AuditEvent {
        timestamp_unix_ms,
        device_ref: device_reference_for_error(serial),
        operation,
        outcome,
    };
    let Ok(line) = serde_json::to_string(&event) else {
        eprintln!("ACB audit warning: event serialization failed");
        return;
    };
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options
        .open(&path)
        .and_then(|mut file| writeln!(file, "{line}"))
    {
        Ok(()) => {}
        Err(error) => eprintln!("ACB audit warning: cannot append audit event: {error}"),
    }
}

pub(crate) fn device_allowed(serial: &str, allowlist: Option<&str>) -> bool {
    let Some(allowlist) = allowlist else {
        return true;
    };
    allowlist
        .split(',')
        .map(str::trim)
        .any(|allowed| !allowed.is_empty() && allowed == serial)
}

pub(crate) fn audit_context(args: &[&str]) -> Option<(String, String)> {
    let serial = args
        .windows(2)
        .find(|pair| pair[0] == "-s")?
        .get(1)?
        .to_string();
    let operation = if args.windows(2).any(|p| p == ["exec-out", "screencap"]) {
        "screenshot"
    } else if args.iter().any(|a| *a == "uiautomator") {
        "ui_hierarchy"
    } else if let Some(index) = args.iter().position(|a| *a == "shell") {
        match args.get(index + 1).copied().unwrap_or("shell") {
            "input" => match args.get(index + 2).copied().unwrap_or("input") {
                "tap" => "tap",
                "swipe" => "swipe_or_long_press",
                "keyevent" => "key_event",
                "text" => "text_input",
                _ => "input",
            },
            "monkey" => "app_launch",
            "am" if args.get(index + 2) == Some(&"force-stop") => "app_force_stop",
            "pm" if args.get(index + 2) == Some(&"list") => "app_list",
            "wm" => "display_query",
            "dumpsys" => "system_query",
            "getprop" => "device_property",
            "rm" => "temporary_file_cleanup",
            _ => "device_shell",
        }
    } else {
        "device_command"
    };
    Some((serial, operation.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_context_records_operation_without_raw_arguments() {
        let (serial, operation) = audit_context(&[
            "-s",
            "DEVICE_SERIAL",
            "shell",
            "input",
            "text",
            "private text",
        ])
        .unwrap();
        assert_eq!(serial, "DEVICE_SERIAL");
        assert_eq!(operation, "text_input");
        assert!(!operation.contains("private"));
    }

    #[test]
    fn device_allowlist_is_opt_in_and_exact() {
        assert!(device_allowed("A", None));
        assert!(device_allowed("B", Some("A, B")));
        assert!(!device_allowed("AB", Some("A, B")));
        assert!(!device_allowed("C", Some("A,B")));
    }

    #[test]
    fn device_reference_does_not_expose_serial() {
        let reference = device_reference_for_error("serial-123");
        assert_ne!(reference, "serial-123");
        assert_eq!(reference.len(), 16);
    }
}
