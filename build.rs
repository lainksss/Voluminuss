use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-env-changed=RC");
    if env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("Voluminuss.res");
    let rc = env::var_os("RC").map(PathBuf::from).unwrap_or_else(|| {
        let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
            .join("Windows Kits/10/bin");
        std::fs::read_dir(kits)
            .into_iter()
            .flatten()
            .flatten()
            .map(|d| d.path().join("x64/rc.exe"))
            .filter(|p| p.is_file())
            .max()
            .unwrap_or_else(|| "rc.exe".into())
    });
    let status = Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&out)
        .arg("assets/Voluminuss.rc")
        .status()
        .expect("Install Windows SDK or set RC to rc.exe");
    assert!(status.success(), "Could not compile Voluminuss icons");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}
