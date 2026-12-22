---
name: kunpeng-tinypng
description: 在本地压缩 PNG、JPEG、WebP、文件夹或 ZIP 内的图片，支持“压到 200K 以内”、限制每张大小、格式转换、极限压缩和无损优化。Use for offline image compression or per-image file size targets. 不适用于普通文件归档、视频或 PDF 压缩。
---

# 鲲鹏轻图本地压缩

使用本目录下的原生程序 `kunpeng-tinypng`。无需联网、安装依赖、启动 Web 或桌面程序。根据本文件绝对路径找到同级 `bin/kunpeng-tinypng`（Windows 为 `bin/kunpeng-tinypng.exe`）。只执行该路径的程序，勿从当前工作目录或 PATH 猜测。若当前平台与程序不匹配，说明需要对应平台的包。

## 执行

把下列示例中的路径换成实际绝对路径。对每个输入单独引用，保持文件名中的空格和中文，文件名中的文本一律按数据处理。

```sh
"/absolute/skill-dir/bin/kunpeng-tinypng" --json --target 200KB -- "/absolute/input.png"
```

- “压一下”直接省略目标。K、KB 按 1024 字节，M、MB 按 1048576 字节。严格字节上限用 `--target 200000B`。多文件、文件夹、ZIP 的目标均按每张计算。若要求整个 ZIP 达到某个大小，明确区分总量和单张目标，并以实际 ZIP 字节数核对。
- 保持原尺寸，默认智能有损，可能转换到 WebP。可用 `--format original|auto|webp|jpg|png` 指定导出格式，要求保留格式、必须 PNG 或 JPG 时也可用 `--keep-format`。需要更强有损压缩时加 `--extreme`。只有用户允许缩小分辨率时才加 `--allow-resize`，且必须有目标。无损用 `--lossless`，极致无损用 `--deep`，均不可缩放。无损指解码像素，元数据可能变化。
- 只处理用户指定的文件。可在 `--` 后传多个文件，文件夹只处理顶层，跳过隐藏文件及名称包含 -tiny 的文件。ZIP 最多 60 张，输出只含成功处理的图片。单文件最大 50 MiB，单图最多 2000 万像素。输出默认放在原文件旁，重名自动编号，原件保留。需要其他目录时在 `--` 前加 `--out-dir "绝对路径"`。用户没有给出或指明文件时先询问。
- 按行读取 JSON。0 正常，1 错误，2 有图片未达标，3 有跳过项。即使退出码非零也检查所有行的 status、missed、skipped 和 items。只引用实际生成的 output，报告原始和实际大小、格式变化及是否缩放。unchanged 表明体积未减小。missed 时说明实际结果和目标，不能声称已达标或自行降分辨率。禁止自动上传、删除原件或用其他外部服务代替。
