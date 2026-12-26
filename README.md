<p align="center"><img src="assets/pegasus-control-master.png" width="112" alt="Pegasus Control logo"></p>
<h1 align="center">Pegasus Control</h1>

An independent, lightweight Windows configuration utility for the **Kreo Pegasus** mouse, built with Rust and Slint.

> Private release candidate (0.36.19). Licensed under GPLv3; public distribution is pending final release validation and corresponding-source review. This is not an official Kreo product.

## Features

- Performance: 125, 250, 500 and 1000 Hz polling rates, lift-off distance, scroll speed, motion sync and sleep settings.
- DPI: editable supported DPI stages and reported active stage when available.
- Lighting: bottom-strip effects, effect-dependent brightness and speed, live local preview.
- Buttons: side-button and DPI-button assignments, keyboard capture, repeat and macro assignments.
- Macros: event editing, keyboard/mouse recording, validation, import and export.
- Profiles: named local configurations, duplication, import/export and restoration.
- Battery: estimated wireless percentage and connection information; Bluetooth battery reporting when available.
- Background operation: optional lightweight native notification-area process with battery tooltip and restore support.

## Download and run

Once a public release is approved, download the Windows x64 portable ZIP from the repository's Releases page. Extract the entire archive to a writable folder and run `pegasus-control-modern.exe`. Keep `pegasus-control-tray.exe` beside it with its original name. There is no installer and no Rust toolchain is needed at runtime.

Enable **Run in background** on Performance to close to the notification area with X; regular minimize still uses the taskbar. To quit completely, use the tray menu.

## Compatibility and limits

| Connection | Support |
| --- | --- |
| 2.4 GHz wireless | Configuration and telemetry on tested hardware |
| USB wired | Supported captured configuration operations; no reliable wired battery percentage assumed |
| Bluetooth | Connection and battery monitoring only; no configuration writes |

Tested on Windows 11 x64 with a Kreo Pegasus. Other models and firmware variations are not validated. In USB mode, lights-off-while-moving did not operate even with the official utility in the owner's test.

The editor stores local profiles rather than reading a complete configuration from the device. Apply changes only for the selected configuration group you intend to write. A failed or interrupted write may leave some hardware settings applied; inspect the error rather than retrying blindly.

## Resource usage

Owner measurements on one Windows 11 system, 15 seconds idle (Stage 0.36.19; software renderer):

| Mode | Working set | Private commit | CPU |
| --- | ---: | ---: | ---: |
| Visible GUI | 38.78 MiB | 19.30 MiB | 0.01% |
| Native background | 9.71 MiB | 1.65 MiB | 0.00% |

These are observed samples, not hardware-independent guarantees.

## Build and test

Use Windows x64 with Rust 1.100.1 (MSVC) and Visual Studio C++ Build Tools. Run from the repository root in PowerShell. Both Cargo lockfiles must be present. The exact modern lockfile from the validated Windows build is included.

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

Pegasus Control project-authored source code is licensed under [GNU GPL version 3 only](LICENSE) (GPL-3.0-only). Slint is used under its GPLv3 option. Third-party components retain their own compatible terms and notices, including [Lucide/Feather](modern/ui/icons/LICENSE). See [copyright and notices](COPYRIGHT.md) and [corresponding-source release policy](docs/SOURCE-DISTRIBUTION.md). The candidate has not yet been published.
