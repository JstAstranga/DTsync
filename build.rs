fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set("ProductName", "DTSync");
        res.set("FileDescription", "DTSync - Multi-Comptes DOFUS Touch");
        res.set("OriginalFilename", "dtsync.exe");
        res.set("CompanyName", "DTSync");
        res.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        res.set("FileVersion", env!("CARGO_PKG_VERSION"));
        if let Err(e) = res.compile() {
            eprintln!("cargo:warning=Failed to compile Windows resource icon: {}", e);
        }
    }
}
