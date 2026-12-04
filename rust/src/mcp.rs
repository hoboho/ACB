use crate::{
    automation::{AutomationEngine, Workflow, WorkflowStep},
    connectivity::AdbClient,
    control::{AndroidController, AndroidKey},
    core::{DeviceLockManager, DeviceManager},
    ui::UiInspector,
};
use base64::Engine;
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
    automation: AutomationEngine,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SerialInput {
    pub serial: String,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ClickTextInput {
    pub serial: String,
    pub text: String,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct KeyInput {
    pub serial: String,
    pub key: String,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PackageInput {
    pub serial: String,
    pub package: String,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TapInput {
    pub serial: String,
    pub x: u32,
    pub y: u32,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct LongPressInput {
    pub serial: String,
    pub x: u32,
    pub y: u32,
    pub duration_ms: u32,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SwipeInput {
    pub serial: String,
    pub x1: u32,
    pub y1: u32,
    pub x2: u32,
    pub y2: u32,
    pub duration_ms: u32,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TextInput {
    pub serial: String,
    pub text: String,
}
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct WorkflowInput {
    pub serial: String,
    pub name: String,
    pub steps: Vec<WorkflowStep>,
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
            inspector: UiInspector::new_with_locks(adb.clone(), locks.clone()),
            automation: AutomationEngine::new_with_locks(adb, locks),
        }
    }
}

#[tool_router]
impl AcbMcpServer {
    #[tool(
        name = "android_list_devices",
        description = "List Android devices connected through ADB with basic identity metadata."
    )]
    fn list_devices(&self) -> CallToolResult {
        match self.manager.discover() {
            Ok(devices) => match serde_json::to_string(&devices) {
                Ok(v) => success(v),
                Err(e) => failure(format!("Serialization failed: {e}")),
            },
            Err(e) => failure(format!("ADB device discovery failed: {e}")),
        }
    }

    #[tool(
        name = "android_screenshot",
        description = "Capture a screenshot as base64 PNG. Screenshot data may contain private information."
    )]
    fn screenshot(&self, Parameters(input): Parameters<SerialInput>) -> CallToolResult {
        match self.controller.screenshot(&input.serial) {
            Ok(bytes) if bytes.len() <= 8 * 1024 * 1024 => success(serde_json::json!({"serial":input.serial,"format":"png","bytes":bytes.len(),"base64":base64::engine::general_purpose::STANDARD.encode(bytes)}).to_string()),
            Ok(_) => failure("Screenshot exceeds the 8 MiB response limit"),
            Err(e) => failure(format!("Screenshot failed: {e}")),
        }
    }

    #[tool(
        name = "android_tap",
        description = "Tap a coordinate after validating it against display bounds."
    )]
    fn tap(&self, Parameters(input): Parameters<TapInput>) -> CallToolResult {
        match self.controller.tap(&input.serial,input.x,input.y) {
            Ok(v) => success(serde_json::json!({"success":true,"serial":input.serial,"action":v.action,"x":input.x,"y":input.y}).to_string()),
            Err(e) => failure(format!("Tap failed: {e}")),
        }
    }

    #[tool(
        name = "android_long_press",
        description = "Long-press a coordinate for 100 to 10000 milliseconds."
    )]
    fn long_press(&self, Parameters(input): Parameters<LongPressInput>) -> CallToolResult {
        match self
            .controller
            .long_press(&input.serial, input.x, input.y, input.duration_ms)
        {
            Ok(v) => success(
                serde_json::json!({"success":true,"serial":input.serial,"action":v.action})
                    .to_string(),
            ),
            Err(e) => failure(format!("Long press failed: {e}")),
        }
    }

    #[tool(
        name = "android_swipe",
        description = "Swipe between two coordinates for 50 to 30000 milliseconds."
    )]
    fn swipe(&self, Parameters(input): Parameters<SwipeInput>) -> CallToolResult {
        match self.controller.swipe(&input.serial,input.x1,input.y1,input.x2,input.y2,input.duration_ms) {
            Ok(v) => success(serde_json::json!({"success":true,"serial":input.serial,"action":v.action,"from":[input.x1,input.y1],"to":[input.x2,input.y2]}).to_string()),
            Err(e) => failure(format!("Swipe failed: {e}")),
        }
    }

    #[tool(
        name = "android_type_text",
        description = "Enter constrained ASCII text. Unicode and shell-sensitive characters are rejected."
    )]
    fn type_text(&self, Parameters(input): Parameters<TextInput>) -> CallToolResult {
        if input.text.chars().count() > 512 {
            return failure("Text input exceeds 512 characters");
        }
        match self.controller.type_text(&input.serial,&input.text) {
            Ok(v) => success(serde_json::json!({"success":true,"serial":input.serial,"action":v.action,"character_count":input.text.chars().count()}).to_string()),
            Err(e) => failure(format!("Text input failed: {e}")),
        }
    }

    #[tool(
        name = "android_ui_summary",
        description = "Inspect UI hierarchy and return aggregate counts only; visible text is not exposed."
    )]
    fn ui_summary(&self, Parameters(input): Parameters<SerialInput>) -> CallToolResult {
        match self.inspector.dump_hierarchy(&input.serial) {
            Ok(s) => {
                let clickable = s
                    .elements
                    .iter()
                    .filter(|e| e.clickable && e.enabled)
                    .count();
                let scrollable = s.elements.iter().filter(|e| e.scrollable).count();
                let packages: std::collections::BTreeSet<_> = s
                    .elements
                    .iter()
                    .map(|e| e.package.as_str())
                    .filter(|p| !p.is_empty())
                    .collect();
                success(serde_json::json!({"serial":input.serial,"rotation":s.rotation,"element_count":s.elements.len(),"clickable_count":clickable,"scrollable_count":scrollable,"packages":packages}).to_string())
            }
            Err(e) => failure(format!("UI inspection failed: {e}")),
        }
    }

    #[tool(
        name = "android_click_text",
        description = "Click exactly one enabled clickable UI element by exact text; fails closed on missing or ambiguous matches."
    )]
    fn click_text(&self, Parameters(input): Parameters<ClickTextInput>) -> CallToolResult {
        if input.text.is_empty() || input.text.chars().count() > 512 {
            return failure("Selector text must contain 1 to 512 characters");
        }
        match self.inspector.click_unique_by_text(&input.serial,&input.text) {
            Ok(e)=>success(serde_json::json!({"success":true,"serial":input.serial,"selector":"text","class":e.class_name,"bounds":e.bounds.map(|b|[b.left,b.top,b.right,b.bottom])}).to_string()),
            Err(e)=>failure(format!("Semantic click failed: {e}")),
        }
    }

    #[tool(
        name = "android_press_key",
        description = "Send an allow-listed Android navigation or volume key."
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
            _ => return failure(format!("Unsupported key: {}", input.key)),
        };
        match self.controller.press_key(&input.serial, key) {
            Ok(_) => success(
                serde_json::json!({"success":true,"serial":input.serial,"key":input.key})
                    .to_string(),
            ),
            Err(e) => failure(format!("Key dispatch failed: {e}")),
        }
    }

    #[tool(
        name = "android_launch_app",
        description = "Launch an installed Android application by package name."
    )]
    fn launch_app(&self, Parameters(input): Parameters<PackageInput>) -> CallToolResult {
        match self.controller.launch_app(&input.serial,&input.package) {Ok(v)=>success(serde_json::json!({"success":true,"serial":input.serial,"package":input.package,"action":v.action,"detail":v.detail}).to_string()),Err(e)=>failure(format!("Application launch failed: {e}"))}
    }

    #[tool(
        name = "android_stop_app",
        description = "Force-stop an application without uninstalling it or deleting its data."
    )]
    fn stop_app(&self, Parameters(input): Parameters<PackageInput>) -> CallToolResult {
        match self.controller.stop_app(&input.serial,&input.package) {Ok(v)=>success(serde_json::json!({"success":true,"serial":input.serial,"package":input.package,"action":v.action,"detail":v.detail}).to_string()),Err(e)=>failure(format!("Application stop failed: {e}"))}
    }

    #[tool(
        name = "android_list_user_apps",
        description = "List third-party application package names installed for the current Android user."
    )]
    fn list_user_apps(&self, Parameters(input): Parameters<SerialInput>) -> CallToolResult {
        match self.controller.list_user_apps(&input.serial) {
            Ok(v) => success(serde_json::to_string(&v).unwrap_or_default()),
            Err(e) => failure(format!("App listing failed: {e}")),
        }
    }

    #[tool(
        name = "android_cancel_workflow",
        description = "Request cancellation of the currently running workflow. Cancellation is checked between steps, during UI waits, and during delays."
    )]
    fn cancel_workflow(&self) -> CallToolResult {
        self.automation.cancel();
        success("{\"cancellation_requested\":true}")
    }

    #[tool(
        name = "android_run_workflow",
        description = "Run a sequential workflow of at most 50 steps. Step types: press_key, click_text, wait_for_text, launch_app, stop_app, delay. Wait timeout is at most 300000 ms; delay is at most 300000 ms."
    )]
    fn run_workflow(&self, Parameters(input): Parameters<WorkflowInput>) -> CallToolResult {
        if input.steps.is_empty() || input.steps.len() > 50 {
            return failure("Workflow must contain 1 to 50 steps");
        }
        let workflow = Workflow {
            name: input.name,
            steps: input.steps,
        };
        if let Err(error) = crate::automation::validate_workflow(&workflow) {
            return failure(format!("Invalid workflow: {error}"));
        }
        self.automation.reset_cancellation();
        match self.automation.execute(&input.serial, &workflow) {
            Ok(v) => success(serde_json::to_string(&v).unwrap_or_default()),
            Err(e) => failure(format!("Workflow failed: {e}")),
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
