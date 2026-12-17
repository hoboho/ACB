# MCP installation and usage guide

This guide explains how to install ACB and connect it to **any MCP-compatible AI client that supports local stdio servers**. Hermes is only one example. The exact settings screen and configuration-file location depend on your client; the MCP server definition is the portable part.

## 1. How the connection works

```text
AI agent / MCP client
        |
        | MCP over local stdio
        v
     acb-mcp
        |
        | Android Debug Bridge (ADB)
        v
 Android phone / tablet
```

The client launches `acb-mcp` as a child process. ACB invokes ADB on the same host. Therefore:

- Install ADB on the computer that runs ACB.
- Connect the Android device to that computer, or establish an authorized ADB connection to it.
- Configure the MCP client to launch the ACB executable on that computer.
- ACB does not need an API key, model provider, Hermes installation, or cloud account.
- ACB does not currently expose a network endpoint. A remote/cloud agent cannot directly launch a local stdio process on your computer unless that agent/client provides a supported local-host or secure remote-connector mechanism.

## 2. Install the prerequisites

### 2.1 Android Debug Bridge (ADB)

Install Android SDK Platform-Tools from the official Android page:

https://developer.android.com/tools/releases/platform-tools

Make sure `adb` is available in your terminal's PATH. Check:

```bash
adb version
adb devices -l
```

Platform-specific notes:

- **Windows:** Download the Windows Platform-Tools ZIP, extract it to a stable folder (for example `C:\\Android\\platform-tools`), and add that folder to your user PATH. Open a new terminal after changing PATH.
- **macOS:** Install the official Platform-Tools package or use the Android SDK installation. Ensure the `platform-tools` directory is on PATH.
- **Linux:** Install Platform-Tools using the official archive or your distribution's package manager. Ensure the `adb` executable is on PATH. Some distributions require additional USB udev rules for non-root access.

Do not run ADB as root merely to bypass device authorization. Follow your operating system's USB permission guidance.

### 2.2 Rust toolchain

If building from source, install Rust and Cargo using:

https://www.rust-lang.org/tools/install

Check:

```bash
rustc --version
cargo --version
```

The repository currently declares Rust 1.88 or newer. A compatible current stable toolchain is recommended.

### 2.3 Prepare the Android device

On the phone/tablet:

1. Open Settings → About phone/tablet.
2. Enable Developer options (the exact steps vary by manufacturer).
3. In Developer options, enable USB debugging.
4. Connect the device with a data-capable USB cable.
5. Unlock the device and approve the computer's RSA debugging prompt.

Verify:

```bash
adb devices -l
```

The device must show state `device`.

- `unauthorized`: unlock the device and approve the prompt on its screen.
- `offline`: reconnect the cable, check USB debugging, and restart the ADB server if necessary using `adb kill-server` followed by `adb start-server`.
- No device listed: check the cable, USB mode, drivers (Windows), and host USB permissions (Linux).

Never bypass Android's authorization prompt.

## 3. Get and build ACB

Clone the repository:

```bash
git clone https://github.com/hoboho/ACB.git
cd ACB
```

Build the MCP server in release mode:

```bash
cargo build --release --bin acb-mcp
```

Expected executable:

- Linux/macOS: `target/release/acb-mcp`
- Windows: `target\\release\\acb-mcp.exe`

Find the absolute path:

- Linux/macOS: from the repository directory run `pwd`, then append `/target/release/acb-mcp`.
- Windows PowerShell: run `(Resolve-Path .).Path`, then append `\target\release\acb-mcp.exe`.

Keep the repository and executable in a stable location. If you rebuild ACB, the executable at this path is replaced.

## 4. Configure your MCP client

In your AI client's settings, find the section named **MCP**, **MCP Servers**, **Tools**, or **Developer / Extensions**. Add a new local server using the stdio transport.

A common JSON configuration is:

```json
{
  "mcpServers": {
    "android-control-bridge": {
      "command": "/absolute/path/to/target/release/acb-mcp"
    }
  }
}
```

On Windows, use the full path to `acb-mcp.exe`, for example:

```json
{
  "mcpServers": {
    "android-control-bridge": {
      "command": "C:\\Users\\YOUR_USER\\source\\ACB\\target\\release\\acb-mcp.exe"
    }
  }
}
```

Important:

- Replace the example path with the actual absolute path on your computer.
- JSON backslashes on Windows must be escaped as `\\`.
- Some clients use a different configuration format or require an `args` array. Follow that client's official MCP setup instructions; do not assume every client uses the same file or JSON schema.
- Do not enter this JSON in the agent's chat. It belongs in the client's MCP server configuration.
- If the client provides a tool-approval/enable screen, enable the ACB tools.
- Restart the client or start a new agent session if it does not reload MCP settings automatically.

### Hermes example (optional)

If you use Hermes Agent, its CLI can register the server:

```bash
hermes mcp add android-control-bridge --command /absolute/path/to/acb-mcp
hermes mcp list
hermes mcp test android-control-bridge
```

Use the actual absolute executable path. The Hermes commands are only an example; they are not required by ACB.

## 5. Verify the connection safely

First, ask the agent to perform read-only device discovery:

```text
Use the android-control-bridge MCP server.
Call android_list_devices and report the connected Android devices.
Do not touch the screen, launch or stop apps, type text, or change device settings.
```

Expected result: the agent calls `android_list_devices` and reports devices whose ADB state is `device`.

Next, you may ask it to call `android_ui_summary` for one selected serial. This returns aggregate UI information, not the visible text on the screen.

Do not start with tap, swipe, text entry, app launch, or workflow execution when validating a new setup.

## MCP tools

All tools take a device serial when an operation targets a device, except workflow cancellation.

| Tool | Required inputs | Description |
|---|---|---|
| `android_list_devices` | none | List ADB devices and basic metadata |
| `android_screenshot` | `serial` | Capture a PNG screenshot, returned as base64; maximum response size 8 MiB |
| `android_ui_summary` | `serial` | Return UI element counts, rotation, and package metadata; visible text is not returned |
| `android_tap` | `serial, x, y` | Tap a screen coordinate after display-bound validation |
| `android_long_press` | `serial, x, y, duration_ms` | Long-press for 100–10,000 ms |
| `android_swipe` | `serial, x1, y1, x2, y2, duration_ms` | Swipe for 50–30,000 ms |
| `android_type_text` | `serial, text` | Enter up to 512 characters from a restricted ASCII subset |
| `android_click_text` | `serial, text` | Click exactly one enabled/clickable element with matching text |
| `android_press_key` | `serial, key` | Send one supported key: home, back, enter, tab, menu, app-switch, volume-up, volume-down |
| `android_list_user_apps` | `serial` | List third-party app package names |
| `android_launch_app` | `serial, package` | Launch an installed app by package name |
| `android_stop_app` | `serial, package` | Force-stop a third-party app; does not uninstall or clear its data |
| `android_run_workflow` | `serial, name, steps` | Run a validated sequential workflow of 1–50 steps |
| `android_cancel_workflow` | none | Request cancellation of the active workflow |

Tool names and input schemas are part of the MCP interface. The client should discover schemas using MCP rather than inventing parameters.

### Workflow examples

The workflow tool accepts these step forms:

```json
{"type":"press_key","value":"home"}
{"type":"click_text","value":"App drawer"}
{"type":"wait_for_text","value":{"text":"App drawer","timeout_ms":8000,"poll_interval_ms":400}}
{"type":"launch_app","value":"com.example.app"}
{"type":"stop_app","value":"com.example.app"}
{"type":"delay","value":{"duration_ms":500}}
```

Constraints:

- A workflow must contain 1–50 steps.
- The full workflow is validated before its first device action.
- Wait timeout: 1–300,000 ms.
- Poll interval: 1–10,000 ms.
- Delay: 0–300,000 ms.
- Cancellation is checked between steps, during waits, and during delays.
- There are no automatic retries for actions that may not be safe to repeat.

## 7. Security, privacy, and operating guidance

- ACB local stdio has no separate authentication layer. Any client that can launch the process under your OS account inherits that user's ADB access.
- Connect only MCP clients you trust. Do not expose the stdio process using an unauthenticated network wrapper.
- The agent/client—not ACB—must request explicit user confirmation before consequential actions such as sending messages, making payments, deleting information, or changing account/security settings.
- Use `ACB_ALLOWED_DEVICES` to restrict control to an explicit comma-separated list of ADB serials. Example (Linux/macOS shell):

  ```bash
  export ACB_ALLOWED_DEVICES="SERIAL_ONE,SERIAL_TWO"
  ```

  Set this environment variable in the MCP client's launch environment, not only in a terminal that the client does not inherit.
- Audit events are written to `data/audit.jsonl` by default; set `ACB_AUDIT_LOG` to change the path. Logs record operation category, outcome, timestamp, and a truncated SHA-256 device reference. They intentionally exclude raw serials, typed text, screenshots, visible UI content, package names, and raw ADB arguments. Audit write failure warns on stderr but does not block the action; this is operational logging, not tamper-proof compliance evidence.
- Screenshots can contain personal information. Handle them as sensitive data.
- Text entry is restricted to ASCII. Unicode input is not supported in this release.
- `android_stop_app` is a force-stop operation, not an uninstall or data wipe. No uninstall, clear-data, SMS, call, payment, or account-security tool is exposed.

## 8. Troubleshooting

| Symptom | Checks |
|---|---|
| `adb: command not found` | Install Platform-Tools and add its directory to PATH; reopen the terminal/client |
| No Android device appears | Check cable, USB data mode, USB debugging, Windows drivers, Linux USB permissions |
| Device says `unauthorized` | Unlock the device and approve the RSA prompt |
| MCP client cannot start ACB | Verify the absolute executable path, file permissions, and that the binary was built for this OS/CPU |
| Client reports no tools | Confirm stdio transport, save settings, enable tools, restart/reload the client, inspect client logs |
| ACB starts but sees no devices | Run `adb devices -l` as the same OS user that launches the MCP client |
| Screenshot/UI calls time out | Reconnect the phone and retry; ADB subprocess calls have a 15-second timeout |
| Text input rejects a string | The current implementation only accepts a restricted ASCII subset |

## 9. Current transport scope

Implemented: local stdio MCP.

Not implemented: Streamable HTTP, remote MCP hosting, TLS/network authentication, per-client network authorization, and a built-in ChatGPT connector. A cloud agent cannot directly use this local server unless a separate supported secure connector/host arrangement is provided.

## 10. Development checks

From the repository root:

```bash
cargo fmt --all -- --check
cargo test
cargo build --release --bin acb-mcp
```

The test suite covers core parsing, validation, UI hierarchy handling, locking, cancellation, allowlist behavior, and audit privacy. Hardware compatibility can vary by Android version and OEM; report the device model and Android version with compatibility issues.
