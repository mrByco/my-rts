fn main() {
    // Linux runtime installations sometimes lack the unversioned ALSA linker name.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        let out = std::env::var("OUT_DIR").unwrap();
        std::fs::write(format!("{out}/libasound.so"), "INPUT ( libasound.so.2 )").unwrap();
        println!("cargo:rustc-link-search=native={out}");
    }
}
