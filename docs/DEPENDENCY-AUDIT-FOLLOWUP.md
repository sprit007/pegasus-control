# Follow-up dependency notice audit — Stage 0.36.19

Source: the dependency audit archive generated from the validated Windows build. The ZIP integrity check passed. The active counts include normal and build dependencies, not only linked runtime components.

| Metric | Count |
|---|---:|
| Conservative Windows registry package inventory | 364 |
| Enabled normal/build registry packages | 318 |
| Missing recognized notices in initial audit | 34 |
| Missing after nested notice scan | 19 |
| Missing in enabled graph | 15 |
| Missing outside enabled graph | 4 |

The exact Slint 1.16.1 GPLv3, Royalty-free 2.0 and Software 3.0 license texts were present in this audit. Pegasus Control subsequently adopted GPL-3.0-only. No license conflicts were established merely by counting flags; missing texts require review.

## Enabled graph: initially missing recognized notice files (recovered below)

| Crate | Declared license |
|---|---|
| accesskit-0.22.0 | MIT OR Apache-2.0 |
| accesskit_consumer-0.32.0 | MIT OR Apache-2.0 |
| accesskit_windows-0.30.0 | MIT OR Apache-2.0 |
| accesskit_winit-0.30.0 | Apache-2.0 |
| clipboard-win-5.5.1 | BSL-1.0 |
| harfrust-0.5.2 | MIT |
| integer-sqrt-0.1.5 | Apache-2.0/MIT |
| lyon_algorithms-1.0.22 | MIT OR Apache-2.0 |
| lyon_extra-1.1.0 | MIT OR Apache-2.0 |
| lyon_geom-1.0.20 | MIT OR Apache-2.0 |
| lyon_path-1.0.19 | MIT OR Apache-2.0 |
| profiling-1.0.18 | MIT OR Apache-2.0 |
| profiling-procmacros-1.0.18 | MIT OR Apache-2.0 |
| rspolib-0.1.2 | MIT |
| taffy-0.9.2 | MIT |

## Outside the enabled default graph

| Crate | Declared license |
|---|---|
| gl_generator-0.14.0 | Apache-2.0 |
| khronos_api-3.1.0 | Apache-2.0 |
| skia-bindings-0.90.0 | MIT |
| skia-safe-0.90.0 | MIT |

These four are not required by the current default normal/build package tree. Retain their separate review status if future builds enable optional GPU features.

## Notice recovery procedure

The audit used tools/recover-missing-notices.ps1 on the validated Windows candidate. It uses Cargo package VCS metadata to locate exact GitHub revisions; it downloads only candidate notice files from those revisions and records URLs and SHA256 hashes. It never executes downloaded content or writes into app code. Any unresolved items are flagged rather than assumed compliant. Review retrieved texts and relevant upstream notices before public release.

## License choice

For a fully open-source combined release, GPLv3 is Slint’s documented open-source route. MIT for the project source may instead be considered along with Slint’s separate licensing and attribution terms. Pegasus Control is licensed under GPL-3.0-only; this section preserves the alternatives considered during the audit.

## Recovered exact-version notices

The exact-revision upstream notice review archive was verified. All 15 default-graph
gaps returned candidate notice files (30 documents); every document's SHA256
matched its recorded provenance. These files are kept in
release/third-party-notices/ with the original URLs and hashes. The packaging
collector copies them for their exact package versions, and refuses files with
a hash mismatch. The optional four graphics-related gaps remain recorded and
must be reviewed if that build configuration is distributed.

This resolves the known missing-notice-file entries in the enabled graph;
it does not itself determine that every distribution obligation is fulfilled.

## Release archive follow-up

The 0.36.19 GitHub artifact at commit f768c48 contained 318 verified enabled crate archives and 206 project files. A recursive inspection identified additional license files inside dependency subdirectories, including the HIDAPI C library, tracing-core and font-related files. The 1.0.0 collector now scans nested directories for notices, preserves their relative paths, and includes file-specific license sidecars and attribution files.

The Slint source package i-slint-common 1.16.1 includes Inter version 4.001 (font revision 66647c0bb). The original upstream SIL Open Font License 1.1 from revision 66647c0bbbe41a850d79d9c76fb13add3378940f is preserved in the checked-in notice supplements. Its SHA-256 is recorded in MANIFEST.tsv. The font's original SPDX sidecar is also included by the recursive collector. This is a conservative source and notice review, not a claim that the font is embedded in the production executable.
