//! Embeds the app icon into the Windows exe.

fn main() {
    println!("cargo:rerun-if-changed=assets/unitv.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/unitv.ico");
        res.set("ProductName", "UNITV");
        res.set("FileDescription", "UNITV");
        res.compile().expect("failed to embed the app icon");
    }
}
