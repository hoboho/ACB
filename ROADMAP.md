# Android Control Bridge — Roadmap

## Objective
Build a reusable, device-agnostic Android automation bridge that exposes safe, verifiable capabilities to AI agents through MCP. ACB is agent-neutral: Hermes is one integration test client, not a runtime dependency or product requirement.

## Architecture
1. Connectivity: ADB over USB and optionally Wireless Debugging.
2. Device control: screenshots, touch, gestures, text entry, navigation, app launch/stop.
3. UI intelligence: UI hierarchy/selectors first; screenshot visual interpretation by the connected agent as fallback.
4. Automation: bounded workflows, timeouts, verification, cancellation and recovery.
5. MCP interface: stable, documented tools independent of agent.
6. Agent integrations: local stdio MCP for any compatible client; remote/hosted routes are future work.

## Technology direction
- Rust for core, device manager, control engine, automation, security and MCP server.
- ADB for transport and baseline controls.
- UI Automator for semantic UI inspection and interaction.
- scrcpy optional for viewing/debugging, not a runtime dependency.
- SQLite may be evaluated if persistent state beyond the current JSONL audit log is required.
- Python is not part of the runtime architecture.

## Phases

### Phase 0 — Environment & Device Audit — PASSED
Host/device capabilities documented in `docs/environment-report.md` and `data/device-audit.json`. Read-only properties, screenshot and UI hierarchy probes succeeded. No dependencies were installed and no system settings changed during audit.

### Phase 1 — Universal Device Manager — PASSED
Rust ADB client, device discovery/parser, device records, USB/TCP-IP classification, property inspection, CLI and parser tests implemented. Two physical Android devices were independently discovered and inspected; screenshot capture was verified.

### Phase 2 — Android Control Engine — PASSED (core implementation)
Implemented screenshot capture, coordinate tap, long press, swipe, allow-listed navigation/volume keys, constrained ASCII text entry, third-party app enumeration, launch and force-stop. Coordinate validation and action dispatch execute under a per-device lock and account for display orientation. ADB subprocesses have bounded timeouts and drain stdout/stderr concurrently, including binary screenshots. Unicode text entry is rejected until a dedicated IME helper is implemented.

### Phase 3 — UI Intelligence — PASSED (semantic selectors + agent-vision fallback)
Implemented UI Automator hierarchy capture, typed node parsing, exact text/resource-ID/content-description selectors, unique enabled/clickable semantic clicks, bounds validation, orientation-aware coordinate mapping, temporary-file cleanup, an 8 MiB XML input limit and a 20,000-node limit. Screenshot is exposed through MCP for agent-side visual interpretation. OCR is not bundled; visual interpretation depends on the connected agent's capabilities.

### Phase 4 — Automation Engine — PASSED (core workflow runtime)
Implemented sequential workflows with 1–50 steps, preflight validation of all steps before the first device action, bounded UI-text waits/polling, semantic click, navigation, app launch/stop, bounded delay, per-step timing, cancellation checks, and an MCP cancellation request. ADB commands have a 15-second timeout. No automatic retry is performed for potentially non-idempotent actions.

### Phase 5 — MCP Server — PASSED (local stdio transport)
Implemented MCP JSON-RPC stdio server with 14 tools: device discovery, screenshot, tap, long press, swipe, constrained text entry, third-party app listing, UI summary, semantic click, key dispatch, app launch/stop, workflow execution and workflow cancellation. Tool errors use isError=true. Server identity is android-control-bridge 0.1.0 and tools capability is explicitly advertised. Input limits, screenshot response cap, shared per-device locks, and workflow preflight validation are implemented. Protocol initialize/tools/list and tools/call were exercised. Setup guides now cover generic MCP clients in English and Persian. Hermes was used as one local stdio compatibility test; it is not required.

### Phase 6 — Agent/Client Interoperability — PARTIALLY COMPLETE
The MCP server is agent-neutral and exposes standard MCP tools over local stdio. Hermes successfully connected and discovered all 14 tools on the development host. Direct MCP tool calls were tested against physical Huawei hardware. Independent acceptance with additional MCP clients (for example clients using different configuration conventions), clean-machine installation by a novice, and a maintained client compatibility matrix remain outstanding. ACB does not depend on or configure model providers, API keys, or agent authentication.

### Phase 7 — Reliability, Security & Multi-Device — IN PROGRESS
Implemented JSONL audit events for device-scoped ADB operations. Records contain a truncated SHA-256 device reference, operation category, timestamp and outcome only; raw serials, typed text, screenshots, UI contents, package names and raw ADB arguments are excluded. Default path is data/audit.jsonl; ACB_AUDIT_LOG overrides it. Logs rotate at approximately 5 MiB and are created with Unix mode 0600. ACB_ALLOWED_DEVICES optionally restricts ADB actions to an explicit comma-separated serial allowlist. Audit write failures warn on stderr but do not block device operations, so logs are operational telemetry rather than tamper-proof compliance records. Force-stop is restricted to third-party user-installed packages. Per-device locks and workflow cancellation are implemented and unit-tested.

Remaining acceptance/hardening:
- User-confirmation/approval mechanism or documented client-side approval contract for consequential UI actions.
- Simultaneous physical two-device acceptance and landscape hardware acceptance.
- Compatibility matrix across Android versions/OEMs and operating systems.
- More independent MCP client acceptance tests and novice clean-install validation.
- Streamable HTTP/remote access only if required, with TLS, authentication, per-client authorization, and threat-model review before exposure.
- CI builds/tests and tagged release artifacts for supported OS/CPU targets.

## Engineering rules
- Validate each phase before marking it complete.
- Keep host-side code and device-side changes separate and documented.
- Never silently perform destructive, financial, messaging or account-security actions.
- Prefer official Android interfaces and document API/OEM compatibility.
- Do not commit secrets, device identifiers, personal data, screenshots or sensitive logs.
- Do not claim remote access or client compatibility without testing the actual transport/client combination.
