#[path="build_support/windows_icon.rs"] mod windows_icon;
fn main(){
    let root=std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rerun-if-changed=build_support/windows_icon.rs");
    windows_icon::link_icon("pegasus-control-tray",&root.join("assets"));
}
