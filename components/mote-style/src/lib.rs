//! Small shared preference for Mote's CPUI clients. Read once at process startup.
use cpui::{Color, Theme};
use std::{
    env, fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Accent {
    #[default]
    Iris,
    Ocean,
    Mono,
    Amber,
    Rose,
    Mint,
}
impl Accent {
    pub const ALL: [Self; 6] = [
        Self::Iris,
        Self::Ocean,
        Self::Mono,
        Self::Amber,
        Self::Rose,
        Self::Mint,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Iris => "iris",
            Self::Ocean => "ocean",
            Self::Mono => "mono",
            Self::Amber => "amber",
            Self::Rose => "rose",
            Self::Mint => "mint",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Iris => "鸢尾紫",
            Self::Ocean => "冰川蓝",
            Self::Mono => "单色",
            Self::Amber => "琥珀",
            Self::Rose => "蔷薇",
            Self::Mint => "薄荷青",
        }
    }

    pub fn color(self, dark: bool) -> Color {
        let (day, night) = match self {
            Self::Iris => (0x593bb5, 0xac9aff),
            Self::Ocean => (0x215d91, 0x83c8ff),
            Self::Mono => (0x32323d, 0xdadbe0),
            Self::Amber => (0x894b04, 0xffbd73),
            Self::Rose => (0xa1295b, 0xff94b4),
            Self::Mint => (0x176452, 0x70d6bc),
        };
        Color::hex(if dark { night } else { day })
    }
}
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct Style {
    pub dark: bool,
    pub accent: Accent,
    pub reduced_motion: bool,
}
fn file() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".config"))
        })
        .map(|p| p.join("mote/appearance"))
}
impl Style {
    fn parse(text: &str) -> Self {
        let mut style = Self::default();
        for line in text.lines() {
            match line.trim() {
                "mode=dark" => style.dark = true,
                "mode=light" => style.dark = false,
                entry if entry.starts_with("accent=") => {
                    if let Some(accent) = Accent::ALL.into_iter().find(|a| a.key() == &entry[7..]) {
                        style.accent = accent;
                    }
                }
                "motion=normal" => style.reduced_motion = false,
                "motion=reduced" => style.reduced_motion = true,
                _ => {}
            }
        }
        style
    }
    pub fn load() -> Self {
        file()
            .and_then(|path| fs::read_to_string(path).ok())
            .map(|s| Self::parse(&s))
            .unwrap_or_default()
    }
    pub fn save(self) -> io::Result<()> {
        self.write_to(&file().ok_or(io::ErrorKind::NotFound)?)
    }
    fn write_to(self, path: &Path) -> io::Result<()> {
        fs::create_dir_all(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = (|| {
            writeln!(out, "mode={}", if self.dark { "dark" } else { "light" })?;
            writeln!(out, "accent={}", self.accent.key())?;
            writeln!(
                out,
                "motion={}",
                if self.reduced_motion {
                    "reduced"
                } else {
                    "normal"
                }
            )?;
            out.sync_all()?;
            fs::rename(&tmp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
    pub fn theme(self) -> Theme {
        let mut t = if self.dark {
            Theme::dark()
        } else {
            Theme::light()
        }
        .with_accent(self.accent.color(self.dark))
        .with_radius(0);
        let (bg, surface, border, fg) = if self.dark {
            (0x101015, 0x17171e, 0x35353e, 0xf8f8fb)
        } else {
            (0xfafafa, 0xeeedf2, 0xceccd6, 0x191922)
        };
        t.background = Color::hex(bg);
        t.surface = Color::hex(surface);
        t.border = Color::hex(border);
        t.foreground = Color::hex(fg);
        if self.reduced_motion {
            t.motion = 0.;
        }
        t
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_and_defaults() {
        assert_eq!(Style::default().accent, Accent::Iris);
        assert_eq!(
            Style::parse("mode=light\naccent=mint\nmotion=normal").accent,
            Accent::Mint
        );
        assert_eq!(
            Style::parse("accent=ocean\naccent=unknown").accent,
            Accent::Ocean
        );
    }
    #[test]
    fn grid_contrast() {
        fn luminance(c: Color) -> f32 {
            let [r, g, b] = [c.r, c.g, c.b].map(|v| {
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            r * 0.2126 + g * 0.7152 + b * 0.0722
        }
        for accent in Accent::ALL {
            for dark in [false, true] {
                let t = Style {
                    dark,
                    accent,
                    ..Style::default()
                }
                .theme();
                for (text, base) in [
                    (t.accent_foreground, t.accent),
                    (t.foreground, t.background),
                    (t.foreground, t.surface),
                    (t.accent, t.surface),
                ] {
                    let a = luminance(text);
                    let b = luminance(base);
                    assert!(
                        (a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5,
                        "{accent:?} dark={dark}"
                    );
                }
            }
        }
    }
    #[test]
    fn persistence() {
        let dir = env::temp_dir().join(format!("mote-style-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("appearance");
        for accent in Accent::ALL {
            for dark in [false, true] {
                let mode = Style {
                    dark,
                    accent,
                    reduced_motion: dark,
                };
                mode.write_to(&file).unwrap();
                assert_eq!(Style::parse(&fs::read_to_string(&file).unwrap()), mode);
                assert_eq!(mode.theme().is_dark(), dark);
                assert_eq!(mode.theme().accent, accent.color(dark));
            }
        }
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
        assert_eq!(Style::parse("unrecognized=1"), Style::default());
    }
}
