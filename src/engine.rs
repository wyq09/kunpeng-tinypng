use anyhow::{bail, ensure, Result};
use kp_image::{check_zip, compress_image, Config, OutputFormat};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read, Seek, Write},
    path::Path,
    time::Instant,
};
use zip::{write::FileOptions, CompressionMethod, ZipArchive, ZipWriter};

pub const MB: u64 = 1024 * 1024;
const SINGLE: u64 = 50 * MB;

#[derive(Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub kb: u64,
    pub lossless: bool,
    pub webp: bool,
    pub deep: bool,
    pub extreme: bool,
    pub resize: bool,
    pub format: Option<String>,
}

impl Options {
    pub fn to_config(&self) -> Result<Config> {
        let format = match self.format.as_deref() {
            Some(s) => match s.trim().to_ascii_lowercase().as_str() {
                "original" | "orig" | "keep" => OutputFormat::Original,
                "auto" => OutputFormat::Auto,
                "webp" => OutputFormat::WebP,
                "jpg" | "jpeg" => OutputFormat::Jpeg,
                "png" => OutputFormat::Png,
                _ => bail!("导出格式仅支持 original / auto / webp / jpg / png"),
            },
            None => {
                if self.webp {
                    OutputFormat::Auto
                } else {
                    OutputFormat::Original
                }
            }
        };
        let lossless = self.lossless || self.deep;
        let cfg = Config {
            target: (self.kb as usize).saturating_mul(1024),
            lossless,
            deep: self.deep,
            extreme: self.extreme && !lossless,
            keep: format == OutputFormat::Original,
            format,
            resize: self.resize && self.kb > 0 && !lossless,
            dest: None,
        };
        cfg.check()?;
        Ok(cfg)
    }
}

#[derive(Default)]
pub struct Stats {
    pub count: u64,
    pub reduced: u64,
    pub converted: u64,
    pub resized: u64,
    pub original_format: Option<&'static str>,
    pub skipped: u64,
    pub missed: u64,
    pub before: u64,
    pub after: u64,
}

fn one(dir: &Path, opt: &Options, stats: &mut Stats) -> Result<(&'static str, File)> {
    let cfg = opt.to_config()?;
    let src = dir.join("input");
    let before_len = fs::metadata(&src)?.len();
    let out = compress_image(&src, &cfg)?;
    let after_len = out.bytes.len() as u64;
    let unchanged = after_len == before_len && out.ext == out.original_ext;

    let file = if unchanged {
        File::open(&src)?
    } else {
        let mut tmp = tempfile::tempfile()?;
        tmp.write_all(&out.bytes)?;
        tmp.rewind()?;
        tmp
    };

    stats.count += 1;
    stats.reduced += u64::from(after_len < before_len);
    stats.converted += u64::from(out.ext != out.original_ext);
    stats.resized += u64::from(out.wh != out.original);
    stats.original_format = Some(out.original_ext);
    stats.before += before_len;
    stats.after += after_len;
    if cfg.target > 0 && out.bytes.len() > cfg.target {
        stats.missed += 1;
    }
    Ok((out.ext, file))
}

pub fn process(dir: &Path, opt: Options) -> Result<(&'static str, File, Stats)> {
    opt.to_config()?;
    let path = dir.join("input");
    let mut f = File::open(&path)?;
    let mut magic = [0; 4];
    f.read_exact(&mut magic)?;
    let mut stats = Stats::default();
    if &magic != b"PK\x03\x04" {
        let (ext, out) = one(dir, &opt, &mut stats)?;
        return Ok((ext, out, stats));
    }
    check_zip(&mut f)?;
    let mut archive = ZipArchive::new(f)?;
    fs::remove_file(&path)?;
    let mut out = ZipWriter::new(tempfile::tempfile()?);
    let mut names = HashSet::new();
    let mut total = 0;
    let start = Instant::now();
    for i in 0..archive.len() {
        ensure!(
            start.elapsed().as_secs() < 180,
            "处理时间过长，请拆分压缩包"
        );
        let Ok(mut entry) = archive.by_index(i) else {
            stats.skipped += 1;
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().to_owned();
        let lower = name.to_lowercase();
        if entry.enclosed_name().is_none()
            || name.len() > 512
            || name.contains(['\\', ':'])
            || name.chars().any(char::is_control)
            || name
                .split('/')
                .any(|a| a.is_empty() || a.starts_with('.') || a == "__MACOSX")
            || ![".png", ".jpg", ".jpeg", ".webp"]
                .iter()
                .any(|e| lower.ends_with(e))
            || entry.size() > SINGLE
        {
            stats.skipped += 1;
            continue;
        }
        ensure!(stats.count < 60, "每包最多 60 张图片");
        let expected = entry.size();
        let copied = io::copy(
            &mut entry.by_ref().take(SINGLE + 1),
            &mut File::create(&path)?,
        )?;
        total += copied;
        ensure!(
            copied == expected && total <= 100 * MB,
            "解压大小异常或超过 100 MB"
        );
        // Bound high-effort search on archives so an early photo cannot consume the whole batch.
        let batch = Options {
            deep: opt.deep && start.elapsed().as_secs() < 55,
            ..opt.clone()
        };
        let Ok((ext, mut result)) = one(dir, &batch, &mut stats) else {
            stats.skipped += 1;
            continue;
        };
        let stem = name.rsplit_once('.').unwrap().0;
        let mut key = format!("{stem}.{ext}");
        let mut id = 1;
        while !names.insert(key.to_lowercase()) {
            id += 1;
            key = format!("{stem}-{id}.{ext}")
        }
        out.start_file(
            key,
            FileOptions::default().compression_method(CompressionMethod::Stored),
        )?;
        io::copy(&mut result, &mut out)?;
    }
    ensure!(stats.count > 0, "ZIP 中没有可处理的图片");
    let mut file = out.finish()?;
    file.rewind()?;
    Ok(("zip", file, stats))
}
