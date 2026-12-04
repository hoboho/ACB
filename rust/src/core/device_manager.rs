use crate::connectivity::{AdbClient, AdbDevice, AdbError};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceRecord {
    pub serial: String,
    pub state: String,
    pub transport: Option<String>,
    pub product: Option<String>,
    pub model: Option<String>,
    pub codename: Option<String>,
    pub manufacturer: Option<String>,
    pub android_version: Option<String>,
    pub api_level: Option<String>,
    pub display_size: Option<String>,
    pub display_density: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DeviceManager {
    adb: AdbClient,
}
impl Default for DeviceManager {
    fn default() -> Self {
        Self::new(AdbClient::default())
    }
}
impl DeviceManager {
    pub fn new(adb: AdbClient) -> Self {
        Self { adb }
    }
    pub fn discover(&self) -> Result<Vec<DeviceRecord>, AdbError> {
        Ok(self
            .adb
            .list_devices()?
            .iter()
            .map(Self::from_adb_device)
            .collect())
    }
    fn from_adb_device(device: &AdbDevice) -> DeviceRecord {
        let transport = if device.attributes.contains_key("usb") {
            Some("usb".into())
        } else if device.attributes.contains_key("tcp") || device.serial.contains(':') {
            Some("tcpip".into())
        } else {
            None
        };
        DeviceRecord {
            serial: device.serial.clone(),
            state: device.state.clone(),
            transport,
            product: device.attributes.get("product").cloned(),
            model: device.attributes.get("model").cloned(),
            codename: device.attributes.get("device").cloned(),
            manufacturer: None,
            android_version: None,
            api_level: None,
            display_size: None,
            display_density: None,
        }
    }
    pub fn inspect(&self, serial: &str) -> Result<DeviceRecord, AdbError> {
        let device = self
            .adb
            .list_devices()?
            .into_iter()
            .find(|d| d.serial == serial)
            .ok_or_else(|| AdbError(format!("device not found: {serial}")))?;
        if device.state != "device" {
            return Err(AdbError(format!(
                "device {serial} is not ready (state: {})",
                device.state
            )));
        }
        let mut record = Self::from_adb_device(&device);
        record.manufacturer = nonempty(self.adb.getprop(serial, "ro.product.manufacturer")?);
        record.model = nonempty(self.adb.getprop(serial, "ro.product.model")?).or(record.model);
        record.android_version = nonempty(self.adb.getprop(serial, "ro.build.version.release")?);
        record.api_level = nonempty(self.adb.getprop(serial, "ro.build.version.sdk")?);
        record.display_size = nonempty(
            self.adb
                .shell(serial, &["wm", "size"])?
                .replace("Physical size:", "")
                .trim()
                .to_owned(),
        );
        record.display_density = nonempty(
            self.adb
                .shell(serial, &["wm", "density"])?
                .replace("Physical density:", "")
                .trim()
                .to_owned(),
        );
        Ok(record)
    }
}
fn nonempty(value: String) -> Option<String> {
    let value = value.trim().to_owned();
    if value.is_empty() { None } else { Some(value) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connectivity::AdbClient;
    use std::time::Duration;

    #[test]
    fn parses_multiple_devices_and_transport_types() {
        let rows = AdbClient::parse_devices_output(
            "List of devices attached\nUSB123 device usb:1-2 product:pixel model:Pixel_8 device:shiba\n192.168.1.4:5555 device product:generic model:Android device:emu\n",
        );
        assert_eq!(rows.len(), 2);
        let manager = DeviceManager::new(AdbClient::new("adb", Duration::from_secs(1)));
        let first = DeviceManager::from_adb_device(&rows[0]);
        let second = DeviceManager::from_adb_device(&rows[1]);
        assert_eq!(first.transport.as_deref(), Some("usb"));
        assert_eq!(second.transport.as_deref(), Some("tcpip"));
        assert_ne!(first.serial, second.serial);
        let _ = manager;
    }

    #[test]
    fn preserves_unauthorized_and_offline_states() {
        let rows = AdbClient::parse_devices_output(
            "List of devices attached\nA unauthorized usb:1-1\nB offline\n",
        );
        assert_eq!(rows[0].state, "unauthorized");
        assert_eq!(rows[1].state, "offline");
    }

    #[test]
    fn ignores_header_and_empty_lines() {
        assert!(AdbClient::parse_devices_output("List of devices attached\n\n").is_empty());
    }
}
