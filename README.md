<p align="center"><img src="assets/pegasus-control-master.png" width="112" alt="Pegasus Control logo"></p>
<h1 align="center">Pegasus Control</h1>

I built Pegasus Control as an independent, lightweight Windows utility for the **Kreo Pegasus** mouse. It is written in Rust using Slint for the interface.

> Version 0.36.19 is a private test build. The public release is being prepared. Pegasus Control is not affiliated with Kreo.

## Features

- Performance: 125, 250, 500 and 1000 Hz polling rates, lift-off distance, scroll speed, motion sync and sleep settings.
- DPI: customize DPI stages and see the active stage when the mouse reports it.
- Lighting: customize bottom-strip effects, brightness and speed where supported, with a live preview.
- Buttons: side-button and DPI-button assignments, keyboard capture, repeat and macro assignments.
- Macros: event editing, keyboard/mouse recording, validation, import and export.
- Profiles: named local configurations, duplication, import/export and restoration.
- Battery: estimated wireless percentage and connection information; Bluetooth battery reporting when available.
- Background mode: see the battery level from the system tray and reopen the app when needed, without keeping the full window running.

## Download and run

Once a public release is approved, download the Windows x64 portable ZIP from the repository's Releases page. Extract the entire archive to a writable folder and run `pegasus-control-modern.exe`. Keep `pegasus-control-tray.exe` beside it with its original name. There is no installer and no Rust toolchain is needed at runtime. The executables are not code-signed.

Enable **Run in background** on Performance to close to the notification area with X; regular minimize still uses the taskbar. To quit completely, use the tray menu.

## Compatibility and limits

| Connection | Support |
| --- | --- |
| 2.4 GHz wireless | Change settings and view device information |
| USB wired | Change supported settings; wired battery percentage is not available |
| Bluetooth | View connection and battery information when available; settings cannot be changed |

Tested on Windows 11 x64 with a Kreo Pegasus. Other Windows versions, mouse models and firmware variations have not been validated. In my USB tests, lights off while moving did not work in either Pegasus Control or the official Kreo software.

Settings shown in the app come from saved profiles, not a complete readout of the mouse. Apply changes affects the settings group you are editing. If an apply fails, some settings may already have changed on the mouse. Check the error before trying again.

## Resource usage

I measured memory and CPU usage on my Windows 11 x64 PC with the app idle for 15 seconds (version 0.36.19, software renderer):

| Mode | Working set | Private commit | CPU |
| --- | ---: | ---: | ---: |
| App window open | 38.78 MiB | 19.30 MiB | 0.01% |
| System tray only | 9.71 MiB | 1.65 MiB | 0.00% |

Working set is the memory currently in RAM; private commit is memory reserved specifically for the process. Actual usage may vary depending on your system.

## Build and test

Use Windows x64 with Rust 1.100.1 (MSVC) and Visual Studio C++ Build Tools. Run from the repository root in PowerShell. Both Cargo lockfiles must be present. The included lockfiles keep dependency versions consistent with the tested build.

```powershell
cargo test --locked
```

```powershell
cargo test --locked --manifest-path .\modern\Cargo.toml
```

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File ".\tools\package-portable.ps1"
```

The packaging script builds both production executables using the default low-memory software renderer and creates a fresh ZIP in `dist/`. It doesn't include personal profiles or logs.

## Development

See [architecture](docs/ARCHITECTURE.md), [contributing](CONTRIBUTING.md), [release checklist](docs/RELEASE-CHECKLIST.md), and [changelog](CHANGELOG.md).

## License

Project copyright (c) 2026 sprit007.

Pegasus Control is licensed under [GNU GPL version 3 only](LICENSE) (GPL-3.0-only). Slint is used under its GPLv3 option. Third-party components retain their own licenses and notices, including [Lucide/Feather](modern/ui/icons/LICENSE). See [copyright and notices](COPYRIGHT.md) and [corresponding-source release policy](docs/SOURCE-DISTRIBUTION.md). The candidate has not yet been published.
