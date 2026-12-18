mod app;
#[cfg(target_os = "linux")]
mod layer;
use std::{env, path::Path};

fn preview(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    use cpui::{Context, Offscreen};
    let style = mote_style::Style::default();
    let (fonts, display) = app::fonts();
    let mut target = Offscreen::with_fonts(1920.0, 1080.0, 1.0, &fonts)?;
    let mut ctx = Context::new(app::theme(&style));
    let mut saver = app::Saver::new(style, display);
    for _ in 0..3 {
        ctx.frame(&mut target, &mut saver);
    }
    let shot = target.snapshot();
    let mut rgba = Vec::with_capacity(shot.pixels.len() * 4);
    for &pixel in &shot.pixels {
        let [b, g, r, _] = pixel.to_le_bytes();
        rgba.extend_from_slice(&[r, g, b, 255]);
    }
    let png = cpui_render::png::encode(shot.width, shot.height, &rgba);
    std::fs::write(path, png)?;
    println!("wrote {} ({}x{})", path.display(), shot.width, shot.height);
    Ok(())
}

fn main() {
    let mut args = env::args().skip(1);
    let result = match args.next().as_deref() {
        None => {
            #[cfg(target_os = "linux")]
            {
                layer::run()
            }
            #[cfg(not(target_os = "linux"))]
            {
                eprintln!(
                    "mote-screensaver: Wayland session is only available on Linux; use --preview"
                );
                std::process::exit(1);
            }
        }
        Some("stop") | Some("--stop") => {
            #[cfg(target_os = "linux")]
            {
                layer::stop()
            }
            #[cfg(not(target_os = "linux"))]
            {
                Ok(())
            }
        }
        Some("--preview") => {
            let path = args
                .next()
                .unwrap_or_else(|| "mote-screensaver-preview.png".into());
            preview(Path::new(&path))
        }
        Some("-h") | Some("--help") => {
            println!("Usage: mote-screensaver [--preview FILE | stop]");
            Ok(())
        }
        Some(other) => {
            eprintln!("mote-screensaver: unknown argument: {other}");
            std::process::exit(2);
        }
    };
    if let Err(err) = result {
        eprintln!("mote-screensaver: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui::{Context, Offscreen};

    #[test]
    fn next_minute_delay() {
        assert_eq!(
            app::until_next_minute(0, 0),
            std::time::Duration::from_millis(60_000)
        );
        assert_eq!(
            app::until_next_minute(59, 500),
            std::time::Duration::from_millis(500)
        );
        assert_eq!(
            app::until_next_minute(125, 0),
            std::time::Duration::from_millis(55_000)
        );
    }

    #[test]
    fn renders_mote_grid_palette() {
        let style = mote_style::Style::default();
        let (fonts, display) = app::fonts();
        let mut target = Offscreen::with_fonts(1920.0, 1080.0, 1.0, &fonts).unwrap();
        let mut ctx = Context::new(app::theme(&style));
        let mut saver = app::Saver::new(style, display);
        for _ in 0..3 {
            ctx.frame(&mut target, &mut saver);
        }
        let shot = target.snapshot();
        assert_eq!((shot.width, shot.height), (1920, 1080));
        let has = |hex: u32| {
            shot.pixels
                .iter()
                .any(|pixel| pixel & 0x00ff_ffff == hex & 0x00ff_ffff)
        };
        let other = shot
            .pixels
            .iter()
            .filter(|pixel| *pixel & 0x00ff_ffff != app::BACKGROUND)
            .count();
        assert!(has(app::BACKGROUND));
        assert!(has(app::MINT));
        assert!(has(0xAC9AFF));
        assert!(other > 10_000);
    }
}
