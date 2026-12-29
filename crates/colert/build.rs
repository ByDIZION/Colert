fn main() {
    // cfg(win): код для Windows. Включается и при проверке типов на другой системе.
    println!("cargo:rustc-check-cfg=cfg(win)");
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    if windows || std::env::var_os("CARGO_FEATURE_CHECK_WINDOWS").is_some() {
        println!("cargo:rustc-cfg=win");
    }
    println!("cargo:rerun-if-env-changed=COLERT_OWNER");
    println!("cargo:rerun-if-changed=../../assets");
    if windows {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("../../assets/colert.ico", "1");
        res.set_manifest_file("../../assets/colert.manifest");
        res.set("ProductName", "Colert");
        res.set("FileDescription", "Colert");
        res.compile().expect("не удалось собрать ресурсы Windows");
    }
}
