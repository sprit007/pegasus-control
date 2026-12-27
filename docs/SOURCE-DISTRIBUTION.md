# Corresponding Source distribution plan (GPLv3)

Pegasus Control uses GPL-3.0-only for its project-authored source and the GPLv3 licensing option for Slint.
The two executable portable ZIP remains separate from any source archive.
Do not make a binary release public until its complete matching Corresponding
Source is available with equivalent access at no additional charge.

For GitHub Releases, publish clear source directions alongside each binary:
- Exact project revision/tag, full project source, all build/package scripts,
  both Cargo.lock files, pinned Rust toolchain and required build configuration.
- Exact sources needed to build the distributed configuration, including
  applicable locked crate dependency sources and their preserved notices.
- Any patches or source changes applied to dependencies.
- A matching source archive or clearly identified equivalent source locations
  with availability maintained for as long as required. Cargo lockfiles alone
  do not substitute for supplying source availability.
- Source and binary checksums and build instructions.

A separate review is necessary if optional GPU configurations are released,
or if a broad all-features vendored archive includes additional dependencies.
Do not include unreviewed vendor binaries, private profiles or device captures
in source packages. The normal production renderer is the default software
renderer, and the selected build does not use the optional four GPU packages
with unresolved notice gaps.

GPLv3 section 6(d) permits offering binary and corresponding source access via
a download server with clear source directions. The distributor is responsible
for the source remaining available:
https://opensource.org/license/gpl-3.0

This document is a release checklist, not a determination that the final
distribution already satisfies every requirement. Public release remains gated
on completing the source availability review and checking the exact artifacts.

## Release tooling

`tools/package-corresponding-source.ps1` creates a source candidate from a
clean committed Git revision, with the exact enabled normal/build registry
source archives selected for Windows x64, checked against both lockfiles.
The manually triggered Portable build workflow builds its portable ZIP and matching source archive
from the same commit. It accepts private candidates or a version tag in a public repository. A human review of completeness and all applicable
distribution terms is still required. Optional configurations are excluded
from the source-archive selection and require a separate review if shipped.
