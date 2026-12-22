mod codec;
mod png_zip;
pub use codec::{compress as compress_image, Output as ImageOutput};
pub use png_zip::check_zip;
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use zip::{write::FileOptions, CompressionMethod, ZipArchive, ZipWriter};
const MB: u64 = 1024 * 1024;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutputFormat {
    #[default]
    Auto,
    Original,
    WebP,
    Jpeg,
    Png,
}
impl OutputFormat {
    pub fn ext(self) -> Option<&'static str> {
        match self {
            Self::Auto | Self::Original => None,
            Self::WebP => Some("webp"),
            Self::Jpeg => Some("jpg"),
            Self::Png => Some("png"),
        }
    }
}
#[derive(Clone, Default)]
pub struct Config {
    pub target: usize,
    pub lossless: bool,
    pub deep: bool,
    pub extreme: bool,
    pub keep: bool,
    pub format: OutputFormat,
    pub resize: bool,
    pub dest: Option<PathBuf>,
}
impl Config {
    pub fn effective_format(&self) -> OutputFormat {
        if self.format != OutputFormat::Auto {
            self.format
        } else if self.keep {
            OutputFormat::Original
        } else {
            OutputFormat::Auto
        }
    }
    pub fn check(&self) -> Result<()> {
        ensure!(self.target <= 50 * MB as usize, "目标不能超过 50 MB");
        ensure!(
            !self.resize || self.target > 0 && !self.lossless,
            "只有指定大小的智能压缩可允许缩小尺寸"
        );
        Ok(())
    }
}
fn item(name: &str, before: usize, data: &codec::Output, c: &Config) -> Value {
    let after = data.bytes.len();
    let converted = data.ext != data.original_ext;
    json!({"input":name,"before":before,"after":after,"format":data.ext,"original_format":data.original_ext,"dimensions":data.wh,"original_dimensions":data.original,
 "resized":data.wh!=data.original,"converted":converted,"status":if c.target>0&&after>c.target{"missed"}else if after==before && !converted{"unchanged"}else{"compressed"}})
}
fn archive(src: &Path, tmp: &mut NamedTempFile, c: &Config) -> Result<(Vec<Value>, Vec<String>)> {
    let mut f = File::open(src)?;
    png_zip::check_zip(&mut f)?;
    let mut zip = ZipArchive::new(f)?;
    let mut out = ZipWriter::new(tmp.as_file_mut());
    let mut names = HashSet::new();
    let mut total = 0;
    let mut rows = vec![];
    let mut skipped = vec![];
    let work = tempfile::tempdir()?;
    let path = work.path().join("input");
    for i in 0..zip.len() {
        let Ok(mut entry) = zip.by_index(i) else {
            skipped.push(format!("#{}", i + 1));
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().to_string();
        if entry.enclosed_name().is_none()
            || name.len() > 512
            || name.contains(['\\', ':'])
            || name.chars().any(char::is_control)
            || name
                .split('/')
                .any(|p| p.is_empty() || p.starts_with('.') || p == "__MACOSX")
            || !supported(Path::new(&name), false)
            || entry.size() > 50 * MB
        {
            skipped.push(name);
            continue;
        }
        ensure!(rows.len() < 60, "ZIP 图片超过 60 张");
        let expected = entry.size();
        let got = io::copy(
            &mut entry.by_ref().take(50 * MB + 1),
            &mut File::create(&path)?,
        )?;
        total += got;
        ensure!(
            got == expected && total <= 100 * MB,
            "ZIP 展开超过 100 MB 或内容损坏"
        );
        let data = match codec::compress(&path, c) {
            Ok(v) => v,
            Err(e) => {
                skipped.push(format!("{name} ({e})"));
                continue;
            }
        };
        let stem = name.rsplit_once('.').unwrap().0;
        let mut dest = format!("{stem}.{}", data.ext);
        let mut num = 1;
        while !names.insert(dest.to_lowercase()) {
            num += 1;
            dest = format!("{stem}-{num}.{}", data.ext)
        }
        out.start_file(
            &dest,
            FileOptions::default().compression_method(CompressionMethod::Stored),
        )?;
        out.write_all(&data.bytes)?;
        let mut row = item(&name, got as usize, &data, c);
        row["member"] = json!(dest);
        rows.push(row);
    }
    ensure!(!rows.is_empty(), "ZIP 中没有可处理的图片");
    out.finish()?;
    Ok((rows, skipped))
}
pub fn supported(p: &Path, zip: bool) -> bool {
    let e = p
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    matches!(e.as_str(), "png" | "jpg" | "jpeg" | "webp") || zip && e == "zip"
}
pub fn expand(p: &Path) -> Result<Vec<PathBuf>> {
    let p = p.canonicalize()?;
    if !p.is_dir() {
        return Ok(vec![p]);
    }
    let mut entries = Vec::new();
    for child in fs::read_dir(&p)? {
        let child = child?;
        let path = child.path();
        if child.file_type()?.is_file()
            && supported(&path, true)
            && !child.file_name().to_string_lossy().starts_with('.')
            && !path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .contains("-tiny")
        {
            entries.push(path)
        }
    }
    entries.sort();
    ensure!(!entries.is_empty(), "该目录顶层没有可处理的文件");
    Ok(entries)
}
pub fn process(src: &Path, c: &Config) -> Result<Value> {
    c.check()?;
    let src = src.canonicalize()?;
    let mut f = File::open(&src)?;
    let m = f.metadata()?;
    ensure!(
        m.is_file() && m.len() <= 50 * MB,
        "请输入不超过 50 MB 的文件"
    );
    let mut head = [0; 4];
    f.read_exact(&mut head)?;
    f.rewind()?;
    let dir = c.dest.as_deref().unwrap_or_else(|| src.parent().unwrap());
    fs::create_dir_all(dir)?;
    let dir = dir.canonicalize()?;
    let mut tmp = NamedTempFile::new_in(&dir).context("输出目录不可写，可指定 --out-dir")?;
    let (ext, items, skipped) = if head == *b"PK\x03\x04" {
        let (rows, skip) = archive(&src, &mut tmp, c)?;
        ("zip", rows, skip)
    } else {
        let data = codec::compress(&src, c)?;
        tmp.write_all(&data.bytes)?;
        (
            data.ext,
            vec![item(&src.to_string_lossy(), m.len() as usize, &data, c)],
            vec![],
        )
    };
    let actual = tmp.as_file().metadata()?.len();
    let stem = src.file_stem().unwrap_or_default().to_string_lossy();
    let mut saved = None;
    for i in 1..=9999 {
        let suffix = if i == 1 {
            String::new()
        } else {
            format!("-{i}")
        };
        let path = dir.join(format!("{stem}-tiny{suffix}.{ext}"));
        match tmp.persist_noclobber(&path) {
            Ok(_) => {
                saved = Some(path);
                break;
            }
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => tmp = e.file,
            Err(e) => bail!("不能保存文件 {e}"),
        }
    }
    let dest = saved.context("输出重名过多")?;
    let misses = items.iter().filter(|i| i["status"] == "missed").count();
    let changed = items
        .iter()
        .filter(|i| i["after"].as_u64() < i["before"].as_u64() || i["converted"] == true)
        .count();
    Ok(
        json!({"input":src,"output":dest,"before_bytes":m.len(),"after_bytes":actual,"target_bytes_per_image":c.target,"missed":misses,"reduced":changed,"skipped":skipped,"items":items,
 "status":if misses>0{"missed"}else if !skipped.is_empty(){"partial"}else if changed==0{"unchanged"}else{"ok"}}),
    )
}
