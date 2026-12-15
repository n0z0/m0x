fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    println!("cargo:rerun-if-changed=assets/m0x.ico");

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let ico = format!("{manifest_dir}/assets/m0x.ico");
    let out_dir = std::env::var("OUT_DIR").unwrap();
    let rc = format!("{out_dir}/m0x.rc");
    std::fs::write(
        &rc,
        format!("1 ICON \"{}\"\n", ico.replace('/', "\\")),
    )
    .unwrap();
    let res = format!("{out_dir}/m0x.res");

    // 1) winres (mencari rc.exe dari Visual Studio / Windows SDK) — untuk MSVC.
    let winres_ok = std::panic::catch_unwind(|| {
        let mut w = winres::WindowsResource::new();
        w.set_icon(&ico);
        w.compile()
    })
    .is_ok();
    if winres_ok {
        return;
    }

    // 2) windres (MinGW) / rc.exe manual.
    let windres_ok = std::process::Command::new("windres")
        .args(["-O", "coff", "-i", &rc, "-o", &res])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if windres_ok {
        println!("cargo:rustc-link-arg={res}");
        return;
    }
    let rc_ok = std::process::Command::new("rc")
        .args(["-nologo", "-fo", &res, &rc])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if rc_ok {
        println!("cargo:rustc-link-arg={res}");
        return;
    }

    // 3) Tanpa ikon — build tetap jalan (tray memakai ikon default).
    println!("cargo:warning=rc/windres tidak ditemukan, ikon tray memakai default");
}