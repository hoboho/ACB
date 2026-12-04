use android_bridge::connectivity::AdbClient;
use android_bridge::control::{AndroidController, AndroidKey};
use android_bridge::core::DeviceManager;
use android_bridge::ui::UiInspector;
use std::env;
use std::fs;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut inspect = false;
    let mut list_apps = false;
    let mut ui_summary = false;
    let mut ui_click_text: Option<String> = None;
    let mut key: Option<String> = None;
    let mut serial: Option<String> = None;
    let mut screenshot_path: Option<String> = None;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--inspect" => inspect = true,
            "--list-apps" => list_apps = true,
            "--ui-summary" => ui_summary = true,
            "--ui-click-text" => ui_click_text = args.next(),
            "--serial" => serial = args.next(),
            "--key" => key = args.next(),
            "--screenshot" => screenshot_path = args.next(),
            "--help" | "-h" => {
                println!(
                    "Usage: acb [--inspect] [--serial SERIAL] [--screenshot PATH] [--list-apps] [--ui-summary] [--ui-click-text TEXT] [--key home|back|enter|tab|menu|app-switch|volume-up|volume-down]"
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument: {other}");
                return ExitCode::from(2);
            }
        }
    }

    let manager = DeviceManager::default();
    let selected = match serial {
        Some(id) => Some(id),
        None => match manager.discover() {
            Ok(devices) if devices.len() == 1 && devices[0].state == "device" => {
                Some(devices[0].serial.clone())
            }
            Ok(devices)
                if screenshot_path.is_some()
                    || list_apps
                    || ui_summary
                    || ui_click_text.is_some()
                    || key.is_some() =>
            {
                eprintln!(
                    "--serial is required unless exactly one ready device is connected (found {})",
                    devices.iter().filter(|d| d.state == "device").count()
                );
                return ExitCode::from(2);
            }
            Ok(_) => None,
            Err(error) => {
                eprintln!("ADB error: {error}");
                return ExitCode::FAILURE;
            }
        },
    };

    let controller = AndroidController::new(AdbClient::default());
    if let Some(path) = screenshot_path {
        let Some(id) = selected.as_deref() else {
            eprintln!("--serial is required");
            return ExitCode::from(2);
        };
        match controller.screenshot(id).and_then(|bytes| {
            fs::write(&path, &bytes).map_err(|e| {
                android_bridge::connectivity::AdbError(format!("failed to write screenshot: {e}"))
            })?;
            Ok(bytes.len())
        }) {
            Ok(size) => {
                println!(
                    "{{\"device_serial\":\"{}\",\"path\":\"{}\",\"bytes\":{},\"format\":\"PNG\"}}",
                    esc(id),
                    esc(&path),
                    size
                );
                return ExitCode::SUCCESS;
            }
            Err(error) => {
                eprintln!("screenshot failed: {error}");
                return ExitCode::FAILURE;
            }
        }
    }
    if ui_summary {
        let Some(id) = selected.as_deref() else {
            eprintln!("--serial is required");
            return ExitCode::from(2);
        };
        let inspector = UiInspector::new(AdbClient::default());
        return match inspector.dump_hierarchy(id) {
            Ok(snapshot) => {
                let clickable = snapshot.elements.iter().filter(|e| e.clickable).count();
                let scrollable = snapshot.elements.iter().filter(|e| e.scrollable).count();
                let packages: std::collections::BTreeSet<_> = snapshot
                    .elements
                    .iter()
                    .map(|e| e.package.as_str())
                    .filter(|p| !p.is_empty())
                    .collect();
                println!(
                    "{{\"device_serial\":\"{}\",\"rotation\":{},\"element_count\":{},\"clickable_count\":{},\"scrollable_count\":{},\"packages\":[{}]}}",
                    esc(id),
                    snapshot
                        .rotation
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "null".into()),
                    snapshot.elements.len(),
                    clickable,
                    scrollable,
                    packages
                        .iter()
                        .map(|p| format!("\"{}\"", esc(p)))
                        .collect::<Vec<_>>()
                        .join(",")
                );
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("UI hierarchy failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(text) = ui_click_text {
        let Some(id) = selected.as_deref() else {
            eprintln!("--serial is required");
            return ExitCode::from(2);
        };
        let inspector = UiInspector::new(AdbClient::default());
        return match inspector.click_unique_by_text(id, &text) {
            Ok(element) => {
                println!(
                    "{{\"device_serial\":\"{}\",\"action\":\"semantic_click\",\"selector\":\"text\",\"matched\":true,\"element_class\":\"{}\",\"bounds\":{}}}",
                    esc(id),
                    esc(&element.class_name),
                    element
                        .bounds
                        .map(|b| format!("[{},{}][{},{}]", b.left, b.top, b.right, b.bottom))
                        .unwrap_or_else(|| "null".into())
                );
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("semantic click failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if list_apps {
        let Some(id) = selected.as_deref() else {
            eprintln!("--serial is required");
            return ExitCode::from(2);
        };
        return match controller.list_user_apps(id) {
            Ok(apps) => {
                for app in apps {
                    println!("{app}");
                }
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("app listing failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(key_name) = key {
        let Some(id) = selected.as_deref() else {
            eprintln!("--serial is required");
            return ExitCode::from(2);
        };
        let key = match key_name.as_str() {
            "home" => AndroidKey::Home,
            "back" => AndroidKey::Back,
            "enter" => AndroidKey::Enter,
            "tab" => AndroidKey::Tab,
            "menu" => AndroidKey::Menu,
            "app-switch" => AndroidKey::AppSwitch,
            "volume-up" => AndroidKey::VolumeUp,
            "volume-down" => AndroidKey::VolumeDown,
            _ => {
                eprintln!("unsupported key: {key_name}");
                return ExitCode::from(2);
            }
        };
        return match controller.press_key(id, key) {
            Ok(result) => {
                println!(
                    "{{\"device_serial\":\"{}\",\"action\":\"{}\",\"success\":true,\"detail\":\"{}\"}}",
                    esc(id),
                    esc(&result.action),
                    esc(&result.detail)
                );
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("key action failed: {error}");
                ExitCode::FAILURE
            }
        };
    }

    let result = if inspect {
        match selected {
            Some(id) => manager.inspect(&id).map(|d| vec![d]),
            None => manager.discover().and_then(|devices| {
                devices
                    .into_iter()
                    .map(|d| manager.inspect(&d.serial))
                    .collect()
            }),
        }
    } else {
        manager.discover()
    };
    match result {
        Ok(devices) => {
            println!("[");
            for (i, d) in devices.iter().enumerate() {
                println!(
                    "  {{\"serial\":\"{}\",\"state\":\"{}\",\"transport\":{},\"product\":{},\"model\":{},\"codename\":{},\"manufacturer\":{},\"android_version\":{},\"api_level\":{},\"display_size\":{},\"display_density\":{}}}{}",
                    esc(&d.serial),
                    esc(&d.state),
                    opt(&d.transport),
                    opt(&d.product),
                    opt(&d.model),
                    opt(&d.codename),
                    opt(&d.manufacturer),
                    opt(&d.android_version),
                    opt(&d.api_level),
                    opt(&d.display_size),
                    opt(&d.display_density),
                    if i + 1 == devices.len() { "" } else { "," }
                );
            }
            println!("]");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ADB error: {e}");
            ExitCode::FAILURE
        }
    }
}
fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}
fn opt(v: &Option<String>) -> String {
    v.as_ref()
        .map(|s| format!("\"{}\"", esc(s)))
        .unwrap_or_else(|| "null".into())
}
