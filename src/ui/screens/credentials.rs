use crate::app::App;
use crate::config::Language;
use crate::i18n::tr;
use crate::quality::guidance_text;
use crate::tiktok::models::{FieldStatus, LiveStatus, UnverifiedReason};
use crate::ui::theme::Palette;
use crate::ui::widgets::{card_block, wrap_lines};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

const MASK: &str = "••••••••••••";

fn status_line(status: LiveStatus, lang: Language, pal: &Palette) -> Line<'static> {
    let (glyph, text, style) = match status {
        LiveStatus::Live => (
            "●",
            tr(lang, "credentials.status_live"),
            Style::default()
                .fg(pal.success)
                .add_modifier(Modifier::BOLD),
        ),
        LiveStatus::Offline => (
            "○",
            tr(lang, "credentials.status_offline"),
            Style::default().fg(pal.muted),
        ),
        LiveStatus::Suspended => (
            "!",
            tr(lang, "credentials.status_suspended"),
            Style::default().fg(pal.error).add_modifier(Modifier::BOLD),
        ),
        LiveStatus::LiveAndLeave => (
            "●",
            tr(lang, "credentials.status_live_and_leave"),
            Style::default().fg(pal.warning),
        ),
        LiveStatus::Unknown(_) => (
            "?",
            tr(lang, "credentials.status_unknown"),
            Style::default().fg(pal.muted),
        ),
    };
    Line::from(Span::styled(format!("{glyph} {text}"), style))
}

fn applied_line(label: &str, status: &FieldStatus, lang: Language, pal: &Palette) -> Line<'static> {
    let label_span = Span::styled(
        format!("  {label}: "),
        Style::default().fg(pal.text).add_modifier(Modifier::BOLD),
    );
    match status {
        FieldStatus::Applied => Line::from(vec![
            label_span,
            Span::styled(
                format!("✓ {}", tr(lang, "credentials.applied_ok")),
                Style::default().fg(pal.success),
            ),
        ]),
        FieldStatus::Unverified(reason) => {
            let reason_key = match reason {
                UnverifiedReason::TitleNotConfirmed => "credentials.reason.title_not_confirmed",
                UnverifiedReason::TopicNotConfirmed => "credentials.reason.topic_not_confirmed",
                UnverifiedReason::AgeMayNotPersist => "credentials.reason.age_may_not_persist",
                UnverifiedReason::GameTagUnconfirmed => "credentials.reason.game_tag_unconfirmed",
            };
            Line::from(vec![
                label_span,
                Span::styled(
                    format!(
                        "⚠ {} — {}",
                        tr(lang, "credentials.unverified"),
                        tr(lang, reason_key)
                    ),
                    Style::default().fg(pal.warning),
                ),
            ])
        }
        FieldStatus::NotRequested => Line::from(vec![
            label_span,
            Span::styled(
                format!("— {}", tr(lang, "credentials.not_requested")),
                Style::default().fg(pal.muted),
            ),
        ]),
    }
}

fn credential_lines(app: &App, pal: &Palette, lang: Language) -> Vec<Line<'static>> {
    let mut lines: Vec<Line<'static>> = Vec::new();
    if let Some(room) = &app.room {
        let credentials = &room.result.credentials;
        let masked_combined = format!("{}/{}", credentials.server_url.trim_end_matches('/'), MASK);
        let combined = if app.reveal_key {
            credentials.combined_url.clone()
        } else {
            masked_combined
        };
        let key_value = if app.reveal_key {
            credentials.stream_key.clone()
        } else {
            MASK.to_string()
        };
        lines.push(Line::from(Span::styled(
            tr(lang, "credentials.server"),
            Style::default().fg(pal.muted),
        )));
        lines.push(Line::from(Span::styled(
            credentials.server_url.clone(),
            Style::default().fg(pal.text).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            tr(lang, "credentials.stream_key"),
            Style::default().fg(pal.muted),
        )));
        lines.push(Line::from(Span::styled(
            key_value,
            Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            tr(lang, "credentials.combined"),
            Style::default().fg(pal.muted),
        )));
        lines.push(Line::from(Span::styled(
            combined,
            Style::default().fg(pal.text),
        )));
        lines.push(Line::from(vec![
            Span::styled(
                format!("{}: ", tr(lang, "credentials.room_id")),
                Style::default().fg(pal.muted),
            ),
            Span::styled(
                room.result.room_id.clone(),
                Style::default().fg(pal.text).add_modifier(Modifier::BOLD),
            ),
        ]));
    } else {
        lines.push(Line::from(Span::styled(
            "…",
            Style::default().fg(pal.muted),
        )));
    }
    if app.busy {
        lines.push(Line::from(Span::styled(
            "…",
            Style::default().fg(pal.accent),
        )));
    }
    lines
}

fn status_lines(app: &App, pal: &Palette, lang: Language) -> Vec<Line<'static>> {
    let mut lines: Vec<Line<'static>> = Vec::new();
    let Some(room) = &app.room else {
        return vec![Line::from(Span::styled(
            "…",
            Style::default().fg(pal.muted),
        ))];
    };
    lines.push(status_line(room.live_status, lang, pal));
    if room.existing {
        lines.push(Line::from(Span::styled(
            tr(lang, "credentials.existing"),
            Style::default().fg(pal.warning),
        )));
    }
    lines.push(Line::from(Span::styled(
        tr(lang, "credentials.applied"),
        Style::default().fg(pal.text).add_modifier(Modifier::BOLD),
    )));
    let applied = &room.result.applied;
    lines.push(applied_line(
        tr(lang, "credentials.field_topic"),
        &applied.topic,
        lang,
        pal,
    ));
    lines.push(applied_line(
        tr(lang, "credentials.field_title"),
        &applied.title,
        lang,
        pal,
    ));
    lines.push(applied_line(
        tr(lang, "credentials.field_age"),
        &applied.age_restricted,
        lang,
        pal,
    ));
    lines.push(applied_line(
        tr(lang, "credentials.field_game_tag"),
        &applied.game_tag,
        lang,
        pal,
    ));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        tr(lang, "credentials.encoder"),
        Style::default().fg(pal.text).add_modifier(Modifier::BOLD),
    )));
    if let Some(option) = app.selected_quality() {
        let availability = if option.available {
            tr(lang, "credentials.quality_available")
        } else {
            tr(lang, "credentials.quality_unavailable")
        };
        lines.push(Line::from(Span::styled(
            format!(
                "{}: {} · {} · {}   [ / ]",
                tr(lang, "credentials.quality"),
                option.label,
                option.key,
                availability
            ),
            Style::default().fg(pal.accent),
        )));
        lines.push(Line::from(Span::styled(
            guidance_text(&option),
            Style::default().fg(pal.text),
        )));
    }
    lines
}

fn render_credentials_card(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let lang = app.config.language;
    let block = card_block(format!(" {} ", tr(lang, "credentials.rtmp_title")), pal)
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
        Paragraph::new(credential_lines(app, pal, lang))
            .style(Style::default().bg(pal.surface))
            .wrap(Wrap { trim: true }),
        content,
    );
}

fn render_status_card(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let lang = app.config.language;
    let block = card_block(format!(" {} ", tr(lang, "credentials.status_title")), pal)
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
        Paragraph::new(status_lines(app, pal, lang))
            .style(Style::default().bg(pal.surface))
            .wrap(Wrap { trim: true }),
        content,
    );
}

fn render_narrow(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let lang = app.config.language;
    let block = card_block(format!(" {} ", tr(lang, "credentials.rtmp_title")), pal)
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
    let mut lines = credential_lines(app, pal, lang);
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("── {} ──", tr(lang, "credentials.status_title")),
        Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
    )));
    lines.extend(status_lines(app, pal, lang));
    let wrapped = wrap_lines(lines, width);
    let max_scroll = wrapped.len().saturating_sub(content.height as usize);
    let scroll = app.credentials_scroll.min(max_scroll) as u16;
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
        let left_width = inner.width * 52 / 100;
        let right_x = inner.x + left_width + 1;
        let right_width = inner.width.saturating_sub(left_width + 1);
        let left = Rect::new(inner.x, inner.y, left_width, inner.height);
        let right = Rect::new(right_x, inner.y, right_width, inner.height);
        render_credentials_card(frame, left, app, pal);
        render_status_card(frame, right, app, pal);
    } else {
        render_narrow(frame, inner, app, pal);
    }
}
