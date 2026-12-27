pub mod input;
pub mod overlays;
pub mod screens;
pub mod theme;
pub mod widgets;

use crate::app::{App, Overlay, Screen};
use crate::i18n::tr;
use ratatui::backend::TestBackend;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::{Frame, Terminal};
use theme::{detect_color_depth, palette, Palette};

pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let pal = palette(app.config.theme, detect_color_depth());
    let lang = app.config.language;
    if area.width < 80 || area.height < 24 {
        let chunks = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Fill(1),
        ])
        .split(area);
        let message = Paragraph::new(tr(lang, "screen.too_small"))
            .style(Style::default().fg(pal.warning))
            .alignment(Alignment::Center);
        frame.render_widget(message, chunks[1]);
        return;
    }
    frame.render_widget(
        ratatui::widgets::Block::new().style(Style::default().bg(pal.background)),
        area,
    );
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .split(area);
    render_header(frame, chunks[0], app, &pal);
    render_main(frame, chunks[1], app, &pal);
    render_footer(frame, chunks[2], app, &pal);
    render_toast(frame, area, app, &pal);
    overlays::render_overlay(frame, area, app, &pal);
}

fn render_toast(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let Some(toast) = &app.toast else {
        return;
    };
    let color = match toast.kind {
        crate::app::ToastKind::Info => pal.accent,
        crate::app::ToastKind::Success => pal.success,
        crate::app::ToastKind::Warning => pal.warning,
        crate::app::ToastKind::Error => pal.error,
    };
    let text = widgets::truncate_width(
        &format!(" {} ", toast.message),
        area.width.saturating_sub(4) as usize,
    );
    let width = (unicode_width::UnicodeWidthStr::width(text.as_str()) as u16 + 2)
        .min(area.width.saturating_sub(2));
    if width == 0 || area.height < 3 {
        return;
    }
    let rect = Rect::new(
        area.right().saturating_sub(width + 1),
        area.bottom() - 2,
        width,
        1,
    );
    frame.render_widget(
        Paragraph::new(text).style(Style::default().bg(pal.surface).fg(color)),
        rect,
    );
}

fn screen_title(lang: crate::config::Language, screen: Screen) -> &'static str {
    match screen {
        Screen::Session => tr(lang, "session.title"),
        Screen::Setup => tr(lang, "setup.title"),
        Screen::Credentials => tr(lang, "credentials.title"),
    }
}

fn render_header(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let lang = app.config.language;
    let source_label = app
        .active_session
        .as_ref()
        .map(|session| session.source.label())
        .or_else(|| {
            app.sources
                .get(app.selected_source)
                .map(|entry| entry.source.label())
        })
        .unwrap_or_else(|| tr(lang, "screen.no_session").to_string());
    let left = Line::from(vec![
        Span::styled(
            " ● ",
            Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            tr(lang, "app.name"),
            Style::default().fg(pal.text).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ·  ", Style::default().fg(pal.muted)),
        Span::styled(
            screen_title(lang, app.screen),
            Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ·  ", Style::default().fg(pal.muted)),
        Span::styled(source_label, Style::default().fg(pal.muted)),
    ]);
    let right = format!(
        "{} · {} ",
        app.config.language.as_str().to_uppercase(),
        match app.config.theme {
            crate::config::Theme::Dark => "DARK",
            crate::config::Theme::Light => "LIGHT",
        }
    );
    let width = area.width;
    let right_len = right.chars().count() as u16;
    let split = Layout::horizontal([Constraint::Min(0), Constraint::Length(right_len.min(width))])
        .split(area);
    let style = Style::default().bg(pal.surface).fg(pal.text);
    frame.render_widget(Paragraph::new(left).style(style), split[0]);
    frame.render_widget(
        Paragraph::new(right)
            .style(style.fg(pal.muted))
            .alignment(Alignment::Right),
        split[1],
    );
}

fn render_main(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    match app.screen {
        Screen::Session => screens::session::render(frame, area, app, pal),
        Screen::Setup => screens::setup::render(frame, area, app, pal),
        Screen::Credentials => screens::credentials::render(frame, area, app, pal),
    }
}

fn render_footer(frame: &mut Frame, area: Rect, app: &App, pal: &Palette) {
    let lang = app.config.language;
    let hint = match &app.overlay {
        Overlay::TopicPicker(_) => tr(lang, "topic_picker.hints"),
        Overlay::Settings => tr(lang, "settings.hints"),
        Overlay::ConfirmEnd { .. } | Overlay::ConfirmQuit => tr(lang, "confirm.hints"),
        Overlay::Help => tr(lang, "help.close"),
        Overlay::Error(_) => tr(lang, "error.hints"),
        Overlay::None => match app.screen {
            Screen::Session => tr(lang, "session.footer"),
            Screen::Setup if area.width < 100 => tr(lang, "setup.footer_narrow"),
            Screen::Setup => tr(lang, "setup.footer"),
            Screen::Credentials if area.width < 100 => tr(lang, "credentials.footer_narrow"),
            Screen::Credentials => tr(lang, "credentials.footer"),
        },
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!(" {hint} "),
            Style::default().fg(pal.muted),
        )))
        .style(Style::default().bg(pal.surface)),
        area,
    );
}

pub fn render_to_string(app: &App, width: u16, height: u16) -> String {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("test backend should initialize");
    terminal
        .draw(|frame| render(frame, app))
        .expect("test frame should render");
    let buffer = terminal.backend().buffer();
    let area = buffer.area;
    let mut out = String::new();
    for y in area.top()..area.bottom() {
        let mut line = String::new();
        for x in area.left()..area.right() {
            if let Some(cell) = buffer.cell((x, y)) {
                line.push_str(cell.symbol());
            } else {
                line.push(' ');
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}
