use crate::config::Theme;
use ratatui::style::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorDepth {
    TrueColor,
    Ansi256,
    Monochrome,
}

pub fn color_depth_from(no_color: bool, colorterm: Option<&str>) -> ColorDepth {
    if no_color {
        return ColorDepth::Monochrome;
    }
    match colorterm.map(str::to_ascii_lowercase) {
        Some(value) if value.contains("truecolor") || value.contains("24bit") => {
            ColorDepth::TrueColor
        }
        _ => ColorDepth::Ansi256,
    }
}

pub fn detect_color_depth() -> ColorDepth {
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
    let colorterm = std::env::var("COLORTERM").ok();
    color_depth_from(no_color, colorterm.as_deref())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub background: Color,
    pub surface: Color,
    pub border: Color,
    pub border_focus: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
}

pub fn palette(mode: Theme, depth: ColorDepth) -> Palette {
    if depth == ColorDepth::Monochrome {
        return Palette {
            background: Color::Reset,
            surface: Color::Reset,
            border: Color::Gray,
            border_focus: Color::White,
            text: Color::Reset,
            muted: Color::Gray,
            accent: Color::White,
            success: Color::Reset,
            warning: Color::White,
            error: Color::White,
        };
    }
    if depth == ColorDepth::Ansi256 {
        let values: [u8; 10] = match mode {
            Theme::Dark => [233, 235, 238, 80, 252, 245, 80, 78, 220, 203],
            Theme::Light => [255, 231, 250, 30, 232, 244, 30, 28, 130, 124],
        };
        return Palette {
            background: Color::Indexed(values[0]),
            surface: Color::Indexed(values[1]),
            border: Color::Indexed(values[2]),
            border_focus: Color::Indexed(values[3]),
            text: Color::Indexed(values[4]),
            muted: Color::Indexed(values[5]),
            accent: Color::Indexed(values[6]),
            success: Color::Indexed(values[7]),
            warning: Color::Indexed(values[8]),
            error: Color::Indexed(values[9]),
        };
    }
    let rgb: [(u8, u8, u8); 10] = match mode {
        Theme::Dark => [
            (11, 15, 20),
            (17, 24, 33),
            (42, 54, 68),
            (79, 209, 197),
            (230, 237, 243),
            (139, 152, 165),
            (79, 209, 197),
            (52, 211, 153),
            (251, 191, 36),
            (248, 113, 113),
        ],
        Theme::Light => [
            (245, 247, 250),
            (255, 255, 255),
            (215, 222, 231),
            (15, 118, 110),
            (17, 24, 39),
            (107, 114, 128),
            (15, 118, 110),
            (4, 120, 87),
            (180, 83, 9),
            (185, 28, 28),
        ],
    };
    let color = |index: usize| Color::Rgb(rgb[index].0, rgb[index].1, rgb[index].2);
    Palette {
        background: color(0),
        surface: color(1),
        border: color(2),
        border_focus: color(3),
        text: color(4),
        muted: color(5),
        accent: color(6),
        success: color(7),
        warning: color(8),
        error: color(9),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Theme;

    fn assert_no_rgb(palette: &Palette) {
        for color in [
            palette.background,
            palette.surface,
            palette.border,
            palette.border_focus,
            palette.text,
            palette.muted,
            palette.accent,
            palette.success,
            palette.warning,
            palette.error,
        ] {
            assert!(!matches!(color, ratatui::style::Color::Rgb(..)));
        }
    }

    #[test]
    fn color_depth_prefers_no_color_then_truecolor() {
        assert_eq!(
            color_depth_from(true, Some("truecolor")),
            ColorDepth::Monochrome
        );
        assert_eq!(
            color_depth_from(false, Some("truecolor")),
            ColorDepth::TrueColor
        );
        assert_eq!(
            color_depth_from(false, Some("24bit")),
            ColorDepth::TrueColor
        );
        assert_eq!(color_depth_from(false, Some("")), ColorDepth::Ansi256);
        assert_eq!(color_depth_from(false, None), ColorDepth::Ansi256);
    }

    #[test]
    fn dark_and_light_palettes_differ() {
        let dark = palette(Theme::Dark, ColorDepth::TrueColor);
        let light = palette(Theme::Light, ColorDepth::TrueColor);
        assert_ne!(dark.background, light.background);
        assert_ne!(dark.text, light.text);
        assert_ne!(dark.accent, light.accent);
    }

    #[test]
    fn ansi256_never_uses_rgb() {
        for mode in [Theme::Dark, Theme::Light] {
            let pal = palette(mode, ColorDepth::Ansi256);
            assert_no_rgb(&pal);
            for color in [
                pal.background,
                pal.surface,
                pal.border,
                pal.text,
                pal.accent,
            ] {
                assert!(matches!(color, ratatui::style::Color::Indexed(_)));
            }
        }
    }

    #[test]
    fn monochrome_uses_no_rgb_or_indexed() {
        for mode in [Theme::Dark, Theme::Light] {
            let pal = palette(mode, ColorDepth::Monochrome);
            for color in [
                pal.background,
                pal.surface,
                pal.border,
                pal.border_focus,
                pal.text,
                pal.muted,
                pal.accent,
                pal.success,
                pal.warning,
                pal.error,
            ] {
                assert!(!matches!(
                    color,
                    ratatui::style::Color::Rgb(..) | ratatui::style::Color::Indexed(_)
                ));
            }
        }
    }
}
