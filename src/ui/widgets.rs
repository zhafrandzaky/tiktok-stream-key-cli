use crate::ui::theme::Palette;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Block, BorderType};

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
