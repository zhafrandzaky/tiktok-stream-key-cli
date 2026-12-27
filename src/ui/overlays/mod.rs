pub mod topic_picker;

use crate::app::{App, Overlay};
use crate::ui::theme::Palette;
use ratatui::layout::Rect;
use ratatui::Frame;

pub fn render_overlay(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    if matches!(app.overlay, Overlay::TopicPicker(_)) {
        topic_picker::render(frame, area, app, pal);
    }
}
