fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/icon.ico");
        if !cfg!(windows) {
            r.set_windres_path("x86_64-w64-mingw32-windres");
            r.set_ar_path("x86_64-w64-mingw32-ar");
        }
        if let Err(e) = r.compile() {
            println!("cargo:warning=icon not embedded: {e}");
        }
    }
}
