#[path="../build_support/windows_icon.rs"] mod windows_icon;
fn main() {
    let root=std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rerun-if-changed=../build_support/windows_icon.rs");
    windows_icon::link_icon("pegasus-control-modern",&root.join("../assets"));
    slint_build::compile_with_config("ui/main.slint",
        slint_build::CompilerConfiguration::new().with_style("fluent-dark".into()))
        .expect("Compile Pegasus native UI");
}
