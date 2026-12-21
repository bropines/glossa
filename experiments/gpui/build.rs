//! Use common controls and per-monitor DPI on Windows.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("lab.o");
    assert!(
        std::process::Command::new("x86_64-w64-mingw32-windres")
            .args(["lab.rc", "-O", "coff", "-o"])
            .arg(&out)
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-arg-bins={}", out.display());
    for path in ["build.rs", "lab.rc", "lab.manifest"] {
        println!("cargo:rerun-if-changed={path}");
    }
}
