# Release checklist

## Private candidate

- [x] Existing stable 0.36.19 source and prior portable package retained separately.
- [x] Standalone portable smoke tests and display names verified.
- [x] Historical development notes excluded from candidate; runtime source and test coverage preserved.
- [x] Copy the original, validated modern/Cargo.lock into the candidate without changing it.
- [x] Compare root Cargo.lock with the validated portable-source checkpoint.
- [x] Record validated Rust 1.100.1 x64 MSVC toolchain.
- [x] Build cleanly from the repository candidate on Windows.
- [x] GPL-3.0-only selected; recovered notices for all 15 known default-graph gaps verified.
- [x] Maintainer and project copyright attribution: sprit007.
- [ ] Confirm rights/provenance and remaining distribution requirements.
- [ ] Add a current, privacy-reviewed application screenshot.
- [x] Run both locked Cargo test suites and package script from the Windows candidate.
- [ ] Verify the final public-version portable build with a short standalone smoke test.
- [x] Review the initial Git tracked file list for private material and required files.
- [ ] Recheck the tracked files and release artifacts for the final public version.
- [x] Create private GitHub repository.
- [x] Initial Windows CI run passed (commit d9caca9, 22m 29s).
- [ ] Verify the updated workflow and matching source archive.
- [ ] Review output ZIP and licenses; verify release version and documentation.
- [ ] Approve public publication and first version tag/release.
- [ ] Publish portable ZIP with SHA256 and equivalent free access to matching Corresponding Source; no installer.

The existing portable build is a stable private checkpoint. Do not delete it or rename its executables. A later public version bump must update native window identity, icon resources, portable package validation and version metadata together.
