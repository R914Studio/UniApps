//! Embeds the app icon and version info into the Windows exe.

fn main() {
    println!("cargo:rerun-if-changed=assets/unidown.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/unidown.ico");
        res.set("ProductName", "UniDown");
        res.set("FileDescription", "UniDown");
        if let Err(e) = res.compile() {
            // A missing resource compiler must not block the build; the window
            // icon is still set at runtime.
            println!("cargo:warning=could not embed the exe icon: {e}");
        }
    }
}
