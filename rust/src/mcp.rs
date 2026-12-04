use crate::{
    connectivity::AdbClient,
    control::{AndroidController, AndroidKey},
    core::{DeviceLockManager, DeviceManager},
    ui::UiInspector,
};
use rmcp::{
    ServerHandler,
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig},
    schemars, tool, tool_handler, tool_router,
};
use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct AcbMcpServer {
    manager: DeviceManager,
    controller: AndroidController,
    inspector: UiInspector,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SerialInput {
    /// ADB serial of the target Android device.
    pub serial: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ClickTextInput {
    /// ADB serial of the target Android device.
    pub serial: String,
    /// Exact visible text of one enabled, clickable UI element.
    pub text: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct KeyInput {
    /// ADB serial of the target Android device.
    pub serial: String,
    /// Navigation key: home, back, enter, tab, menu, app-switch, volume-up, volume-down.
    pub key: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PackageInput {
    /// ADB serial of the target Android device.
    pub serial: String,
    /// Android application package name, e.g. com.example.app.
    pub package: String,
}

fn success(value: impl Into<String>) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(value.into())])
}

fn failure(value: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(value.into())])
}

impl Default for AcbMcpServer {
    fn default() -> Self {
        let adb = AdbClient::default();
        let locks = DeviceLockManager::default();
        Self {
            manager: DeviceManager::new(adb.clone()),
            controller: AndroidController::new_with_locks(adb.clone(), locks.clone()),
            inspector: UiInspector::new_with_locks(adb, locks),
        }
    }
}

#[tool_router]
impl AcbMcpServer {
    #[tool(
        name = "android_list_devices",
        description = "List Android devices connected through ADB. Returns device state and basic identity metadata."
    )]
    fn list_devices(&self) -> CallToolResult {
        match self.manager.discover() {
            Ok(devices) => match serde_json::to_string(&devices) {
                Ok(json) => success(json),
                Err(error) => failure(format!("Device serialization failed: {error}")),
            },
            Err(error) => failure(format!("ADB device discovery failed: {error}")),
        }
    }

    #[tool(
        name = "android_ui_summary",
        description = "Inspect the current UI hierarchy and return aggregate counts only; does not expose visible text."
    )]
    fn ui_summary(&self, Parameters(input): Parameters<SerialInput>) -> CallToolResult {
        match self.inspector.dump_hierarchy(&input.serial) {
            Ok(snapshot) => {
                let clickable = snapshot
                    .elements
                    .iter()
                    .filter(|e| e.clickable && e.enabled)
                    .count();
                let scrollable = snapshot.elements.iter().filter(|e| e.scrollable).count();
                let packages: std::collections::BTreeSet<_> = snapshot
                    .elements
                    .iter()
                    .map(|e| e.package.as_str())
                    .filter(|p| !p.is_empty())
                    .collect();
                success(
                    serde_json::json!({
                        "serial": input.serial,
                        "rotation": snapshot.rotation,
                        "element_count": snapshot.elements.len(),
                        "clickable_count": clickable,
                        "scrollable_count": scrollable,
                        "packages": packages
                    })
                    .to_string(),
                )
            }
            Err(error) => failure(format!("UI inspection failed: {error}")),
        }
    }

    #[tool(
        name = "android_click_text",
        description = "Click exactly one enabled/clickable UI element by exact visible text. Fails closed when missing or ambiguous."
    )]
    fn click_text(&self, Parameters(input): Parameters<ClickTextInput>) -> CallToolResult {
        match self
            .inspector
            .click_unique_by_text(&input.serial, &input.text)
        {
            Ok(element) => success(
                serde_json::json!({
                    "success": true, "serial": input.serial, "selector": "text",
                    "class": element.class_name,
                    "bounds": element.bounds.map(|b| [b.left, b.top, b.right, b.bottom])
                })
                .to_string(),
            ),
            Err(error) => failure(format!("Semantic click failed: {error}")),
        }
    }

    #[tool(
        name = "android_press_key",
        description = "Send a supported Android navigation key to a connected device."
    )]
    fn press_key(&self, Parameters(input): Parameters<KeyInput>) -> CallToolResult {
        let key = match input.key.as_str() {
            "home" => AndroidKey::Home,
            "back" => AndroidKey::Back,
            "enter" => AndroidKey::Enter,
            "tab" => AndroidKey::Tab,
            "menu" => AndroidKey::Menu,
            "app-switch" => AndroidKey::AppSwitch,
            "volume-up" => AndroidKey::VolumeUp,
            "volume-down" => AndroidKey::VolumeDown,
            _ => return failure(format!("Unsupported Android key: {}", input.key)),
        };
        match self.controller.press_key(&input.serial, key) {
            Ok(_) => success(
                serde_json::json!({
                    "success": true, "serial": input.serial, "key": input.key
                })
                .to_string(),
            ),
            Err(error) => failure(format!("Key dispatch failed: {error}")),
        }
    }

    #[tool(
        name = "android_launch_app",
        description = "Launch an installed Android application by package name."
    )]
    fn launch_app(&self, Parameters(input): Parameters<PackageInput>) -> CallToolResult {
        match self.controller.launch_app(&input.serial, &input.package) {
            Ok(result) => success(
                serde_json::json!({
                    "success": true, "serial": input.serial, "package": input.package,
                    "action": result.action, "detail": result.detail
                })
                .to_string(),
            ),
            Err(error) => failure(format!("Application launch failed: {error}")),
        }
    }

    #[tool(
        name = "android_stop_app",
        description = "Force-stop an Android application by package name. This does not uninstall the app or delete its data."
    )]
    fn stop_app(&self, Parameters(input): Parameters<PackageInput>) -> CallToolResult {
        match self.controller.stop_app(&input.serial, &input.package) {
            Ok(result) => success(
                serde_json::json!({
                    "success": true, "serial": input.serial, "package": input.package,
                    "action": result.action, "detail": result.detail
                })
                .to_string(),
            ),
            Err(error) => failure(format!("Application stop failed: {error}")),
        }
    }
}

#[tool_handler]
impl ServerHandler for AcbMcpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(
            Implementation::new("android-control-bridge", env!("CARGO_PKG_VERSION")),
        )
    }
}
