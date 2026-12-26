# Release checklist

## Private candidate

- [x] Existing stable 0.36.19 source and prior portable package retained separately.
- [x] Owner confirmed standalone portable smoke tests and display names.
- [x] Historical development notes excluded from candidate; runtime source and test coverage preserved.
- [x] Copy the original, validated modern/Cargo.lock into the candidate without changing it.
- [ ] Compare root Cargo.lock with the original Windows project.
- [x] Record validated Rust 1.100.1 x64 MSVC toolchain.
- [ ] Build cleanly from the repository candidate on Windows.
- [x] Owner selected GPLv3. Validated 15 recovered notice gaps for the default graph.
- [x] Owner selected public author credit: sprit007.
- [ ] Confirm rights/provenance and remaining distribution requirements.
- [ ] Add a current, privacy-reviewed application screenshot.
- [ ] Run both locked Cargo test suites, package script, and short standalone smoke test from candidate folder.
- [ ] Review Git's tracked file list for private material and verify all required files are tracked.
- [ ] Create private GitHub repository and verify Windows CI.
- [ ] Review output ZIP and licenses; verify release version and documentation.
- [ ] Owner approves public publication and first version tag/release.
- [ ] Publish portable ZIP with SHA256 and equivalent free access to matching Corresponding Source; no installer.

The existing portable build is a stable private checkpoint. Do not delete it or rename its executables. A later public version bump must update native window identity, icon resources, portable package validation and version metadata together.
