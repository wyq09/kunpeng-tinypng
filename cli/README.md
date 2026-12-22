# 鲲鹏轻图 · kunpeng-tinypng（本地核心库 / CLI / 桌面客户端）

CLI、桌面客户端与根目录 Web 服务共用同一个 Rust 压缩库 `kp-image`，编码结果在各端与不同机型上保持比特级一致。

## 直接使用

- **桌面端**：打开 `kunpeng-tinypng.app`（macOS），拖入或选择图片、文件夹或 ZIP。处理过程中仍可继续追加文件，并配有实时进度条。
- **Agent Skill**：双击 `Install-Skill.command`，复制到 Codex / WorkBuddy 用户技能目录。
- **命令行**：

```sh
./skills/kunpeng-tinypng/bin/kunpeng-tinypng --target 200KB --json -- "/path/to/photo.png"
./skills/kunpeng-tinypng/bin/kunpeng-tinypng --extreme --format webp -- "/path/to/folder"
./skills/kunpeng-tinypng/bin/kunpeng-tinypng --deep --keep-format --allow-resize --target 100KB --out-dir ./out -- "/path/to/images.zip"
```

默认保持原分辨率，永不覆盖原文件（自动保存 `-tiny` 后缀副本）。支持 `--format original|auto|webp|jpg|png`、`--keep-format`、`--extreme`、`--lossless`、`--deep`、`--allow-resize`。退出码：`0` 正常、`1` 错误、`2` 未达标、`3` 有跳过项。

## 源码构建

```sh
cargo test --release --locked
cargo build --release --locked
cargo build --release --locked --manifest-path desktop/Cargo.toml
./pack-mac.sh
```

跨平台自动打包见仓库根目录 `.github/workflows/release.yml`。第三方许可说明见 `skills/kunpeng-tinypng/NOTICE.txt`。
