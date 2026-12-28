//! The client's icon and what Windows says of it, from
//! `assets/logga/vy.res`, which `tools/logga/gor.py` makes: MSVC's linker
//! takes such a file as it is, so nothing is built or fetched for it.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let is = |var: &str, value: &str| std::env::var(var).is_ok_and(|v| v == value);
    if is("CARGO_CFG_TARGET_OS", "windows") && is("CARGO_CFG_TARGET_ENV", "msvc") {
        let here = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        let res = std::path::Path::new(&here).join("../../assets/logga/vy.res");
        println!("cargo:rerun-if-changed={}", res.display());
        println!("cargo:rustc-link-arg-bins={}", res.display());
    }
}
