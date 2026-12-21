use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn find_windres() -> Option<PathBuf> {
    for cand in [
        PathBuf::from(r"C:\Tools\mingw64\bin\windres.exe"),
        PathBuf::from("windres.exe"),
        PathBuf::from("x86_64-w64-mingw32-windres.exe"),
    ] {
        if cand.is_file() {
            return Some(cand);
        }
    }
    if let Ok(path_var) = env::var("PATH") {
        for dir in env::split_paths(&path_var) {
            let p = dir.join("windres.exe");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let Some(windres) = find_windres() else {
        return;
    };
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.0.0.0" processorArchitecture="amd64" name="ModX.HTeam.AutoUocNRB" type="win32"/>
  <description>MOD X - H TEAM Auto Uoc Ngoc Rong Bang (100% Pure Rust Win32)</description>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>
"#;
    let manifest_file = out_dir.join("app.manifest");
    fs::write(&manifest_file, manifest_xml).unwrap();
    let man_rc = manifest_file.to_string_lossy().replace('\\', "/");
    let rc_file = out_dir.join("app.rc");
    let res_obj = out_dir.join("app_res.o");
    fs::write(&rc_file, format!("1 24 \"{}\"\n", man_rc)).unwrap();

    let status = Command::new(&windres)
        .args([
            rc_file.to_str().unwrap(),
            "-O",
            "coff",
            "-o",
            res_obj.to_str().unwrap(),
        ])
        .status();
    if matches!(status, Ok(s) if s.success()) && res_obj.is_file() {
        println!("cargo:rustc-link-arg={}", res_obj.display());
    }
}
