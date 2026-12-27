use crate::app::App;
use crate::config::Language;
use crate::i18n::{tr, trf};
use crate::ui::theme::Palette;
use crate::ui::widgets::{card_block, wrap_lines};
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

fn segmented(active: bool, pal: &Palette) -> Style {
    if active {
        Style::default()
            .bg(pal.accent)
            .fg(pal.background)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(pal.muted)
    }
}

fn form_lines(app: &App, pal: &Palette, lang: Language, show_source: bool) -> Vec<Line<'static>> {
    let focus = app.setup_focus;
    let live = app.live_status().is_some_and(|status| status.is_live());
    let mut lines: Vec<Line<'static>> = Vec::new();

    if show_source {
        if let Some(session) = &app.active_session {
            let mut text = format!("{}: {}", tr(lang, "setup.account"), session.source.label());
            if let Some(handle) = &session.account_handle {
                text.push_str(&format!(" · @{handle}"));
            }
            lines.push(Line::from(Span::styled(
                text,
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
            trf(lang, "setup.live_banner", &[("room_id", &room_id)]),
            Style::default()
                .fg(pal.warning)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            tr(lang, "setup.live_hint"),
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
        Span::styled(input_text, Style::default().fg(pal.text).bg(pal.background)),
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
        if app.form.game_tag.is_some() {
            Span::styled(
                format!("  {}", tr(lang, "setup.clear_hint")),
                Style::default().fg(pal.muted),
            )
        } else {
            Span::raw("")
        },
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
        format!("  {}", tr(lang, "setup.age_note")),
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
        let message = match error {
            crate::app::TitleError::Empty => tr(lang, "setup.error_title_empty").to_string(),
            crate::app::TitleError::TooLong(count) => {
                let count = count.to_string();
                trf(lang, "setup.error_title_too_long", &[("count", &count)])
            }
        };
        lines.push(Line::from(Span::styled(
            format!("  ⚠ {message}"),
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
    lines
}

fn side_lines(app: &App, pal: &Palette, lang: Language) -> Vec<Line<'static>> {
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
    lines
}

fn render_wide_form(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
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
    frame.render_widget(
        Paragraph::new(form_lines(app, pal, lang, false)).style(Style::default().bg(pal.surface)),
        content,
    );
}

fn render_wide_side(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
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
    frame.render_widget(
        Paragraph::new(side_lines(app, pal, lang))
            .style(Style::default().bg(pal.surface))
            .wrap(Wrap { trim: true }),
        content,
    );
}

fn render_narrow(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let lang = app.config.language;
    let block = card_block(format!(" {} ", tr(lang, "setup.title")), pal)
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
    if content.width == 0 || content.height == 0 {
        return;
    }
    let width = content.width as usize;
    let mut lines = form_lines(app, pal, lang, true);
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("── {} ──", tr(lang, "setup.side_title")),
        Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
    )));
    lines.extend(side_lines(app, pal, lang));
    let wrapped = wrap_lines(lines, width);
    let max_scroll = wrapped.len().saturating_sub(content.height as usize);
    let scroll = app.setup_scroll.min(max_scroll) as u16;
    frame.render_widget(
        Paragraph::new(wrapped)
            .style(Style::default().bg(pal.surface))
            .scroll((scroll, 0)),
        content,
    );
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
    if area.width >= 100 {
        let left_width = inner.width * 55 / 100;
        let right_x = inner.x + left_width + 1;
        let right_width = inner.width.saturating_sub(left_width + 1);
        let left = Rect::new(inner.x, inner.y, left_width, inner.height);
        let right = Rect::new(right_x, inner.y, right_width, inner.height);
        render_wide_form(frame, left, app, pal);
        render_wide_side(frame, right, app, pal);
    } else {
        render_narrow(frame, inner, app, pal);
    }
}
