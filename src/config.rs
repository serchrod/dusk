use gtk4::{gdk::RGBA, glib, pango};
use serde::Deserialize;
use std::{fs, io::ErrorKind};
use vte4::prelude::*;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LastExit {
    Hide,
    Quit,
    Restart,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub start_at_login: bool,
    pub on_last_exit: LastExit,
    pub height: i32,
    pub width_percent: i32,
    pub height_percent: i32,
    scrollback: u32,
    cursor_shape: String,
    cursor_blink: bool,
    pub theme: String,
    #[serde(default)]
    pub shortcuts: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub monitor: String,
    #[serde(default)]
    pub profiles: std::collections::BTreeMap<String, Vec<String>>,
    pub animation_ms: u32,
    pub opacity: f32,
    font: String,
    pub font_size: i32,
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
    pub fn parse(input: &str) -> Result<Self, String> {
        let mut table = include_str!("../config.toml")
            .parse::<toml::Table>()
            .expect("valid bundled TOML");
        table.extend(input.parse::<toml::Table>().map_err(|e| e.to_string())?);
        let mut theme: Theme = table
            .try_into()
            .map_err(|e: toml::de::Error| e.to_string())?;
        if !(25..=100).contains(&theme.width_percent)
            || !(theme.height_percent == 0 || (15..=100).contains(&theme.height_percent))
            || theme.scrollback > 1_000_000
            || !matches!(theme.cursor_shape.as_str(), "beam" | "underline" | "block")
        {
            return Err("Check width_percent, height_percent, scrollback or cursor_shape".into());
        }
        if theme.profiles.values().any(|cmd| {
            cmd.first().is_none_or(|s| s.trim().is_empty()) || cmd.iter().any(|s| s.contains('\0'))
        }) {
            return Err("Profiles require an executable and optional arguments".into());
        }
        for action in theme.shortcuts.keys() {
            if !matches!(
                action.as_str(),
                "new-tab"
                    | "duplicate-tab"
                    | "split-right"
                    | "split-down"
                    | "copy"
                    | "paste"
                    | "find"
                    | "close"
                    | "fullscreen"
                    | "move-tab-left"
                    | "move-tab-right"
                    | "prev-tab"
                    | "next-tab"
                    | "pane"
                    | "back-pane"
                    | "in"
                    | "out"
                    | "reset"
                    | "hide"
            ) {
                return Err(format!("Unknown shortcut: {action}"));
            }
        }
        match theme.theme.as_str() {
            "afterglow" => (),
            "tide" => theme.preset("#0D202B", "#D5EDF1", "#6DE3D1", "#245060"),
            "orchard" => theme.preset("#201928", "#F7E4EF", "#F7A9CA", "#5A3856"),
            _ => return Err("Unknown theme".into()),
        }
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

    fn preset(&mut self, bg: &str, fg: &str, cursor: &str, selection: &str) {
        self.background = bg.into();
        self.foreground = fg.into();
        self.cursor = cursor.into();
        self.selection = selection.into();
    }

    pub fn style(&self, window: &gtk4::Window, css: &gtk4::CssProvider) {
        use gtk4_layer_shell::{Edge, LayerShell};
        let display = WidgetExt::display(window);
        let screens = display.monitors();
        let selected = (0..screens.n_items())
            .filter_map(|i| screens.item(i).and_downcast::<gtk4::gdk::Monitor>())
            .find(|m| m.connector().is_some_and(|name| name == self.monitor));
        if window.is_layer_window()
            && !window.is_visible()
            && (!self.monitor.is_empty() || window.monitor().is_some())
        {
            window.set_monitor(selected.as_ref());
        }
        let monitor = selected
            .or_else(|| {
                window
                    .surface()
                    .and_then(|s| display.monitor_at_surface(&s))
            })
            .or_else(|| screens.item(0).and_downcast::<gtk4::gdk::Monitor>());
        let mut height = self.height;
        if let Some(m) = monitor {
            let rect = m.geometry();
            if self.height_percent != 0 {
                height = (rect.height() * self.height_percent / 100).max(120);
            }
            if window.is_layer_window() {
                let margin = if window.is_anchor(Edge::Bottom) {
                    0
                } else {
                    rect.width() * (100 - self.width_percent) / 200
                };
                for edge in [Edge::Left, Edge::Right] {
                    window.set_margin(edge, margin);
                }
            }
        }
        window.set_default_height(height);
        css.load_from_string(
            &include_str!("style.css")
                .replace("@ink", &self.foreground)
                .replace("@accent", &self.cursor)
                .replace("@base", &self.background)
                .replace("@opacity", &self.opacity.to_string()),
        );
    }

    pub fn apply(&self, terminal: &vte4::Terminal) {
        terminal.set_scrollback_lines(self.scrollback.into());
        terminal.set_cursor_shape(match self.cursor_shape.as_str() {
            "beam" => vte4::CursorShape::Ibeam,
            "underline" => vte4::CursorShape::Underline,
            _ => vte4::CursorShape::Block,
        });
        terminal.set_cursor_blink_mode(if self.cursor_blink {
            vte4::CursorBlinkMode::On
        } else {
            vte4::CursorBlinkMode::Off
        });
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
        background.set_alpha(0.);
        terminal.set_colors(
            Some(&color(&self.foreground).unwrap()),
            Some(&background),
            &palette.each_ref(),
        );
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
    fn login_preference() {
        assert!(Theme::parse("").unwrap().start_at_login);
        assert!(
            !Theme::parse("start_at_login = false")
                .unwrap()
                .start_at_login
        );
        assert!(Theme::parse("start_at_login = 'false'").is_err());
    }

    #[test]
    fn last_exit_policy() {
        assert_eq!(Theme::parse("").unwrap().on_last_exit, LastExit::Hide);
        for (value, expected) in [
            ("hide", LastExit::Hide),
            ("quit", LastExit::Quit),
            ("restart", LastExit::Restart),
        ] {
            assert_eq!(
                Theme::parse(&format!("on_last_exit = '{value}'"))
                    .unwrap()
                    .on_last_exit,
                expected
            );
        }
        assert!(Theme::parse("on_last_exit = 'close'").is_err());
    }

    #[test]
    fn reject_invalid_input() {
        for input in [
            "width_percent=0",
            "height_percent=101",
            "scrollback=-1",
            "cursor_shape='circle'",
            "theme='x'",
            "profiles.X=[]",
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
