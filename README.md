# Android Control Bridge
[فارسی](README.fa.md) | [English](README.md)


A device-agnostic Android automation bridge that exposes safe, verifiable device capabilities to AI agents through MCP.

## Technology
- **Rust** for the core engine, device manager, automation runtime, and MCP server.
- **Android Debug Bridge (ADB)** for USB and TCP/IP device connectivity and baseline control.
- UI Automator semantics before coordinate-based visual fallback.
- SQLite for local state/audit history when persistence is introduced.

## Current status
- Phase 0 environment/device audit: passed.
- Rust migration: core ADB client and universal device manager implemented.
- Phase 1: passed; two physical Android devices independently discovered, inspected, and screenshot-tested.
- Phase 2: in progress; control APIs, app enumeration, HOME key dispatch and screenshot capture verified. Coordinate validation and touch dispatch are atomic under the per-device lock; touch gestures and app lifecycle actions still require hardware verification.
- Phase 3: in progress; UI Automator hierarchy capture, typed node parsing, bounds, exact-match selectors, and guarded semantic click methods implemented. Huawei hardware hierarchy capture verified on lock screen and unlocked launcher; semantic click was hardware-verified by opening the launcher app drawer and Calculator, confirming the Calculator package in the hierarchy, then returning HOME and confirming the launcher state.
- Phase 4: in progress; sequential workflow engine supports semantic click, bounded wait-for-text, key dispatch, app launch/stop and cancellable delay. Huawei smoke test passed for HOME followed by waiting for the launcher App drawer label. Automatic action retries are intentionally disabled until idempotency and verification policies are defined. The CLI exposes `--ui-click-text TEXT`.

## Build and test
```bash
cargo test
cargo build --release
cargo run --bin acb -- --inspect
```
List devices without inspecting properties:
```bash
cargo run --bin acb
```
Inspect one device:
```bash
cargo run --bin acb -- --inspect --serial DEVICE_SERIAL
```
Capture a screenshot (PNG):
```bash
cargo run --bin acb -- --screenshot /tmp/android-screen.png --serial DEVICE_SERIAL
```
List third-party packages:
```bash
cargo run --bin acb -- --list-apps --serial DEVICE_SERIAL
```
Send a navigation key:
```bash
cargo run --bin acb -- --key home --serial DEVICE_SERIAL
```
Inspect UI hierarchy metadata without printing on-screen text:
```bash
cargo run --bin acb -- --ui-summary --serial DEVICE_SERIAL
```
The Rust API `UiInspector::dump_hierarchy` returns semantic node data. UI text/content descriptions may contain private information and must be handled as sensitive data.

Semantic click methods require a unique enabled/clickable match and validate element bounds before dispatch:
- `UiInspector::click_unique_by_text(serial, text)`
- `UiInspector::click_unique_by_resource_id(serial, resource_id)`
- `UiInspector::click_unique_by_content_description(serial, description)`

The CLI currently exposes text-based semantic click with `--ui-click-text TEXT`. A physical Huawei test opened the app drawer, launched Calculator by its unique visible label, verified `com.android.calculator2` in the resulting UI hierarchy, and returned to the launcher using HOME.

A selector that matches zero or multiple elements fails closed; no coordinate guess is made.

## Safety principles
- Prefer semantic UI selectors over coordinates.
- Serialize actions per device.
- Require explicit approval for destructive, financial, messaging, or account-security actions.
- Keep secrets, screenshots, personal data, and sensitive logs out of source control.

## Local MCP server

Prerequisites:
- A compatible Rust toolchain (see `rust-version` in `Cargo.toml`).
- Android Debug Bridge (ADB) installed and available on `PATH`.
- USB debugging or Wireless Debugging enabled, with the computer authorized on the phone.

Run the stdio MCP server:
```bash
cargo run --release --bin acb-mcp
```

For an MCP client that supports local stdio servers, configure the built executable using its absolute path:
```json
{
  "mcpServers": {
    "android-control-bridge": {
      "command": "/absolute/path/to/acb-mcp"
    }
  }
}
```

Current MCP tools:
- `android_list_devices`: list ADB devices and connection state.
- `android_ui_summary`: return aggregate UI counts and package names, without exposing raw visible text.
- `android_click_text`: click exactly one enabled/clickable element matching exact visible text; fails closed on missing or ambiguous matches.
- `android_press_key`: dispatch an allow-listed Android navigation or volume key.
- `android_launch_app`: launch an installed application by package name.
- `android_stop_app`: force-stop an application without uninstalling it or deleting its data.

The implemented transport is local stdio. Streamable HTTP, network authentication and remote access are not implemented yet. A local MCP server is not automatically accessible from ChatGPT or another remote agent; a supported secure connection route is required.

See [Persian documentation](README.fa.md) for the equivalent Persian-language README.

### Hermes Agent integration

On a machine with Hermes Agent installed, register the local server:
```bash
hermes mcp add android-control-bridge --command /absolute/path/to/acb-mcp
hermes mcp list
hermes mcp test android-control-bridge
```
Enable the discovered tools when prompted, then start a new Hermes session (or reload MCP in an existing session). The project was connected and all six tools were discovered successfully with Hermes on the development host. The MCP test verified transport connectivity and tool discovery; a full model-driven agent action remains a separate end-to-end acceptance test.
