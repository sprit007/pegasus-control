# Security review — v1.0.0

Review date: 27 December 2026. Scope: the Windows x64 portable release, built from commit `e168e426361679fefbf5b86f4eb905ab135db3c2`. This is a project security review, not an independent certification or a guarantee of safety.

## Release integrity and malware scans

The two executables in the release package were hashed locally and matched the SHA-256 identifiers in the VirusTotal reports. The original portable ZIP used for the final runtime checks also matched the release SHA-256: `c46e471fcda3185b9d5fd7e3104025a186360ac93f28856838bbcab873007ee7`.

| File | SHA-256 | VirusTotal detections |
| --- | --- | --- |
| `pegasus-control-modern.exe` | `0245a0b338212237d48248e30b7c9f70be6fe7de56bf0de7f0f6b0cb76c81785` | [0/69](https://www.virustotal.com/gui/file/0245a0b338212237d48248e30b7c9f70be6fe7de56bf0de7f0f6b0cb76c81785) |
| `pegasus-control-tray.exe` | `36fd6152bdb745fc993e1c8d9136c40e196980503e562f9a8abd455bb305a77d` | [0/70](https://www.virustotal.com/gui/file/36fd6152bdb745fc993e1c8d9136c40e196980503e562f9a8abd455bb305a77d) |

The antivirus reports showed no malicious detections at review time. Some engines did not process the Windows executable format, and the main application report also showed one engine failure. These are point-in-time results, not a guarantee that every engine successfully scanned the file.

### Behavioral analysis

The [main application](https://www.virustotal.com/gui/file/0245a0b338212237d48248e30b7c9f70be6fe7de56bf0de7f0f6b0cb76c81785/behavior) and [tray](https://www.virustotal.com/gui/file/36fd6152bdb745fc993e1c8d9136c40e196980503e562f9a8abd455bb305a77d/behavior) behavior reports showed no sandbox malware detections, IDS or Sigma matches, or dropped files in their activity summaries. The Zenbox reports classified the main application as Non Malicious (1/100) and the tray as Non Malicious (0/100).

The grouped reports also contained MITRE ATT&CK technique matches (main: 7 medium, 21 low, 11 informational; tray: 1 medium, 11 low, 14 informational). These are behavioral or capability indicators and require context; they are not themselves proof of malicious actions.

- **Keyboard input:** The main application's credential-related matches (`T1003`, `T1552.001`) cited the application's use of `GetAsyncKeyState`, not a demonstrated credential dump or password-file read. The Windows API checks key state ([Microsoft documentation](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getasynckeystate)). Inspection of the corresponding Winit 0.30.13 dependency source showed that its Windows keyboard implementation queries key state when the window gains focus to synchronize input state; its default raw-input setting is focused-window input. The main executable imports keyboard-state and raw-input APIs. The first-party application has explicit macro capture functionality, but no direct `GetAsyncKeyState` call was found in the reviewed first-party source. The Winit implementation is a plausible explanation for the observed API call; the sandbox did not supply a call stack establishing that exact origin.
- **Process and memory indicators:** The reports included process-injection, privilege-escalation, debugger and memory-protection technique labels. Observed matches included exception-handler registration, PE TLS callbacks, guarded memory and operating-system process activity. No direct evidence of successful remote-process injection or privilege elevation was established by these matches. No direct use of `WriteProcessMemory`, `CreateRemoteThread`, `ReadProcessMemory` or `AdjustTokenPrivileges` was found in the reviewed first-party source or executable imports. These checks are not exhaustive.
- **Encoding and system discovery:** The tray CAPA report included command-line handling, shared modules, file discovery and encoding indicators. Base64 encoding is used for the fixed Bluetooth helper script. An RC4-like heuristic and generic obfuscation/debugger tags were not conclusively attributed to individual routines. The GUI CAPE report also listed Windows services, registry reads and file opens; the grouped report alone does not attribute every such operation to Pegasus Control.
- **Network:** Both later behavior summaries showed one UDP destination, `162.159.36.2:53`, in the Zenbox report, consistent with DNS traffic. The reports did not establish the originating process or DNS request contents. Domain and URL strings found in memory are not proof of network connections. No TCP or UDP event was recorded for the monitored Pegasus processes or PowerShell helpers in the local captures described below.

The sandbox results and source inspection are useful evidence, but individual heuristic matches and sandbox network traffic have not all been conclusively attributed. No claim is made that every behavioral flag is a false positive.

## Dependency security

The following commands were run against the release lockfiles:

```powershell
cargo audit --file .\Cargo.lock
cargo audit --file .\modern\Cargo.lock
cargo tree --locked --manifest-path .\modern\Cargo.toml --target x86_64-pc-windows-msvc --edges normal,build --invert zbus@5.19.0
```

- The core lockfile (10 crate dependencies) reported no known vulnerabilities.
- The GUI lockfile (644 crate dependencies) reported one medium-severity advisory in `zbus 5.19.0` ([RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724)), a D-Bus denial-of-service issue. The Windows x64 dependency-tree check returned no dependency path for that package. It was not part of the reviewed default Windows build. This finding does not establish that other target platforms are unaffected.
- The GUI audit also reported nine unmaintained-package warnings. Five were in the Windows build dependency inventory: `chrono`, `paste`, `pin-utils`, `rustybuzz` and `ttf-parser`. These warnings indicate maintenance risk, not a confirmed exploitable vulnerability in this release. The other four packages were outside the reviewed Windows build inventory.
- GitHub Dependabot vulnerability and malware dashboards each showed zero open alerts on the review date. These results do not override the RustSec findings above.
- The audit is limited to advisories present at the time of the scan. Future dependency updates and findings need continued review.

## Source and runtime review

The reviewed release uses local HID communication for supported mouse settings. The GUI and tray launch one another using paths derived from the application directory. Place the portable package in a trusted writable folder and keep the original executables together.

Macro capture is started explicitly and is scoped to the relevant application window. Bluetooth connection checking uses a fixed embedded Windows PowerShell helper with no user text interpolated into the command; the helper is invoked for Bluetooth mode, not general execution of user commands. It uses local Windows Bluetooth APIs and does not authorize configuration writes.

Source inspection included these code paths, local storage, protocol checks and child process creation. This is not exhaustive verification of all Rust dependencies, Windows APIs or potential vulnerabilities.

A Windows Process Monitor review of a wireless configuration session and GUI/tray handoff contained 1,563 distinct event entries for the two executables.

- The recorded process creation events were the GUI launching the tray and the tray reopening the GUI.
- No network events appeared in the supplied capture.
- Observed file writes and renames were for local preferences and an application diagnostic log.
- Registry queries and Windows Background Activity Moderator (BAM) entries were observed. The recorded successful `RegSetInfoKey` operations reported handle-tag information, not a change to a security policy.

### Final runtime checks of the original portable release

Following the wireless test, a fresh extraction of the checksum-verified release ZIP was tested. A second Process Monitor capture recorded 17,834 events across the main application and tray (two GUI instances and one tray instance).

- Six successful process creations were recorded: four Windows PowerShell helper launches, one GUI-to-tray handoff and one tray-to-GUI handoff.
- No TCP or UDP events were recorded for the two Pegasus executables.
- The first-party Bluetooth implementation invokes the system Windows PowerShell executable in non-interactive mode, without loading a user profile, using an encoded copy of the fixed local Bluetooth status script. The script is not constructed from arbitrary user input.

A separate capture of two PowerShell helper instances contained 27,894 displayed events. The submitted event summaries showed:

| Check | Observed result |
| --- | --- |
| TCP/UDP events | 0 |
| Child process creation | Two successful launches of Windows `conhost.exe` |
| Successful `RegCreateKey` | 470 existing-key opens; no new keys reported |
| Successful `RegSetInfoKey` | 118 handle-tag operations, all length 0 |
| Successful `RegSetValue` | Four writes to Windows BAM entries for PowerShell and the console host |
| Successful `WriteFile` | 96 writes to PowerShell's non-interactive startup-profile data file; four writes to temporary `__PSScriptPolicyTest_*` files |
| Successful `SetDispositionInformationEx` | Four operations on the same temporary policy-test files |

The recorded write targets are consistent with normal Windows and PowerShell runtime activity. Microsoft documents the temporary [PowerShell application-control policy test files](https://learn.microsoft.com/en-us/powershell/scripting/security/application-control?view=powershell-7.4). The disposition operations concern those temporary files, rather than other user files. No security-policy, credential-store, service-configuration or application-control changes were identified in the reported write targets.

These captures are limited to the selected processes, configured event classes, filters and tested sessions. The separate helper capture was filtered to PowerShell; Windows console host and other operating-system activity were not independently audited in that capture. The final two captures were reviewed from the supplied event summaries rather than complete raw traces. Process Monitor does not establish the provenance of every API call, including keyboard-state calls, or exclude network traffic mediated by other processes. A standalone local antivirus scan was not performed. No independent penetration test or certification is claimed.

## Privacy and distribution

The reviewed tracked source, release materials and commit identity were checked for unintended personal information. The project uses the maintainer's GitHub username. No unintended personal information was identified in the reviewed material; the checks are not a guarantee that every possible identifier has been eliminated. Raw runtime logs, personal profiles and device captures are not part of this report; such files may contain local paths or device identifiers and should not be shared without review.

The release executables are not digitally signed. Obtain the original portable ZIP and SHA-256 checksums from the [release page](https://github.com/sprit007/pegasus-control/releases/tag/v1.0.0). To verify individual executables after extraction, use PowerShell in the extracted folder:

```powershell
Get-FileHash .\pegasus-control-modern.exe -Algorithm SHA256
Get-FileHash .\pegasus-control-tray.exe -Algorithm SHA256
```

Compare the results to the table above or the included checksum file. A checksum verifies matching bytes, not publisher identity or absence of vulnerabilities.

For security concerns, see [SECURITY.md](../SECURITY.md).
