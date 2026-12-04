# Phase 0 — Environment & Device Audit

**Status:** Passed. Optional development/runtime dependencies have not yet been installed.

## Host
- Machine: TradingMachine
- OS: Ubuntu 26.04.1 LTS (x86_64)
- Kernel: Linux 7.0.0-44-generic
- Python: 3.12.11
- ADB: 1.0.41 (`/usr/bin/adb`)
- scrcpy: not installed (optional viewing/debugging tool)
- Appium CLI: not installed (to be evaluated before UI automation implementation)

## Test device
- ADB serial: `GUYDU17929023668`
- Manufacturer: HUAWEI
- Model: `BAC-L21`
- Device codename: `HWBAC`
- Android release: 8.0.0
- Android API level: 26
- EMUI: 8.0.0
- Display: 1080 × 1920, 480 dpi
- Battery at audit: 75%
- Connection: USB; ADB state `device`

## Capability probes
- ADB shell/property access: successful
- Screenshot capture: successful; PNG 1080 × 1920
- UI hierarchy dump: successful using `adb shell uiautomator dump`
- Parsed hierarchy: 70 nodes across 10 distinct Android view classes
- Temporary hierarchy XML was removed from the device after inspection.

## Host Python package availability
- Installed: Pillow
- Not installed: MCP SDK, FastAPI, PyYAML, pytest, Appium Python client, lxml
- No packages were installed or system settings changed during this audit.

## Engineering implications
1. The test device supports basic ADB control and UI hierarchy extraction.
2. Android 8 / API 26 is the minimum compatibility baseline demonstrated so far; newer Android versions and other OEMs still require testing.
3. `uiautomator dump` is available and works on this device. Appium UiAutomator2 remains a candidate for richer semantic interaction and must be version-checked before installation.
4. scrcpy is optional and can be installed later if live screen mirroring is needed.
5. Use an isolated Python virtual environment for project dependencies; do not install project packages globally.

Machine-readable results: `../data/device-audit.json`.
