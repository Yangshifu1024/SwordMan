//! Native window with a CPU pixel buffer. No Bevy plugins, WebView or GPU.
use super::report::Journal;
use ab_glyph::{Font, FontArc, ScaleFont};
use softbuffer::{Context, Surface};
use std::{error::Error, num::NonZeroU32, path::PathBuf, process::Command, sync::Arc};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{Key, NamedKey},
    window::{CursorIcon, Window, WindowId},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const WIDTH: f64 = 628.;
const HEIGHT: f64 = 394.;
const BUTTONS: [(i32, i32); 3] = [(36, 221), (272, 195), (482, 110)];
const TOP: i32 = 314;
const PAPER: u32 = 0xF6F3E9;
const INK: u32 = 0x153D40;
const TEAL: u32 = 0x096D66;
const GOLD: u32 = 0xDFBC78;

struct Dialog {
    surface: Option<Surface<Arc<Window>, Arc<Window>>>,
    font: FontArc,
    zh: bool,
    report: Journal,
    path: Option<PathBuf>,
    clipboard: Option<arboard::Clipboard>,
    focus: usize,
    hover: Option<usize>,
    shortcut: bool,
    status: &'static str,
    failed: Option<Box<dyn Error>>,
}

pub(super) fn show(report: Journal, path: Option<PathBuf>) -> Result<()> {
    let font = crate::hud::body_font().and_then(|data| FontArc::try_from_vec(data).ok());
    let zh = font.is_some();
    let mut dialog = Dialog {
        surface: None,
        font: font.unwrap_or(FontArc::try_from_slice(bevy::text::DEFAULT_FONT_DATA)?),
        zh,
        report,
        path,
        focus: 0,
        hover: None,
        shortcut: false,
        status: "",
        clipboard: None,
        failed: None,
    };
    EventLoop::new()?.run_app(&mut dialog)?;
    if let Some(err) = dialog.failed {
        return Err(err);
    }
    Ok(())
}

impl Dialog {
    fn init(&mut self, el: &ActiveEventLoop) -> Result<()> {
        let window = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title("青墨行 · SwordMan")
                    .with_resizable(false)
                    .with_inner_size(LogicalSize::new(WIDTH, HEIGHT)),
            )?,
        );
        let context = Context::new(window.clone())?;
        self.surface = Some(Surface::new(&context, window.clone())?);
        window.request_redraw();
        Ok(())
    }

    fn move_focus(&mut self, step: usize) {
        self.focus = (self.focus + step) % BUTTONS.len();
        if self.focus == 1 && self.path.is_none() {
            self.focus = (self.focus + step) % BUTTONS.len();
        }
    }

    fn execute(&mut self, action: usize, el: &ActiveEventLoop) {
        self.focus = action;
        let zh = self.zh;
        self.status = match action {
            0 => {
                if self.clipboard.is_none() {
                    self.clipboard = arboard::Clipboard::new().ok();
                }
                if self
                    .clipboard
                    .as_mut()
                    .is_some_and(|c| c.set_text(self.report.text()).is_ok())
                {
                    if zh {
                        "已复制反馈信息，可粘贴给开发者。"
                    } else {
                        "Copied. Paste the report into your feedback."
                    }
                } else if self.path.is_none() {
                    if zh {
                        "无法访问剪贴板，请重试或截取此窗口。"
                    } else {
                        "Copy failed. Try again or take a screenshot."
                    }
                } else if zh {
                    "无法复制，请打开日志目录。"
                } else {
                    "Copy failed. Please open the log folder."
                }
            }
            1 => {
                let program = if cfg!(windows) {
                    "explorer.exe"
                } else if cfg!(target_os = "macos") {
                    "open"
                } else {
                    "xdg-open"
                };
                if let Some(dir) = self.path.as_deref().and_then(|p| p.parent())
                    && Command::new(program).arg(dir).spawn().is_ok()
                {
                    ""
                } else if zh {
                    "无法打开日志目录，请复制反馈信息。"
                } else {
                    "Cannot open log folder. Copy the report instead."
                }
            }
            _ => {
                el.exit();
                ""
            }
        };
    }

    fn draw(&mut self) -> Result<()> {
        let Some(surface) = self.surface.as_mut() else {
            return Ok(());
        };
        let size = surface.window().inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(());
        };
        surface.resize(w, h)?;
        let mut buffer = surface.buffer_mut()?;
        let mut c = Canvas {
            buf: &mut buffer,
            width: w.get() as usize,
            font: &self.font,
            scale: w.get() as f32 / WIDTH as f32,
        };
        c.buf.fill(PAPER);
        c.rect(0, 0, 628, 106, INK);
        c.rect(36, 29, 4, 48, GOLD);
        let label = |cn, en| if self.zh { cn } else { en };
        c.text(
            56,
            43,
            17.,
            GOLD,
            label("青墨行   /   本地诊断", "SWORDMAN   /   LOCAL REPORT"),
        );
        c.text(
            55,
            80,
            31.,
            PAPER,
            label("游戏意外退出", "The game closed unexpectedly"),
        );
        c.text(
            487,
            42,
            16.,
            PAPER,
            &format!("v{}", env!("CARGO_PKG_VERSION")),
        );
        let details = if self.zh {
            [
                self.report.reason(),
                format!("{} · {}", self.report.mode, self.report.stage),
            ]
        } else {
            [
                if self.report.panic.is_some() {
                    "Rust panic"
                } else {
                    "Unexpected exit"
                }
                .into(),
                format!("{} / {}", std::env::consts::OS, std::env::consts::ARCH),
            ]
        };
        for (i, key) in [
            label("原因", "Cause"),
            label("阶段", "Stage"),
            label("日志", "Log"),
        ]
        .iter()
        .enumerate()
        {
            let y = 145 + i as i32 * 37;
            c.text(36, y, 18., TEAL, key);
            let value = if i < 2 {
                &details[i]
            } else {
                self.path
                    .as_deref()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str())
                    .unwrap_or(label(
                        "写入失败，请复制反馈信息。",
                        "Could not save. Please copy the report.",
                    ))
            };
            c.text(112, y, 19., INK, value);
        }
        c.rect(36, 242, 556, 1, 0xCECFC1);
        let message = if !self.status.is_empty() {
            self.status
        } else if self.path.is_none() {
            label(
                "报告未保存，关闭窗口前请先复制反馈信息。",
                "Report not saved. Copy it before closing.",
            )
        } else {
            label(
                "报告仅保存在本机。复制后可粘贴给开发者，不会自动上传。",
                "Local only. Nothing is sent automatically.",
            )
        };
        c.text(36, 282, 18., TEAL, message);
        let labels = [
            label("复制反馈信息", "Copy report"),
            label("打开日志目录", "Log folder"),
            label("关闭", "Close"),
        ];
        for (i, (x, width)) in BUTTONS.iter().copied().enumerate() {
            if i == 1 && self.path.is_none() {
                continue;
            }
            let active = self.hover.unwrap_or(self.focus) == i;
            c.rect(x, TOP, width, 46, if active { TEAL } else { 0xDEE5DB });
            c.center(
                x + width / 2,
                TOP + 30,
                20.,
                if active { PAPER } else { INK },
                labels[i],
            );
        }
        buffer.present()?;
        Ok(())
    }
}

impl ApplicationHandler for Dialog {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.surface.is_none()
            && let Err(e) = self.init(el)
        {
            self.failed = Some(e);
            el.exit();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(surface) = &self.surface else { return };
        let window = surface.window().clone();
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.draw() {
                    self.failed = Some(e);
                    el.exit();
                }
                return;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let scale = window.inner_size().width as f64 / WIDTH;
                let (x, y) = ((position.x / scale) as i32, (position.y / scale) as i32);
                self.hover = BUTTONS
                    .iter()
                    .position(|&(a, w)| (a..a + w).contains(&x) && (TOP..TOP + 46).contains(&y))
                    .filter(|&i| i != 1 || self.path.is_some());
                window.set_cursor(if self.hover.is_some() {
                    CursorIcon::Pointer
                } else {
                    CursorIcon::Default
                });
            }
            WindowEvent::ModifiersChanged(m) => {
                self.shortcut = m.state().control_key() || m.state().super_key()
            }
            WindowEvent::CursorLeft { .. } => self.hover = None,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(i) = self.hover {
                    self.execute(i, el);
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state.is_pressed() && !event.repeat =>
            {
                self.hover = None;
                match event.logical_key {
                    Key::Named(NamedKey::Escape) => el.exit(),
                    Key::Named(NamedKey::Tab | NamedKey::ArrowRight) => self.move_focus(1),
                    Key::Named(NamedKey::ArrowLeft) => self.move_focus(2),
                    Key::Named(NamedKey::Enter | NamedKey::Space) => self.execute(self.focus, el),
                    Key::Character(key) if self.shortcut && key.eq_ignore_ascii_case("c") => {
                        self.execute(0, el)
                    }
                    _ => return,
                }
            }
            WindowEvent::Resized(_) => {}
            _ => return,
        }
        window.request_redraw();
    }
}

struct Canvas<'a> {
    buf: &'a mut [u32],
    width: usize,
    scale: f32,
    font: &'a FontArc,
}
impl Canvas<'_> {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let pixel = |v| (v as f32 * self.scale).round() as usize;
        for row in self
            .buf
            .chunks_exact_mut(self.width)
            .take(pixel(y + h))
            .skip(pixel(y))
        {
            row[pixel(x)..pixel(x + w)].fill(color);
        }
    }
    fn center(&mut self, x: i32, y: i32, size: f32, color: u32, s: &str) {
        let f = self.font.as_scaled(size);
        let width: f32 = s.chars().map(|c| f.h_advance(f.glyph_id(c))).sum();
        self.text(x - width.round() as i32 / 2, y, size, color, s);
    }
    fn text(&mut self, x: i32, y: i32, size: f32, color: u32, s: &str) {
        let font = self.font.as_scaled(size * self.scale);
        let mut pos = ab_glyph::point(x as f32 * self.scale, y as f32 * self.scale);
        for ch in s.chars() {
            let id = font.glyph_id(ch);
            if pos.x + font.h_advance(id) > self.width as f32 - 16. * self.scale {
                break;
            }
            if let Some(g) = font.outline_glyph(id.with_scale_and_position(font.scale(), pos)) {
                let min = g.px_bounds().min;
                g.draw(|x, y, a| {
                    let i = (y as usize + min.y.max(0.) as usize) * self.width
                        + x as usize
                        + min.x.max(0.) as usize;
                    if let Some(px) = self.buf.get_mut(i) {
                        let blend = |shift: u32| {
                            let channel = |c: u32| ((c >> shift) & 255) as f32;
                            ((channel(*px) * (1. - a) + channel(color) * a).round() as u32) << shift
                        };
                        *px = blend(16) | blend(8) | blend(0);
                    }
                });
            }
            pos.x += font.h_advance(id);
        }
    }
}
