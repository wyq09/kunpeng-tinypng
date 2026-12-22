use anyhow::{bail, ensure, Result};
use kp_image::{expand, process, Config, OutputFormat};
use serde_json::json;
use std::{env, path::PathBuf, process::ExitCode};
fn target(raw: &str) -> Result<usize> {
    let s = raw.trim().to_ascii_lowercase();
    let i = s
        .find(|x: char| !x.is_ascii_digit() && x != '.')
        .unwrap_or(s.len());
    let factor = match s[i..].trim() {
        "" | "k" | "kb" | "kib" => 1024,
        "m" | "mb" | "mib" => 1048576,
        "b" => 1,
        _ => bail!("目标示例 200KB / 1.5MB / 100000B"),
    };
    let n = (s[..i].parse::<f64>()? * factor as f64).floor() as usize;
    ensure!(n > 0, "目标必须大于 0");
    Ok(n)
}
fn run() -> Result<u8> {
    let mut c = Config::default();
    let mut inputs = vec![];
    let mut args = env::args().skip(1);
    let mut json_mode = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                println!("kunpeng-tinypng (鲲鹏轻图) [--target 200KB] [--format original|auto|webp|jpg|png] [--keep-format] [--extreme] [--lossless | --deep] [--allow-resize] [--out-dir DIR] [--json] -- FILE/DIR ...\n纯本地压缩 PNG、JPEG、WebP 和 ZIP。目录只处理顶层。默认保持原分辨率，永不覆盖，输出在原文件旁。KB=1024 B。退出码 0 正常，1 错误，2 有图片未达标，3 有跳过项。");
                return Ok(0);
            }
            "--version" => {
                println!("kunpeng-tinypng {}", env!("CARGO_PKG_VERSION"));
                return Ok(0);
            }
            "--target" | "-t" => {
                c.target = target(&args.next().ok_or_else(|| anyhow::anyhow!("缺少目标大小"))?)?
            }
            "--out-dir" | "-o" => {
                c.dest = Some(
                    args.next()
                        .ok_or_else(|| anyhow::anyhow!("缺少输出目录"))?
                        .into(),
                )
            }
            "--lossless" => {
                c.lossless = true;
                c.extreme = false;
            }
            "--deep" => {
                c.deep = true;
                c.lossless = true;
                c.extreme = false;
            }
            "--extreme" => {
                c.extreme = true;
                c.lossless = false;
                c.deep = false;
            }
            "--keep-format" => c.keep = true,
            "--format" | "-f" => {
                let raw = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("缺少导出格式"))?
                    .to_ascii_lowercase();
                c.format = match raw.as_str() {
                    "auto" => OutputFormat::Auto,
                    "original" | "orig" | "keep" => OutputFormat::Original,
                    "webp" => OutputFormat::WebP,
                    "jpg" | "jpeg" => OutputFormat::Jpeg,
                    "png" => OutputFormat::Png,
                    _ => bail!("导出格式支持 auto / original / webp / jpg / png"),
                };
            }
            "--allow-resize" => c.resize = true,
            "--json" => json_mode = true,
            "--" => {
                inputs.extend(args.map(PathBuf::from));
                break;
            }
            a if a.starts_with('-') => bail!("未知参数 {a}"),
            _ => inputs.push(PathBuf::from(a)),
        }
    }
    c.check()?;
    ensure!(!inputs.is_empty(), "请指定图片、ZIP 或文件夹，查看 --help");
    let mut code = 0;
    let mut emit = |path: &std::path::Path, r: Result<serde_json::Value>| match r {
        Err(e) => {
            code = 1;
            println!(
                "{}",
                json!({"status":"error","input":path,"error":format!("{e:#}")})
            )
        }
        Ok(v) => {
            if v["status"] == "missed" && code != 1 {
                code = 2
            }
            if v["status"] == "partial" && code == 0 {
                code = 3
            }
            if json_mode {
                println!("{v}")
            } else {
                println!(
                    "{} → {}  {} B → {} B  {} (未达标 {}，跳过 {})",
                    path.display(),
                    v["output"].as_str().unwrap_or_default(),
                    v["before_bytes"],
                    v["after_bytes"],
                    v["status"],
                    v["missed"],
                    v["skipped"].as_array().unwrap().len()
                )
            }
        }
    };
    for input in inputs {
        match expand(&input) {
            Ok(paths) => {
                for p in paths {
                    emit(&p, process(&p, &c))
                }
            }
            Err(e) => emit(&input, Err(e)),
        }
    }
    Ok(code)
}
fn main() -> ExitCode {
    match run() {
        Ok(code) => code.into(),
        Err(e) => {
            println!("{}", json!({"status":"error","error":format!("{e:#}")}));
            1.into()
        }
    }
}
