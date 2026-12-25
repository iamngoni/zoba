//
//  Zoba
//  build.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Gives the app for Windows its icon, and what Windows says about it.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    icon();
}

#[cfg(windows)]
fn icon() {
    const ICON: &str = "../../assets/icon/Zoba.ico";
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed=zoba.rc");
    let version =
        |part: &str| std::env::var(format!("CARGO_PKG_VERSION_{part}")).unwrap_or_default();
    let [major, minor, patch] = ["MAJOR", "MINOR", "PATCH"].map(version);
    let whole = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let given = [
        format!("ZOBA_NUMBERS={major},{minor},{patch},0"),
        format!("ZOBA_VERSION=\"{whole}\""),
    ];
    // Without the icon it is still the same app.
    if let Err(error) =
        embed_resource::compile("zoba.rc", embed_resource::ParamsMacros(given)).manifest_optional()
    {
        println!("cargo:warning=the app has no icon: {error}");
    }
}
