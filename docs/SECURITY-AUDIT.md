# Security review — v1.0.0

Review date: 27 December 2026. Scope: the Windows x64 portable release, built from commit `e168e426361679fefbf5b86f4eb905ab135db3c2`. This is a project security review, not an independent certification or a guarantee of safety.

## Release integrity and malware scans

The two executables in the release package were hashed locally and matched the SHA-256 identifiers in the VirusTotal reports.

| File | SHA-256 | VirusTotal detections |
| --- | --- | --- |
| `pegasus-control-modern.exe` | `0245a0b338212237d48248e30b7c9f70be6fe7de56bf0de7f0f6b0cb76c81785` | [0/69](https://www.virustotal.com/gui/file/0245a0b338212237d48248e30b7c9f70be6fe7de56bf0de7f0f6b0cb76c81785) |
| `pegasus-control-tray.exe` | `36fd6152bdb745fc993e1c8d9136c40e196980503e562f9a8abd455bb305a77d` | [0/70](https://www.virustotal.com/gui/file/36fd6152bdb745fc993e1c8d9136c40e196980503e562f9a8abd455bb305a77d) |

The antivirus reports showed no malicious detections at review time. Some engines did not process the Windows executable format, and the main application report also showed one engine failure. These are point-in-time results, not a guarantee that every engine successfully scanned the file.

### Behavioral analysis

The available [main application](https://www.virustotal.com/gui/file/0245a0b338212237d48248e30b7c9f70be6fe7de56bf0de7f0f6b0cb76c81785/behavior) and [tray](https://www.virustotal.com/gui/file/36fd6152bdb745fc993e1c8d9136c40e196980503e562f9a8abd455bb305a77d/behavior) behavior reports showed no network communication or dropped files in their activity summaries at review time. Some sandbox analyses were still pending.

The tray CAPA report contained informational matches, including command-line argument handling, shared modules, file discovery and encoding patterns. The command-line match was for accepting arguments; it does not establish that a shell was launched. Base64 encoding is present in the Bluetooth helper code. A separate heuristic match for an RC4-like loop, and the generic debugger/obfuscation tags, have not been conclusively attributed to individual source routines. These are capability indicators, not malware detections.

The GUI CAPE report listed Windows system processes, services, registry reads and file opens outside the application directory. Its grouped summary does not establish that Pegasus Control directly initiated those actions. The report also listed a Pegasus Control mutex consistent with single-instance coordination. The local process trace below provides separate evidence from a real-device session; it does not explain every sandbox event.

No claim is made that every behavioral flag is a false positive or that all sandbox analysis is complete.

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

This capture is limited to the tested session. Bluetooth helper execution was reviewed in source but was not covered by that runtime capture. A standalone local antivirus scan was not performed.

## Privacy and distribution

The reviewed tracked source, release materials and commit identity were checked for unintended personal information. The public project uses the maintainer's GitHub username. Raw runtime logs, personal profiles and device captures are not part of this report; such files may contain local paths or device identifiers and should not be shared without review.

The release executables are not digitally signed. Obtain the original portable ZIP and SHA-256 checksums from the [release page](https://github.com/sprit007/pegasus-control/releases/tag/v1.0.0). To verify individual executables after extraction, use PowerShell in the extracted folder:

```powershell
Get-FileHash .\pegasus-control-modern.exe -Algorithm SHA256
Get-FileHash .\pegasus-control-tray.exe -Algorithm SHA256
```

Compare the results to the table above or the included checksum file. A checksum verifies matching bytes, not publisher identity or absence of vulnerabilities.

For security concerns, see [SECURITY.md](../SECURITY.md).
