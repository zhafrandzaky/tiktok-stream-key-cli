use crate::app::App;
use crate::i18n::{tr, trf};
use crate::ui::theme::Palette;
use crate::ui::widgets::{card_block, truncate_width};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

fn focus_prefix(focused: bool, pal: &Palette) -> Span<'static> {
    if focused {
        Span::styled(
            "▸ ",
            Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled("  ", Style::default().fg(pal.muted))
    }
}

fn label_style(focused: bool, pal: &Palette) -> Style {
    if focused {
        Style::default().fg(pal.accent).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(pal.text).add_modifier(Modifier::BOLD)
    }
}

fn input_display(value: &str, cursor: usize) -> String {
    let mut chars: Vec<char> = value.chars().collect();
    let cursor = cursor.min(chars.len());
    chars.insert(cursor, '▌');
    chars.into_iter().collect()
}

fn segmented(label: bool, pal: &Palette) -> Style {
    if label {
        Style::default()
            .bg(pal.accent)
            .fg(pal.background)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(pal.muted)
    }
}

fn render_form(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let lang = app.config.language;
    let block = card_block(format!(" {} ", tr(lang, "setup.title")), pal)
        .style(Style::default().bg(pal.surface));
    let body = block.inner(area);
    frame.render_widget(block, area);
    if body.width < 10 || body.height < 3 {
        return;
    }
    let content = Rect::new(
        body.x + 1,
        body.y + 1,
        body.width.saturating_sub(2),
        body.height.saturating_sub(2),
    );
    let width = content.width as usize;
    let focus = app.setup_focus;
    let live = app.live_status().is_some_and(|status| status.is_live());
    let mut lines: Vec<Line<'static>> = Vec::new();

    if area.width < 100 {
        if let Some(session) = &app.active_session {
            let mut text = format!("{}: {}", tr(lang, "setup.account"), session.source.label());
            if let Some(handle) = &session.account_handle {
                text.push_str(&format!(" · @{handle}"));
            }
            lines.push(Line::from(Span::styled(
                truncate_width(&text, width),
                Style::default().fg(pal.muted),
            )));
        }
    }
    if live {
        let room_id = app
            .room
            .as_ref()
            .map(|room| room.result.room_id.clone())
            .or_else(|| {
                app.active_session
                    .as_ref()
                    .and_then(|session| session.last_room_id.clone())
            })
            .unwrap_or_default();
        lines.push(Line::from(Span::styled(
            truncate_width(
                &trf(lang, "setup.live_banner", &[("room_id", &room_id)]),
                width,
            ),
            Style::default()
                .fg(pal.warning)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            truncate_width(tr(lang, "setup.live_hint"), width),
            Style::default().fg(pal.warning),
        )));
    }

    let count = app.form.title.char_count().to_string();
    let counter = trf(lang, "setup.title_counter", &[("count", &count)]);
    lines.push(Line::from(vec![
        focus_prefix(focus == 0, pal),
        Span::styled(tr(lang, "setup.title_label"), label_style(focus == 0, pal)),
        Span::raw("  "),
        Span::styled(counter, Style::default().fg(pal.muted)),
    ]));
    let input_text = format!(
        " {} ",
        input_display(app.form.title.value(), app.form.title.cursor)
    );
    lines.push(Line::from(vec![
        Span::raw("  "),
        Span::styled(
            truncate_width(&input_text, width.saturating_sub(2)),
            Style::default().fg(pal.text).bg(pal.background),
        ),
    ]));

    let topic_value = if app.topics.is_none() {
        Span::styled(
            tr(lang, "setup.loading_topics").to_string(),
            Style::default().fg(pal.muted),
        )
    } else {
        let text = app
            .form
            .topic
            .as_ref()
            .map(|topic| format!("{} ({})", topic.title, topic.id))
            .unwrap_or_else(|| tr(lang, "setup.none").to_string());
        Span::styled(text, Style::default().fg(pal.text))
    };
    lines.push(Line::from(vec![
        focus_prefix(focus == 1, pal),
        Span::styled(tr(lang, "setup.topic_label"), label_style(focus == 1, pal)),
        Span::raw(": "),
        topic_value,
    ]));

    let game_value = app
        .form
        .game_tag
        .as_ref()
        .map(|game| format!("{} ({})", game.full_name, game.id))
        .unwrap_or_else(|| tr(lang, "setup.none").to_string());
    lines.push(Line::from(vec![
        focus_prefix(focus == 2, pal),
        Span::styled(
            tr(lang, "setup.game_tag_label"),
            label_style(focus == 2, pal),
        ),
        Span::raw(": "),
        Span::styled(game_value, Style::default().fg(pal.text)),
    ]));

    lines.push(Line::from(vec![
        focus_prefix(focus == 3, pal),
        Span::styled(tr(lang, "setup.age_label"), label_style(focus == 3, pal)),
        Span::raw(": "),
        Span::styled(
            format!(" [{}] ", tr(lang, "setup.age_off")),
            segmented(!app.form.age_restricted_18, pal),
        ),
        Span::raw("  "),
        Span::styled(
            format!(" [{}] ", tr(lang, "setup.age_18")),
            segmented(app.form.age_restricted_18, pal),
        ),
    ]));
    lines.push(Line::from(Span::styled(
        format!(
            "  {}",
            truncate_width(tr(lang, "setup.age_note"), width.saturating_sub(2))
        ),
        Style::default().fg(pal.muted),
    )));

    lines.push(Line::from(vec![
        focus_prefix(focus == 4, pal),
        Span::styled(
            tr(lang, "setup.orientation_label"),
            label_style(focus == 4, pal),
        ),
        Span::raw(": "),
        Span::styled(
            format!(" [{}] ", tr(lang, "setup.portrait")),
            segmented(
                app.form.orientation == crate::quality::Orientation::Portrait,
                pal,
            ),
        ),
        Span::raw("  "),
        Span::styled(
            format!(" [{}] ", tr(lang, "setup.landscape")),
            segmented(
                app.form.orientation == crate::quality::Orientation::Landscape,
                pal,
            ),
        ),
    ]));

    if let Some(error) = &app.form_error {
        lines.push(Line::from(Span::styled(
            format!("  ⚠ {}", error),
            Style::default().fg(pal.error),
        )));
    }

    let button_label = if live {
        tr(lang, "setup.view_current")
    } else {
        tr(lang, "setup.create")
    };
    let button_style = if focus == 5 {
        Style::default()
            .bg(pal.accent)
            .fg(pal.background)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(pal.accent).add_modifier(Modifier::BOLD)
    };
    lines.push(Line::from(vec![
        focus_prefix(focus == 5, pal),
        Span::styled(format!(" [ {button_label} ] "), button_style),
    ]));
    let switch_style = if focus == 6 {
        Style::default()
            .bg(pal.border)
            .fg(pal.text)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(pal.muted)
    };
    lines.push(Line::from(vec![
        focus_prefix(focus == 6, pal),
        Span::styled(
            format!(" [ {} ] ", tr(lang, "setup.switch_session")),
            switch_style,
        ),
    ]));
    if app.busy {
        lines.push(Line::from(Span::styled(
            format!("  {}", tr(lang, "setup.busy")),
            Style::default().fg(pal.accent),
        )));
    }

    let paragraph = Paragraph::new(lines).style(Style::default().bg(pal.surface));
    frame.render_widget(paragraph, content);
}

fn render_side(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let lang = app.config.language;
    let block = card_block(format!(" {} ", tr(lang, "setup.side_title")), pal)
        .style(Style::default().bg(pal.surface));
    let body = block.inner(area);
    frame.render_widget(block, area);
    if body.width < 8 || body.height < 3 {
        return;
    }
    let content = Rect::new(
        body.x + 1,
        body.y + 1,
        body.width.saturating_sub(2),
        body.height.saturating_sub(2),
    );
    let mut lines: Vec<Line<'static>> = Vec::new();
    if let Some(session) = &app.active_session {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{}: ", tr(lang, "setup.account")),
                Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                session.source.label(),
                Style::default().fg(pal.text).add_modifier(Modifier::BOLD),
            ),
        ]));
        if let Some(handle) = &session.account_handle {
            lines.push(Line::from(Span::styled(
                format!("@{handle}"),
                Style::default().fg(pal.accent),
            )));
        }
        if session.live_status.is_live() {
            lines.push(Line::from(Span::styled(
                "● LIVE",
                Style::default()
                    .fg(pal.success)
                    .add_modifier(Modifier::BOLD),
            )));
        }
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        tr(lang, "setup.side_note"),
        Style::default().fg(pal.muted),
    )));
    lines.push(Line::from(""));
    let orientation_note = match app.form.orientation {
        crate::quality::Orientation::Portrait => tr(lang, "setup.portrait_note"),
        crate::quality::Orientation::Landscape => tr(lang, "setup.landscape_note"),
    };
    lines.push(Line::from(Span::styled(
        orientation_note,
        Style::default().fg(pal.accent),
    )));
    let paragraph = Paragraph::new(lines)
        .style(Style::default().bg(pal.surface))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, content);
}

pub fn render(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let inner = Rect::new(
        area.x + 1,
        area.y,
        area.width.saturating_sub(2),
        area.height,
    );
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    if inner.width >= 100 {
        let left_width = inner.width * 55 / 100;
        let right_x = inner.x + left_width + 1;
        let right_width = inner.width.saturating_sub(left_width + 1);
        let left = Rect::new(inner.x, inner.y, left_width, inner.height);
        let right = Rect::new(right_x, inner.y, right_width, inner.height);
        render_form(frame, left, app, pal);
        render_side(frame, right, app, pal);
    } else {
        render_form(frame, inner, app, pal);
    }
}
