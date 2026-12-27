use crate::app::App;
use crate::config::Language;
use crate::i18n::tr;
use crate::ui::theme::Palette;
use crate::ui::widgets::{card_block, modal_area};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Wrap};
use ratatui::Frame;

pub fn render(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let lang = app.config.language;
    let modal = modal_area(area, 60, 10);
    frame.render_widget(Clear, modal);
    let block = card_block(format!(" {} ", tr(lang, "settings.title")), pal)
        .style(Style::default().bg(pal.surface));
    let body = block.inner(modal);
    frame.render_widget(block, modal);
    if body.width < 8 || body.height < 3 {
        return;
    }
    let content = Rect::new(
        body.x + 1,
        body.y + 1,
        body.width.saturating_sub(2),
        body.height.saturating_sub(2),
    );
    let language_en_active = app.config.language == Language::En;
    let language_id_active = app.config.language == Language::Id;
    let theme_dark_active = app.config.theme == crate::config::Theme::Dark;
    let theme_light_active = app.config.theme == crate::config::Theme::Light;
    let marker = |active: bool, pal: &Palette| {
        if active {
            Span::styled(
                "● ",
                Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled("○ ", Style::default().fg(pal.muted))
        }
    };
    let lines = vec![
        Line::from(vec![
            Span::styled(
                format!("{}: ", tr(lang, "settings.language")),
                Style::default().fg(pal.text).add_modifier(Modifier::BOLD),
            ),
            marker(language_en_active, pal),
            Span::styled(
                tr(lang, "settings.language_en"),
                Style::default().fg(pal.text),
            ),
            Span::raw("    "),
            marker(language_id_active, pal),
            Span::styled(
                tr(lang, "settings.language_id"),
                Style::default().fg(pal.text),
            ),
        ]),
        Line::from(vec![
            Span::styled(
                format!("{}: ", tr(lang, "settings.theme")),
                Style::default().fg(pal.text).add_modifier(Modifier::BOLD),
            ),
            marker(theme_dark_active, pal),
            Span::styled(
                tr(lang, "settings.theme_dark"),
                Style::default().fg(pal.text),
            ),
            Span::raw("    "),
            marker(theme_light_active, pal),
            Span::styled(
                tr(lang, "settings.theme_light"),
                Style::default().fg(pal.text),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            tr(lang, "settings.hints"),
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
