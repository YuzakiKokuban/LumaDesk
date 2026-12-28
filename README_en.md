<img src="assets/LumaDesk.png" width="96" alt="LumaDesk logo">

# LumaDesk · 机耀处

[![Build](https://github.com/YuzakiKokuban/LumaDesk/actions/workflows/ci.yml/badge.svg)](https://github.com/YuzakiKokuban/LumaDesk/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MPL--2.0-blue)](LICENSE)

A Windows control center for Mechrevo laptops, built with WinUI 3 and a Rust hardware backend. It supports the **Yaoshi 15 Air (EC project 0x1A)** and a subset of features on the **Yilong 15 Pro (GM5HG0A, EC project 0x19)**.

The Yilong 15 Pro supports three performance profiles, temperature and fan speed readings, and single-zone keyboard lighting. Fan boost is read-only. The tested firmware lacks the interfaces required for charging limits and GPU switching.

[中文](README.md)

## Features

- **Performance and cooling**: Office, Balanced and Beast profiles, fan boost, CPU/GPU/fan monitoring, and five-minute trends while the window is visible.
- **Keyboard backlight**: on/off control, four brightness levels, eight solid color presets and custom hexadecimal colors.
- **Power management**: 60%, 80% and 100% charging limits, Windows power modes and power plans, and configurable AC and battery rules for performance profiles and internal display refresh rates.
- **GPU modes**: hybrid, discrete and integrated output settings, applied after a restart.
- **Desktop integration**: system tray with quick controls, elevated startup, Windows key lock, and hotkey and system status OSD.
- **Display settings**: supported refresh rates and built-in screen brightness, confirmed by readback after applying.
- **Diagnostics and backups**: export version, notification health, recent logs and settings; preview and restore current or legacy backups with an automatic backup before restoration.
- **OEM software management**: control center takeover and restoration.

See [feature support](docs/FEATURES.md) and [verification records](docs/VALIDATION.md) for hardware coverage. GPU switching across a restart, visible backlight behavior and charging cutoff remain unverified.

## Getting started

Requires Windows 11 x64, .NET 10, Windows App SDK Runtime 2.7.2, and UWACPIDriver installed with the OEM control center. See [runtime dependencies](docs/RUNTIMES.md).

1. Download the installer from [Releases](https://github.com/YuzakiKokuban/LumaDesk/releases), or extract the portable ZIP to a permanent directory.
2. Run `LumaDesk.exe` and accept the administrator prompt.
3. LumaDesk takes over the OEM control center on first launch. Use the restore option in System settings to switch back.

Closing or minimizing the window keeps the application in the tray. Double-click the tray icon to reopen it, or right-click to exit. Configuration and logs are stored in `%APPDATA%\JiYaoChu`.

## Development and documentation

- [Build and release](docs/BUILD.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Hardware protocol analysis](reverse/native/REPORT.md)

## License

This project is licensed under the [Mozilla Public License 2.0](LICENSE).
