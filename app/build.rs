//! Legt das Symbol in die EXE; Taskleiste, Startmenü und Explorer lesen es von dort.
//! Nach Änderungen an basalt.ico in assets/ neu erzeugen: rc /fo basalt.res basalt.rc
fn main() {
    println!("cargo:rerun-if-changed=assets/basalt.res");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins={}/assets/basalt.res", std::env::var("CARGO_MANIFEST_DIR").unwrap());
    }
}
