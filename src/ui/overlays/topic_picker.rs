use crate::app::{App, Overlay, TopicTarget};
use crate::i18n::{tr, trf};
use crate::tiktok::models::{TopicSearchItem, TopicTab};
use crate::ui::theme::Palette;
use crate::ui::widgets::{card_block, modal_area};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;

pub fn render(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let lang = app.config.language;
    let Overlay::TopicPicker(state) = &app.overlay else {
        return;
    };
    let width = ((area.width as u32 * 72) / 100)
        .clamp(40, 110)
        .min(area.width as u32) as u16;
    let height = ((area.height as u32 * 72) / 100)
        .clamp(12, 36)
        .min(area.height as u32) as u16;
    let modal = modal_area(area, width, height);
    frame.render_widget(Clear, modal);

    let title = match state.target {
        TopicTarget::Topic => tr(lang, "topic_picker.title_topic"),
        TopicTarget::GameTag => tr(lang, "topic_picker.title_game"),
    };
    let block = card_block(format!(" {title} "), pal).style(Style::default().bg(pal.surface));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);
    if inner.width < 4 || inner.height < 6 {
        return;
    }
    let content = Rect::new(
        inner.x + 1,
        inner.y + 1,
        inner.width.saturating_sub(2),
        inner.height.saturating_sub(2),
    );
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .split(content);

    let query_span = if state.query.is_empty() {
        Span::styled(
            tr(lang, "topic_picker.search_placeholder"),
            Style::default().fg(pal.muted),
        )
    } else {
        Span::styled(state.query.clone(), Style::default().fg(pal.text))
    };
    let search = Line::from(vec![
        Span::styled(
            format!("{}: ", tr(lang, "topic_picker.search_label")),
            Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
        ),
        query_span,
        Span::styled("▌", Style::default().fg(pal.accent)),
    ]);
    frame.render_widget(
        Paragraph::new(search).style(Style::default().bg(pal.surface)),
        chunks[0],
    );

    let tabs = [
        (TopicTab::Studio, tr(lang, "topic_picker.tab_studio")),
        (TopicTab::General, tr(lang, "topic_picker.tab_general")),
        (TopicTab::Games, tr(lang, "topic_picker.tab_games")),
    ];
    let mut tab_spans = Vec::new();
    for (index, (tab, label)) in tabs.iter().enumerate() {
        if index > 0 {
            tab_spans.push(Span::raw("  "));
        }
        let style = if state.tab == *tab {
            Style::default()
                .bg(pal.accent)
                .fg(pal.background)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(pal.muted)
        };
        tab_spans.push(Span::styled(format!(" {label} "), style));
    }
    frame.render_widget(
        Paragraph::new(Line::from(tab_spans)).style(Style::default().bg(pal.surface)),
        chunks[1],
    );

    let items = app.picker_items();
    let count = items.len();
    let count_text = trf(
        lang,
        "topic_picker.match_count",
        &[("count", &count.to_string())],
    );
    frame.render_widget(
        Paragraph::new(Span::styled(count_text, Style::default().fg(pal.muted)))
            .style(Style::default().bg(pal.surface)),
        chunks[2],
    );

    let list_area = chunks[3];
    if count == 0 {
        frame.render_widget(
            Paragraph::new(tr(lang, "topic_picker.no_matches"))
                .style(Style::default().fg(pal.muted).bg(pal.surface)),
            list_area,
        );
    } else {
        let visible = list_area.height.max(1) as usize;
        let selected = state.selected.min(count - 1);
        let start = if count <= visible {
            0
        } else {
            selected.saturating_sub(visible / 2).min(count - visible)
        };
        let rows: Vec<ListItem> = items
            .iter()
            .skip(start)
            .take(visible)
            .map(|item| match item {
                TopicSearchItem::Topic(topic) => ListItem::new(Line::from(vec![
                    Span::styled(topic.title.clone(), Style::default().fg(pal.text)),
                    Span::styled(format!("  ({})", topic.id), Style::default().fg(pal.muted)),
                ])),
                TopicSearchItem::Game(game) => ListItem::new(Line::from(vec![
                    Span::styled(game.full_name.clone(), Style::default().fg(pal.text)),
                    Span::styled(
                        format!("  {} · ({})", game.short_name, game.id),
                        Style::default().fg(pal.muted),
                    ),
                ])),
            })
            .collect();
        let mut list_state = ListState::default();
        list_state.select(Some(selected.saturating_sub(start)));
        let list = List::new(rows)
            .style(Style::default().bg(pal.surface))
            .highlight_style(
                Style::default()
                    .bg(pal.border)
                    .fg(pal.accent)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("▸ ");
        frame.render_stateful_widget(list, list_area, &mut list_state);
    }

    frame.render_widget(
        Paragraph::new(tr(lang, "topic_picker.hints"))
            .style(Style::default().fg(pal.muted).bg(pal.surface))
            .wrap(Wrap { trim: true }),
        chunks[4],
    );
}
