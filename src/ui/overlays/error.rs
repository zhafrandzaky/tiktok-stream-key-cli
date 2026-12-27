use crate::app::{App, Overlay};
use crate::i18n::tr;
use crate::ui::theme::Palette;
use crate::ui::widgets::{card_block, modal_area};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Wrap};
use ratatui::Frame;

pub fn render(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let Overlay::Error(message) = &app.overlay else {
        return;
    };
    let lang = app.config.language;
    let modal = modal_area(area, 70, 10);
    frame.render_widget(Clear, modal);
    let block = card_block(format!(" {} ", tr(lang, "error.title")), pal)
        .style(Style::default().bg(pal.surface));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.width < 8 || inner.height < 3 {
        return;
    }
    let content = Rect::new(
        inner.x + 1,
        inner.y + 1,
        inner.width.saturating_sub(2),
        inner.height.saturating_sub(2),
    );
    let lines = vec![
        Line::from(Span::styled(
            message.clone(),
            Style::default().fg(pal.error).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            tr(lang, "error.hints"),
            Style::default().fg(pal.muted),
        )),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .style(Style::default().bg(pal.surface))
            .wrap(Wrap { trim: true }),
        content,
    );
}
