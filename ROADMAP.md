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

### Phase 2 — Android Control Engine — IN PROGRESS
Implemented typed Rust APIs for screenshot, tap, long press, swipe, navigation keys, constrained ASCII text input, third-party app listing, launch and force-stop, plus structured action results and coordinate/package/text validation. Screenshot capture was verified on both physical devices. ADB subprocess pipe handling was corrected for large binary screenshots. Per-device operation locks serialize actions on the same phone while allowing independent operations across phones; coordinate validation and touch dispatch now execute under the same lock to eliminate a validation/action race. Hardware-verified on Huawei BAC-L21: user-app enumeration and HOME key dispatch succeeded; screenshot capture remains verified on both previously connected physical devices. Tap/swipe/long-press still need targeted hardware verification; launch and force-stop were subsequently verified through the MCP server on Huawei BAC-L21. Unicode text input requires a dedicated IME/helper and is intentionally rejected rather than corrupted.

### Phase 3 — UI Intelligence — IN PROGRESS
Implemented UI Automator hierarchy capture over ADB, temporary remote XML cleanup (including cleanup attempts after dump/read failures), XML parsing with `roxmltree`, typed semantic node attributes, bounds/center extraction, and exact-match selectors for text, resource ID, and content description. Added semantic click operations that require exactly one enabled/clickable match, valid non-empty bounds, and an on-screen center; hierarchy capture, resolution and tap are serialized together within the inspector. Hardware validation on Huawei BAC-L21 succeeded both on the lock/System UI surface (67 nodes) and on the unlocked launcher/home surface (33 nodes, 11 clickable, 2 scrollable; visible packages limited to launcher and Persian calendar). The CLI reports aggregate metadata only for hierarchy summaries; raw hierarchy text is treated as sensitive. Semantic click was hardware-verified on Huawei: clicked the launcher App drawer by unique text, then clicked Calculator by unique text, confirmed the resulting hierarchy package was `com.android.calculator2`, and returned HOME to the launcher. Remaining: selector wait semantics, rotation/display mapping, robust XML limits, and screenshot-vision fallback. The MCP server constructs the controller and inspector with one shared per-device lock manager.

### Phase 4 — Automation Engine — IN PROGRESS
Added a Rust workflow model and sequential automation engine with semantic click, bounded UI-text wait/poll, key dispatch, app launch/stop, and cancellable delay steps. Execution returns per-step timing/results and checks cancellation between steps and during waits/delays. Wait/delay inputs are bounded. Actions are deliberately not automatically retried because taps and app lifecycle operations may not be idempotent; retry policies require explicit semantics and verification. Hardware smoke test on Huawei passed: HOME dispatch followed by a semantic wait for the launcher App drawer label. Remaining: workflow persistence, richer postcondition assertions, per-step execution deadlines that include ADB subprocess time, recovery policies, and audit events.

### Phase 5 — MCP Server — CORE IMPLEMENTATION COMPLETE; HARDENING REMAINS
Implemented an MCP stdio server using rmcp with six tools: device discovery, UI summary, semantic text click, navigation key, app launch and force-stop. MCP tool execution failures are returned with isError=true. Server identity is android-control-bridge 0.1.0. Protocol initialize, tools/list, live device discovery and UI summary were verified against Huawei BAC-L21. Hardware tests also launched and force-stopped Calculator; an invalid key returned an MCP tool error. Remaining: add formal MCP regression tests, tighten input bounds and error taxonomy, add setup documentation and test additional client integrations. Local stdio only; network transport and authentication are not implemented.

### Phase 6 — Agent Integration — IN PROGRESS
Hermes Agent is installed on the development host, ACB was registered as a local stdio MCP server, all six tools were enabled, and hermes mcp test verified connectivity and discovery. Full model-driven tool invocation remains to be validated. Next: test a new Hermes session using android_list_devices, then evaluate the supported secure ChatGPT tool-access route.

### Phase 7 — Reliability, Security & Multi-Device
Authentication for networked use, least-privilege policies, approval gates, audit logs, device locks, compatibility tests and recovery.

## Engineering rules
- Validate each phase before marking it complete.
- Keep host-side code and device-side changes separate and documented.
- Never silently perform destructive, financial, messaging or account-security actions.
- Prefer official Android interfaces and document API/OEM compatibility.
- Do not commit secrets, device identifiers, personal data, screenshots or sensitive logs.
