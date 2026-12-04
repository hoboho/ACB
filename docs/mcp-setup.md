# MCP Server Setup and Tool Reference

ACB currently exposes a local MCP server over stdio. It does not open a network listener. The MCP process inherits the user's ADB access and can control every Android device authorized by that ADB installation.

## Requirements

- Linux, macOS, or Windows host with ADB installed and available on PATH.
- Android device with Developer options and USB debugging enabled, or an authorized Wireless debugging/ADB TCP connection.
- ACB built from this repository: `cargo build --release --bin acb-mcp`.
- An MCP-compatible client.

## Verify ADB first

Run `adb devices -l`. The device must show state `device`. If it shows `unauthorized`, unlock the phone and approve the host's RSA debugging prompt. Do not attempt to bypass Android authorization.

## Run the server

From the repository root:

```bash
cargo build --release --bin acb-mcp
./target/release/acb-mcp
```

The server speaks MCP JSON-RPC on stdin/stdout. Do not pipe arbitrary logs into stdout; diagnostics belong on stderr.

## Hermes Agent

Register the server:

```bash
hermes mcp add android-control-bridge --command /absolute/path/to/acb-mcp
hermes mcp list
hermes mcp test android-control-bridge
```

Enable the tools when prompted, then start a new Hermes session or reload MCP. The development host has been connected and Hermes has discovered all tools.

## Tools

| Tool | Purpose |
|---|---|
| `android_list_devices` | Discover ADB devices and basic metadata |
| `android_screenshot` | Return a base64 PNG screenshot (8 MiB response cap) |
| `android_tap` | Coordinate tap with display-bound validation |
| `android_long_press` | Long press, 100–10000 ms |
| `android_swipe` | Swipe, 50–30000 ms |
| `android_type_text` | Constrained ASCII text entry (512 characters maximum) |
| `android_list_user_apps` | List third-party app package names |
| `android_ui_summary` | Aggregate UI metadata; does not return visible text |
| `android_click_text` | Exact semantic text click; requires one enabled/clickable match |
| `android_press_key` | Allow-listed navigation/volume key |
| `android_launch_app` | Launch an app by package |
| `android_stop_app` | Force-stop an app; does not uninstall or erase app data |
| `android_run_workflow` | Run a sequential workflow of 1–50 validated steps |

### Workflow step JSON examples

```json
{"type":"press_key","value":"home"}
{"type":"click_text","value":"App drawer"}
{"type":"wait_for_text","value":{"text":"App drawer","timeout_ms":8000,"poll_interval_ms":400}}
{"type":"launch_app","value":"com.android.calculator2"}
{"type":"stop_app","value":"com.android.calculator2"}
{"type":"delay","value":{"duration_ms":500}}
```

Wait timeout is limited to 1–300000 ms; polling interval 1–10000 ms; delay 0–300000 ms. Workflows are preflight-validated before the first action. There are no automatic retries for potentially non-idempotent actions.

## Safety and privacy

- ADB authorization is the host-level security boundary. A local stdio server has no separate authentication layer.
- The server can control all devices authorized by the ADB user; do not expose it to untrusted clients.
- Screenshot payloads and UI hierarchy data can contain personal information. The summary tool deliberately returns aggregate metadata only.
- Semantic click fails closed when a selector is absent, ambiguous, disabled, non-clickable, or has invalid/out-of-screen bounds.
- App stop is a force-stop, not an uninstall or data wipe. No uninstall, clear-data, SMS, call, payment, or account-security tool is exposed.
- Text input currently supports a constrained ASCII subset. Unicode requires a separately installed and explicitly configured IME helper.
- Each device has a shared operation lock across controller, UI inspector, and workflow execution.

## Audit logging and access policy

Device-scoped ADB operations are recorded as JSONL events in data/audit.jsonl. Override the location with ACB_AUDIT_LOG. The log rotates at approximately 5 MiB. Device serials are represented by truncated SHA-256 references; typed text, screen contents, screenshots, raw ADB arguments, and package names are not recorded. Audit write failures emit a stderr warning and do not block the device action; this log is operational observability, not tamper-proof compliance evidence.

Set ACB_ALLOWED_DEVICES to a comma-separated list of permitted ADB serials to restrict access at the ADB boundary; when set, all other devices are rejected. On Unix hosts, the audit file is created with mode 0600. Force-stop is restricted to packages reported as third-party user-installed apps. The MCP client must obtain explicit user approval before consequential clicks/taps (for example payments, sending, deletion, or account-security changes); ACB stdio does not provide an interactive approval UI. No uninstall, clear-data, or other destructive app-management tool is exposed.

## Current transport scope

Local stdio is implemented and tested with Hermes. Streamable HTTP, remote authentication, TLS termination, per-client authorization, and a supported ChatGPT connector route are not implemented. Do not expose the stdio process over a network using an unauthenticated wrapper.

## Troubleshooting

- No devices: verify `adb devices -l`, cable/data mode, USB debugging, and host authorization.
- Unauthorized: approve the RSA prompt on the device.
- Tool list empty: verify the client negotiated MCP tools capability; update ACB and reload the client.
- Screenshot/UI inspection timeout: reconnect the device and retry; ADB subprocess calls have a 15-second timeout.
