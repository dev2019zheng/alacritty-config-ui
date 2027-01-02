use std::{env, path::PathBuf, process::Command};

fn main() {
    // Compile a standalone, dependency-free executable for the app's *target*
    // architecture, rather than the build host. Embed its bytes in the app
    // binary so portable and installer builds carry exactly the same resource.
    // No downloadable helper or PATH lookup is used at runtime.
    println!("cargo:rerun-if-changed=preview-helper/main.rs");
    println!("cargo:rerun-if-changed=preview-helper/scalar.rs");
    let target = env::var("TARGET").expect("Cargo provides TARGET");
    let rustc = env::var_os("RUSTC").expect("Cargo provides the compiler path");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo provides OUT_DIR"));
    let status = Command::new(rustc)
        .args([
            "--crate-name",
            "alacritty_preview_helper",
            "--edition",
            "2024",
            "--target",
            &target,
        ])
        .args([
            "-C",
            "opt-level=s",
            "-C",
            "strip=symbols",
            "--remap-path-prefix",
            "preview-helper=preview-helper",
        ])
        .arg("preview-helper/main.rs")
        .arg("-o")
        .arg(out.join("preview-helper.bin"))
        .status()
        .expect("compile bundled preview helper");
    assert!(
        status.success(),
        "bundled preview helper compilation failed"
    );
    tauri_build::build()
}
