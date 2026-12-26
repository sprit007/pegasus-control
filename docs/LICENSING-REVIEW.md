# Licensing review (not a license grant)

The project owner selected GPLv3 for Pegasus Control. The original project code is now GPL-3.0-only. **Do not publish the source candidate or binary ZIP until the release checklist is complete.**

Slint is pinned at 1.16.1 (the runtime and build-tool dependency). Check the exact installed crate license files against Slint's upstream guidance:

- https://slint.dev/legal/
- https://github.com/slint-ui/slint/blob/master/FAQ.md#licensing

For a fully open-source combined product, Slint describes GPLv3 as its open-source route. A permissive project-source license such as MIT can also be considered under compatible distribution terms; Slint's separate royalty-free desktop license requires attribution and has its own conditions. MIT alone is not a blanket permission to redistribute the combined executable. Review pinned dependency terms before selecting a route.

The UI icon notice is retained at modern/ui/icons/LICENSE. The original project logo and normalized, user-generated device-test fixtures require provenance confirmation by the project owner. No vendor firmware, vendor executable, or original packet capture archive is included in this candidate.

Required before public publication:
- GPLv3 selected; owner chose public copyright attribution sprit007.
- Exact validated modern/Cargo.lock and Windows dependency inventory obtained.
- Inspect license expressions and upstream notices including nested LICENSES directories; evaluate any copyleft, font, runtime, and source-distribution requirements.
- GPL-3.0-only recorded in LICENSE, Cargo manifest metadata, README, and distribution documentation; confirm all required notices and corresponding-source availability before release.
- Verify that any published screenshots and assets are cleared and free of private data.

The generated dependency inventory is useful input, not proof of compliance.

## Preliminary audit result

The owner's lockfile and original inventory are now reviewed at a manifest
level. See [DEPENDENCY-AUDIT.md](DEPENDENCY-AUDIT.md). The previous notice
collector missed nested license directories. Run the updated audit on the
validated Windows toolchain from the repository candidate:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File ".\tools\audit-dependencies.ps1"
```

It prints a ZIP path containing upstream notices (where present), the inventory,
and the Windows normal/build dependency graphs; no user profiles or local
Cargo metadata path dump is included. This is for private review only.
