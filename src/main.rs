use http_body::Body as _;
mod engine;
use axum::{
    body::Body,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Router,
};
use engine::{Options, MB};
use std::sync::Arc;
use tokio::{
    io::AsyncWriteExt,
    sync::Semaphore,
    time::{timeout, Duration},
};
use tokio_util::io::ReaderStream;
#[derive(Clone)]
struct Limits {
    slots: Arc<Semaphore>,
    worker: Arc<Semaphore>,
}
fn app() -> Router {
    Router::new()
        .route("/", get(|| async { Html(include_str!("../index.html")) }))
        .route(
            "/logo.png",
            get(|| async {
                (
                    [
                        (axum::http::header::CONTENT_TYPE, "image/png"),
                        (axum::http::header::CACHE_CONTROL, "public, max-age=86400"),
                    ],
                    include_bytes!("../cli/desktop/assets/logo.png").as_slice(),
                )
            }),
        )
        .route("/health", get(|| async { "ok" }))
        .route("/compress", post(compress))
        .with_state(Limits {
            slots: Arc::new(Semaphore::new(5)),
            worker: Arc::new(Semaphore::new(1)),
        })
}
#[tokio::main(worker_threads = 2)]
async fn main() -> std::io::Result<()> {
    let port = std::env::var("KP_PORT")
        .ok()
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(37821);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    axum::serve(listener, app()).await
}
type Error = (StatusCode, String);
fn bad(s: &str) -> Error {
    (StatusCode::BAD_REQUEST, s.into())
}
fn busy() -> Error {
    (StatusCode::TOO_MANY_REQUESTS, "队列已满，请稍后重试".into())
}
fn internal(_: impl std::fmt::Display) -> Error {
    (StatusCode::INTERNAL_SERVER_ERROR, "服务暂时不可用".into())
}
async fn compress(
    State(l): State<Limits>,
    Query(opt): Query<Options>,
    headers: HeaderMap,
    mut body: Body,
) -> Result<Response, Error> {
    if opt.kb > 51200 {
        return Err(bad("目标不能超过 51200 KB"));
    }
    if headers.get("x-compress").is_none() {
        return Err(bad("缺少请求标识"));
    }
    let slot = l.slots.try_acquire_owned().map_err(|_| busy())?;
    let dir = tempfile::tempdir().map_err(internal)?;
    let upload = async {
        let mut file = tokio::fs::File::create(dir.path().join("input"))
            .await
            .map_err(internal)?;
        let mut n = 0;
        while let Some(frame) =
            std::future::poll_fn(|cx| std::pin::Pin::new(&mut body).poll_frame(cx)).await
        {
            let Ok(chunk) = frame.map_err(|_| bad("上传中断"))?.into_data() else {
                continue;
            };
            n += chunk.len() as u64;
            if n > 50 * MB {
                return Err((StatusCode::PAYLOAD_TOO_LARGE, "文件超过 50 MB".into()));
            }
            file.write_all(&chunk).await.map_err(internal)?;
        }
        file.flush().await.map_err(internal)?;
        Ok::<_, Error>(())
    };
    timeout(Duration::from_secs(120), upload)
        .await
        .map_err(|_| bad("上传超时"))??;
    let worker = timeout(Duration::from_secs(240), l.worker.acquire_owned())
        .await
        .map_err(|_| busy())?
        .map_err(internal)?;
    let (ext, file, s, slot) = tokio::task::spawn_blocking(move || {
        let _permit = worker;
        engine::process(dir.path(), opt).map(|(e, f, s)| (e, f, s, slot))
    })
    .await
    .map_err(internal)?
    .map_err(|e| {
        if e.is::<std::io::Error>() {
            eprintln!("encoder/io: {e}");
            internal(e)
        } else if e.to_string().chars().next().is_some_and(|c| !c.is_ascii())
            || e.to_string().starts_with("ZIP")
        {
            bad(&e.to_string())
        } else {
            bad("文件损坏或格式不受支持")
        }
    })?;
    let len = file.metadata().map_err(internal)?.len();
    let stream = ReaderStream::new(tokio::fs::File::from_std(file));
    let mut response = Body::from_stream(futures_util::StreamExt::map(stream, move |item| {
        let _ = &slot;
        item
    }))
    .into_response();
    let h = response.headers_mut();
    for (key, value) in [
        ("content-length", len),
        ("x-count", s.count),
        ("x-reduced", s.reduced),
        ("x-converted", s.converted),
        ("x-resized", s.resized),
        ("x-skipped", s.skipped),
        ("x-missed", s.missed),
        ("x-before", s.before),
        ("x-after", s.after),
    ] {
        h.insert(key, value.into());
    }
    if ext != "zip" {
        if let Some(orig) = s.original_format {
            h.insert("x-original-format", orig.parse().unwrap());
        }
    }
    h.insert("cache-control", "no-store".parse().unwrap());
    h.insert(
        "content-disposition",
        format!("attachment; filename=compressed.{ext}")
            .parse()
            .unwrap(),
    );
    h.insert("x-format", ext.parse().unwrap());
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::to_bytes, http::Request};
    use image::{ImageFormat, RgbImage};
    use std::io::{Cursor, Write};
    use tower::ServiceExt;
    fn sample(fmt: ImageFormat) -> Vec<u8> {
        let pic = RgbImage::from_fn(480, 320, |x, y| {
            image::Rgb([x as u8, y as u8, (x * y) as u8])
        });
        let mut out = Cursor::new(Vec::new());
        if fmt == ImageFormat::Jpeg {
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 99)
                .encode_image(&pic)
                .unwrap()
        } else {
            pic.write_to(&mut out, fmt).unwrap()
        }
        out.into_inner()
    }
    pub(super) async fn send(router: Router, data: Vec<u8>, opts: &str) -> Response {
        router
            .oneshot(
                Request::post(format!("/compress?{opts}"))
                    .header("x-compress", "1")
                    .body(Body::from(data))
                    .unwrap(),
            )
            .await
            .unwrap()
    }
    pub(super) async fn bytes(res: Response) -> Vec<u8> {
        to_bytes(res.into_body(), 60 * 1024 * 1024)
            .await
            .unwrap()
            .to_vec()
    }
    #[tokio::test]
    async fn jpeg_target() {
        let src = sample(ImageFormat::Jpeg);
        for kb in [0, 1, 40, 80, 500] {
            let r = send(app(), src.clone(), &format!("kb={kb}")).await;
            assert_eq!(r.status(), 200);
            assert_eq!(
                r.headers()["x-missed"],
                if kb == 1 { "1" } else { "0" }
            );
            let data = bytes(r).await;
            println!("{kb} KB: {} -> {}", src.len(), data.len());
            assert!(data.len() <= src.len());
            if kb == 40 || kb == 80 {
                assert!(data.len() <= kb * 1024)
            }
            if kb == 500 {
                assert_eq!(data, src)
            }
            assert_eq!(image::load_from_memory(&data).unwrap().width(), 480)
        }
    }
    #[tokio::test]
    async fn lossless() {
        for fmt in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
            let src = sample(fmt);
            let r = send(app(), src.clone(), "lossless=true").await;
            assert_eq!(r.status(), 200, "{fmt:?}");
            let data = bytes(r).await;
            assert!(data.len() <= src.len());
            assert!(
                image::load_from_memory(&data).unwrap() == image::load_from_memory(&src).unwrap()
            );
        }
    }
    #[tokio::test]
    async fn archive() {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for name in [
            "../escape.jpg",
            "a.txt",
            "图/1.jpg",
            "图/1.jpeg",
            "图/2.png",
            "图/3.webp",
        ] {
            z.start_file(name, zip::write::FileOptions::default())
                .unwrap();
            z.write_all(&sample(if name.ends_with("png") {
                ImageFormat::Png
            } else if name.ends_with("webp") {
                ImageFormat::WebP
            } else {
                ImageFormat::Jpeg
            }))
            .unwrap();
        }
        let r = send(app(), z.finish().unwrap().into_inner(), "").await;
        assert_eq!(r.status(), 200);
        assert_eq!(r.headers()["x-count"], "4");
        assert_eq!(r.headers()["x-skipped"], "2");
        let mut out = zip::ZipArchive::new(Cursor::new(bytes(r).await)).unwrap();
        for name in ["图/1.jpg", "图/1-2.jpg", "图/2.png", "图/3.webp"] {
            assert!(out.by_name(name).is_ok())
        }
    }
    #[tokio::test]
    async fn overload() {
        let router = app();
        let mut open = Vec::new();
        for _ in 0..5 {
            let r = send(router.clone(), sample(ImageFormat::Jpeg), "kb=500").await;
            assert_eq!(r.status(), 200);
            open.push(r)
        }
        assert_eq!(send(router.clone(), vec![], "").await.status(), 429);
        drop(open);
        assert_eq!(send(router.clone(), vec![0; 10], "").await.status(), 400);
        assert_eq!(send(router.clone(), vec![], "kb=51201").await.status(), 400);
        assert_eq!(
            send(router.clone(), b"PK\x03\x04".to_vec(), "")
                .await
                .status(),
            400
        );
    }
}
#[cfg(test)]
#[test]
#[ignore = "manual memory benchmark"]
fn large_photo() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("input");
    if let Some(src) = std::env::var_os("KP_SAMPLE") {
        std::fs::copy(src, path).unwrap();
    } else {
        let pic = image::RgbImage::from_fn(4032, 3024, |x, y| {
            image::Rgb([(x / 16) as u8, (y / 12) as u8, ((x * y / 1000) % 256) as u8])
        });
        image::codecs::jpeg::JpegEncoder::new_with_quality(
            std::fs::File::create(&path).unwrap(),
            98,
        )
        .encode_image(&pic)
        .unwrap();
        drop(pic);
    }
    let start = std::time::Instant::now();
    let (_, _, s) = engine::process(d.path(), Options::default()).unwrap();
    println!("{} -> {} bytes in {:?}", s.before, s.after, start.elapsed());
}
#[cfg(test)]
#[tokio::test]
async fn transparent_png_and_limit() {
    use image::{
        codecs::png::{CompressionType, FilterType, PngEncoder},
        ImageEncoder,
    };
    let pic = image::RgbaImage::from_fn(500, 300, |x, y| image::Rgba([10, 20, x as u8, y as u8]));
    let mut png = vec![];
    PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::NoFilter)
        .write_image(pic.as_raw(), 500, 300, image::ExtendedColorType::Rgba8)
        .unwrap();
    let original = png.len();
    let response = tests::send(app(), png, "lossless=true").await;
    assert_eq!(response.status(), 200);
    let out = tests::bytes(response).await;
    assert!(out.len() <= original);
    assert!(image::load_from_memory(&out).unwrap().to_rgba8() == pic);
    let mut buf = std::io::Cursor::new(Vec::new());
    image::GrayImage::new(16385, 1)
        .write_to(&mut buf, image::ImageFormat::Png)
        .unwrap();
    let r = tests::send(app(), buf.into_inner(), "").await;
    assert_eq!(r.status(), 400);
}

#[cfg(test)]
#[tokio::test]
#[ignore = "run on a local PNG via KP_SAMPLE"]
async fn png_real() {
    let src = std::fs::read(std::env::var("KP_SAMPLE").unwrap()).unwrap();
    let orig = image::load_from_memory(&src).unwrap().to_rgba8();
    for opts in [
        "lossless=true",
        "lossless=true&webp=true",
        "lossless=true&webp=true&deep=true",
        "lossless=true&deep=true",
        "webp=false",
        "webp=true",
        "webp=true&kb=500",
        "webp=true&kb=200",
        "webp=true&kb=1",
    ] {
        let t = std::time::Instant::now();
        let res = tests::send(app(), src.clone(), opts).await;
        assert_eq!(res.status(), 200);
        let headers = res.headers().clone();
        let data = tests::bytes(res).await;
        let elapsed = t.elapsed();
        let result = image::load_from_memory(&data).unwrap().to_rgba8();
        assert_eq!(orig.dimensions(), result.dimensions());
        let mut max_delta = 0;
        let mut sum = 0u64;
        for (x, y) in orig.pixels().zip(result.pixels()) {
            assert_eq!(x[3], y[3]);
            for c in 0..3 {
                let d = x[c].abs_diff(y[c]);
                max_delta = max_delta.max(d);
                sum += u64::from(d).pow(2)
            }
        }
        let rms = (sum as f64 / (orig.len() / 4 * 3) as f64).sqrt();
        println!(
            "{opts}: {} -> {} {:?}, {elapsed:?}, max={max_delta}, rms={rms:.2}, missed={:?}",
            src.len(),
            data.len(),
            headers["x-format"],
            headers["x-missed"]
        );
        if opts.starts_with("lossless=true") {
            assert_eq!(max_delta, 0)
        } else {
            assert!(data.len() < src.len())
        }
    }
}

#[cfg(test)]
#[tokio::test]
async fn png_upload_boundary() {
    use image::{
        codecs::png::{CompressionType, FilterType, PngEncoder},
        ImageEncoder,
    };
    // A real 48 MiB PNG, then one legal ancillary chunk to reach exactly 50 MiB.
    let mut data = Vec::new();
    let w = 4096;
    let h = 4096;
    PngEncoder::new_with_quality(
        &mut data,
        CompressionType::Uncompressed,
        FilterType::NoFilter,
    )
    .write_image(
        &vec![130; w * h * 3],
        w as u32,
        h as u32,
        image::ExtendedColorType::Rgb8,
    )
    .unwrap();
    let end = data.split_off(data.len() - 12);
    let pad = 50 * MB as usize - data.len() - end.len() - 12;
    data.extend_from_slice(&(pad as u32).to_be_bytes());
    let start = data.len();
    data.extend_from_slice(b"ruSt");
    data.resize(start + 4 + pad, 0);
    data.extend_from_slice(&crc32fast::hash(&data[start..]).to_be_bytes());
    data.extend_from_slice(&end);
    assert_eq!(data.len(), 50 * MB as usize);
    let res = tests::send(app(), data, "webp=false").await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["x-reduced"], "1");
    let out = tests::bytes(res).await;
    assert!(out.len() < 1024 * 1024);
    assert_eq!(image::load_from_memory(&out).unwrap().width(), 4096);
    let too_big = tests::send(app(), vec![0; 50 * MB as usize + 1], "").await;
    assert_eq!(too_big.status(), 413);
}

#[cfg(test)]
#[tokio::test]
async fn export_formats_and_extreme() {
    let pic = image::RgbaImage::from_fn(240, 160, |x, y| {
        image::Rgba([x as u8, y as u8, (x ^ y) as u8, if x < 12 { 0 } else { 255 }])
    });
    let mut png_buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(pic)
        .write_to(&mut png_buf, image::ImageFormat::Png)
        .unwrap();
    let png_src = png_buf.into_inner();

    let r_webp = tests::send(app(), png_src.clone(), "format=webp").await;
    assert_eq!(r_webp.status(), 200);
    assert_eq!(r_webp.headers()["x-format"], "webp");
    assert_eq!(r_webp.headers()["x-original-format"], "png");
    assert_eq!(r_webp.headers()["x-resized"], "0");
    let webp_data = tests::bytes(r_webp).await;
    assert_eq!(image::load_from_memory(&webp_data).unwrap().width(), 240);

    let r_jpg = tests::send(app(), png_src.clone(), "format=jpg&extreme=true").await;
    assert_eq!(r_jpg.status(), 200);
    assert_eq!(r_jpg.headers()["x-format"], "jpg");
    assert_eq!(r_jpg.headers()["x-original-format"], "png");
    let jpg_data = tests::bytes(r_jpg).await;
    let jpg_img = image::load_from_memory(&jpg_data).unwrap().to_rgb8();
    assert_eq!(jpg_img.dimensions(), (240, 160));
    let p = jpg_img.get_pixel(2, 2);
    assert!(p[0] > 240 && p[1] > 240 && p[2] > 240);

    let r_png = tests::send(app(), jpg_data, "format=png").await;
    assert_eq!(r_png.status(), 200);
    assert_eq!(r_png.headers()["x-format"], "png");
    assert_eq!(r_png.headers()["x-original-format"], "jpg");
    assert_eq!(r_png.headers()["x-resized"], "0");

    let r_bad = tests::send(app(), png_src, "format=bmp").await;
    assert_eq!(r_bad.status(), 400);
}
