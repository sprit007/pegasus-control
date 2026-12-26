//! GPU-only measurement window. No Pegasus logic, hardware access,
//! profile files, background tasks, timers or tray icon.
#![cfg_attr(windows, windows_subsystem = "windows")]

use slint::ComponentHandle;

#[cfg(feature = "software")]
compile_error!("The GPU baseline must be built without the software renderer.");

slint::slint! {
    export component GpuBaseline inherits Window {
        title: "Pegasus GPU baseline";
        background: #1a1b1e;
        preferred-width: 1120px;
        preferred-height: 850px;
        min-width: 1000px;
        min-height: 730px;
        default-font-family: "Segoe UI";
        default-font-size: 16px;
        Text {
            width: parent.width;
            height: parent.height;
            color: #d8dde5;
            text: "GPU baseline - no mouse access";
            horizontal-alignment: center;
            vertical-alignment: center;
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    // Uses the same default Winit/FemtoVG selection as the GPU app;
    // this binary cannot be compiled with the software feature.
    GpuBaseline::new()?.run()
}
