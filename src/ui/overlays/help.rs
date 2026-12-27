use crate::app::App;
use crate::i18n::tr;
use crate::ui::theme::Palette;
use crate::ui::widgets::{card_block, modal_area};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Wrap};
use ratatui::Frame;

pub fn render(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let lang = app.config.language;
    let width = ((area.width as u32 * 86) / 100)
        .clamp(60, 104)
        .min(area.width as u32) as u16;
    let modal = modal_area(area, width, 18);
    frame.render_widget(Clear, modal);
    let block = card_block(format!(" {} ", tr(lang, "help.title")), pal)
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
    let keys = [
        "help.global",
        "help.session",
        "help.setup",
        "help.credentials",
        "help.topic_picker",
    ];
    let mut lines: Vec<Line<'static>> = keys
        .iter()
        .map(|key| Line::from(Span::styled(tr(lang, key), Style::default().fg(pal.text))))
        .collect();
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        tr(lang, "help.close"),
        Style::default().fg(pal.muted),
    )));
    frame.render_widget(
        Paragraph::new(lines)
            .style(Style::default().bg(pal.surface))
            .wrap(Wrap { trim: true }),
        content,
    );
}
