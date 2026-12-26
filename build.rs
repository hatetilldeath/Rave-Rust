fn find_rc_exe() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(&kits) {
        let mut candidates: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.exists())
            .collect();
        candidates.sort();
        if let Some(last) = candidates.pop() {
            return Some(last);
        }
    }
    None
}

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
    println!("cargo:rerun-if-changed=rave_app.rc");
    println!("cargo:rerun-if-changed=rave.ico");
    let p = env::var("CARGO_MANIFEST_DIR").unwrap();
    if let (Some(rc), Ok(out_dir)) = (find_rc_exe(), env::var("OUT_DIR")) {
        let rc_path = format!("{p}\\rave_app.rc");
        let ico_path = format!("{p}\\rave.ico");
        if std::path::Path::new(&rc_path).exists() && std::path::Path::new(&ico_path).exists() {
            let res_path = format!("{out_dir}\\rave_app.res");
            let status = std::process::Command::new(rc)
                .args(["/nologo", "/fo", &res_path, &rc_path])
                .current_dir(&p)
                .status();
            if let Ok(s) = status {
                if s.success() {
                    println!("cargo:rustc-link-arg-bins={res_path}");
                }
            }
        }
    }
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
