// Incrusta el icono y los datos de versión en descargalo.exe.
fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=../installer/descargalo.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // Los ejecutables publicados son GNU; con MSVC (las pruebas en GitHub) se compila sin icono.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") {
        return;
    }
    let dir = std::env::var("OUT_DIR").unwrap();
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let rc = std::fs::read_to_string("app.rc")
        .expect("falta app.rc")
        .replace("@VERSION_COMAS@", &version.replace('.', ","))
        .replace("@VERSION@", &version);
    let source = format!("{dir}/app.rc");
    std::fs::write(&source, rc).expect("no pude escribir app.rc");
    let out = format!("{dir}/app.o");
    let ok = std::process::Command::new("x86_64-w64-mingw32-windres")
        .args(["-c", "65001", "--include-dir", ".", &source, "-O", "coff", "-o", &out])
        .status()
        .is_ok_and(|s| s.success());
    assert!(ok, "windres no pudo compilar el icono");
    println!("cargo:rustc-link-arg-bins={out}");
}
