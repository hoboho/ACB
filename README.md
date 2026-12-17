# Android Control Bridge (ACB)

**Control Android devices from AI agents through the Model Context Protocol (MCP).**

ACB is an open-source, device-agnostic Android automation server. It connects to Android devices through Android Debug Bridge (ADB) and exposes device discovery, screenshots, UI inspection, touch input, navigation, app operations, and bounded workflows as MCP tools.

> **Who is this for?** Anyone who wants an MCP-compatible AI agent to interact with an Android phone or tablet. Hermes is one tested client—not a requirement and not the product's target boundary.

[فارسی](README.fa.md) · [Quick start](#quick-start) · [Full setup guide](docs/mcp-setup.md) · [Tool reference](docs/mcp-setup.md#mcp-tools) · [Roadmap](ROADMAP.md)

## Important: understand the connection model

The current release uses **local MCP over stdio**:

- The MCP client (your AI agent) starts the `acb-mcp` process on its own host.
- ACB uses the host's ADB installation to communicate with Android devices.
- Therefore, the agent's host must be the machine that can access ADB and the phone (or a machine with an authorized ADB connection to it).
- ACB does **not** currently provide a hosted endpoint, Streamable HTTP server, remote access service, or built-in network authentication.

You do not need Hermes, a model API key, or a particular AI provider. You do need an MCP-compatible client that supports local stdio servers.

## Quick install (Windows and Linux)

Official release packages include the ACB executable and Android Platform-Tools. Users do not need to install Rust, Cargo, or ADB separately.

- **Windows x86_64:** Extract the ZIP and run `powershell -ExecutionPolicy Bypass -File .\\Install-ACB.ps1` in PowerShell.
- **Linux x86_64:** Extract the tar.gz and run `./install.sh`.
- Register the installed executable as a local stdio MCP server in your MCP client.
- On Android, enable Developer options and USB debugging, then approve the computer's RSA authorization prompt.

Release packages target Windows x86_64 and Linux x86_64 only. macOS is not part of the build, CI, or release scope.

## What ACB can do

| Capability | MCP tools |
|---|---|
| Discover connected devices | `android_list_devices` |
| Capture a screenshot | `android_screenshot` |
| Inspect aggregate UI metadata | `android_ui_summary` |
| Tap, long-press, and swipe | `android_tap`, `android_long_press`, `android_swipe` |
| Click a unique semantic text match | `android_click_text` |
| Send navigation/volume keys | `android_press_key` |
| Enter constrained text | `android_type_text` |
| List, launch, and stop user apps | `android_list_user_apps`, `android_launch_app`, `android_stop_app` |
| Run and cancel bounded workflows | `android_run_workflow`, `android_cancel_workflow` |

See the [complete tool schemas, parameters, workflow examples, and troubleshooting guide](docs/mcp-setup.md).

## Safety and limitations

- **Approval:** ACB does not implement its own human approval dialog. Your MCP client/agent must ask for explicit confirmation before consequential actions such as sending messages, payments, deletion, or account/security changes.
- **Local trust boundary:** A local stdio server inherits the permissions of the operating-system user running it. Only connect trusted MCP clients.
- **Device access:** ACB can access devices authorized by that user's ADB installation. Set `ACB_ALLOWED_DEVICES` to restrict the allowed serials.
- **Text input:** Only a constrained ASCII subset is supported. Unicode text entry is not implemented.
- **Screenshots:** Screenshots can contain personal information. Treat returned image data as sensitive.
- **Semantic UI:** Exact semantic clicks fail closed when the match is missing, ambiguous, disabled, or invalid. Screenshot-based visual interpretation is performed by the agent; ACB does not bundle OCR.
- **No destructive management tools:** ACB does not expose app uninstall or clear-data operations.
- **No remote server yet:** Do not expose the stdio process through an unauthenticated network wrapper.

## Project status

The Rust ADB/device-control core, UI inspection and semantic click, bounded workflow engine, and local stdio MCP server are implemented. Automated tests and hardware checks have been run on Android devices. Reliability/security hardening is ongoing; see [ROADMAP.md](ROADMAP.md) for completed work and remaining acceptance items.

ACB is currently at version `0.1.0`. The project is under active development; APIs and tool schemas may change before a stable `1.0` release.

## Contributing and support

Bug reports, compatibility reports, and pull requests are welcome. When reporting a problem, include your operating system, ADB version, Android version/device model, MCP client name/version, and the relevant error output. Remove serial numbers, screenshots, personal data, and credentials before sharing logs.

## License

MIT. See [LICENSE](LICENSE).
