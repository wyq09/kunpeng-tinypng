use crate::{png_zip::png_encode, Config, OutputFormat, MB};
use anyhow::{bail, ensure, Result};
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageFormat as F, ImageReader, RgbaImage};
use mozjpeg_rs::{Encoder as MozEncoder, Preset, Subsampling};
use std::{fs, io::Write, num::NonZeroU64, path::Path, ptr};

extern "C" {
    fn kp_free(buf: *mut u8, jpeg: i32);
    fn kp_optimize(src: *const u8, len: usize, progressive: i32, out: *mut *mut u8) -> usize;
    fn kp_webp(
        src: *const u8,
        w: i32,
        h: i32,
        q: i32,
        level: i32,
        icc: *const u8,
        icc_len: usize,
        exif: *const u8,
        exif_len: usize,
        out: *mut *mut u8,
    ) -> usize;
}

struct Buffer(*mut u8, i32);
impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe { kp_free(self.0, self.1) }
    }
}
impl Buffer {
    fn copy(&self, len: usize) -> Result<Vec<u8>> {
        ensure!(len > 0 && !self.0.is_null(), "编码器未产生有效结果");
        Ok(unsafe { std::slice::from_raw_parts(self.0, len) }.to_vec())
    }
}

struct Meta {
    icc: Vec<u8>,
    exif: Vec<u8>,
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn push_png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
    let c = crc32(&out[start..]);
    out.extend_from_slice(&c.to_be_bytes());
}

fn paeth_predictor(a: u8, b: u8, c: u8) -> u8 {
    let a = a as i32;
    let b = b as i32;
    let c = c as i32;
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

fn filter_indexed_rows(pixels: &[u8], w: usize, h: usize, filter: u8) -> Vec<u8> {
    let mut raw = Vec::with_capacity(h * (w + 1));
    for y in 0..h {
        raw.push(filter);
        let row = &pixels[y * w..(y + 1) * w];
        let prev = if y > 0 {
            Some(&pixels[(y - 1) * w..y * w])
        } else {
            None
        };
        match filter {
            0 => raw.extend_from_slice(row),
            1 => {
                for x in 0..w {
                    let a = if x > 0 { row[x - 1] } else { 0 };
                    raw.push(row[x].wrapping_sub(a));
                }
            }
            2 => {
                for x in 0..w {
                    let b = prev.map_or(0, |p| p[x]);
                    raw.push(row[x].wrapping_sub(b));
                }
            }
            4 => {
                for x in 0..w {
                    let a = if x > 0 { row[x - 1] } else { 0 };
                    let b = prev.map_or(0, |p| p[x]);
                    let c = if x > 0 { prev.map_or(0, |p| p[x - 1]) } else { 0 };
                    raw.push(row[x].wrapping_sub(paeth_predictor(a, b, c)));
                }
            }
            _ => raw.extend_from_slice(row),
        }
    }
    raw
}

fn zlib_flate(data: &[u8]) -> Result<Vec<u8>> {
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(data)?;
    Ok(enc.finish()?)
}

fn zlib_zopfli(data: &[u8], iterations: u64) -> Result<Vec<u8>> {
    let opts = zopfli::Options {
        iteration_count: NonZeroU64::new(iterations.max(1)).unwrap(),
        ..Default::default()
    };
    let mut out = Vec::new();
    let mut enc = zopfli::ZlibEncoder::new(opts, zopfli::BlockType::Dynamic, &mut out)?;
    enc.write_all(data)?;
    enc.finish()?;
    Ok(out)
}

fn encode_png_quantized(
    rgba: &RgbaImage,
    icc: &[u8],
    max_colors: u32,
    min_q: u8,
    max_q: u8,
    dither: f32,
    zopfli_iters: u64,
) -> Result<Vec<u8>> {
    let (w, h) = rgba.dimensions();
    let raw = rgba.as_raw();
    let pixels_rgba: Vec<imagequant::RGBA> = raw
        .chunks_exact(4)
        .map(|c| imagequant::RGBA::new(c[0], c[1], c[2], c[3]))
        .collect();

    let mut liq = imagequant::new();
    // Speed 1 = highest visual quality & deterministic palette selection.
    liq.set_speed(1)?;
    liq.set_max_colors(max_colors)?;
    liq.set_quality(min_q, max_q)?;

    let mut img = liq.new_image_borrowed(&pixels_rgba, w as usize, h as usize, 0.0)?;
    let mut res = match liq.quantize(&mut img) {
        Ok(r) => r,
        Err(_) => {
            liq.set_quality(0, max_q)?;
            liq.quantize(&mut img)?
        }
    };
    res.set_dithering_level(dither)?;
    let (palette, indices) = res.remapped(&mut img)?;

    // Choose best scanline filter via fast deflate, then refine winner with Zopfli.
    let mut best_filter = 0u8;
    let mut best_raw = filter_indexed_rows(&indices, w as usize, h as usize, 0);
    let mut best_idat = zlib_flate(&best_raw)?;
    for f in [1u8, 2u8, 4u8] {
        let candidate_raw = filter_indexed_rows(&indices, w as usize, h as usize, f);
        let candidate_idat = zlib_flate(&candidate_raw)?;
        if candidate_idat.len() < best_idat.len() {
            best_idat = candidate_idat;
            best_raw = candidate_raw;
            best_filter = f;
        }
    }
    let _ = best_filter;
    if zopfli_iters > 0 && best_raw.len() <= 8 * 1024 * 1024 {
        if let Ok(z_idat) = zlib_zopfli(&best_raw, zopfli_iters) {
            if z_idat.len() < best_idat.len() {
                best_idat = z_idat;
            }
        }
    }

    let mut out = Vec::with_capacity(best_idat.len() + 1024);
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    // IHDR: width, height, bit_depth=8, color_type=3 (Indexed), comp=0, filter=0, interlace=0
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 3, 0, 0, 0]);
    push_png_chunk(&mut out, b"IHDR", &ihdr);

    // Preserve ICC profile if present and reasonable (< 16 KB)
    if !icc.is_empty() && icc.len() <= 16384 {
        if let Ok(z_icc) = zlib_flate(icc) {
            let mut iccp = Vec::with_capacity(z_icc.len() + 6);
            iccp.extend_from_slice(b"icc\0\0");
            iccp.extend_from_slice(&z_icc);
            push_png_chunk(&mut out, b"iCCP", &iccp);
        }
    }

    // PLTE
    let mut plte = Vec::with_capacity(palette.len() * 3);
    for c in &palette {
        plte.push(c.r);
        plte.push(c.g);
        plte.push(c.b);
    }
    push_png_chunk(&mut out, b"PLTE", &plte);

    // tRNS (only if any palette entry has alpha < 255)
    let mut trns: Vec<u8> = palette.iter().map(|c| c.a).collect();
    while trns.last() == Some(&255) {
        trns.pop();
    }
    if !trns.is_empty() {
        push_png_chunk(&mut out, b"tRNS", &trns);
    }

    push_png_chunk(&mut out, b"IDAT", &best_idat);
    push_png_chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

impl Meta {
    fn webp(&self, pic: &RgbaImage, q: i32, level: i32, strip_exif: bool) -> Result<Vec<u8>> {
        let mut b = Buffer(ptr::null_mut(), 0);
        let (w, h) = pic.dimensions();
        ensure!(w <= 16383 && h <= 16383, "超过 WebP 尺寸上限");
        let exif = if strip_exif { &[][..] } else { &self.exif[..] };
        let icc = if self.icc.len() <= 16384 {
            &self.icc[..]
        } else {
            &[][..]
        };
        let n = unsafe {
            kp_webp(
                pic.as_ptr(),
                w as i32,
                h as i32,
                q,
                level,
                icc.as_ptr(),
                icc.len(),
                exif.as_ptr(),
                exif.len(),
                &mut b.0,
            )
        };
        b.copy(n)
    }

    fn jpeg(&self, pic: &DynamicImage, q: i32, strip_exif: bool) -> Result<Vec<u8>> {
        let rgb = pic.to_rgb8();
        let (w, h) = rgb.dimensions();
        let mut enc = MozEncoder::new(Preset::ProgressiveSmallest)
            .quality(q.clamp(1, 100) as u8)
            .subsampling(Subsampling::S420);
        if !self.icc.is_empty() && self.icc.len() <= 16384 {
            enc = enc.icc_profile(self.icc.clone());
        }
        if !strip_exif && !self.exif.is_empty() && self.exif.len() <= 16384 {
            enc = enc.exif_data(self.exif.clone());
        }
        Ok(enc.encode_rgb(rgb.as_raw(), w, h)?)
    }

    fn png_lossless(&self, pic: &DynamicImage, deep: bool) -> Result<Vec<u8>> {
        let mut data = Vec::new();
        let mut enc = image::codecs::png::PngEncoder::new_with_quality(
            &mut data,
            if deep {
                image::codecs::png::CompressionType::Best
            } else {
                image::codecs::png::CompressionType::Default
            },
            image::codecs::png::FilterType::Adaptive,
        );
        enc.set_icc_profile(self.icc.clone())?;
        enc.set_exif_metadata(self.exif.clone())?;
        pic.write_with_encoder(enc)?;
        Ok(data)
    }
}

fn flatten_to_rgb(pic: &DynamicImage) -> DynamicImage {
    let rgba = pic.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut rgb = image::RgbImage::new(w, h);
    for (x, y, p) in rgba.enumerate_pixels() {
        let a = p[3] as u32;
        let inv = 255 - a;
        let r = ((p[0] as u32 * a + 255 * inv + 127) / 255) as u8;
        let g = ((p[1] as u32 * a + 255 * inv + 127) / 255) as u8;
        let b = ((p[2] as u32 * a + 255 * inv + 127) / 255) as u8;
        rgb.put_pixel(x, y, image::Rgb([r, g, b]));
    }
    DynamicImage::ImageRgb8(rgb)
}

pub struct Output {
    pub bytes: Vec<u8>,
    pub ext: &'static str,
    pub original_ext: &'static str,
    pub wh: (u32, u32),
    pub original: (u32, u32),
}

impl Output {
    fn prefer(&mut self, data: Vec<u8>, ext: &'static str, wh: (u32, u32)) {
        if !data.is_empty() && data.len() < self.bytes.len() {
            self.bytes = data;
            self.ext = ext;
            self.wh = wh;
        }
    }
}

fn encode_target(
    mut encode: impl FnMut(i32) -> Result<Vec<u8>>,
    target: usize,
    default: i32,
    min_q: i32,
) -> Result<Vec<u8>> {
    let mut best = encode(default)?;
    if target == 0 || best.len() <= target {
        return Ok(best);
    }
    let mut low = min_q;
    let mut high = default - 1;
    while low <= high {
        let q = (low + high) / 2;
        let data = encode(q)?;
        if data.len() <= target {
            best = data;
            low = q + 1;
        } else {
            if data.len() < best.len() {
                best = data;
            }
            high = q - 1;
        }
    }
    Ok(best)
}

fn encode_png_smart(rgba: &RgbaImage, icc: &[u8], c: &Config) -> Result<Vec<u8>> {
    let zopfli_iters = if c.extreme { 10 } else { 5 };
    let presets: &[(u32, u8, u8, f32)] = if c.extreme {
        &[
            (80, 15, 58, 0.18),
            (64, 10, 48, 0.15),
            (48, 0, 40, 0.12),
            (32, 0, 32, 0.08),
        ]
    } else {
        &[
            (192, 35, 72, 0.30),
            (128, 20, 62, 0.25),
            (96, 10, 52, 0.20),
            (64, 0, 42, 0.15),
            (32, 0, 32, 0.10),
        ]
    };

    let (mc, mq, xq, d) = presets[0];
    let mut best = encode_png_quantized(rgba, icc, mc, mq, xq, d, zopfli_iters)?;
    if c.target == 0 || best.len() <= c.target {
        return Ok(best);
    }
    for &(mc, mq, xq, d) in &presets[1..] {
        let candidate = encode_png_quantized(rgba, icc, mc, mq, xq, d, zopfli_iters)?;
        if candidate.len() < best.len() {
            best = candidate;
        }
        if best.len() <= c.target {
            break;
        }
    }
    Ok(best)
}

pub fn compress(src: &Path, c: &Config) -> Result<Output> {
    let reader = ImageReader::open(src)?.with_guessed_format()?;
    let fmt = reader.format().ok_or_else(|| anyhow::anyhow!("未知格式"))?;
    let ext = match fmt {
        F::Png => "png",
        F::Jpeg => "jpg",
        F::WebP => "webp",
        _ => bail!("只支持静态 PNG、JPEG、WebP"),
    };
    let (w, h) = reader.into_dimensions()?;
    let pixels = w as u64 * h as u64;
    ensure!(
        pixels > 0 && pixels <= 20_000_000 && w <= 16384 && h <= 16384,
        "超过 2000 万像素或单边 16384 限制"
    );
    let bytes = fs::read(src)?;
    let orig_len = bytes.len();
    ensure!(orig_len <= 50 * MB as usize, "单图超过 50 MB");
    let mut best = Output {
        bytes,
        ext,
        original_ext: ext,
        wh: (w, h),
        original: (w, h),
    };
    let mut sixteen = false;
    if fmt == F::Png {
        let r = png::Decoder::new(std::io::Cursor::new(&best.bytes)).read_info()?;
        ensure!(r.info().animation_control.is_none(), "不支持 APNG");
        sixteen = r.info().bit_depth == png::BitDepth::Sixteen;
    } else if fmt == F::WebP {
        ensure!(
            !image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(&best.bytes))?
                .has_animation(),
            "不支持动态 WebP"
        )
    }

    let out_fmt = c.effective_format();
    let explicit_convert = match out_fmt {
        OutputFormat::WebP => fmt != F::WebP,
        OutputFormat::Jpeg => fmt != F::Jpeg,
        OutputFormat::Png => fmt != F::Png,
        OutputFormat::Auto | OutputFormat::Original => false,
    };
    let satisfied = |b: &Output| c.target > 0 && b.bytes.len() <= c.target;
    if !explicit_convert && satisfied(&best) {
        ImageReader::open(src)?.with_guessed_format()?.decode()?;
        return Ok(best);
    }

    let default_jpg_q = if c.extreme { 55 } else { 70 };
    let min_jpg_q = if c.extreme { 28 } else { 42 };
    let default_webp_q = if c.extreme { 48 } else { 74 };
    let min_webp_q = if c.extreme { 25 } else { 40 };
    let strip_exif = !c.lossless;

    // --- EXPLICIT CROSS-FORMAT CONVERSION ---
    if explicit_convert {
        let mut decoder = ImageReader::open(src)?
            .with_guessed_format()?
            .into_decoder()?;
        let meta = Meta {
            icc: decoder.icc_profile()?.unwrap_or_default(),
            exif: decoder.exif_metadata()?.unwrap_or_default(),
        };
        let pic = DynamicImage::from_decoder(decoder)?;
        let mut converted = match out_fmt {
            OutputFormat::WebP => {
                let rgba = pic.to_rgba8();
                let data = if c.lossless {
                    let mut smallest: Option<Vec<u8>> = None;
                    for level in if c.deep && pixels <= 2_000_000 {
                        &[6, 9][..]
                    } else if pixels <= 4_000_000 {
                        &[6]
                    } else {
                        &[3]
                    } {
                        let d = meta.webp(&rgba, 100, *level, false)?;
                        if smallest.as_ref().is_none_or(|s| d.len() < s.len()) {
                            smallest = Some(d);
                        }
                    }
                    smallest.unwrap()
                } else {
                    let mut d = encode_target(
                        |q| meta.webp(&rgba, q, 0, strip_exif),
                        c.target,
                        default_webp_q,
                        min_webp_q,
                    )?;
                    // Prevent PNG/JPG -> WebP bloat when no target is set: try lossless WebP or lower Q if larger than source.
                    if c.target == 0 && d.len() >= orig_len {
                        if let Ok(ll) = meta.webp(&rgba, 100, 6, strip_exif) {
                            if ll.len() < d.len() {
                                d = ll;
                            }
                        }
                        if d.len() >= orig_len {
                            for q in [68, 58, 48] {
                                if let Ok(cand) = meta.webp(&rgba, q, 0, strip_exif) {
                                    if cand.len() < d.len() {
                                        d = cand;
                                    }
                                    if d.len() < orig_len {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    d
                };
                Output {
                    bytes: data,
                    ext: "webp",
                    original_ext: ext,
                    wh: (w, h),
                    original: (w, h),
                }
            }
            OutputFormat::Jpeg => {
                let rgb = flatten_to_rgb(&pic);
                let data = if c.lossless {
                    let raw = meta.jpeg(&rgb, 94, false)?;
                    let mut best_jpg = raw;
                    for progressive in 0..=i32::from(c.deep) {
                        let mut b = Buffer(ptr::null_mut(), 1);
                        let len = unsafe {
                            kp_optimize(best_jpg.as_ptr(), best_jpg.len(), progressive, &mut b.0)
                        };
                        if let Ok(opt) = b.copy(len) {
                            if opt.len() < best_jpg.len() {
                                best_jpg = opt;
                            }
                        }
                    }
                    best_jpg
                } else {
                    encode_target(
                        |q| meta.jpeg(&rgb, q, strip_exif),
                        c.target,
                        default_jpg_q,
                        min_jpg_q,
                    )?
                };
                Output {
                    bytes: data,
                    ext: "jpg",
                    original_ext: ext,
                    wh: (w, h),
                    original: (w, h),
                }
            }
            OutputFormat::Png => {
                let data = if c.lossless || sixteen {
                    meta.png_lossless(&pic, c.deep)?
                } else {
                    let rgba = pic.to_rgba8();
                    encode_png_smart(&rgba, &meta.icc, c)?
                };
                Output {
                    bytes: data,
                    ext: "png",
                    original_ext: ext,
                    wh: (w, h),
                    original: (w, h),
                }
            }
            OutputFormat::Auto | OutputFormat::Original => unreachable!(),
        };

        if c.resize && !satisfied(&converted) && !c.lossless && !sixteen {
            let mut scale = 1.0_f64;
            for _ in 0..10 {
                scale *= ((c.target as f64 / converted.bytes.len() as f64).sqrt() * 0.93).min(0.85);
                let ww = ((w as f64 * scale) as u32).max(1);
                let hh = ((h as f64 * scale) as u32).max(1);
                let smaller = pic.resize_exact(ww, hh, image::imageops::FilterType::Lanczos3);
                match out_fmt {
                    OutputFormat::WebP => {
                        let rgba = smaller.into_rgba8();
                        converted.prefer(
                            encode_target(
                                |q| meta.webp(&rgba, q, 0, strip_exif),
                                c.target,
                                default_webp_q,
                                min_webp_q,
                            )?,
                            "webp",
                            (ww, hh),
                        );
                    }
                    OutputFormat::Jpeg => {
                        let rgb = flatten_to_rgb(&smaller);
                        converted.prefer(
                            encode_target(
                                |q| meta.jpeg(&rgb, q, strip_exif),
                                c.target,
                                default_jpg_q,
                                min_jpg_q,
                            )?,
                            "jpg",
                            (ww, hh),
                        );
                    }
                    OutputFormat::Png => {
                        let rgba = smaller.into_rgba8();
                        converted.prefer(
                            encode_png_smart(&rgba, &meta.icc, c)?,
                            "png",
                            (ww, hh),
                        );
                    }
                    _ => {}
                }
                if satisfied(&converted) || ww == 1 && hh == 1 {
                    break;
                }
            }
        }
        return Ok(converted);
    }

    // --- ORIGINAL OR AUTO FORMAT ---
    let keep_format = out_fmt != OutputFormat::Auto;
    let allow_webp = (!keep_format || fmt == F::WebP) && !sixteen && w < 16384 && h < 16384;

    if fmt == F::Png && (c.lossless || sixteen) {
        use png::Filter::*;
        let tmp = tempfile::tempdir()?;
        let candidate = tmp.path().join("out");
        let filters = &[Adaptive, Paeth, Sub, Avg, Up, NoFilter];
        let passes = if c.deep { 6 } else { 2 };
        for &filter in filters.iter().take(passes) {
            png_encode(src, &candidate, 1, filter)?;
            if candidate.metadata()?.len() < best.bytes.len() as u64 {
                best.prefer(fs::read(&candidate)?, ext, (w, h));
            }
            if satisfied(&best) {
                break;
            }
        }
        if !allow_webp || satisfied(&best) {
            return Ok(best);
        }
    }

    if c.lossless && fmt == F::Jpeg {
        let data = fs::read(src)?;
        for progressive in 0..=i32::from(c.deep) {
            let mut b = Buffer(ptr::null_mut(), 1);
            let len = unsafe { kp_optimize(data.as_ptr(), data.len(), progressive, &mut b.0) };
            let output = b.copy(len)?;
            if output.len() < best.bytes.len()
                && image::load_from_memory(&output)? == image::load_from_memory(&data)?
            {
                best.prefer(output, "jpg", (w, h));
            }
        }
        return Ok(best);
    }

    let mut decoder = ImageReader::open(src)?
        .with_guessed_format()?
        .into_decoder()?;
    let meta = Meta {
        icc: decoder.icc_profile()?.unwrap_or_default(),
        exif: decoder.exif_metadata()?.unwrap_or_default(),
    };
    let pic = DynamicImage::from_decoder(decoder)?;

    if fmt == F::Png && !c.lossless && !sixteen {
        let rgba = pic.to_rgba8();
        let quant = encode_png_smart(&rgba, &meta.icc, c)?;
        best.prefer(quant, "png", (w, h));
        if (!allow_webp && !c.resize) || satisfied(&best) {
            return Ok(best);
        }
    }

    if fmt == F::Jpeg {
        best.prefer(
            encode_target(
                |q| meta.jpeg(&pic, q, strip_exif),
                c.target,
                default_jpg_q,
                min_jpg_q,
            )?,
            "jpg",
            (w, h),
        );
        if satisfied(&best) || (!c.resize && !allow_webp) {
            return Ok(best);
        }
    }

    if allow_webp {
        let rgba = pic.to_rgba8();
        if c.lossless {
            for level in if c.deep && pixels <= 2_000_000 {
                &[6, 9][..]
            } else if pixels <= 4_000_000 {
                &[6]
            } else {
                &[3]
            } {
                let data = meta.webp(&rgba, 100, *level, false)?;
                if data.len() < best.bytes.len()
                    && image::load_from_memory(&data)?.into_rgba8() == rgba
                {
                    best.prefer(data, "webp", (w, h));
                }
            }
        } else {
            best.prefer(
                encode_target(
                    |q| meta.webp(&rgba, q, 0, strip_exif),
                    c.target,
                    default_webp_q,
                    min_webp_q,
                )?,
                "webp",
                (w, h),
            );
        }
    }

    if c.resize && !satisfied(&best) && !c.lossless && !sixteen {
        let mut scale = 1.0_f64;
        for _ in 0..10 {
            scale *= ((c.target as f64 / best.bytes.len() as f64).sqrt() * 0.93).min(0.85);
            let ww = ((w as f64 * scale) as u32).max(1);
            let hh = ((h as f64 * scale) as u32).max(1);
            let smaller = pic.resize_exact(ww, hh, image::imageops::FilterType::Lanczos3);
            if allow_webp {
                let rgba = smaller.into_rgba8();
                best.prefer(
                    encode_target(
                        |q| meta.webp(&rgba, q, 0, strip_exif),
                        c.target,
                        default_webp_q,
                        min_webp_q,
                    )?,
                    "webp",
                    (ww, hh),
                );
            } else if fmt == F::Jpeg {
                best.prefer(
                    encode_target(
                        |q| meta.jpeg(&smaller, q, strip_exif),
                        c.target,
                        default_jpg_q,
                        min_jpg_q,
                    )?,
                    "jpg",
                    (ww, hh),
                );
            } else if fmt == F::Png {
                let rgba = smaller.into_rgba8();
                best.prefer(
                    encode_png_smart(&rgba, &meta.icc, c)?,
                    "png",
                    (ww, hh),
                );
            }
            if satisfied(&best) || ww == 1 && hh == 1 {
                break;
            }
        }
    }
    Ok(best)
}
