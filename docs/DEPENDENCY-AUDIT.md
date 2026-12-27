# Initial dependency audit — 0.36.19

Input: the validated lockfile and initial notice inventory from the Windows portable package.

- Rust: 1.100.1, x86_64-pc-windows-msvc
- Modern lockfile package records: 644 (including optional/platform-specific dependencies and local crates)
- Conservative Windows inventory: 364 distinct package records
- Initial collector flagged 34 packages without recognized root notices.
- SHA-256 of unmodified modern/Cargo.lock: `fd0e9f93241d54825ac6cc5254123f0e85cc6773fd17c00161165e69a4aef949`

This is a preliminary review, not a legal compliance determination or a runtime dependency count. The package manifest expression alone does not prove that all needed notices are included. The updated collector also searches actual nested license directories; rerun it and review residual gaps. The active Windows feature graphs distinguish the selected build from optional Cargo packages.

## Manifest license expressions

| Expression | Count |
|---|---:|
| MIT OR Apache-2.0 | 176 |
| MIT | 59 |
| Apache-2.0 OR MIT | 29 |
| Unicode-3.0 | 22 |
| MIT/Apache-2.0 | 11 |
| GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 | 11 |
| Apache-2.0 | 10 |
| BSD-3-Clause | 7 |
| MIT OR Apache-2.0 OR Zlib | 6 |
| BSD-2-Clause | 4 |
| Unlicense OR MIT | 3 |
| Zlib OR Apache-2.0 OR MIT | 3 |
| Apache-2.0/MIT | 3 |
| Zlib | 3 |
| BSL-1.0 | 2 |
| MIT OR Zlib OR Apache-2.0 | 2 |
| BSD-3-Clause OR Apache-2.0 | 2 |
| BSD-3-Clause OR MIT OR Apache-2.0 | 2 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | 2 |
| BSD-2-Clause OR Apache-2.0 OR MIT | 2 |
| 0BSD OR MIT OR Apache-2.0 | 1 |
| MIT / Apache-2.0 | 1 |
| Apache-2.0 AND MIT | 1 |
| CC0-1.0 OR Apache-2.0 | 1 |
| ISC | 1 |

## Initial missing-root-notice list (requires recheck)

| Package | Declared expression |
|---|---|
| accesskit-0.22.0 | MIT OR Apache-2.0 |
| accesskit_consumer-0.32.0 | MIT OR Apache-2.0 |
| accesskit_windows-0.30.0 | MIT OR Apache-2.0 |
| accesskit_winit-0.30.0 | Apache-2.0 |
| clipboard-win-5.5.1 | BSL-1.0 |
| const-field-offset-0.2.1 | MIT OR Apache-2.0 |
| const-field-offset-macro-0.2.1 | MIT OR Apache-2.0 |
| gl_generator-0.14.0 | Apache-2.0 |
| harfrust-0.5.2 | MIT |
| i-slint-backend-selector-1.16.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| i-slint-backend-winit-1.16.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| i-slint-common-1.16.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| i-slint-compiler-1.16.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| i-slint-core-1.16.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| i-slint-core-macros-1.16.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| i-slint-renderer-skia-1.16.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| i-slint-renderer-software-1.16.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| integer-sqrt-0.1.5 | Apache-2.0/MIT |
| khronos_api-3.1.0 | Apache-2.0 |
| lyon_algorithms-1.0.22 | MIT OR Apache-2.0 |
| lyon_extra-1.1.0 | MIT OR Apache-2.0 |
| lyon_geom-1.0.20 | MIT OR Apache-2.0 |
| lyon_path-1.0.19 | MIT OR Apache-2.0 |
| profiling-1.0.18 | MIT OR Apache-2.0 |
| profiling-procmacros-1.0.18 | MIT OR Apache-2.0 |
| rspolib-0.1.2 | MIT |
| skia-bindings-0.90.0 | MIT |
| skia-safe-0.90.0 | MIT |
| slint-1.16.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| slint-build-1.16.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| slint-macros-1.16.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| taffy-0.9.2 | MIT |
| vtable-0.4.0 | MIT OR Apache-2.0 |
| vtable-macro-0.4.0 | MIT OR Apache-2.0 |

The 11 Slint packages in the initial inventory declare the alternative GPL-3.0-only, Royalty-free 2.0 and Software 3.0 licensing routes. This initial audit predates the decision to adopt GPL-3.0-only. See [the follow-up audit](DEPENDENCY-AUDIT-FOLLOWUP.md) for the subsequent notice recovery and current review status.
