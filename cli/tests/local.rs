use image::{ImageFormat, RgbaImage};
use serde_json::Value;
use std::{
    fs,
    io::{Cursor, Write},
    process::Command,
};
fn photo(fmt: ImageFormat) -> Vec<u8> {
    let pic = RgbaImage::from_fn(500, 320, |x, y| {
        image::Rgba([
            x as u8,
            y as u8,
            (x * y) as u8,
            if x < 10 { 0 } else { 255 },
        ])
    });
    let mut data = Cursor::new(Vec::new());
    let mut img = image::DynamicImage::ImageRgba8(pic);
    if fmt == ImageFormat::Jpeg {
        img = image::DynamicImage::ImageRgb8(img.into_rgb8())
    }
    img.write_to(&mut data, fmt).unwrap();
    data.into_inner()
}
fn call(args: &[&str], file: &std::path::Path, exit: i32) -> Value {
    let r = Command::new(env!("CARGO_BIN_EXE_kunpeng-tinypng"))
        .env("PATH", "")
        .arg("--json")
        .args(args)
        .arg("--")
        .arg(file)
        .output()
        .unwrap();
    assert_eq!(
        r.status.code(),
        Some(exit),
        "{}",
        String::from_utf8_lossy(&r.stdout)
    );
    serde_json::from_slice(&r.stdout).unwrap()
}
#[test]
fn targets_and_original() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("原图 - 图.png");
    let raw = photo(ImageFormat::Png);
    fs::write(&file, &raw).unwrap();
    let miss = call(&["--target", "1k"], &file, 2);
    assert_eq!(miss["missed"], 1);
    let small = call(&["--target", "1K", "--allow-resize"], &file, 0);
    assert!(small["after_bytes"].as_u64().unwrap() <= 1024);
    assert_eq!(small["items"][0]["resized"], true);
    assert_ne!(small["output"], miss["output"]);
    let same = call(&["--target", "50MB"], &file, 0);
    assert_eq!(same["status"], "unchanged");
    assert_eq!(fs::read(&file).unwrap(), raw);
}
#[test]
fn verify_pixels() {
    let d = tempfile::tempdir().unwrap();
    for (name, fmt) in [
        ("a.png", ImageFormat::Png),
        ("b.jpg", ImageFormat::Jpeg),
        ("c.webp", ImageFormat::WebP),
    ] {
        let file = d.path().join(name);
        let raw = photo(fmt);
        fs::write(&file, &raw).unwrap();
        let result = call(&["--lossless"], &file, 0);
        let out = fs::read(result["output"].as_str().unwrap()).unwrap();
        assert!(out.len() <= raw.len());
        assert!(
            image::load_from_memory(&raw).unwrap().to_rgba8()
                == image::load_from_memory(&out).unwrap().to_rgba8()
        );
    }
}
#[test]
fn safe_archive() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("中文.zip");
    let mut archive = zip::ZipWriter::new(fs::File::create(&file).unwrap());
    let raw = photo(ImageFormat::Png);
    for name in ["图/测试.png", "图/测试.png", "../error.png", "note.txt"] {
        archive
            .start_file(name, zip::write::FileOptions::default())
            .unwrap();
        archive.write_all(&raw).unwrap();
    }
    archive.finish().unwrap();
    let report = call(&["--keep-format"], &file, 3);
    assert_eq!(report["skipped"].as_array().unwrap().len(), 2);
    let zip =
        zip::ZipArchive::new(fs::File::open(report["output"].as_str().unwrap()).unwrap()).unwrap();
    assert_eq!(zip.len(), 2);
    assert!(zip.file_names().any(|n| n == "图/测试-2.png"));
}
#[test]
fn export_formats_keep_resolution() {
    let d = tempfile::tempdir().unwrap();
    let png_file = d.path().join("sample.png");
    fs::write(&png_file, photo(ImageFormat::Png)).unwrap();

    let to_webp = call(&["--format", "webp"], &png_file, 0);
    assert_eq!(to_webp["items"][0]["format"], "webp");
    assert_eq!(to_webp["items"][0]["original_format"], "png");
    assert_eq!(to_webp["items"][0]["resized"], false);

    let to_jpg = call(&["--format", "jpg"], &png_file, 0);
    assert_eq!(to_jpg["items"][0]["format"], "jpg");
    assert_eq!(to_jpg["items"][0]["resized"], false);
    let jpg_img = image::open(to_jpg["output"].as_str().unwrap()).unwrap().to_rgb8();
    assert_eq!(jpg_img.dimensions(), (500, 320));
    // Transparent pixels (x < 10) should be flattened onto white, not black.
    let p = jpg_img.get_pixel(2, 2);
    assert!(p[0] > 240 && p[1] > 240 && p[2] > 240);

    let to_png = call(&["--format", "png"], std::path::Path::new(to_jpg["output"].as_str().unwrap()), 0);
    assert_eq!(to_png["items"][0]["format"], "png");
    assert_eq!(to_png["items"][0]["original_format"], "jpg");
    assert_eq!(to_png["items"][0]["resized"], false);
}
