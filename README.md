<p align="center">
  <img src="cli/desktop/assets/logo-1024.png" width="128" alt="鲲鹏轻图 kunpeng-tinypng logo" />
</p>

<h1 align="center">鲲鹏轻图 · kunpeng-tinypng</h1>

<p align="center">
  纯本地、跨端统一引擎的极致图片压缩工具 —— 桌面客户端 / CLI 命令行 / Agent Skill / Web 服务
</p>

---

## 核心特性

- **三端统一压缩引擎（`kp-image`）**：macOS/桌面客户端、CLI 与 Web 后端共用同一 Rust 压缩库，输出**比特级 100% 一致**。
- **媲美甚至超越 TinyPNG 的压缩率**：
  - **PNG**：`imagequant` 感知调色板量化（8-bit 索引 `PLTE + tRNS`）+ 多 Filter 择优 + `zopfli` 深度重压。
  - **JPEG**：`mozjpeg-rs` `ProgressiveSmallest`（4:2:0 色度抽样 + Trellis 网格量化 + 渐进式多扫描 + 双遍霍夫曼优化）。
  - **WebP**：`libwebp` 最高压缩档（`method=6`, `pass=6`, `autofilter=1`, `preprocessing=2`, `use_sharp_yuv=1`），锁定单线程确保跨机型零误差；内置防膨胀兜底。
- **默认保持原分辨率**：不裁剪、不降尺寸；仅在智能/极限压缩且指定目标大小时，可手动开启「超限时允许缩放」。
- **自由选择导出格式**：`原格式`（默认）/ `自动最优` / `WebP` / `JPEG`（透明通道自动补白）/ `PNG`。
- **四种压缩模式**：`智能压缩` / `极限压缩` / `无损压缩` / `极致无损`。
- **苹果液态玻璃风格桌面客户端（GPUI）**：支持 5 种不透明背景色主题（清玉 / 纯白 / 冰川 / 暖沙 / 曜石）、处理中随时追加队列与平滑进度条。
- **安全与隐私**：本地/临时处理，永不覆盖原文件（自动保存 `-tiny` 副本）。

## 实测参考（保持原分辨率）

| 测试图 | 原图 | 智能压缩（原格式） | 极限压缩（原格式） | 智能压缩（WebP） | 极限压缩（WebP） |
|---|---:|---:|---:|---:|---:|
| 2000×1593 PNG | 5.39 MB | **771 KB** (-86.0%) | **546 KB** (-90.1%) | **177 KB** (-96.8%) | **133 KB** (-97.6%) |
| 1000×796 JPG | 202.6 KB | **89.4 KB** (-55.9%) | **70.8 KB** (-65.1%) | **71.3 KB** (-64.8%) | **53.6 KB** (-73.6%) |

## 下载与使用

### 1. 桌面客户端 / CLI（GitHub Releases）
前往本仓库 **Releases** 页面下载对应平台安装包：
- **macOS (Apple Silicon)**：`kunpeng-tinypng-macOS-arm64.dmg`（拖入「应用程序」即可；若未公证被系统拦截，执行 `xattr -cr /Applications/kunpeng-tinypng.app` 后打开）
- **Linux / Windows**：对应平台的 `.tar.gz` / `.zip`

### 2. CLI 命令行与 Agent Skill
```sh
kunpeng-tinypng --target 200KB --format original -- "/path/to/photo.png"
kunpeng-tinypng --extreme --format webp -- "/path/to/folder"
kunpeng-tinypng --deep --keep-format --out-dir ./out -- "/path/to/images.zip"
```
退出码：`0` 正常，`1` 错误，`2` 有图片未达标，`3` 有跳过项。可双击 `cli/Install-Skill.command` 安装到 Codex / WorkBuddy 用户技能目录。

### 3. Web 服务与 Docker
本地启动：
```sh
cargo run --release --locked
# 默认监听 http://127.0.0.1:37821 （可通过 KP_PORT 修改端口）
```
HTTP API 示例：
```sh
curl -f -H 'X-Compress: 1' --data-binary @photo.png \
  'http://127.0.0.1:37821/compress?format=webp&extreme=true' -o photo-tiny.webp
```
Docker 构建与运行：
```sh
docker build -t kunpeng-tinypng .
docker run -d -p 127.0.0.1:37821:37821 --memory 320m kunpeng-tinypng
```
自有服务器部署脚本：`KP_DOMAIN=tinypng.example.com ./deploy.sh user@host`（需要本机 Docker Buildx 与目标主机 SSH/Docker）。

## 从源码构建

### 依赖
- Rust stable toolchain
- C 编译器 + `libwebp`（含 `webpmux`、`sharpyuv`）+ `libjpeg-turbo`
  - macOS (Homebrew)：`brew install webp jpeg-turbo`
  - Ubuntu / Debian：`sudo apt-get install libwebp-dev libturbojpeg0-dev pkg-config`
  - 构建 Linux 桌面端还需 Vulkan / Wayland / X11 / xkbcommon 开发头文件（见 `.github/workflows/release.yml`）

### 编译命令
```sh
# 1. 核心库与 CLI
cargo test --release --locked --manifest-path cli/Cargo.toml
cargo build --release --locked --manifest-path cli/Cargo.toml

# 2. 桌面客户端（macOS / Linux / Windows）
cargo build --release --locked --manifest-path cli/desktop/Cargo.toml

# 3. 打包 macOS .app
cd cli && ./pack-mac.sh

# 4. Web 服务
cargo test --release --locked
cargo build --release --locked
```

## 开源协议

本项目采用 **GNU General Public License v3.0 (GPL-3.0)** 开源协议，详见 [LICENSE](LICENSE)。部分编解码组件基于 `imagequant`、`mozjpeg-rs`、`zopfli`、`libwebp` 与 `libjpeg-turbo`（Independent JPEG Group），第三方声明见 [cli/skills/kunpeng-tinypng/NOTICE.txt](cli/skills/kunpeng-tinypng/NOTICE.txt)。
