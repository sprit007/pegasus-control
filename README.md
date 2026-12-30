<p align="center"><img src="assets/pegasus-control-master.png" width="112" alt="Pegasus Control logo"></p>
<h1 align="center">Pegasus Control</h1>

Pegasus Control is an independent, open-source Windows utility for the **Kreo Pegasus Wireless** mouse, developed through reverse engineering of its device communication protocol. It provides an alternative to the official Kreo software, with a lightweight interface written in Rust using Slint.

Pegasus Control is not affiliated with Kreo.

![Pegasus Control v1.0.0 — Performance page](docs/screenshots/performance.webp)

## Reverse engineering

Pegasus Control was developed by analysing USB communication between the official software and the mouse, identifying device commands, and validating their behaviour through extensive hardware testing.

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

Download the Windows x64 portable ZIP from [Releases](https://github.com/sprit007/pegasus-control/releases). Extract the entire archive to a writable folder and run `pegasus-control-modern.exe`. Keep `pegasus-control-tray.exe` beside it with its original name. There is no installer and no Rust toolchain is needed at runtime. The executables are not code-signed.

Enable **Run in background** on Performance to close to the notification area with X; regular minimize still uses the taskbar. To quit completely, use the tray menu.

## Compatibility and limits

| Connection | Support |
| --- | --- |
| 2.4 GHz wireless | Change settings and view device information |
| USB cable (Wireless model) | Change supported settings; wired battery percentage is not available |
| Bluetooth | View connection and battery information when available; settings cannot be changed |

Tested on Windows 11 x64 with a Kreo Pegasus Wireless. The separate Kreo Pegasus Wired model is not officially supported or tested. Other Windows versions, mouse models and firmware variations have not been validated. During USB testing, the lights-off-while-moving feature did not work in either Pegasus Control or the official Kreo software.

Settings shown in the app come from saved profiles, not a complete readout of the mouse. **Apply changes** affects the settings group you are editing. If an apply fails, some settings may already have changed on the mouse. Check the error before trying again.

## Resource usage

Memory and CPU usage were measured on one Windows 11 x64 system over a 15-second idle period (development version 0.36.19, using the same software renderer as version 1.0.0):

| Mode | Working set | Private commit | CPU |
| --- | ---: | ---: | ---: |
| App window open | 38.78 MiB | 19.30 MiB | 0.01% |
| System tray only | 9.71 MiB | 1.65 MiB | 0.00% |

Working set is the memory currently in RAM; private commit is committed memory that is private to the process. Actual usage may vary depending on your system.

## Security and verification

The Windows x64 executables in v1.0.0 were scanned on VirusTotal on 27 December 2026.

| Executable | Detections | Report |
| --- | ---: | --- |
| Main application | 0/69 | [VirusTotal](https://www.virustotal.com/gui/file/0245a0b338212237d48248e30b7c9f70be6fe7de56bf0de7f0f6b0cb76c81785) |
| Background tray | 0/70 | [VirusTotal](https://www.virustotal.com/gui/file/36fd6152bdb745fc993e1c8d9136c40e196980503e562f9a8abd455bb305a77d) |

The files matched the release SHA-256 checksums. The security review also included Rust dependency checks, source review, Windows Process Monitor testing and a privacy review.

For verification, compare the downloaded files with the SHA-256 checksums provided in the release. The executables are currently unsigned.

See the [security review](docs/SECURITY-AUDIT.md) for findings and limitations, and the [security policy](SECURITY.md) for reporting vulnerabilities.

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

Pegasus Control is licensed under [GNU GPL version 3 only](LICENSE) (GPL-3.0-only). Slint is used under its GPLv3 option. Third-party components retain their own licenses and notices, including [Lucide/Feather](modern/ui/icons/LICENSE) and the Inter font (SIL Open Font License 1.1). See [copyright and notices](COPYRIGHT.md) and [corresponding-source release policy](docs/SOURCE-DISTRIBUTION.md). Matching source archives and checksums are provided alongside the portable packages on the [release page](https://github.com/sprit007/pegasus-control/releases).
