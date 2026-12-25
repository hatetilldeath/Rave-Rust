fn main() {
    use std::env;
    println!("cargo:rerun-if-changed=native.cpp");
    println!("cargo:rerun-if-changed=ambient.hpp");
    println!("cargo:rerun-if-changed=ambient_field.hpp");
    println!("cargo:rerun-if-changed=glyphs.hpp");
    println!("cargo:rerun-if-changed=media.cpp");
    println!("cargo:rerun-if-changed=identity.cpp");
    println!("cargo:rerun-if-changed=lan.cpp");
    println!("cargo:rerun-if-changed=http_win.cpp");
    let p = env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-search=native={p}");
    println!("cargo:rustc-link-lib=static=adapter");
    for n in [
        "ole32",
        "oleaut32",
        "shlwapi",
        "mfplat",
        "mfreadwrite",
        "mfuuid",
        "uuid",
        "gdi32",
        "user32",
        "comdlg32",
        "comctl32",
        "dwmapi",
        "shell32",
        "crypt32",
        "ncrypt",
        "gdiplus",
        "iphlpapi",
        "ws2_32",
        "winhttp",
        "advapi32",
    ] {
        println!("cargo:rustc-link-lib={n}");
    }
}
