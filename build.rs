// Embute assets/icon.ico no .exe (Explorer, atalhos, barra de tarefas). Só no alvo Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    // Sem a feature "gui" (uso como biblioteca) não há .exe para receber o ícone.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || std::env::var_os("CARGO_FEATURE_GUI").is_none()
    {
        return;
    }
    let out = format!("{}/icon.o", std::env::var("OUT_DIR").unwrap());
    let status = std::process::Command::new("x86_64-w64-mingw32-windres")
        .args(["-I", "assets", "assets/icon.rc", "-O", "coff", "-o", &out])
        .status()
        .expect("x86_64-w64-mingw32-windres não encontrado");
    assert!(status.success(), "windres falhou");
    println!("cargo:rustc-link-arg-bins={out}");
}
