fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/macos.m");
        println!("cargo:rerun-if-changed=src/pasteboard.m");
        cc::Build::new()
            .file("src/macos.m")
            .file("src/pasteboard.m")
            .flag("-fobjc-arc")
            .compile("sona_mac");
        for framework in [
            "AppKit",
            "ApplicationServices",
            "AVFoundation",
            "CoreGraphics",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
    tauri_build::build()
}
