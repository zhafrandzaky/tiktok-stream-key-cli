use crate::ui::theme::Palette;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub fn truncate_width(text: &str, max_width: usize) -> String {
    if UnicodeWidthStr::width(text) <= max_width {
        return text.to_string();
    }
    if max_width == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut width = 0usize;
    for ch in text.chars() {
        let char_width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if width + char_width > max_width.saturating_sub(1) {
            break;
        }
        out.push(ch);
        width += char_width;
    }
    out.push('…');
    out
}

pub fn modal_area(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    let x = area.x + (area.width - width) / 2;
    let y = area.y + (area.height - height) / 2;
    Rect::new(x, y, width, height)
}

pub fn card_block<'a>(title: impl Into<Line<'a>>, palette: &Palette) -> Block<'a> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(palette.border))
        .title(title)
}

pub fn wrap_lines(lines: Vec<Line<'static>>, width: usize) -> Vec<Line<'static>> {
    if width == 0 {
        return lines;
    }
    let mut out = Vec::new();
    for line in lines {
        let mut chars: Vec<(char, Style)> = Vec::new();
        for span in line.spans {
            for ch in span.content.chars() {
                chars.push((ch, span.style));
            }
        }
        if chars.is_empty() {
            out.push(Line::from(""));
            continue;
        }
        let mut start = 0usize;
        while start < chars.len() {
            let mut used = 0usize;
            let mut end = start;
            let mut last_space: Option<usize> = None;
            while end < chars.len() {
                let ch = chars[end].0;
                let char_width = UnicodeWidthChar::width(ch).unwrap_or(0);
                if used + char_width > width && end > start {
                    break;
                }
                if ch == ' ' {
                    last_space = Some(end);
                }
                used += char_width;
                end += 1;
            }
            let (break_at, next_start) = if end < chars.len() {
                match last_space {
                    Some(space) if space > start => (space, space + 1),
                    _ => (end, end),
                }
            } else {
                (end, end)
            };
            let mut spans: Vec<Span<'static>> = Vec::new();
            for &(ch, style) in &chars[start..break_at] {
                spans.push(Span::styled(ch.to_string(), style));
            }
            out.push(Line::from(spans));
            let mut next = next_start;
            if break_at < chars.len() && chars[break_at].0 == ' ' {
                while next < chars.len() && chars[next].0 == ' ' {
                    next += 1;
                }
            }
            if next <= start {
                next = start + 1;
            }
            start = next;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Rect;

    #[test]
    fn modal_area_centers_and_clamps() {
        let area = Rect::new(0, 0, 100, 40);
        let modal = modal_area(area, 60, 20);
        assert_eq!(modal.x, 20);
        assert_eq!(modal.y, 10);
        assert_eq!(modal.width, 60);
        assert_eq!(modal.height, 20);
        let clamped = modal_area(Rect::new(0, 0, 20, 10), 60, 20);
        assert_eq!(clamped, Rect::new(0, 0, 20, 10));
        let offset = Rect::new(5, 4, 20, 10);
        let modal = modal_area(offset, 10, 4);
        assert_eq!(modal.x, 10);
        assert_eq!(modal.y, 7);
    }
}
