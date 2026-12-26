# Architecture

- Root Rust crate: protocol encoders, settings, HID transport, telemetry, macro and profile validation. `src/fixtures.rs` and the compact test fixture files are used by regression tests.
- `modern/`: Slint desktop application, local editing, software renderer, confirmation UI, apply traces and native input capture. The root crate's internal version is 0.26.0; the app is 0.36.19.
- `src/bin/pegasus-control-tray.rs`: native background host. It transfers ownership between GUI and tray, preventing simultaneous device monitoring. Its filename must remain paired with the GUI.
- `assets/` and `build_support/`: approved application art and Windows icon/version resources. `tools/build-icon-resource.py` reproducibly regenerates the resources from the checked-in ICO.
- `tools/package-portable.ps1`: Windows x64 release packaging. Both binaries come from the same source revision.
- Legacy GUI, CLI and diagnostic targets are retained for compatibility and regression coverage. They are not included in the normal portable ZIP. Experimental GPU renderer features are opt-in and not recommended for the production build.

The GUI and tray use local, writable app-directory files. Do not commit real settings, recovery journals, diagnostic traces, hardware captures or vendor binaries. Test fixtures are restricted to test inputs and expected wire reports; raw source captures are not distributed in this candidate.

## Safety invariants

- Bluetooth cannot authorize configuration writes.
- Do not substitute device-status reports for expected configuration acknowledgements.
- Do not retry partial transactions automatically without verified protocol rules.
- Only use captured and validated write encodings for the supported device.
- Recording is explicitly started by a user; review and validate events before persistence or device assignment.
