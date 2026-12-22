use std::{env, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=src/native.c");
    println!("cargo:rerun-if-env-changed=KP_PREFIX");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();

    let (include_dir, lib_dirs, link_static) = if let Ok(prefix) = env::var("KP_PREFIX") {
        (
            format!("{prefix}/include"),
            vec![format!("{prefix}/lib")],
            true,
        )
    } else if Path::new("/opt/homebrew").exists() {
        (
            "/opt/homebrew/include".into(),
            vec!["/opt/homebrew/lib".into()],
            target_os == "macos",
        )
    } else if target_os == "linux" {
        let gnu_arch = match target_arch.as_str() {
            "x86_64" => "x86_64-linux-gnu",
            "aarch64" => "aarch64-linux-gnu",
            other => other,
        };
        let mut dirs = Vec::new();
        let multiarch = format!("/usr/lib/{gnu_arch}");
        if Path::new(&multiarch).exists() {
            dirs.push(multiarch);
        }
        dirs.push("/usr/lib".into());
        ("/usr/include".into(), dirs, false)
    } else {
        (
            "/usr/local/include".into(),
            vec!["/usr/local/lib".into()],
            target_os == "macos",
        )
    };

    cc::Build::new()
        .file("src/native.c")
        .include(&include_dir)
        .compile("kp_codec");

    for dir in &lib_dirs {
        println!("cargo:rustc-link-search=native={dir}");
    }

    let has_lib = |name: &str| {
        lib_dirs.iter().any(|dir| {
            let p = Path::new(dir);
            p.join(format!("lib{name}.a")).exists()
                || p.join(format!("{name}.lib")).exists()
                || p.join(format!("lib{name}.lib")).exists()
                || p.join(format!("lib{name}.so")).exists()
                || p.join(format!("lib{name}.dylib")).exists()
        })
    };

    for lib in ["webpmux", "webp", "sharpyuv", "turbojpeg"] {
        if lib == "sharpyuv" && !has_lib("sharpyuv") {
            continue;
        }
        if link_static {
            println!("cargo:rustc-link-lib=static={lib}");
        } else {
            println!("cargo:rustc-link-lib={lib}");
        }
    }
}
