//! Build script: embeds the icon and version metadata into the Windows
//! executable (Explorer, taskbar, "Properties → Details").

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    // Build scripts run on the host, so check the *target* OS (this also
    // covers cross-compiling from Linux with the MinGW toolchain).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "WolfTeam Nexus")
            .set("FileDescription", "WolfTeam Nexus")
            .set("CompanyName", "WolfTeam Nexus contributors")
            .set("LegalCopyright", "MIT License");
        if let Err(e) = res.compile() {
            // A missing resource compiler must not break the build; the app
            // still works, it just has the default icon in Explorer.
            println!("cargo:warning=could not embed Windows resources: {e}");
        }
    }
}
