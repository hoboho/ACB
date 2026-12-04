use crate::connectivity::{AdbClient, AdbError};
use crate::core::DeviceLockManager;
use roxmltree::Document;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiElement {
    pub index: Option<u32>,
    pub text: String,
    pub resource_id: String,
    pub class_name: String,
    pub package: String,
    pub content_description: String,
    pub bounds: Option<UiBounds>,
    pub clickable: bool,
    pub enabled: bool,
    pub focusable: bool,
    pub focused: bool,
    pub scrollable: bool,
    pub checkable: bool,
    pub checked: bool,
    pub selected: bool,
    pub password: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiBounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
impl UiBounds {
    pub fn center(&self) -> (u32, u32) {
        (
            (((self.left as i64 + self.right as i64) / 2).max(0)) as u32,
            (((self.top as i64 + self.bottom as i64) / 2).max(0)) as u32,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiSnapshot {
    pub device_serial: String,
    pub rotation: Option<u32>,
    pub elements: Vec<UiElement>,
}

impl UiSnapshot {
    pub fn find_by_text(&self, text: &str) -> Vec<&UiElement> {
        self.elements
            .iter()
            .filter(|element| element.text == text)
            .collect()
    }
    pub fn find_by_resource_id(&self, resource_id: &str) -> Vec<&UiElement> {
        self.elements
            .iter()
            .filter(|element| element.resource_id == resource_id)
            .collect()
    }
    pub fn find_by_content_description(&self, description: &str) -> Vec<&UiElement> {
        self.elements
            .iter()
            .filter(|element| element.content_description == description)
            .collect()
    }
    pub fn find_clickable_by_text(&self, text: &str) -> Vec<&UiElement> {
        self.elements
            .iter()
            .filter(|element| element.clickable && element.enabled && element.text == text)
            .collect()
    }
}

#[derive(Debug, Clone)]
pub struct UiInspector {
    adb: AdbClient,
    locks: DeviceLockManager,
}
impl UiInspector {
    pub fn new(adb: AdbClient) -> Self {
        Self::new_with_locks(adb, DeviceLockManager::default())
    }
    pub fn new_with_locks(adb: AdbClient, locks: DeviceLockManager) -> Self {
        Self { adb, locks }
    }

    /// Captures the current accessibility/UIAutomator hierarchy. Text and content descriptions
    /// may contain private on-screen data; callers must treat the snapshot as sensitive.
    pub fn dump_hierarchy(&self, serial: &str) -> Result<UiSnapshot, AdbError> {
        self.locks.run(serial, || {
            let xml = self.capture_xml_unlocked(serial)?;
            parse_hierarchy(serial, &xml)
        })
    }

    /// Clicks exactly one enabled, clickable element matching visible text.
    /// The hierarchy capture, selector resolution, bounds check and tap are serialized
    /// as one operation for this inspector instance.
    pub fn click_unique_by_text(&self, serial: &str, text: &str) -> Result<UiElement, AdbError> {
        self.click_unique(serial, |snapshot| snapshot.find_clickable_by_text(text))
    }

    /// Clicks exactly one enabled, clickable element matching its resource ID.
    pub fn click_unique_by_resource_id(
        &self,
        serial: &str,
        resource_id: &str,
    ) -> Result<UiElement, AdbError> {
        self.click_unique(serial, |snapshot| {
            snapshot
                .elements
                .iter()
                .filter(|e| e.clickable && e.enabled && e.resource_id == resource_id)
                .collect()
        })
    }

    /// Clicks exactly one enabled, clickable element matching its accessibility description.
    pub fn click_unique_by_content_description(
        &self,
        serial: &str,
        description: &str,
    ) -> Result<UiElement, AdbError> {
        self.click_unique(serial, |snapshot| {
            snapshot
                .elements
                .iter()
                .filter(|e| e.clickable && e.enabled && e.content_description == description)
                .collect()
        })
    }

    fn click_unique(
        &self,
        serial: &str,
        select: impl FnOnce(&UiSnapshot) -> Vec<&UiElement>,
    ) -> Result<UiElement, AdbError> {
        self.locks.run(serial, || {
            let xml = self.capture_xml_unlocked(serial)?;
            let snapshot = parse_hierarchy(serial, &xml)?;
            let matches = select(&snapshot);
            if matches.is_empty() {
                return Err(AdbError(
                    "UI selector matched no enabled clickable element".into(),
                ));
            }
            if matches.len() != 1 {
                return Err(AdbError(format!(
                    "UI selector is ambiguous: {} enabled clickable elements matched",
                    matches.len()
                )));
            }
            let element = matches[0].clone();
            let bounds = element
                .bounds
                .ok_or_else(|| AdbError("matched UI element has no valid bounds".into()))?;
            if bounds.right <= bounds.left
                || bounds.bottom <= bounds.top
                || bounds.left < 0
                || bounds.top < 0
            {
                return Err(AdbError(
                    "matched UI element has invalid or empty bounds".into(),
                ));
            }
            let (x, y) = bounds.center();
            let size = self.adb.shell(serial, &["wm", "size"])?;
            let dimensions = size
                .lines()
                .find_map(|line| line.split_once(':').map(|(_, v)| v.trim()))
                .ok_or_else(|| AdbError("unable to determine device display size".into()))?;
            let (w, h) = dimensions
                .split_once('x')
                .ok_or_else(|| AdbError("invalid display size".into()))?;
            let mut width: u32 = w
                .parse()
                .map_err(|_| AdbError("invalid display width".into()))?;
            let mut height: u32 = h
                .parse()
                .map_err(|_| AdbError("invalid display height".into()))?;
            (width, height) = oriented_dimensions(width, height, snapshot.rotation);
            if x >= width || y >= height {
                return Err(AdbError(
                    "UI element center is outside display bounds".into(),
                ));
            }
            self.adb
                .shell(serial, &["input", "tap", &x.to_string(), &y.to_string()])?;
            Ok(element)
        })
    }

    fn capture_xml_unlocked(&self, serial: &str) -> Result<String, AdbError> {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| AdbError(format!("system clock error: {e}")))?
            .as_nanos();
        let remote_path = format!("/sdcard/acb-ui-{nonce}.xml");
        let dump_result = self
            .adb
            .shell(serial, &["uiautomator", "dump", &remote_path]);
        let read_result = match dump_result {
            Ok(_) => self
                .adb
                .run_bytes(&["-s", serial, "exec-out", "cat", &remote_path]),
            Err(error) => Err(error),
        };
        let cleanup_result = self.adb.shell(serial, &["rm", "-f", &remote_path]);
        match (read_result, cleanup_result) {
            (Ok(bytes), Ok(_)) => String::from_utf8(bytes)
                .map_err(|e| AdbError(format!("UI hierarchy is not valid UTF-8: {e}"))),
            (Err(error), _) => Err(error),
            (Ok(_), Err(error)) => Err(AdbError(format!(
                "read hierarchy succeeded but remote cleanup failed: {error}"
            ))),
        }
    }
}

fn oriented_dimensions(width: u32, height: u32, rotation: Option<u32>) -> (u32, u32) {
    if rotation.unwrap_or(0) % 2 == 1 {
        (height, width)
    } else {
        (width, height)
    }
}

pub const MAX_UI_XML_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_UI_NODES: usize = 20_000;

pub fn parse_hierarchy(serial: &str, xml: &str) -> Result<UiSnapshot, AdbError> {
    if xml.len() > MAX_UI_XML_BYTES {
        return Err(AdbError(format!(
            "UI hierarchy exceeds {} byte safety limit",
            MAX_UI_XML_BYTES
        )));
    }
    let doc =
        Document::parse(xml).map_err(|e| AdbError(format!("invalid UI hierarchy XML: {e}")))?;
    let root = doc.root_element();
    let rotation = root.attribute("rotation").and_then(|v| v.parse().ok());
    let mut elements = Vec::new();
    for node in root
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "node")
    {
        let attr = |name: &str| node.attribute(name).unwrap_or("");
        if elements.len() >= MAX_UI_NODES {
            return Err(AdbError(format!(
                "UI hierarchy exceeds {} node safety limit",
                MAX_UI_NODES
            )));
        }
        elements.push(UiElement {
            index: attr("index").parse().ok(),
            text: attr("text").to_owned(),
            resource_id: attr("resource-id").to_owned(),
            class_name: attr("class").to_owned(),
            package: attr("package").to_owned(),
            content_description: attr("content-desc").to_owned(),
            bounds: parse_bounds(attr("bounds")),
            clickable: parse_bool(attr("clickable")),
            enabled: parse_bool(attr("enabled")),
            focusable: parse_bool(attr("focusable")),
            focused: parse_bool(attr("focused")),
            scrollable: parse_bool(attr("scrollable")),
            checkable: parse_bool(attr("checkable")),
            checked: parse_bool(attr("checked")),
            selected: parse_bool(attr("selected")),
            password: parse_bool(attr("password")),
        });
    }
    Ok(UiSnapshot {
        device_serial: serial.to_owned(),
        rotation,
        elements,
    })
}

fn parse_bool(value: &str) -> bool {
    value == "true"
}
fn parse_bounds(value: &str) -> Option<UiBounds> {
    let value = value.strip_prefix('[')?;
    let (left_top, right_bottom) = value.split_once("][")?;
    let right_bottom = right_bottom.strip_suffix(']')?;
    let (left, top) = left_top.split_once(',')?;
    let (right, bottom) = right_bottom.split_once(',')?;
    let bounds = UiBounds {
        left: left.parse().ok()?,
        top: top.parse().ok()?,
        right: right.parse().ok()?,
        bottom: bottom.parse().ok()?,
    };
    if bounds.left < 0
        || bounds.top < 0
        || bounds.right <= bounds.left
        || bounds.bottom <= bounds.top
        || bounds.right > 100_000
        || bounds.bottom > 100_000
    {
        return None;
    }
    Some(bounds)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_semantic_elements_and_bounds() {
        let xml = r#"<?xml version="1.0"?><hierarchy rotation="1"><node index="0" text="Settings" resource-id="com.example:id/title" class="android.widget.TextView" package="com.example" content-desc="Open settings" clickable="true" enabled="true" focusable="true" focused="false" scrollable="false" checkable="false" checked="false" selected="false" password="false" bounds="[10,20][110,60]"/></hierarchy>"#;
        let snapshot = parse_hierarchy("serial", xml).unwrap();
        assert_eq!(snapshot.rotation, Some(1));
        assert_eq!(snapshot.elements.len(), 1);
        let element = &snapshot.elements[0];
        assert_eq!(element.text, "Settings");
        assert_eq!(element.resource_id, "com.example:id/title");
        assert_eq!(element.bounds.unwrap().center(), (60, 40));
        assert!(element.clickable && element.enabled);
        assert_eq!(snapshot.find_by_text("Settings").len(), 1);
        assert_eq!(snapshot.find_clickable_by_text("Settings").len(), 1);
        assert_eq!(
            snapshot.find_by_resource_id("com.example:id/title").len(),
            1
        );
        assert_eq!(
            snapshot.find_by_content_description("Open settings").len(),
            1
        );
    }
    #[test]
    fn rotates_display_dimensions_for_landscape() {
        assert_eq!(oriented_dimensions(1080, 1920, Some(0)), (1080, 1920));
        assert_eq!(oriented_dimensions(1080, 1920, Some(1)), (1920, 1080));
        assert_eq!(oriented_dimensions(1080, 1920, Some(3)), (1920, 1080));
    }

    #[test]
    fn rejects_oversized_xml_and_excessive_node_count() {
        assert!(parse_hierarchy("serial", &" ".repeat(MAX_UI_XML_BYTES + 1)).is_err());
        let xml = format!(
            "<hierarchy>{}</hierarchy>",
            "<node/>".repeat(MAX_UI_NODES + 1)
        );
        assert!(parse_hierarchy("serial", &xml).is_err());
    }

    #[test]
    fn rejects_malformed_bounds_without_failing_snapshot() {
        assert_eq!(parse_bounds("bad"), None);
    }
}
