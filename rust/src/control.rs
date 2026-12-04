use crate::connectivity::{AdbClient, AdbError};
use crate::core::DeviceLockManager;
use rmcp::schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionResult {
    pub device_serial: String,
    pub action: String,
    pub success: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "snake_case")]
pub enum AndroidKey {
    Home,
    Back,
    Enter,
    Tab,
    Menu,
    AppSwitch,
    VolumeUp,
    VolumeDown,
}
impl AndroidKey {
    fn code(self) -> &'static str {
        match self {
            Self::Home => "KEYCODE_HOME",
            Self::Back => "KEYCODE_BACK",
            Self::Enter => "KEYCODE_ENTER",
            Self::Tab => "KEYCODE_TAB",
            Self::Menu => "KEYCODE_MENU",
            Self::AppSwitch => "KEYCODE_APP_SWITCH",
            Self::VolumeUp => "KEYCODE_VOLUME_UP",
            Self::VolumeDown => "KEYCODE_VOLUME_DOWN",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AndroidController {
    adb: AdbClient,
    locks: DeviceLockManager,
}
impl AndroidController {
    pub fn new(adb: AdbClient) -> Self {
        Self::new_with_locks(adb, DeviceLockManager::default())
    }
    pub fn new_with_locks(adb: AdbClient, locks: DeviceLockManager) -> Self {
        Self { adb, locks }
    }

    pub fn screenshot(&self, serial: &str) -> Result<Vec<u8>, AdbError> {
        self.locks.run(serial, || {
            self.adb
                .run_bytes(&["-s", serial, "exec-out", "screencap", "-p"])
        })
    }

    pub fn tap(&self, serial: &str, x: u32, y: u32) -> Result<ActionResult, AdbError> {
        self.locks.run(serial, || {
            self.validate_point_unlocked(serial, x, y)?;
            self.adb
                .shell(serial, &["input", "tap", &x.to_string(), &y.to_string()])?;
            Ok(())
        })?;
        Ok(self.result(serial, "tap"))
    }

    pub fn long_press(
        &self,
        serial: &str,
        x: u32,
        y: u32,
        duration_ms: u32,
    ) -> Result<ActionResult, AdbError> {
        if !(100..=10_000).contains(&duration_ms) {
            return Err(AdbError(
                "long-press duration must be between 100 and 10000 ms".into(),
            ));
        }
        self.locks.run(serial, || {
            self.validate_point_unlocked(serial, x, y)?;
            let px = x.to_string();
            let py = y.to_string();
            let duration = duration_ms.to_string();
            self.adb
                .shell(serial, &["input", "swipe", &px, &py, &px, &py, &duration])?;
            Ok(())
        })?;
        Ok(self.result(serial, "long_press"))
    }

    pub fn swipe(
        &self,
        serial: &str,
        x1: u32,
        y1: u32,
        x2: u32,
        y2: u32,
        duration_ms: u32,
    ) -> Result<ActionResult, AdbError> {
        if !(50..=30_000).contains(&duration_ms) {
            return Err(AdbError(
                "swipe duration must be between 50 and 30000 ms".into(),
            ));
        }
        self.locks.run(serial, || {
            self.validate_point_unlocked(serial, x1, y1)?;
            self.validate_point_unlocked(serial, x2, y2)?;
            let a = x1.to_string();
            let b = y1.to_string();
            let c = x2.to_string();
            let d = y2.to_string();
            let t = duration_ms.to_string();
            self.adb
                .shell(serial, &["input", "swipe", &a, &b, &c, &d, &t])?;
            Ok(())
        })?;
        Ok(self.result(serial, "swipe"))
    }

    pub fn press_key(&self, serial: &str, key: AndroidKey) -> Result<ActionResult, AdbError> {
        self.perform(serial, "press_key", &["input", "keyevent", key.code()])
    }

    pub fn type_text(&self, serial: &str, text: &str) -> Result<ActionResult, AdbError> {
        let encoded = encode_adb_text(text)?;
        self.perform(serial, "type_text", &["input", "text", &encoded])
    }

    pub fn list_user_apps(&self, serial: &str) -> Result<Vec<String>, AdbError> {
        let output = self.locks.run(serial, || {
            self.adb.shell(serial, &["pm", "list", "packages", "-3"])
        })?;
        Ok(output
            .lines()
            .filter_map(|line| line.trim().strip_prefix("package:").map(str::to_owned))
            .collect())
    }

    pub fn launch_app(&self, serial: &str, package: &str) -> Result<ActionResult, AdbError> {
        validate_package(package)?;
        self.perform(
            serial,
            "launch_app",
            &[
                "monkey",
                "-p",
                package,
                "-c",
                "android.intent.category.LAUNCHER",
                "1",
            ],
        )
    }

    pub fn stop_app(&self, serial: &str, package: &str) -> Result<ActionResult, AdbError> {
        validate_package(package)?;
        let installed_user_apps = self.list_user_apps(serial)?;
        if !installed_user_apps
            .iter()
            .any(|installed| installed == package)
        {
            return Err(AdbError(
                "force-stop is restricted to third-party user-installed packages".into(),
            ));
        }
        self.perform(serial, "stop_app", &["am", "force-stop", package])
    }

    pub fn display_dimensions(
        &self,
        serial: &str,
        rotation: Option<u32>,
    ) -> Result<(u32, u32), AdbError> {
        self.locks.run(serial, || {
            let raw = self.adb.shell(serial, &["wm", "size"])?;
            let size = raw
                .lines()
                .find_map(|line| line.split_once(':').map(|(_, v)| v.trim()))
                .ok_or_else(|| AdbError("unable to determine device display size".into()))?;
            let (w, h) = size
                .split_once('x')
                .ok_or_else(|| AdbError("invalid display size".into()))?;
            let width: u32 = w
                .parse()
                .map_err(|_| AdbError("invalid display width".into()))?;
            let height: u32 = h
                .parse()
                .map_err(|_| AdbError("invalid display height".into()))?;
            if rotation.unwrap_or(0) % 2 == 1 {
                Ok((height, width))
            } else {
                Ok((width, height))
            }
        })
    }

    fn validate_point_unlocked(&self, serial: &str, x: u32, y: u32) -> Result<(), AdbError> {
        let raw = self.adb.shell(serial, &["wm", "size"])?;
        let size = raw
            .lines()
            .find_map(|line| line.split_once(':').map(|(_, v)| v.trim()))
            .ok_or_else(|| AdbError("unable to determine device display size".into()))?;
        let (width, height) = size
            .split_once('x')
            .ok_or_else(|| AdbError("invalid display size returned by Android".into()))?;
        let mut width: u32 = width
            .parse()
            .map_err(|_| AdbError("invalid display width".into()))?;
        let mut height: u32 = height
            .parse()
            .map_err(|_| AdbError("invalid display height".into()))?;
        let orientation = self
            .adb
            .shell(serial, &["dumpsys", "display"])
            .ok()
            .and_then(|output| parse_current_orientation(&output));
        if orientation.unwrap_or(0) % 2 == 1 {
            std::mem::swap(&mut width, &mut height);
        }
        if x >= width || y >= height {
            return Err(AdbError(format!(
                "point ({x},{y}) outside display bounds {width}x{height}"
            )));
        }
        Ok(())
    }

    fn perform(&self, serial: &str, action: &str, args: &[&str]) -> Result<ActionResult, AdbError> {
        self.locks.run(serial, || self.adb.shell(serial, args))?;
        Ok(self.result(serial, action))
    }

    fn result(&self, serial: &str, action: &str) -> ActionResult {
        ActionResult {
            device_serial: serial.into(),
            action: action.into(),
            success: true,
            detail: "ADB command completed".into(),
        }
    }
}

fn parse_current_orientation(output: &str) -> Option<u32> {
    output.lines().find_map(|line| {
        line.trim()
            .strip_prefix("mCurrentOrientation=")?
            .parse()
            .ok()
    })
}

fn encode_adb_text(text: &str) -> Result<String, AdbError> {
    if text.is_empty() {
        return Err(AdbError("text must not be empty".into()));
    }
    if !text.is_ascii() {
        return Err(AdbError("ADB input text supports ASCII only in this implementation; Unicode requires a dedicated input method".into()));
    }
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || "_-.@+".contains(ch) {
            out.push(ch);
        } else if ch == ' ' {
            out.push_str("%s");
        } else {
            return Err(AdbError(format!(
                "unsupported character in ADB text input: {ch:?}"
            )));
        }
    }
    Ok(out)
}

pub fn is_valid_package(package: &str) -> bool {
    package.split('.').count() >= 2
        && package.split('.').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .enumerate()
                    .all(|(i, c)| c.is_ascii_alphanumeric() || c == '_' && i > 0)
        })
}

fn validate_package(package: &str) -> Result<(), AdbError> {
    if is_valid_package(package) {
        Ok(())
    } else {
        Err(AdbError(format!("invalid Android package name: {package}")))
    }
}

impl fmt::Display for AndroidKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_android_display_orientation() {
        assert_eq!(
            parse_current_orientation("mCurrentOrientation=1\n"),
            Some(1)
        );
        assert_eq!(parse_current_orientation("no orientation data"), None);
    }

    #[test]
    fn encodes_spaces_safely() {
        assert_eq!(
            encode_adb_text("hello world-42").unwrap(),
            "hello%sworld-42"
        );
    }
    #[test]
    fn rejects_shell_metacharacters() {
        assert!(encode_adb_text("hello; reboot").is_err());
    }
    #[test]
    fn rejects_unicode_until_ime_exists() {
        assert!(encode_adb_text("سلام").is_err());
    }
    #[test]
    fn validates_package_names() {
        assert!(validate_package("com.example.app").is_ok());
        assert!(validate_package("com;reboot").is_err());
    }
}
