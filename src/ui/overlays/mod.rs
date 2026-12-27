pub mod confirm;
pub mod error;
pub mod help;
pub mod settings;
pub mod topic_picker;

use crate::app::{App, Overlay};
use crate::ui::theme::Palette;
use ratatui::layout::Rect;
use ratatui::Frame;

pub fn render_overlay(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    match &app.overlay {
        Overlay::None => {}
        Overlay::TopicPicker(_) => topic_picker::render(frame, area, app, pal),
        Overlay::Settings => settings::render(frame, area, app, pal),
        Overlay::ConfirmEnd { .. } | Overlay::ConfirmQuit => confirm::render(frame, area, app, pal),
        Overlay::Help => help::render(frame, area, app, pal),
        Overlay::Error(_) => error::render(frame, area, app, pal),
    }
}
