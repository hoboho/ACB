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
- Phase 2: core complete; screenshot, tap, long-press, swipe, navigation, constrained ASCII text entry, app enumeration, launch and force-stop implemented. Tap, long-press and swipe were exercised on Huawei BAC-L21 through MCP; app launch/force-stop and screenshots were also verified. Unicode input requires an optional IME helper and is explicitly rejected.
- Phase 3: core complete; UI Automator capture, typed selectors, exact semantic click, rotation-aware bounds validation, 8 MiB XML and 20,000-node limits, and temporary hierarchy-file cleanup implemented. Screenshot capture is available as the visual fallback for agent-side image interpretation; OCR is not bundled.
- Phase 4: core complete; bounded 1–50-step workflows, full preflight validation, per-step timing, semantic click, bounded UI wait, key dispatch, app lifecycle, cancellable delay and cancellation request implemented. ADB commands have a 15-second timeout; automatic retries are disabled for non-idempotent actions.

- Phase 5: passed for local stdio; 14 MCP tools, structured tool errors, setup docs in English/Persian, and Hermes transport discovery verified.
- Phase 6: Hermes is connected and discovers all 14 tools. Full model-driven execution is blocked: Hermes custom:hermes points to 127.0.0.1:31415, where no provider process is listening; no valid alternate model credentials are configured.
- Phase 7: in progress; privacy-minimizing JSONL ADB audit log, 5 MiB rotation, Unix mode 0600, truncated SHA-256 device references, optional ACB_ALLOWED_DEVICES allowlist, third-party-only force-stop policy, and per-device concurrency/cancellation tests implemented. Human approval UI and dual-device/landscape hardware acceptance remain.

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

## Audit log
Device-scoped ADB operations are recorded to data/audit.jsonl (override with ACB_AUDIT_LOG). The log stores operation categories and outcomes with truncated SHA-256 device references; it excludes typed text, screenshots, screen contents, package names and raw ADB arguments. It rotates at approximately 5 MiB. Unix files are created with mode 0600. Set ACB_ALLOWED_DEVICES to a comma-separated list of permitted ADB serials to restrict which phones ACB may control. Audit failures warn on stderr but do not block actions.

## Safety principles
- Prefer semantic UI selectors over coordinates.
- Serialize actions per device.
- Require the trusted MCP client/agent to obtain user approval before consequential UI actions; ACB stdio does not provide an interactive approval UI.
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

Current MCP tools (14):
- android_list_devices, android_screenshot
- android_tap, android_long_press, android_swipe, android_type_text
- android_list_user_apps, android_ui_summary, android_click_text
- android_press_key, android_launch_app, android_stop_app
- android_run_workflow, android_cancel_workflow

Input bounds, isError failures, shared per-device operation locks, screenshot response limits, and workflow preflight validation are implemented. See docs/mcp-setup.md and docs/mcp-setup.fa.md for the English and Persian setup guides.

The implemented transport is local stdio. Streamable HTTP, network authentication and remote access are not implemented yet. A local MCP server is not automatically accessible from ChatGPT or another remote agent; a supported secure connection route is required.

See [Persian documentation](README.fa.md) for the equivalent Persian-language README.

### Hermes Agent integration

On a machine with Hermes Agent installed, register the local server:
```bash
hermes mcp add android-control-bridge --command /absolute/path/to/acb-mcp
hermes mcp list
hermes mcp test android-control-bridge
```
Enable the discovered tools when prompted, then start a new Hermes session (or reload MCP in an existing session). The project was connected and all fourteen tools were discovered successfully with Hermes on the development host. The MCP test verified transport connectivity and tool discovery. Device discovery, screenshot, UI summary, touch gestures, and workflow execution were tested directly through MCP on Huawei; a full model-driven Hermes session remains to be validated.
