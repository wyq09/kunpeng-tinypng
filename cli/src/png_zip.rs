// Independent snapshot of the Web server's streaming PNG and ZIP validation routines.
use crate::MB;
use anyhow::{ensure, Result};
use std::{
    fs::File,
    io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::Path,
};
// Keep only the current scanline in memory for non-interlaced PNG.
pub fn png_encode(src: &Path, tmp: &Path, step: u8, filter: png::Filter) -> Result<()> {
    use png::{BitDepth, ColorType, Decoder, DeflateCompression, Encoder, Info, Transformations};
    let mut decoder = Decoder::new(BufReader::new(File::open(src)?));
    decoder.set_transformations(Transformations::EXPAND);
    let mut reader = decoder.read_info()?;
    let input = reader.info();
    let (w, h) = (input.width, input.height);
    let (color, depth) = reader.output_color_type();
    let mut info = Info::with_size(w, h);
    info.color_type = color;
    info.bit_depth = depth;
    info.source_gamma = input.source_gamma;
    info.source_chromaticities = input.source_chromaticities;
    info.srgb = input.srgb;
    info.icc_profile = input.icc_profile.clone();
    info.exif_metadata = input.exif_metadata.clone();
    let mut enc = Encoder::with_info(BufWriter::new(File::create(tmp)?), info)?;
    enc.set_filter(filter);
    enc.set_deflate_compression(DeflateCompression::Level(if step == 1 { 8 } else { 6 }));
    let mut writer = enc.write_header()?;
    let mut stream = writer.stream_writer_with_size(64 * 1024)?;
    let stride = color.samples();
    let channels =
        stride - usize::from(matches!(color, ColorType::Rgba | ColorType::GrayscaleAlpha));
    let lut: [u8; 256] = std::array::from_fn(|v| {
        let s = step as usize;
        if v == 255 {
            255
        } else {
            ((v + s / 2) / s * s).min(255) as u8
        }
    });
    let mut row = Vec::new();
    let mut write_row = |data: &[u8]| -> Result<()> {
        if step == 1 || depth == BitDepth::Sixteen {
            stream.write_all(data)?;
        } else {
            row.clear();
            row.extend_from_slice(data);
            for px in row.chunks_exact_mut(stride) {
                for c in &mut px[..channels] {
                    *c = lut[*c as usize]
                }
            }
            stream.write_all(&row)?;
        }
        Ok(())
    };
    if input.interlaced {
        let len = reader
            .output_buffer_size()
            .ok_or_else(|| anyhow::anyhow!("像素过多"))?;
        ensure!(len <= 160 * MB as usize, "图片展开过大");
        let mut data = vec![0; len];
        let frame = reader.next_frame(&mut data)?;
        for line in data[..frame.buffer_size()].chunks_exact(frame.line_size) {
            write_row(line)?
        }
    } else {
        while let Some(scan) = reader.next_row()? {
            write_row(scan.data())?
        }
    }
    reader.finish()?;
    stream.finish()?;
    writer.finish()?;
    Ok(())
}
// Bound central directory allocation before passing an untrusted archive to zip.
pub fn check_zip(file: &mut File) -> Result<()> {
    let n = file.metadata()?.len();
    ensure!(n >= 22, "ZIP 文件不完整");
    file.seek(SeekFrom::End(-22))?;
    let mut b = [0; 22];
    file.read_exact(&mut b)?;
    let u16at = |i| u16::from_le_bytes([b[i], b[i + 1]]);
    let u32at = |i| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as u64;
    ensure!(
        &b[..4] == b"PK\x05\x06"
            && u16at(20) == 0
            && u16at(10) <= 150
            && u16at(8) == u16at(10)
            && u32at(12) <= MB
            && u32at(12) + u32at(16) == n - 22,
        "仅支持无注释的普通 ZIP，最多 150 个条目"
    );
    if n >= 42 {
        file.seek(SeekFrom::End(-42))?;
        file.read_exact(&mut b[..4])?;
        ensure!(&b[..4] != b"PK\x06\x07", "不支持 ZIP64")
    }
    file.rewind()?;
    Ok(())
}
