//! Link the checked-in native icon and version resource without new Rust dependencies.
//! MSVC accepts .res directly; GNU requires a COFF object from windres.
pub fn link_icon(binary:&str, assets:&std::path::Path){
    let resource=assets.join(format!("{binary}.res"));
    let icon=assets.join("pegasus-control.ico");
    println!("cargo:rerun-if-changed={}",resource.display());
    println!("cargo:rerun-if-changed={}",icon.display());
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref()!=Ok("windows"){return;}
    let env=std::env::var("CARGO_CFG_TARGET_ENV").expect("Windows target environment");
    let link_file=if env=="msvc"{
        assert!(resource.is_file(),"Missing Pegasus executable resource");
        resource
    }else if env=="gnu" || env=="gnullvm"{
        let target=std::env::var("TARGET").expect("target triple");
        let prefix=target.replace("-pc-windows-gnu","-w64-mingw32");
        let output=std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("pegasus-icon.o");
        let candidates=if let Some(rc)=std::env::var_os("WINDRES"){vec![rc]}else{
            vec![format!("{prefix}-windres").into(),"windres".into(),"llvm-windres".into()]
        };
        let mut compiled=false;
        for rc in candidates{
            if std::process::Command::new(rc).args(["-J","res","-O","coff","-i"]).arg(&resource).arg("-o").arg(&output).status().is_ok_and(|s|s.success()){compiled=true;break;}
        }
        assert!(compiled,"Windows GNU builds need windres (or WINDRES set to its path) for the Pegasus executable icon");
        output
    }else{panic!("Unsupported Windows resource toolchain: {env}");};
    println!("cargo:rustc-link-arg-bin={binary}={}",link_file.display());
}
