//! The icon and the version resource of the Windows program. Explorer, the taskbar and
//! the shortcuts show the icon. SignPath only signs an `.exe` whose ProductName is the
//! project and whose ProductVersion is set.

fn main() {
    println!("cargo::rerun-if-changed=assets/icons/icon.ico");
    println!("cargo::rerun-if-changed=build.rs");
    // The target, not cfg!(windows): a build script runs on the host.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // The two versions are the one of Cargo.toml, which release-please writes.
        winresource::WindowsResource::new()
            .set("ProductName", "Photogenic")
            .set("FileDescription", "Photogenic")
            .set_icon("assets/icons/icon.ico")
            .compile()
            .expect("the Windows resources are compiled");
    }
}
