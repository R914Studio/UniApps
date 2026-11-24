//! Embeds the app icon and version info into the Windows exe, and sets up
//! on-demand loading of the WinFsp driver's DLL.

fn main() {
    // Load the WinFsp DLL only when the drive is first used (from WinFsp's
    // own install folder), so UniSafe starts even before WinFsp is installed.
    winfsp::build::winfsp_link_delayload();
    println!("cargo:rerun-if-changed=assets/unisafe.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/unisafe.ico");
        res.set("ProductName", "UniSafe");
        res.set("FileDescription", "UniSafe");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the exe icon: {e}");
        }
    }
}
