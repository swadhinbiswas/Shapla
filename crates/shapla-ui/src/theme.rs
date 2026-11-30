//! Hot-swappable TOML themes with a 256-colour fallback.

use ratatui::style::Color;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Palette {
    background: String,
    panel: String,
    border: String,
    focus: String,
    text: String,
    muted: String,
    gold: String,
    teal: String,
    up: String,
    down: String,
    neutral: String,
    warning: String,
    info: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ThemeFile {
    name: String,
    palette: Palette,
}

/// Fully resolved theme. All fields are 24-bit colours; `fallback()` produces
/// a 16-colour approximation for terminals without truecolor support.
#[derive(Clone, Debug)]
pub struct Theme {
    pub name: String,
    pub background: Color,
    pub panel: Color,
    pub border: Color,
    pub focus: Color,
    pub text: Color,
    pub muted: Color,
    pub gold: Color,
    pub teal: Color,
    pub up: Color,
    pub down: Color,
    pub neutral: Color,
    pub warning: Color,
    pub info: Color,
}

fn parse(hex: &str) -> Color {
    let s = hex.trim_start_matches('#');
    if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(255);
        let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(255);
        let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(255);
        Color::Rgb(r, g, b)
    } else {
        Color::White
    }
}

impl Theme {
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let file: ThemeFile = toml::from_str(text).map_err(|e| e.to_string())?;
        Ok(Self {
            name: file.name,
            background: parse(&file.palette.background),
            panel: parse(&file.palette.panel),
            border: parse(&file.palette.border),
            focus: parse(&file.palette.focus),
            text: parse(&file.palette.text),
            muted: parse(&file.palette.muted),
            gold: parse(&file.palette.gold),
            teal: parse(&file.palette.teal),
            up: parse(&file.palette.up),
            down: parse(&file.palette.down),
            neutral: parse(&file.palette.neutral),
            warning: parse(&file.palette.warning),
            info: parse(&file.palette.info),
        })
    }

    pub fn change_color(&self, pct: f64) -> Color {
        if pct > 0.001 {
            self.up
        } else if pct < -0.001 {
            self.down
        } else {
            self.neutral
        }
    }

    /// Approximate colours for 16-colour terminals.
    pub fn fallback(&self) -> Self {
        let mut t = self.clone();
        t.background = Color::Black;
        t.panel = Color::Reset;
        t.border = Color::DarkGray;
        t.focus = Color::Green;
        t.text = Color::White;
        t.muted = Color::Gray;
        t.gold = Color::Yellow;
        t.teal = Color::Green;
        t.up = Color::Green;
        t.down = Color::LightRed;
        t.warning = Color::Yellow;
        t.info = Color::LightBlue;
        t
    }
}

const SHAPLA_DARK: &str = include_str!("../../../assets/themes/shapla-dark.toml");
const PAPER_LIGHT: &str = include_str!("../../../assets/themes/paper-light.toml");
const HIGH_CONTRAST: &str = include_str!("../../../assets/themes/high-contrast.toml");
const COLORBLIND: &str = include_str!("../../../assets/themes/colorblind.toml");
const TOKYO_NIGHT: &str = include_str!("../../../assets/themes/tokyo-night.toml");
const NORD: &str = include_str!("../../../assets/themes/nord.toml");
const DRACULA: &str = include_str!("../../../assets/themes/dracula.toml");
const GRUVBOX: &str = include_str!("../../../assets/themes/gruvbox.toml");
const CATPPUCCIN: &str = include_str!("../../../assets/themes/catppuccin.toml");

/// All bundled themes, in the order cycled by the `t` key.
#[derive(Clone, Debug)]
pub struct ThemeSet {
    pub themes: Vec<Theme>,
    pub index: usize,
}

impl Default for ThemeSet {
    fn default() -> Self {
        Self::new()
    }
}

impl ThemeSet {
    pub fn new() -> Self {
        let themes = [
            SHAPLA_DARK,
            PAPER_LIGHT,
            HIGH_CONTRAST,
            COLORBLIND,
            TOKYO_NIGHT,
            NORD,
            DRACULA,
            GRUVBOX,
            CATPPUCCIN,
        ]
        .iter()
        .filter_map(|t| Theme::from_toml(t).ok())
        .collect();
        Self { themes, index: 0 }
    }

    pub fn current(&self) -> &Theme {
        &self.themes[self.index.min(self.themes.len().saturating_sub(1))]
    }

    /// Advance to the next theme in the cycle.
    pub fn cycle(&mut self) -> &Theme {
        if !self.themes.is_empty() {
            self.index = (self.index + 1) % self.themes.len();
        }
        self.current()
    }

    pub fn by_name(&mut self, name: &str) -> bool {
        if let Some(i) = self
            .themes
            .iter()
            .position(|t| t.name.eq_ignore_ascii_case(name))
        {
            self.index = i;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loads_all_themes() {
        let set = ThemeSet::new();
        assert_eq!(set.themes.len(), 9);
        assert_eq!(set.current().name, "shapla-dark");
    }
}
