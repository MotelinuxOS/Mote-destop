//! Mote Grid idle screensaver rendering.
//!
//! This is only a visual idle layer. Authentication stays with `swaylock`; this
//! app never asks for credentials and exits on the first real input event.
use chrono::{Local, Timelike};
use cpui::{
    App, Color, Font, FontKind, FontSet, FontSpec, FontStack, Painter, Rect, Sizing, Theme, Ui,
};
use mote_style::Style;
use std::time::Duration;

pub const BACKGROUND: u32 = 0x101015;
pub const SURFACE: u32 = 0x17171E;
pub const LINE: u32 = 0x35353E;
pub const TEXT: u32 = 0xF8F8FB;
pub const MINT: u32 = 0x70D6BC;
pub const NODES: usize = 11;
pub const STEP: Duration = Duration::from_millis(700);

pub fn fonts() -> (FontSet, FontKind) {
    let mut fonts = FontSet::default();
    let display = fonts.add(FontStack::proportional(vec![FontSpec::Bytes(
        include_bytes!("../assets/MoteDisplaySC-Regular.ttf"),
    )]));
    (fonts, display)
}

pub fn theme(style: &Style) -> Theme {
    let mut theme = Theme::dark();
    theme.background = Color::hex(BACKGROUND);
    theme.surface = Color::hex(SURFACE);
    theme.border = Color::hex(LINE);
    theme.foreground = Color::hex(TEXT);
    theme.accent = style.accent.color(true);
    theme.motion = if style.reduced_motion { 0.0 } else { 1.0 };
    theme
}

pub fn until_next_minute(second: u32, millis: u32) -> Duration {
    let elapsed = ((second % 60) * 1000 + millis.min(999)) % 60_000;
    Duration::from_millis(u64::from(60_000 - elapsed))
}

pub struct Saver {
    style: Style,
    display: FontKind,
}

impl Saver {
    pub fn new(style: Style, display: FontKind) -> Self {
        Self { style, display }
    }
}

impl App for Saver {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let now = Local::now();
        if self.style.reduced_motion {
            ui.request_repaint_after(until_next_minute(
                now.second(),
                now.timestamp_subsec_millis(),
            ));
        } else {
            ui.request_repaint_after(STEP);
        }
        let time = now.format("%H:%M").to_string();
        let phase = if self.style.reduced_motion {
            0
        } else {
            (ui.elapsed().as_millis() / STEP.as_millis()) as usize % NODES
        };
        let accent = self.style.accent.color(true);
        let display = self.display;
        ui.stack().fill().bg(Color::hex(BACKGROUND)).children(|ui| {
            ui.canvas(Sizing::FILL, Sizing::FILL)
                .aria_label("Mote screensaver")
                .paint(|p| paint(p, &time, phase, accent, display));
        });
    }
}

fn paint(p: &mut Painter<'_>, time: &str, phase: usize, accent: Color, display: FontKind) {
    let (w, h) = p.size();
    if w < 1.0 || h < 1.0 {
        return;
    }
    let s = (h / 1080.0).clamp(0.55, 2.0);
    p.rect(Rect::new(0.0, 0.0, w, h), Color::hex(BACKGROUND));

    let line = Color::hex(LINE);
    let text = Color::hex(TEXT);
    let mint = Color::hex(MINT);
    let surface = Color::hex(SURFACE);
    let inset = 48.0 * s;
    let fx = inset;
    let fy = inset;
    let fw = (w - inset * 2.0).max(1.0);
    let fh = (h - inset * 2.0).max(1.0);
    let right = fx + fw;
    let bottom = fy + fh;

    p.rect(Rect::new(fx, fy, fw, 1.0), line.alpha(0.85));
    p.rect(Rect::new(fx, bottom - 1.0, fw, 1.0), line.alpha(0.85));
    p.rect(Rect::new(fx, fy, 1.0, fh), line.alpha(0.85));
    p.rect(Rect::new(right - 1.0, fy, 1.0, fh), line.alpha(0.85));

    let corner = 22.0 * s;
    let thick = (2.0 * s).max(1.0);
    for (x, y, dx, dy) in [(fx, fy, 1.0, 1.0), (right, bottom, -1.0, -1.0)] {
        let x0 = if dx > 0.0 { x } else { x - corner };
        let y0 = if dy > 0.0 { y } else { y - thick };
        p.rect(Rect::new(x0, y0, corner, thick), mint);
        let y1 = if dy > 0.0 { y } else { y - corner };
        p.rect(Rect::new(x0, y1, thick, corner), mint);
    }

    let mark = 5.0 * s;
    let gap = 4.0 * s;
    let gx = right - 28.0 * s - (mark * 3.0 + gap * 2.0);
    let gy = fy + 28.0 * s;
    for row in 0..3 {
        for col in 0..3 {
            let color = if row == 0 && col == 2 { mint } else { accent };
            p.rect(
                Rect::new(
                    gx + col as f32 * (mark + gap),
                    gy + row as f32 * (mark + gap),
                    mark,
                    mark,
                ),
                color.alpha(0.82),
            );
        }
    }

    let mut label_font = Font::new(display, 15.0 * s);
    label_font.letter_spacing = 1.6 * s;
    let label = "MOTE LINUX / IDLE";
    let label_w = p.measure(label_font, label);
    p.text(
        label_font,
        (fx + 28.0 * s, bottom - 28.0 * s - 15.0 * s),
        label,
        text.alpha(0.76),
    );
    p.rect(
        Rect::new(
            fx + 28.0 * s,
            bottom - 28.0 * s - 15.0 * s - 8.0 * s,
            label_w,
            1.0,
        ),
        line.alpha(0.75),
    );

    let cx = w / 2.0;
    let cy = h / 2.0;
    let mark_center = (cx, cy - 142.0 * s);
    let r = 20.0 * s;
    let hex = [
        (mark_center.0, mark_center.1 - r),
        (mark_center.0 + r * 0.87, mark_center.1 - r * 0.5),
        (mark_center.0 + r * 0.87, mark_center.1 + r * 0.5),
        (mark_center.0, mark_center.1 + r),
        (mark_center.0 - r * 0.87, mark_center.1 + r * 0.5),
        (mark_center.0 - r * 0.87, mark_center.1 - r * 0.5),
    ];
    let stroke = (1.8 * s).max(1.0);
    for i in 0..6 {
        p.line(hex[i], hex[(i + 1) % 6], stroke, mint);
    }
    let m = 10.0 * s;
    let m_mid = mark_center.1 + 1.0 * s;
    p.line(
        (mark_center.0 - m, m_mid + m * 0.55),
        (mark_center.0 - m, m_mid - m * 0.55),
        2.0 * s,
        mint,
    );
    p.line(
        (mark_center.0 - m, m_mid - m * 0.55),
        (mark_center.0, m_mid + m * 0.15),
        2.0 * s,
        mint,
    );
    p.line(
        (mark_center.0, m_mid + m * 0.15),
        (mark_center.0 + m, m_mid - m * 0.55),
        2.0 * s,
        mint,
    );
    p.line(
        (mark_center.0 + m, m_mid - m * 0.55),
        (mark_center.0 + m, m_mid + m * 0.55),
        2.0 * s,
        mint,
    );

    let mut brand_font = Font::new(display, 16.0 * s);
    brand_font.letter_spacing = 2.2 * s;
    let brand = "MOTE LINUX";
    let brand_w = p.measure(brand_font, brand);
    p.text(brand_font, (cx - brand_w / 2.0, cy - 96.0 * s), brand, mint);

    let mut clock_font = Font::new(display, 144.0 * s);
    clock_font.tabular_nums = true;
    let clock_w = p.measure(clock_font, time);
    p.text(clock_font, (cx - clock_w / 2.0, cy - 56.0 * s), time, text);

    let cell = 11.0 * s;
    let node_gap = 9.0 * s;
    let total = NODES as f32 * cell + (NODES as f32 - 1.0) * node_gap;
    let start = cx - total / 2.0;
    let ny = cy + 108.0 * s;
    for i in 0..NODES {
        let x = start + i as f32 * (cell + node_gap);
        let rect = Rect::new(x, ny, cell, cell);
        if i == phase {
            p.rect(rect, accent);
        } else {
            p.rect(rect, surface);
            p.rect(Rect::new(x, ny, cell, 1.0), line.alpha(0.85));
            p.rect(Rect::new(x, ny + cell - 1.0, cell, 1.0), line.alpha(0.85));
            p.rect(Rect::new(x, ny, 1.0, cell), line.alpha(0.85));
            p.rect(Rect::new(x + cell - 1.0, ny, 1.0, cell), line.alpha(0.85));
        }
    }

    let hint_font = Font::ui(13.0 * s);
    let hint = "按任意键或移动鼠标返回";
    let hint_w = p.measure(hint_font, hint);
    p.text(
        hint_font,
        (cx - hint_w / 2.0, cy + 152.0 * s),
        hint,
        text.alpha(0.58),
    );
}
