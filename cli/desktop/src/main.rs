#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use gpui::{prelude::*, *};
use kp_image::{expand, process, Config, OutputFormat};
use std::{collections::VecDeque, path::PathBuf, sync::Arc, time::Duration};

const LOGO_PNG: &[u8] = include_bytes!("../assets/logo.png");

#[derive(Clone, Copy, PartialEq, Eq)]
enum BgTheme {
    Jade,
    Pure,
    Glacier,
    Warm,
    Dark,
}

impl BgTheme {
    const ALL: [BgTheme; 5] = [
        BgTheme::Jade,
        BgTheme::Pure,
        BgTheme::Glacier,
        BgTheme::Warm,
        BgTheme::Dark,
    ];

    fn id(self) -> &'static str {
        match self {
            BgTheme::Jade => "bg-jade",
            BgTheme::Pure => "bg-pure",
            BgTheme::Glacier => "bg-glacier",
            BgTheme::Warm => "bg-warm",
            BgTheme::Dark => "bg-dark",
        }
    }

    fn label(self) -> &'static str {
        match self {
            BgTheme::Jade => "清玉",
            BgTheme::Pure => "纯白",
            BgTheme::Glacier => "冰川",
            BgTheme::Warm => "暖沙",
            BgTheme::Dark => "曜石",
        }
    }

    fn swatch(self) -> u32 {
        match self {
            BgTheme::Jade => 0xd9eee3,
            BgTheme::Pure => 0xf3f4f6,
            BgTheme::Glacier => 0xdbe9f8,
            BgTheme::Warm => 0xf2e8d9,
            BgTheme::Dark => 0x1c2522,
        }
    }

    fn palette(self) -> Palette {
        match self {
            BgTheme::Jade => Palette {
                dark: false,
                canvas_top: 0xf3f9f6ff,
                canvas_bot: 0xe6f1ebff,
                panel_top: 0xfcfffdff,
                panel_bot: 0xf3f9f6ff,
                panel_border: 0xd6e5ddff,
                card_bg: 0xffffffeb,
                card_hover: 0xffffffff,
                card_border: 0xdbe8e1ff,
                drop_top: 0xfbfffdff,
                drop_bot: 0xe2f3eaff,
                drop_hover_top: 0xffffffff,
                drop_hover_bot: 0xd5eedfff,
                drop_border: 0xbce0cdff,
                track_bg: 0x1028210f,
                track_border: 0xffffffcc,
                pill_hover: 0xffffffc8,
                ink: 0x102821,
                ink_soft: 0x2f4d44,
                muted: 0x5c756d,
                accent: 0x007a5a,
                accent_light: 0x0f9670,
                amber: 0xa65a17,
                divider: 0x10282114,
            },
            BgTheme::Pure => Palette {
                dark: false,
                canvas_top: 0xf8f9faff,
                canvas_bot: 0xedf0f3ff,
                panel_top: 0xffffffff,
                panel_bot: 0xf9fafbff,
                panel_border: 0xe1e5eaff,
                card_bg: 0xfffffff2,
                card_hover: 0xffffffff,
                card_border: 0xe3e7ecff,
                drop_top: 0xffffffff,
                drop_bot: 0xf0f6f3ff,
                drop_hover_top: 0xffffffff,
                drop_hover_bot: 0xe5f3ecff,
                drop_border: 0xcbe0d6ff,
                track_bg: 0x1118270d,
                track_border: 0xffffffcc,
                pill_hover: 0xffffffd8,
                ink: 0x111827,
                ink_soft: 0x374151,
                muted: 0x6b7280,
                accent: 0x007a5a,
                accent_light: 0x0f9670,
                amber: 0xa65a17,
                divider: 0x11182714,
            },
            BgTheme::Glacier => Palette {
                dark: false,
                canvas_top: 0xf1f6fcff,
                canvas_bot: 0xe2ecf8ff,
                panel_top: 0xfbfdfffe,
                panel_bot: 0xf0f5fbff,
                panel_border: 0xd1dfeeff,
                card_bg: 0xffffffeb,
                card_hover: 0xffffffff,
                card_border: 0xd6e3f0ff,
                drop_top: 0xfafdffff,
                drop_bot: 0xdfeef7ff,
                drop_hover_top: 0xffffffff,
                drop_hover_bot: 0xd2e7f4ff,
                drop_border: 0xb7d4e9ff,
                track_bg: 0x0f253d0f,
                track_border: 0xffffffcc,
                pill_hover: 0xffffffc8,
                ink: 0x0f253d,
                ink_soft: 0x2d4a66,
                muted: 0x5c738a,
                accent: 0x00786c,
                accent_light: 0x0d9488,
                amber: 0xa65a17,
                divider: 0x0f253d14,
            },
            BgTheme::Warm => Palette {
                dark: false,
                canvas_top: 0xfaf7f2ff,
                canvas_bot: 0xf0e9ddff,
                panel_top: 0xfffdfaff,
                panel_bot: 0xf7f2e9ff,
                panel_border: 0xe4d9c8ff,
                card_bg: 0xfffefcee,
                card_hover: 0xffffffff,
                card_border: 0xe7ddceff,
                drop_top: 0xfffefbff,
                drop_bot: 0xeff3eaff,
                drop_hover_top: 0xffffffff,
                drop_hover_bot: 0xe3ecdcff,
                drop_border: 0xcbd8c4ff,
                track_bg: 0x2b21140e,
                track_border: 0xffffffcc,
                pill_hover: 0xffffffc8,
                ink: 0x261f16,
                ink_soft: 0x4c4032,
                muted: 0x776a5a,
                accent: 0x007a5a,
                accent_light: 0x0f9670,
                amber: 0xa65a17,
                divider: 0x261f1614,
            },
            BgTheme::Dark => Palette {
                dark: true,
                canvas_top: 0x131918ff,
                canvas_bot: 0x192220ff,
                panel_top: 0x1c2623ff,
                panel_bot: 0x17201dff,
                panel_border: 0x2c3b36ff,
                card_bg: 0x212d29ff,
                card_hover: 0x283732ff,
                card_border: 0x31433dff,
                drop_top: 0x1d2925ff,
                drop_bot: 0x172620ff,
                drop_hover_top: 0x22322cff,
                drop_hover_bot: 0x1a2f27ff,
                drop_border: 0x2e5848ff,
                track_bg: 0x0b100eff,
                track_border: 0x2a3934ff,
                pill_hover: 0x2a3a35ff,
                ink: 0xeaf4f0,
                ink_soft: 0xb9cdc5,
                muted: 0x809990,
                accent: 0x10916c,
                accent_light: 0x1db488,
                amber: 0xe39648,
                divider: 0xffffff14,
            },
        }
    }
}

#[derive(Clone, Copy)]
struct Palette {
    dark: bool,
    canvas_top: u32,
    canvas_bot: u32,
    panel_top: u32,
    panel_bot: u32,
    panel_border: u32,
    card_bg: u32,
    card_hover: u32,
    card_border: u32,
    drop_top: u32,
    drop_bot: u32,
    drop_hover_top: u32,
    drop_hover_bot: u32,
    drop_border: u32,
    track_bg: u32,
    track_border: u32,
    pill_hover: u32,
    ink: u32,
    ink_soft: u32,
    muted: u32,
    accent: u32,
    accent_light: u32,
    amber: u32,
    divider: u32,
}

fn bytes(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1048576 {
        format!("{:.1} KB", n as f64 / 1024.)
    } else {
        format!("{:.2} MB", n as f64 / 1048576.)
    }
}

fn fmt_badge(s: &str) -> String {
    match s.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "JPEG".into(),
        "png" => "PNG".into(),
        "webp" => "WebP".into(),
        "zip" => "ZIP".into(),
        other => other.to_uppercase(),
    }
}

fn glass_accent_bg(p: Palette) -> Background {
    linear_gradient(
        180.,
        linear_color_stop(rgb(p.accent_light), 0.0),
        linear_color_stop(rgb(p.accent), 1.0),
    )
}

fn section_title(s: &'static str, p: Palette) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(p.muted))
        .child(s)
}

fn hint_text(s: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .text_xs()
        .text_color(rgb(p.muted))
        .line_height(relative(1.4))
        .child(s.into())
}

fn seg_track(p: Palette) -> Div {
    div()
        .flex()
        .gap_1()
        .p(px(3.))
        .rounded_xl()
        .bg(rgba(p.track_bg))
        .border_1()
        .border_color(rgba(p.track_border))
}

fn seg_pill(
    id: &'static str,
    title: impl Into<SharedString>,
    active: bool,
    p: Palette,
) -> Stateful<Div> {
    let base = div()
        .id(id)
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .px_2()
        .py(px(6.))
        .rounded_lg()
        .cursor_pointer()
        .text_xs()
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .border_1();

    if active {
        base.bg(glass_accent_bg(p))
            .text_color(rgb(0xffffff))
            .border_color(rgba(0xffffff38))
            .shadow_xs()
            .child(title.into())
    } else {
        base.bg(rgba(0x00000000))
            .text_color(rgb(p.ink_soft))
            .border_color(rgba(0x00000000))
            .hover(move |s| {
                s.bg(rgba(p.pill_hover))
                    .border_color(rgba(p.card_border))
                    .text_color(rgb(p.ink))
            })
            .child(title.into())
    }
}

struct Job {
    path: PathBuf,
    error: Option<String>,
    config: Config,
}

struct Row {
    name: String,
    format_tag: String,
    size_flow: String,
    dims_note: String,
    badge: String,
    dest: Option<PathBuf>,
    warn: bool,
    neutral: bool,
}

struct Studio {
    logo: Arc<Image>,
    theme: BgTheme,
    cfg: Config,
    amount: String,
    custom_mode: bool,
    editing: bool,
    focus: FocusHandle,
    rows: Vec<Row>,
    queue: VecDeque<Job>,
    running: bool,
    scanning: usize,
    current_name: Option<String>,
    batch_total: usize,
    batch_done: usize,
    in_flight_frac: f32,
    progress: String,
    total_before: u64,
    total_after: u64,
}

impl Studio {
    fn mode_label(&self) -> &'static str {
        if self.cfg.deep {
            "极致无损"
        } else if self.cfg.lossless {
            "无损压缩"
        } else if self.cfg.extreme {
            "极限压缩"
        } else {
            "智能压缩"
        }
    }

    fn format_label(&self) -> &'static str {
        match self.cfg.format {
            OutputFormat::Original => "保持原格式",
            OutputFormat::Auto => "自动最优",
            OutputFormat::WebP => "导出 WebP",
            OutputFormat::Jpeg => "导出 JPEG",
            OutputFormat::Png => "导出 PNG",
        }
    }

    fn format_hint(&self) -> &'static str {
        match self.cfg.format {
            OutputFormat::Original => "保持原图格式不变，仅优化体积与编码",
            OutputFormat::Auto => "对比原格式与 WebP，自动选用体积更小者",
            OutputFormat::WebP => "统一转为 WebP，通常比 PNG/JPEG 小 30%–70%",
            OutputFormat::Jpeg => "统一转为 JPEG，透明背景将自动填充白色",
            OutputFormat::Png => "统一转为 PNG，完整保留透明通道",
        }
    }

    fn resolution_label(&self) -> &'static str {
        if self.cfg.resize && !self.cfg.lossless && !self.amount.is_empty() {
            "超限时等比缩放"
        } else {
            "保持原分辨率"
        }
    }

    fn pick(&mut self, folder: bool, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: !folder,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let response = paths.await;
            let _ = this.update(cx, |s, cx| match response {
                Ok(Ok(Some(mut list))) => {
                    if folder {
                        s.cfg.dest = list.pop();
                        cx.notify()
                    } else {
                        s.enqueue(list, cx)
                    }
                }
                Ok(Ok(None)) => (),
                _ => {
                    s.progress = "无法打开系统选择器，请直接将文件拖入窗口".into();
                    cx.notify()
                }
            });
        })
        .detach();
    }

    fn enqueue(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        let mut config = self.cfg.clone();
        config.target = self.amount.parse::<usize>().unwrap_or_default() * 1024;
        if config.target == 0 || config.lossless {
            config.resize = false;
        }
        if let Err(e) = config.check() {
            self.progress = e.to_string();
            cx.notify();
            return;
        }
        self.editing = false;
        if !self.running && self.queue.is_empty() && self.scanning == 0 {
            self.batch_total = 0;
            self.batch_done = 0;
            self.in_flight_frac = 0.0;
        }
        self.scanning += 1;
        if !self.running {
            self.progress = "正在扫描文件…".into();
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let list = cx
                .background_spawn(async move {
                    let mut list = vec![];
                    for p in paths {
                        match expand(&p) {
                            Ok(v) => list.extend(v.into_iter().map(|p| (p, None))),
                            Err(e) => list.push((p, Some(e.to_string()))),
                        }
                    }
                    list
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.scanning = s.scanning.saturating_sub(1);
                let added = list.len();
                for (path, error) in list {
                    s.queue.push_back(Job {
                        path,
                        error,
                        config: config.clone(),
                    });
                }
                s.batch_total += added;
                if !s.running && !s.queue.is_empty() {
                    s.pump_queue(cx);
                } else if !s.running && s.scanning == 0 && s.batch_total == 0 {
                    s.progress = "未找到可处理的图片文件".into();
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pump_queue(&mut self, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        self.running = true;
        self.in_flight_frac = 0.06;

        // Smooth asymptotic progress ticker while compressing an image
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            let keep_going = this
                .update(cx, |s, cx| {
                    if !s.running {
                        return false;
                    }
                    s.in_flight_frac += (0.90 - s.in_flight_frac) * 0.075;
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !keep_going {
                break;
            }
        })
        .detach();

        // Main queue worker — dynamically picks up newly added jobs mid-run
        cx.spawn(async move |this, cx| loop {
            let next_job = this
                .update(cx, |s, cx| {
                    if let Some(job) = s.queue.pop_front() {
                        let name = job
                            .path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
                        s.current_name = Some(name.clone());
                        s.in_flight_frac = 0.06;
                        s.progress = format!(
                            "正在压缩  {} / {}  ·  {}",
                            s.batch_done + 1,
                            s.batch_total.max(s.batch_done + 1),
                            name
                        );
                        cx.notify();
                        Some((job, name))
                    } else {
                        s.running = false;
                        s.current_name = None;
                        s.in_flight_frac = 0.0;
                        s.progress = format!(
                            "队列处理完成 · 共处理 {} 项 · 原文件均已完整保留",
                            s.batch_done
                        );
                        cx.notify();
                        None
                    }
                })
                .ok()
                .flatten();

            let Some((job, name)) = next_job else {
                break;
            };

            let result = cx
                .background_spawn(async move {
                    if let Some(e) = job.error {
                        Err(e)
                    } else {
                        process(&job.path, &job.config).map_err(|e| format!("{e:#}"))
                    }
                })
                .await;

            let alive = this
                .update(cx, |s, cx| {
                    let row = match result {
                        Ok(v) => {
                            let a = v["before_bytes"].as_u64().unwrap_or(0);
                            let b = v["after_bytes"].as_u64().unwrap_or(0);
                            s.total_before += a;
                            s.total_after += b;
                            let skipped = v["skipped"].as_array().map_or(0, Vec::len);
                            let dest = v["output"].as_str().map(PathBuf::from);
                            let out_ext = dest
                                .as_ref()
                                .and_then(|d| d.extension())
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string();
                            let first = &v["items"][0];
                            let orig_fmt = first["original_format"]
                                .as_str()
                                .unwrap_or(&out_ext);
                            let new_fmt = first["format"].as_str().unwrap_or(&out_ext);
                            let format_tag = if out_ext.eq_ignore_ascii_case("zip") {
                                format!("ZIP · {} 张", v["items"].as_array().map_or(0, Vec::len))
                            } else if !orig_fmt.eq_ignore_ascii_case(new_fmt) {
                                format!("{} → {}", fmt_badge(orig_fmt), fmt_badge(new_fmt))
                            } else {
                                fmt_badge(new_fmt)
                            };

                            let dims_note = if let (Some(dw), Some(dh), Some(ow), Some(oh)) = (
                                first["dimensions"][0].as_u64(),
                                first["dimensions"][1].as_u64(),
                                first["original_dimensions"][0].as_u64(),
                                first["original_dimensions"][1].as_u64(),
                            ) {
                                if dw != ow || dh != oh {
                                    format!("{ow}×{oh} → {dw}×{dh}")
                                } else {
                                    format!("{dw}×{dh} 原分辨率")
                                }
                            } else {
                                String::new()
                            };

                            let status = v["status"].as_str().unwrap_or("ok");
                            let converted = first["converted"] == true;
                            let mut warn = status == "missed" || status == "partial";
                            let mut neutral = false;
                            let mut badge = match status {
                                "missed" => format!("{} 张超出目标", v["missed"]),
                                "unchanged" => {
                                    neutral = true;
                                    "已是最优".into()
                                }
                                _ if b < a => format!(
                                    "-{:.1}%",
                                    100. * (a - b) as f64 / a.max(1) as f64
                                ),
                                _ if converted => {
                                    neutral = true;
                                    "已转格式".into()
                                }
                                _ => {
                                    warn = true;
                                    format!(
                                        "+{:.1}%",
                                        100. * (b - a) as f64 / a.max(1) as f64
                                    )
                                }
                            };
                            if skipped > 0 {
                                badge.push_str(&format!(" · 跳过 {skipped}"));
                            }

                            Row {
                                name,
                                format_tag,
                                size_flow: format!("{} → {}", bytes(a), bytes(b)),
                                dims_note,
                                badge,
                                dest,
                                warn,
                                neutral,
                            }
                        }
                        Err(e) => Row {
                            name,
                            format_tag: "失败".into(),
                            size_flow: e,
                            dims_note: String::new(),
                            badge: "未处理".into(),
                            dest: None,
                            warn: true,
                            neutral: false,
                        },
                    };
                    s.rows.push(row);
                    s.batch_done += 1;
                    cx.notify();
                })
                .is_ok();
            if !alive {
                break;
            }
        })
        .detach();
    }
}

impl Render for Studio {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.theme.palette();
        let can_resize = !self.cfg.lossless && !self.amount.is_empty();
        let saved_bytes = self.total_before as i64 - self.total_after as i64;
        let saved_pct = if self.total_before > 0 && saved_bytes > 0 {
            Some(100. * saved_bytes as f64 / self.total_before as f64)
        } else {
            None
        };

        // --- LEFT SIDEBAR (Floating Liquid Glass Panel on Opaque Canvas) ---
        let mut modes = div().flex().flex_col().gap(px(5.));
        for (id, title, desc, loss, deep, extreme) in [
            ("mode-auto", "智能压缩", "媲美 TinyPNG，高压缩且画质自然", false, false, false),
            ("mode-extreme", "极限压缩", "原分辨率极限瘦身，体积可再降 25%", false, false, true),
            ("mode-loss", "无损压缩", "像素 100% 还原，适合设计稿", true, false, false),
            ("mode-deep", "极致无损", "深度无损寻优，耗时稍长", true, true, false),
        ] {
            let active =
                self.cfg.lossless == loss && self.cfg.deep == deep && self.cfg.extreme == extreme;
            let card = div()
                .id(id)
                .px_3()
                .py(px(7.))
                .rounded_xl()
                .cursor_pointer()
                .border_1()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if active { 0xffffff } else { p.ink }))
                                .child(title),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(if active {
                                    rgba(0xffffffcc)
                                } else {
                                    rgb(p.muted).into()
                                })
                                .child(desc),
                        ),
                )
                .when(active, |el| {
                    el.child(
                        div()
                            .w(px(7.))
                            .h(px(7.))
                            .rounded_full()
                            .bg(rgba(0xbefce1ff)),
                    )
                });

            let styled = if active {
                card.bg(glass_accent_bg(p))
                    .border_color(rgba(0xffffff44))
                    .shadow_sm()
            } else {
                card.bg(rgba(p.card_bg))
                    .border_color(rgba(p.card_border))
                    .hover(move |s| s.bg(rgba(p.card_hover)).border_color(rgb(p.accent)))
            };

            modes = modes.child(styled.on_click(cx.listener(move |s, _, _, cx| {
                s.cfg.lossless = loss;
                s.cfg.deep = deep;
                s.cfg.extreme = extreme;
                s.editing = false;
                if loss {
                    s.cfg.resize = false;
                }
                cx.notify();
            })));
        }

        // Export Format Selector
        let format_row1 = seg_track(p)
            .child(
                seg_pill(
                    "fmt-orig",
                    "原格式",
                    self.cfg.format == OutputFormat::Original,
                    p,
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    s.cfg.format = OutputFormat::Original;
                    cx.notify();
                })),
            )
            .child(
                seg_pill(
                    "fmt-auto",
                    "自动最优",
                    self.cfg.format == OutputFormat::Auto,
                    p,
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    s.cfg.format = OutputFormat::Auto;
                    cx.notify();
                })),
            );

        let format_row2 = seg_track(p)
            .child(
                seg_pill("fmt-webp", "WebP", self.cfg.format == OutputFormat::WebP, p).on_click(
                    cx.listener(|s, _, _, cx| {
                        s.cfg.format = OutputFormat::WebP;
                        cx.notify();
                    }),
                ),
            )
            .child(
                seg_pill("fmt-jpg", "JPEG", self.cfg.format == OutputFormat::Jpeg, p).on_click(
                    cx.listener(|s, _, _, cx| {
                        s.cfg.format = OutputFormat::Jpeg;
                        cx.notify();
                    }),
                ),
            )
            .child(
                seg_pill("fmt-png", "PNG", self.cfg.format == OutputFormat::Png, p).on_click(
                    cx.listener(|s, _, _, cx| {
                        s.cfg.format = OutputFormat::Png;
                        cx.notify();
                    }),
                ),
            );

        // Target Size Segmented Control
        let is_preset_none = !self.custom_mode && self.amount.is_empty();
        let is_preset_200 = !self.custom_mode && self.amount == "200";
        let is_preset_500 = !self.custom_mode && self.amount == "500";
        let is_custom = self.custom_mode;

        let target_bar = seg_track(p)
            .child(
                seg_pill("t-none", "不限", is_preset_none, p).on_click(cx.listener(
                    |s, _, _, cx| {
                        s.amount.clear();
                        s.custom_mode = false;
                        s.editing = false;
                        s.cfg.resize = false;
                        cx.notify();
                    },
                )),
            )
            .child(
                seg_pill("t-200", "200K", is_preset_200, p).on_click(cx.listener(
                    |s, _, _, cx| {
                        s.amount = "200".into();
                        s.custom_mode = false;
                        s.editing = false;
                        cx.notify();
                    },
                )),
            )
            .child(
                seg_pill("t-500", "500K", is_preset_500, p).on_click(cx.listener(
                    |s, _, _, cx| {
                        s.amount = "500".into();
                        s.custom_mode = false;
                        s.editing = false;
                        cx.notify();
                    },
                )),
            )
            .child(
                seg_pill("t-custom", "自定义", is_custom, p).on_click(cx.listener(
                    |s, _, w, cx| {
                        s.custom_mode = true;
                        s.editing = true;
                        if s.amount == "200" || s.amount == "500" {
                            s.amount.clear();
                        }
                        s.focus.focus(w);
                        cx.notify();
                    },
                )),
            );

        let mut target_section = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(section_title("单张目标大小", p))
            .child(target_bar);

        if self.custom_mode {
            target_section = target_section.child(
                div()
                    .id("custom-kb-input")
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .py(px(7.))
                    .rounded_xl()
                    .bg(rgba(p.card_hover))
                    .border_1()
                    .border_color(if self.editing {
                        rgb(p.accent).into()
                    } else {
                        rgba(p.card_border)
                    })
                    .shadow_xs()
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.editing = true;
                        s.focus.focus(w);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if self.amount.is_empty() && !self.editing {
                                rgb(p.muted)
                            } else {
                                rgb(p.ink)
                            })
                            .child(if self.editing {
                                format!("{}▏", self.amount)
                            } else if self.amount.is_empty() {
                                "点击输入目标数值".into()
                            } else {
                                self.amount.clone()
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.accent))
                            .child("KB"),
                    ),
            );
            target_section = target_section.child(hint_text(
                if self.editing {
                    "直接键入数字，按回车确认"
                } else if self.amount.is_empty() {
                    "未填数值时将按「不限」自动优化"
                } else {
                    "点击输入框可修改目标大小"
                },
                p,
            ));
        } else if self.cfg.lossless && !self.amount.is_empty() {
            target_section =
                target_section.child(hint_text("无损模式仅检测是否小于目标，不降低画质", p));
        }

        // Resolution section — explicitly defaults to Keep Original Resolution
        let res_section = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(section_title("输出分辨率", p))
            .child(if can_resize {
                seg_track(p)
                    .child(
                        seg_pill("res-keep", "保持原分辨率", !self.cfg.resize, p).on_click(
                            cx.listener(|s, _, _, cx| {
                                s.cfg.resize = false;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        seg_pill("res-scale", "超限时缩放", self.cfg.resize, p).on_click(
                            cx.listener(|s, _, _, cx| {
                                s.cfg.resize = true;
                                cx.notify();
                            }),
                        ),
                    )
            } else {
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .py(px(7.))
                    .rounded_xl()
                    .bg(rgba(p.card_bg))
                    .border_1()
                    .border_color(rgba(p.card_border))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(p.ink))
                            .child("✓  默认保持原始分辨率"),
                    )
                    .child(div().text_xs().text_color(rgb(p.muted)).child("不裁切"))
            })
            .child(hint_text(
                if can_resize && self.cfg.resize {
                    "仅当压低画质仍超出目标体积时，才等比缩小尺寸"
                } else if can_resize {
                    "保持原图宽高不变；若难达标可切换「超限时缩放」"
                } else {
                    "始终保留原图宽高像素，指定目标大小后可开启缩放"
                },
                p,
            ));

        // Save Location Section
        let folder_display = self
            .cfg
            .dest
            .as_ref()
            .map(|path| {
                path.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.to_string_lossy().to_string())
            })
            .unwrap_or_else(|| "原文件所在目录".into());

        let save_section = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .pt_2()
            .border_t_1()
            .border_color(rgba(p.divider))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section_title("保存位置", p))
                    .when(self.cfg.dest.is_some(), |el| {
                        el.child(
                            div()
                                .id("reset-folder")
                                .cursor_pointer()
                                .text_xs()
                                .text_color(rgb(p.accent))
                                .hover(move |s| s.text_color(rgb(p.accent_light)))
                                .child("恢复默认")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.cfg.dest = None;
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .id("pick-folder")
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py(px(8.))
                    .rounded_xl()
                    .bg(rgba(p.card_bg))
                    .border_1()
                    .border_color(rgba(p.card_border))
                    .hover(move |s| s.bg(rgba(p.card_hover)).border_color(rgb(p.accent)))
                    .on_click(cx.listener(|s, _, _, cx| s.pick(true, cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(p.ink))
                            .child(folder_display),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(p.accent))
                            .child("更改 ↗"),
                    ),
            )
            .child(hint_text("自动保存为「原名-tiny」副本，永不覆盖原图", p));

        let side = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(292.))
            .m_3()
            .mr_0()
            .pt(px(36.))
            .px_4()
            .pb_4()
            .rounded_2xl()
            .bg(linear_gradient(
                180.,
                linear_color_stop(rgba(p.panel_top), 0.0),
                linear_color_stop(rgba(p.panel_bot), 1.0),
            ))
            .border_1()
            .border_color(rgba(p.panel_border))
            .shadow_md()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .mb_4()
                    .child(
                        div()
                            .w(px(40.))
                            .h(px(40.))
                            .rounded_xl()
                            .overflow_hidden()
                            .border_1()
                            .border_color(rgba(p.card_border))
                            .shadow_sm()
                            .child(
                                img(self.logo.clone())
                                    .w(px(40.))
                                    .h(px(40.))
                                    .object_fit(ObjectFit::Cover),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(p.ink))
                                            .child("鲲鹏轻图"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p.accent))
                                            .child("kunpeng-tinypng"),
                                    ),
                            )
                            .child(hint_text("本地极速图片压缩", p)),
                    ),
            )
            .child(
                div()
                    .id("sidebar-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(section_title("压缩模式", p))
                            .child(modes),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(section_title("导出格式", p))
                            .child(format_row1)
                            .child(format_row2)
                            .child(hint_text(self.format_hint(), p)),
                    )
                    .child(target_section)
                    .child(res_section),
            )
            .child(save_section);

        // --- RIGHT WORKSPACE ---
        let pipeline_summary = format!(
            "{}  ·  {}  ·  {}{}",
            self.mode_label(),
            self.format_label(),
            self.resolution_label(),
            if self.amount.is_empty() {
                String::new()
            } else {
                format!("  ·  目标 ≤ {} KB", self.amount)
            }
        );

        // Self-evident Background Color Switcher Pill
        let theme_switcher = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(10.))
            .py(px(5.))
            .rounded_full()
            .bg(rgba(p.card_bg))
            .border_1()
            .border_color(rgba(p.card_border))
            .shadow_xs()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(p.muted))
                    .child(format!("背景·{}", self.theme.label())),
            )
            .children(BgTheme::ALL.into_iter().map(|t| {
                let active = self.theme == t;
                div()
                    .id(t.id())
                    .cursor_pointer()
                    .w(px(16.))
                    .h(px(16.))
                    .rounded_full()
                    .bg(rgb(t.swatch()))
                    .border_2()
                    .border_color(if active {
                        rgb(p.accent).into()
                    } else if p.dark {
                        rgba(0xffffff33)
                    } else {
                        rgba(0x00000022)
                    })
                    .hover(move |s| s.border_color(rgb(p.accent_light)))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.theme = t;
                        cx.notify();
                    }))
            }));

        let drop_zone = div()
            .id("drop-zone")
            .cursor_pointer()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .h(px(210.))
            .px_6()
            .gap_3()
            .rounded(px(22.))
            .bg(linear_gradient(
                155.,
                linear_color_stop(rgba(p.drop_top), 0.0),
                linear_color_stop(rgba(p.drop_bot), 1.0),
            ))
            .border_1()
            .border_color(rgba(p.drop_border))
            .shadow_md()
            .hover(move |s| {
                s.bg(linear_gradient(
                    155.,
                    linear_color_stop(rgba(p.drop_hover_top), 0.0),
                    linear_color_stop(rgba(p.drop_hover_bot), 1.0),
                ))
                .border_color(rgb(p.accent))
            })
            .on_click(cx.listener(|s, _, _, cx| {
                s.pick(false, cx);
            }))
            .child(
                div()
                    .w(px(44.))
                    .h(px(44.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgba(p.card_bg))
                    .border_1()
                    .border_color(rgba(p.card_border))
                    .shadow_sm()
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.accent))
                    .child(if self.running { "＋" } else { "↓" }),
            )
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.ink))
                    .child(if self.running {
                        "队列处理中 · 可继续拖入或添加图片"
                    } else {
                        "拖入图片、文件夹或 ZIP 压缩包"
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(p.muted))
                    .child("支持 PNG · JPEG · WebP · ZIP   ·   单文件 ≤ 50 MB"),
            )
            .child(
                div()
                    .mt_1()
                    .px_5()
                    .py(px(8.))
                    .rounded_full()
                    .bg(glass_accent_bg(p))
                    .border_1()
                    .border_color(rgba(0xffffff44))
                    .shadow_sm()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(0xffffff))
                    .child(if self.running {
                        "＋  继续添加文件"
                    } else {
                        "＋  选择文件"
                    }),
            );

        // Results area or self-evident onboarding guide
        let results_body = if self.rows.is_empty() {
            div()
                .id("results-empty")
                .flex_1()
                .flex()
                .flex_col()
                .justify_center()
                .gap_3()
                .child(
                    div()
                        .grid()
                        .grid_cols(3)
                        .gap_3()
                        .children(
                            [
                                (
                                    "保持原分辨率",
                                    "默认不改变图片宽高尺寸，避免误裁剪或模糊。",
                                ),
                                (
                                    "自由转换格式",
                                    "支持保持原格式，或批量导出为 WebP / JPEG / PNG。",
                                ),
                                (
                                    "纯本地不覆盖",
                                    "所有压缩均在本地离线完成，自动保存 -tiny 副本。",
                                ),
                            ]
                            .into_iter()
                            .map(|(title, desc)| {
                                div()
                                    .p_4()
                                    .rounded_2xl()
                                    .bg(rgba(p.card_bg))
                                    .border_1()
                                    .border_color(rgba(p.card_border))
                                    .shadow_xs()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p.ink))
                                            .child(title),
                                    )
                                    .child(hint_text(desc, p))
                            }),
                        ),
                )
        } else {
            div()
                .id("results-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_2()
                .children(self.rows.iter().enumerate().rev().map(|(i, r)| {
                    let destination = r.dest.clone();
                    let badge_bg = if r.warn {
                        rgba(0xa65a1722)
                    } else if r.neutral {
                        rgba(p.track_bg)
                    } else {
                        rgba(0x0f967024)
                    };
                    let badge_fg = if r.warn {
                        rgb(p.amber)
                    } else if r.neutral {
                        rgb(p.ink_soft)
                    } else {
                        rgb(p.accent)
                    };

                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_4()
                        .py_3()
                        .rounded_xl()
                        .bg(rgba(p.card_bg))
                        .border_1()
                        .border_color(rgba(p.card_border))
                        .shadow_xs()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(p.ink))
                                                .child(r.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .px(px(7.))
                                                .py(px(2.))
                                                .rounded_md()
                                                .bg(rgba(p.track_bg))
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(p.ink_soft))
                                                .child(r.format_tag.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .text_xs()
                                        .text_color(rgb(if r.warn && r.dest.is_none() {
                                            p.amber
                                        } else {
                                            p.muted
                                        }))
                                        .child(r.size_flow.clone())
                                        .when(!r.dims_note.is_empty(), |el| {
                                            el.child("·").child(r.dims_note.clone())
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .px(px(9.))
                                .py(px(4.))
                                .rounded_full()
                                .bg(badge_bg)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(badge_fg)
                                .child(r.badge.clone()),
                        )
                        .when(destination.is_some(), |el| {
                            el.child(
                                div()
                                    .id(("reveal", i))
                                    .flex_shrink_0()
                                    .cursor_pointer()
                                    .px_3()
                                    .py(px(5.))
                                    .rounded_lg()
                                    .bg(rgba(p.card_hover))
                                    .border_1()
                                    .border_color(rgba(p.card_border))
                                    .hover(move |s| s.border_color(rgb(p.accent)))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(p.accent))
                                    .child("访达中显示 ↗")
                                    .on_click(move |_, _, cx| {
                                        if let Some(ref path) = destination {
                                            cx.reveal_path(path);
                                        }
                                    }),
                            )
                        })
                }))
        };

        let right = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .pt(px(30.))
            .px_6()
            .pb_5()
            .gap_4()
            .child(
                // Top Header Bar
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(p.ink))
                                    .child("图片压缩"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(p.ink_soft))
                                    .child(pipeline_summary),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(theme_switcher)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .px_3()
                                    .py(px(6.))
                                    .rounded_full()
                                    .bg(rgba(p.card_bg))
                                    .border_1()
                                    .border_color(rgba(p.card_border))
                                    .shadow_xs()
                                    .child(
                                        div()
                                            .w(px(7.))
                                            .h(px(7.))
                                            .rounded_full()
                                            .bg(rgb(p.accent_light)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(p.ink_soft))
                                            .child("纯本地 · 不上传"),
                                    ),
                            ),
                    ),
            )
            .child(drop_zone)
            .child(
                // Batch Stats & Clear Row
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.ink))
                                    .child(format!("处理记录  {}", self.rows.len())),
                            )
                            .when(!self.rows.is_empty(), |el| {
                                let summary = if let Some(pct) = saved_pct {
                                    format!(
                                        "共节省 {}  (-{:.1}%)",
                                        bytes(saved_bytes.unsigned_abs()),
                                        pct
                                    )
                                } else if saved_bytes < 0 {
                                    format!("体积增加 {}", bytes(saved_bytes.unsigned_abs()))
                                } else {
                                    "体积持平".into()
                                };
                                el.child(
                                    div()
                                        .px(px(9.))
                                        .py(px(3.))
                                        .rounded_full()
                                        .bg(rgba(0x0f967022))
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.accent))
                                        .child(summary),
                                )
                            }),
                    )
                    .when(!self.rows.is_empty(), |el| {
                        el.child(
                            div()
                                .id("clear-rows")
                                .cursor_pointer()
                                .px_3()
                                .py(px(5.))
                                .rounded_full()
                                .bg(rgba(p.card_bg))
                                .border_1()
                                .border_color(rgba(p.card_border))
                                .hover(move |s| s.bg(rgba(p.card_hover)))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(p.ink_soft))
                                .child("清空记录")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.rows.clear();
                                    s.total_before = 0;
                                    s.total_after = 0;
                                    if !s.running && s.scanning == 0 {
                                        s.progress.clear();
                                        s.batch_total = 0;
                                        s.batch_done = 0;
                                    }
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .when(
                self.running || self.scanning > 0 || self.batch_total > 0 || !self.progress.is_empty(),
                |el| {
                    let ratio = if self.batch_total > 0 {
                        if self.running {
                            ((self.batch_done as f32 + self.in_flight_frac)
                                / self.batch_total as f32)
                                .clamp(0.02, 0.99)
                        } else if self.scanning > 0 {
                            0.08
                        } else {
                            1.0
                        }
                    } else if self.scanning > 0 {
                        0.08
                    } else {
                        0.0
                    };
                    let pct_int = (ratio * 100.0).round() as u32;
                    let pending = self.queue.len();
                    let status_line = if self.running {
                        let cur = self
                            .current_name
                            .as_deref()
                            .unwrap_or("准备中…");
                        if pending > 0 {
                            format!(
                                "正在压缩 {}/{}  ·  {}  （排队 {} 项）",
                                self.batch_done + 1,
                                self.batch_total.max(self.batch_done + 1),
                                cur,
                                pending
                            )
                        } else {
                            format!(
                                "正在压缩 {}/{}  ·  {}",
                                self.batch_done + 1,
                                self.batch_total.max(self.batch_done + 1),
                                cur
                            )
                        }
                    } else if self.scanning > 0 {
                        "正在扫描新增文件…".into()
                    } else {
                        self.progress.clone()
                    };

                    el.child(
                        div()
                            .px_4()
                            .py_3()
                            .rounded_xl()
                            .bg(rgba(p.card_bg))
                            .border_1()
                            .border_color(rgba(p.card_border))
                            .shadow_xs()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .w(px(7.))
                                                    .h(px(7.))
                                                    .flex_shrink_0()
                                                    .rounded_full()
                                                    .bg(rgb(if self.running || self.scanning > 0 {
                                                        p.accent_light
                                                    } else {
                                                        p.accent
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(p.ink))
                                                    .child(status_line),
                                            ),
                                    )
                                    .when(self.batch_total > 0 || self.scanning > 0, |el| {
                                        el.child(
                                            div()
                                                .flex_shrink_0()
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(p.accent))
                                                .child(format!("{pct_int}%")),
                                        )
                                    }),
                            )
                            .when(self.batch_total > 0 || self.scanning > 0, |el| {
                                el.child(
                                    div()
                                        .w_full()
                                        .h(px(7.))
                                        .rounded_full()
                                        .overflow_hidden()
                                        .bg(rgba(p.track_bg))
                                        .child(
                                            div()
                                                .h_full()
                                                .w(relative(ratio))
                                                .rounded_full()
                                                .bg(glass_accent_bg(p)),
                                        ),
                                )
                            }),
                    )
                },
            )
            .child(results_body);

        div()
            .id("main")
            .size_full()
            .flex()
            .bg(linear_gradient(
                145.,
                linear_color_stop(rgba(p.canvas_top), 0.0),
                linear_color_stop(rgba(p.canvas_bot), 1.0),
            ))
            .text_color(rgb(p.ink))
            .text_base()
            .track_focus(&self.focus)
            .on_drop(
                cx.listener(|s, paths: &ExternalPaths, _, cx| s.enqueue(paths.paths().to_vec(), cx)),
            )
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                if !s.editing {
                    return;
                }
                let k = &e.keystroke.key;
                match k.as_str() {
                    "backspace" => {
                        s.amount.pop();
                    }
                    "escape" | "enter" | "return" => {
                        s.editing = false;
                        if s.amount.is_empty() {
                            s.cfg.resize = false;
                        }
                    }
                    _ if k.len() == 1 && k.as_bytes()[0].is_ascii_digit() && s.amount.len() < 5 => {
                        s.amount.push_str(k);
                    }
                    _ => return,
                }
                cx.notify();
            }))
            .child(side)
            .child(right)
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(980.), px(740.)), cx);
        let logo = Arc::new(Image::from_bytes(ImageFormat::Png, LOGO_PNG.to_vec()));
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(860.), px(680.))),
                window_background: WindowBackgroundAppearance::Opaque,
                titlebar: Some(TitlebarOptions {
                    title: Some("鲲鹏轻图 · kunpeng-tinypng".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(22.), px(22.))),
                }),
                ..Default::default()
            },
            |w, cx| {
                w.set_window_title("鲲鹏轻图 · kunpeng-tinypng");
                cx.new(|cx| {
                    let mut cfg = Config::default();
                    cfg.format = OutputFormat::Original;
                    Studio {
                        logo,
                        theme: BgTheme::Jade,
                        cfg,
                        amount: String::new(),
                        custom_mode: false,
                        editing: false,
                        focus: cx.focus_handle(),
                        rows: vec![],
                        queue: VecDeque::new(),
                        running: false,
                        scanning: 0,
                        current_name: None,
                        batch_total: 0,
                        batch_done: 0,
                        in_flight_frac: 0.0,
                        progress: String::new(),
                        total_before: 0,
                        total_after: 0,
                    }
                })
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
