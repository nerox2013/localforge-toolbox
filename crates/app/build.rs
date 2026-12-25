fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icon.ico");
        res.set("ProductName", "LocalForge Toolbox");
        res.set("FileDescription", "LocalForge Toolbox — 10 outils du quotidien 100 % locaux");
        res.set("LegalCopyright", "MIT License");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Impossible de compiler la ressource Windows: {e}");
        }
    }
}
