use crate::app::{App, SourceEntry};
use crate::config::Language;
use crate::i18n::tr;
use crate::session::SourceStatus;
use crate::ui::theme::Palette;
use crate::ui::widgets::card_block;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;

fn session_row(entry: &SourceEntry, app: &App, pal: &Palette, lang: Language) -> ListItem<'static> {
    let (glyph, label, badge_style) = match &entry.status {
        SourceStatus::Checking => (
            "…",
            tr(lang, "session.status.checking"),
            Style::default().fg(pal.warning),
        ),
        SourceStatus::Verified { .. } => (
            "●",
            tr(lang, "session.status.verified"),
            Style::default().fg(pal.success),
        ),
        SourceStatus::NotLoggedIn => (
            "○",
            tr(lang, "session.status.not_logged_in"),
            Style::default().fg(pal.muted),
        ),
        SourceStatus::Expired => (
            "!",
            tr(lang, "session.status.expired"),
            Style::default().fg(pal.error),
        ),
        SourceStatus::Error(_) => (
            "!",
            tr(lang, "session.status.error"),
            Style::default().fg(pal.error),
        ),
    };
    let mut spans = vec![
        Span::styled(
            entry.source.label(),
            Style::default().fg(pal.text).add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            format!("{glyph} {label}"),
            badge_style.add_modifier(Modifier::BOLD),
        ),
    ];
    if matches!(&entry.status, SourceStatus::Verified { live_status, .. } if live_status.is_live())
    {
        spans.push(Span::raw("  "));
        spans.push(Span::styled(
            "● LIVE",
            Style::default()
                .fg(pal.success)
                .add_modifier(Modifier::BOLD),
        ));
    }
    if let Some(session) = &app.active_session {
        if session.source.id == entry.source.id {
            if let Some(handle) = &session.account_handle {
                spans.push(Span::raw("  "));
                spans.push(Span::styled(
                    format!("@{handle}"),
                    Style::default().fg(pal.accent),
                ));
            }
        }
    }
    ListItem::new(Line::from(spans))
}

pub fn render(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let lang = app.config.language;
    let inner = Rect::new(
        area.x + 1,
        area.y,
        area.width.saturating_sub(2),
        area.height,
    );
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let block = card_block(format!(" {} ", tr(lang, "session.title")), pal)
        .style(Style::default().bg(pal.surface));
    let body = block.inner(inner);
    frame.render_widget(block, inner);
    if body.width == 0 || body.height == 0 {
        return;
    }

    if app.sources.is_empty() {
        let text = vec![
            Line::from(Span::styled(
                tr(lang, "session.empty_title"),
                Style::default().fg(pal.text).add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(Span::styled(
                tr(lang, "session.empty_hint"),
                Style::default().fg(pal.muted),
            )),
        ];
        let paragraph = Paragraph::new(text)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true })
            .style(Style::default().bg(pal.surface));
        let chunks = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(4),
            Constraint::Fill(1),
        ])
        .split(body);
        let centered = Rect::new(
            chunks[1].x + 2,
            chunks[1].y,
            chunks[1].width.saturating_sub(4),
            chunks[1].height,
        );
        frame.render_widget(paragraph, centered);
        return;
    }

    let content = Rect::new(
        body.x + 1,
        body.y + 1,
        body.width.saturating_sub(2),
        body.height.saturating_sub(2),
    );
    if content.width == 0 || content.height < 2 {
        return;
    }
    let chunks = Layout::vertical([Constraint::Length(2), Constraint::Min(1)]).split(content);
    let hint = Paragraph::new(tr(lang, "session.choose_hint"))
        .style(Style::default().fg(pal.muted).bg(pal.surface))
        .wrap(Wrap { trim: true });
    frame.render_widget(hint, chunks[0]);

    let items: Vec<ListItem> = app
        .sources
        .iter()
        .map(|entry| session_row(entry, app, pal, lang))
        .collect();
    let list = List::new(items)
        .style(Style::default().bg(pal.surface))
        .highlight_style(
            Style::default()
                .bg(pal.border)
                .fg(pal.text)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▸ ");
    let mut state = ListState::default();
    state.select(Some(
        app.selected_source.min(app.sources.len().saturating_sub(1)),
    ));
    frame.render_stateful_widget(list, chunks[1], &mut state);
}
