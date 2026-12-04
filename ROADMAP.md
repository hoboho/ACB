# Android Control Bridge — Roadmap

## Objective
Build a reusable, device-agnostic Android automation bridge that exposes safe, verifiable capabilities to AI agents through MCP.

## Architecture
1. Connectivity: ADB over USB and optionally Wireless Debugging.
2. Device control: screenshots, touch, gestures, text entry, navigation, app launch/stop.
3. UI intelligence: UI hierarchy/selectors first; visual fallback where needed.
4. Automation: workflows, state, retries, timeouts, verification, cancellation and recovery.
5. MCP interface: stable, documented tools independent of agent.
6. Integrations: Hermes first; ChatGPT through a supported secure connector route.

## Technology direction
- Rust for core, device manager, control engine, automation, security and MCP server.
- ADB for transport and baseline controls.
- UI Automator evaluated for semantic UI inspection and interaction.
- scrcpy optional for live viewing/debugging, not a runtime dependency.
- SQLite for local state and audit history when persistence is introduced.
- Python implementation was an initial scaffold and is being retired; it is not part of the runtime architecture.

## Phases

### Phase 0 — Environment & Device Audit — PASSED
Host/device capabilities documented in `docs/environment-report.md` and `data/device-audit.json`. Read-only properties, screenshot and UI hierarchy probes succeeded. No dependencies were installed and no system settings changed during audit.

### Phase 1 — Universal Device Manager — PASSED
Rust ADB client, device discovery/parser, device records, USB/TCP-IP classification, property inspection, CLI and parser tests implemented. Two physical devices (Samsung SM-A720F and Huawei BAC-L21) were discovered and independently inspected through the Rust CLI. Both returned distinct serials, manufacturer/model/Android/API/display properties. Independent screenshot capture was also verified on both devices. Multi-device hardware acceptance passed.

### Phase 2 — Android Control Engine — PASSED
Implemented screenshot capture, coordinate tap, long press, swipe, allow-listed navigation/volume keys, constrained ASCII text entry, third-party app enumeration, launch and force-stop. Coordinate validation and action dispatch execute under a per-device lock and account for current display orientation. ADB subprocesses have bounded timeouts and drain stdout/stderr concurrently, including binary screenshots. Hardware acceptance on Huawei BAC-L21: tap, long-press and swipe were exercised through MCP; screenshot capture, app enumeration, HOME dispatch, Calculator launch and force-stop were also verified. Unicode text entry is explicitly rejected until a dedicated IME helper is installed/configured; no silent transliteration or corruption.

### Phase 3 — UI Intelligence — PASSED (semantic + agent-vision fallback)
Implemented UI Automator hierarchy capture, typed node parsing, exact text/resource-ID/content-description selectors, unique enabled/clickable semantic clicks, bounds validation, orientation-aware coordinate mapping, temporary-file cleanup, an 8 MiB XML input limit and a 20,000-node limit. Hardware semantic click was verified on Huawei by opening App drawer and Calculator, confirming the Calculator package and returning HOME. Screenshot is exposed through MCP for agent-side visual interpretation when semantic hierarchy is insufficient. OCR is not bundled; agents must have image capability for visual fallback. Raw UI text is not returned by summary tools.

### Phase 4 — Automation Engine — PASSED (core workflow runtime)
Implemented sequential workflows with 1–50 steps, preflight validation of all steps before the first device action, bounded UI-text waits/polling, semantic click, navigation, app launch/stop, bounded delay, per-step timing, cancellation checks, and an MCP cancellation request. ADB commands have a 15-second timeout. No automatic retry is performed for potentially non-idempotent actions. Workflow step execution has bounded deadlines and the controller, inspector and automation engine share the same per-device operation lock manager.

### Phase 5 — MCP Server — PASSED (local stdio transport)
Implemented MCP JSON-RPC stdio server with 14 tools: device discovery, screenshot, tap, long press, swipe, constrained text entry, third-party app listing, UI summary, semantic click, key dispatch, app launch/stop, workflow execution and workflow cancellation. Tool errors use isError=true. Server identity is android-control-bridge 0.1.0 and tools capability is explicitly advertised. Input limits, screenshot response cap, shared per-device locks, and workflow preflight validation are implemented. Protocol initialize/tools/list, live device discovery, UI summary, screenshot, touch actions, workflow delay and HOME dispatch were verified against Huawei BAC-L21. Hermes stdio transport and all tool discovery were tested. Setup documentation is provided in English and Persian. Network Streamable HTTP and remote authentication are intentionally outside this phase's local-stdio acceptance scope and remain future work.

### Phase 6 — Agent Integration — PARTIALLY COMPLETE (model authentication required)
ACB is registered in Hermes as a local stdio MCP server. Hermes successfully connects and discovers all 14 tools; hermes mcp test passes. Direct MCP tool calls were verified against physical Huawei hardware, including device discovery, screenshot, touch gestures and workflows. A full model-driven Hermes request could not be completed: the selected custom:hermes provider points to http://127.0.0.1:31415/v1, but no process is listening on that port and Hermes reports APIConnectionError. Nous Portal refresh token is invalid; no OpenAI/OpenRouter/Anthropic/Gemini API credentials or Codex OAuth are configured. Do not modify or create user credentials. The user must start/configure the intended local provider or sign in with a supported provider to finish model-driven acceptance. The ChatGPT route also remains unimplemented pending a supported secure connector path.

### Phase 7 — Reliability, Security & Multi-Device — IN PROGRESS
Implemented JSONL audit events for device-scoped ADB operations. Records contain a truncated SHA-256 device reference, operation category, timestamp and outcome only; raw serials, typed text, screenshots, UI contents, package names and raw ADB arguments are excluded. Default path is data/audit.jsonl; ACB_AUDIT_LOG overrides it. Logs rotate at approximately 5 MiB and are created with Unix mode 0600. ACB_ALLOWED_DEVICES optionally restricts ADB actions to an explicit comma-separated serial allowlist. Audit write failures warn on stderr but do not block device operations, so logs are operational telemetry rather than tamper-proof compliance records. Force-stop is restricted to third-party user-installed packages. Unit tests cover same-device serialization, cross-device concurrency, mid-workflow cancellation, exact device allowlist matching and audit privacy. A concurrent MCP cancellation acceptance test passed. Remaining: a user-confirmation/approval mechanism for consequential UI actions, simultaneous physical two-device acceptance (Samsung must be reconnected), landscape hardware acceptance, and remote authentication if network transport is added. Local stdio remains restricted to trusted MCP clients.
Authentication for networked use, least-privilege policies, approval gates, audit logs, device locks, compatibility tests and recovery.

## Engineering rules
- Validate each phase before marking it complete.
- Keep host-side code and device-side changes separate and documented.
- Never silently perform destructive, financial, messaging or account-security actions.
- Prefer official Android interfaces and document API/OEM compatibility.
- Do not commit secrets, device identifiers, personal data, screenshots or sensitive logs.
