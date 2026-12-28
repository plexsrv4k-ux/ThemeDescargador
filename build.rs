fn main() {
    println!("cargo:rerun-if-changed=assets/icono.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/icono.ico");
        r.set("ProductName", "Theme Descargador");
        r.set("FileDescription", "Theme Descargador");
        r.compile().expect("no se pudo incluir el icono");
    }
}
