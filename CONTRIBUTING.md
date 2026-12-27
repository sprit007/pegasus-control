# Contributing

This repository is currently a private release candidate. Project-authored contributions must be licensed under GPL-3.0-only. Contribute only code and assets you have the right to license, and keep third-party notices intact.

Keep changes focused and describe the device/connection mode involved. Run both locked Cargo test suites on Windows. UI-only changes should not alter hardware protocol behavior. New device commands require clear evidence, offline regression tests and controlled tests on compatible hardware; do not include proprietary firmware, raw personal input captures, or vendor application files.

When reporting a bug, include the version, Windows version, connection mode, steps to reproduce and expected versus observed behavior. Remove usernames, local paths, personal macros, profile names and any unrelated HID input from screenshots or logs.

GitHub Actions runs both Windows test suites and builds the two release executables when code changes. Documentation-only edits to the README, changelog, contributing guide, developer Markdown pages or issue templates skip this build. Dependencies are cached to speed up later runs; portable packages are built separately on request. The first run after a cache change may still take a while.
