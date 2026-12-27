# Release checklist

## Development verification (0.36.19)

- [x] Existing stable 0.36.19 source and prior portable package retained separately.
- [x] Standalone portable smoke tests and display names verified.
- [x] Historical development notes excluded from candidate; runtime source and test coverage preserved.
- [x] Copy the original, validated modern/Cargo.lock into the candidate without changing it.
- [x] Compare root Cargo.lock with the validated portable-source checkpoint.
- [x] Record validated Rust 1.100.1 x64 MSVC toolchain.
- [x] Build cleanly from the repository candidate on Windows.
- [x] GPL-3.0-only selected; recovered notices for all 15 known default-graph gaps verified.
- [x] Maintainer and project copyright attribution: sprit007.
- [x] Run both locked Cargo test suites and package script from the Windows candidate.
- [x] Review the initial Git tracked file list for private material and required files.
- [x] Create private GitHub repository.
- [x] Initial Windows CI run passed (commit d9caca9, 22m 29s).
- [x] Updated Windows CI passed (commit f768c48, 15m 48s).
- [x] Portable candidate passed (5m 42s); outer and inner ZIPs, 206 project files, 318 crate sources and 30 original recovered notices verified.
- [x] Reviewed nested notices and identified missing HIDAPI, Inter and other secondary notices for inclusion in 1.0.0.

## First public release (1.0.0)

- [x] Update version labels, both Cargo package versions and Windows version resources.
- [x] Add the original Inter OFL notice and enable recursive notice collection.
- [x] Update the artifact uploader to Node.js 24-compatible v6.
- [ ] Confirm rights/provenance and remaining distribution requirements.
- [x] Windows CI passed (commit e168e4263616, 5m 7s); portable build passed without annotations warnings.
- [ ] Verify the final portable build with a short standalone smoke test.
- [x] Add a current, privacy-reviewed application screenshot.
- [x] Recheck the release commit and generated artifacts: 207 project files, 318 crate archives, 582 original notices and 31 supplementary notices verified.
- [x] Review output ZIPs, version metadata, source directions and notice files.
- [ ] Approve public publication and first version tag/release.
- [ ] Publish portable ZIP with SHA256 and equivalent free access to matching Corresponding Source; no installer.

The existing portable build is a stable private checkpoint. Do not delete it or rename its executables. Future version bumps must update native window identity, icon resources, portable package validation and version metadata together.
