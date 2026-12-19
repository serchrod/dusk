use gtk4::{gdk::RGBA, glib, pango};
use serde::Deserialize;
use std::{fs, io::ErrorKind};
use vte4::prelude::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    height: i32,
    pub animation_ms: u32,
    opacity: f32,
    font: String,
    font_size: i32,
    foreground: String,
    background: String,
    cursor: String,
    selection: String,
    palette: [String; 16],
}

fn color(hex: &str) -> Result<RGBA, String> {
    if hex.len() != 7 || !hex.starts_with('#') || !hex[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("expected #RRGGBB, got {hex:?}"));
    }
    let channel = |i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap() as f32 / 255.;
    Ok(RGBA::new(channel(1), channel(3), channel(5), 1.))
}

impl Theme {
    fn parse(input: &str) -> Result<Self, String> {
        let mut table = include_str!("../config.toml")
            .parse::<toml::Table>()
            .expect("valid bundled TOML");
        table.extend(input.parse::<toml::Table>().map_err(|e| e.to_string())?);
        let theme: Theme = table
            .try_into()
            .map_err(|e: toml::de::Error| e.to_string())?;
        if theme.animation_ms > 2000 {
            return Err("animation_ms must be 0–2000".into());
        }
        if !(120..=8192).contains(&theme.height)
            || !(0.0..=1.0).contains(&theme.opacity)
            || !(6..=72).contains(&theme.font_size)
            || theme.font.trim().is_empty()
        {
            return Err(
                "expected height 120–8192, opacity 0–1, a font name and font_size 6–72".into(),
            );
        }
        for value in [
            &theme.background,
            &theme.foreground,
            &theme.cursor,
            &theme.selection,
        ]
        .into_iter()
        .chain(theme.palette.iter())
        {
            color(value)?;
        }
        Ok(theme)
    }

    pub fn load() -> Result<Self, String> {
        let path = glib::user_config_dir().join("dusk/config.toml");
        match fs::read_to_string(&path) {
            Ok(input) => Self::parse(&input),
            Err(e) if e.kind() == ErrorKind::NotFound => Self::parse(""),
            Err(e) => Err(e.to_string()),
        }
        .map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn bundled() -> Self {
        Self::parse("").expect("valid bundled theme")
    }

    pub fn apply(&self, window: &gtk4::Window, terminal: &vte4::Terminal, css: &gtk4::CssProvider) {
        window.set_default_height(self.height);
        let mut font = pango::FontDescription::new();
        font.set_family(&self.font);
        font.set_size(self.font_size * pango::SCALE);
        terminal.set_font(Some(&font));
        terminal.set_cell_height_scale(1.12);
        let palette = self.palette.each_ref().map(|s| color(s).unwrap());
        let mut background = color(&self.background).unwrap();
        let cursor = color(&self.cursor).unwrap();
        terminal.set_color_cursor(Some(&cursor));
        terminal.set_color_cursor_foreground(Some(&background));
        terminal.set_color_highlight(Some(&color(&self.selection).unwrap()));
        background.set_alpha(self.opacity);
        terminal.set_colors(
            Some(&color(&self.foreground).unwrap()),
            Some(&background),
            &palette.each_ref(),
        );
        css.load_from_string(&format!(
            "
            window.dusk {{ background: transparent; border-bottom: 2px solid {}; }}
            window.dusk vte-terminal {{ padding: 14px 20px; background: transparent; }}
        ",
            self.cursor
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_config_inherits_defaults() {
        let t = Theme::parse("height = 512\nopacity = 0.8").unwrap();
        assert_eq!(t.height, 512);
        assert_eq!(t.opacity, 0.8);
        assert_eq!(t.palette, Theme::bundled().palette);
    }

    #[test]
    fn reject_invalid_input() {
        for input in [
            "animation_ms = -1",
            "animation_ms = 2001",
            "height = 0",
            "opacity = nan",
            "opacity = 1.1",
            "font_size = -1",
            "font = ''",
            "cursor = '#GG00FF'",
            "palette = []",
            "typo = 3",
            "bad = [",
        ] {
            assert!(Theme::parse(input).is_err(), "{input}");
        }
    }
}
