//! U09 (D15): ícono del ejecutable. En Windows con MSVC se enlaza el recurso ya compilado
//! `recursos/iconos/flow_rust.res` (lo genera `tools/generar_iconos.py`), sin dependencias de compilación nuevas ni
//! el compilador de recursos del SDK. En otros destinos no hace nada.

fn main() {
    let res = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("recursos").join("iconos").join("flow_rust.res");
    println!("cargo:rerun-if-changed={}", res.display());
    let windows = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|s| s == "windows");
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|s| s == "msvc");
    if windows && msvc && res.is_file() {
        println!("cargo:rustc-link-arg-bins={}", res.display());
    }
}
