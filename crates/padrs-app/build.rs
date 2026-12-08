// Icône de l'exécutable (la même que celle de la zone de notification).
fn main() {
    println!("cargo:rerun-if-changed=assets/padrs.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/padrs.ico");
        res.set("ProductName", "Padrs");
        res.set("FileDescription", "Padrs");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icône non intégrée : {e}");
        }
    }
}
