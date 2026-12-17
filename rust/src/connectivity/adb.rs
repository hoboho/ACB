use std::collections::BTreeMap;
use std::fmt;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdbDevice {
    pub serial: String,
    pub state: String,
    pub attributes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdbError(pub String);
impl fmt::Display for AdbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
impl std::error::Error for AdbError {}

#[derive(Debug, Clone)]
pub struct AdbClient {
    executable: PathBuf,
    timeout: Duration,
}

impl Default for AdbClient {
    fn default() -> Self {
        Self::new(resolve_adb_executable(), Duration::from_secs(15))
    }
}

/// Resolve ADB without depending on the caller's working directory.
/// Explicit override wins, then a bundled platform-tools directory beside
/// the executable, then the developer's system PATH.
fn resolve_adb_executable() -> PathBuf {
    if let Some(path) = std::env::var_os("ACB_ADB_PATH") {
        return PathBuf::from(path);
    }
    let executable_name = if cfg!(windows) { "adb.exe" } else { "adb" };
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(parent) = current_exe.parent() {
            let bundled = parent.join("platform-tools").join(executable_name);
            if bundled.is_file() {
                return bundled;
            }
        }
    }
    PathBuf::from(executable_name)
}

impl AdbClient {
    pub fn new(executable: impl Into<PathBuf>, timeout: Duration) -> Self {
        Self {
            executable: executable.into(),
            timeout,
        }
    }

    fn execute(&self, args: &[&str]) -> Result<Output, AdbError> {
        let audit_context = crate::audit::audit_context(args);
        if let Some((serial, _)) = &audit_context {
            let allowlist = std::env::var("ACB_ALLOWED_DEVICES").ok();
            if !crate::audit::device_allowed(serial, allowlist.as_deref()) {
                return Err(AdbError(format!(
                    "device is not in ACB_ALLOWED_DEVICES allowlist: {}",
                    crate::audit::device_reference_for_error(serial)
                )));
            }
        }
        let mut child = Command::new(&self.executable)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| AdbError(format!("failed to execute ADB: {e}")))?;
        // Drain both pipes concurrently: screencap output can exceed the OS pipe
        // buffer, otherwise the child blocks before it can exit.
        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| AdbError("failed to capture ADB stdout".into()))?;
        let mut stderr = child
            .stderr
            .take()
            .ok_or_else(|| AdbError("failed to capture ADB stderr".into()))?;
        let out_reader = thread::spawn(move || {
            let mut bytes = Vec::new();
            stdout.read_to_end(&mut bytes).map(|_| bytes)
        });
        let err_reader = thread::spawn(move || {
            let mut bytes = Vec::new();
            stderr.read_to_end(&mut bytes).map(|_| bytes)
        });
        let started = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if started.elapsed() < self.timeout => {
                    thread::sleep(Duration::from_millis(20))
                }
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_reader.join();
                    let _ = err_reader.join();
                    if let Some((serial, operation)) = &audit_context {
                        crate::audit::record_adb_operation(serial, operation, "timeout");
                    }
                    return Err(AdbError(format!(
                        "ADB command timed out after {} ms",
                        self.timeout.as_millis()
                    )));
                }
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_reader.join();
                    let _ = err_reader.join();
                    return Err(AdbError(format!("failed while waiting for ADB: {error}")));
                }
            }
        };
        let stdout = out_reader
            .join()
            .map_err(|_| AdbError("ADB stdout reader panicked".into()))?
            .map_err(|e| AdbError(format!("failed reading ADB stdout: {e}")))?;
        let stderr = err_reader
            .join()
            .map_err(|_| AdbError("ADB stderr reader panicked".into()))?
            .map_err(|e| AdbError(format!("failed reading ADB stderr: {e}")))?;
        let output = Output {
            status,
            stdout,
            stderr,
        };
        if !output.status.success() {
            if let Some((serial, operation)) = &audit_context {
                crate::audit::record_adb_operation(serial, operation, "error");
            }
            return Err(AdbError(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            ));
        }
        if let Some((serial, operation)) = &audit_context {
            crate::audit::record_adb_operation(serial, operation, "success");
        }
        Ok(output)
    }

    pub fn run(&self, args: &[&str]) -> Result<String, AdbError> {
        let output = self.execute(args)?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    pub fn run_bytes(&self, args: &[&str]) -> Result<Vec<u8>, AdbError> {
        let output = self.execute(args)?;
        Ok(output.stdout)
    }

    pub fn list_devices(&self) -> Result<Vec<AdbDevice>, AdbError> {
        let output = self.run(&["devices", "-l"])?;
        Ok(Self::parse_devices_output(&output))
    }

    pub fn parse_devices_output(output: &str) -> Vec<AdbDevice> {
        output
            .lines()
            .filter_map(|line| {
                let line = line.trim();
                if line.is_empty() || line.starts_with("List of devices") {
                    return None;
                }
                let mut parts = line.split_whitespace();
                let serial = parts.next()?.to_owned();
                let state = parts.next()?.to_owned();
                let attributes = parts
                    .filter_map(|part| {
                        let (key, value) = part.split_once(':')?;
                        Some((key.to_owned(), value.to_owned()))
                    })
                    .collect();
                Some(AdbDevice {
                    serial,
                    state,
                    attributes,
                })
            })
            .collect()
    }

    pub fn shell(&self, serial: &str, args: &[&str]) -> Result<String, AdbError> {
        let mut command = vec!["-s", serial, "shell"];
        command.extend_from_slice(args);
        self.run(&command)
    }

    pub fn getprop(&self, serial: &str, property: &str) -> Result<String, AdbError> {
        self.shell(serial, &["getprop", property])
    }
}
