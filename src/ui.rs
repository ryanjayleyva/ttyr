//! Placeholder rendering; styling comes in a later step.
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use crate::app::{App, Screen};
use crate::typing::{Mark, Typing};

pub fn draw(frame: &mut Frame, app: &App) {
    match app.screen() {
        Screen::Idle | Screen::Running => {
            let [timer, body] =
                Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(frame.area());
            // Round up so the display reads 30 until the first second has passed.
            let secs = app.remaining().as_secs_f64().ceil() as u64;
            frame.render_widget(Paragraph::new(secs.to_string()), timer);
            frame.render_widget(
                Paragraph::new(target_line(app.typing())).wrap(Wrap { trim: false }),
                body,
            );
        }
        Screen::Results(r) => {
            let lines = vec![
                Line::from(format!("WPM: {}", r.wpm)),
                Line::from(format!("Accuracy: {}%", r.accuracy)),
                Line::from(format!("Consistency: {}%", r.consistency)),
                Line::from(""),
                Line::from("tab: restart  esc: quit"),
            ];
            frame.render_widget(Paragraph::new(lines), frame.area());
        }
    }
}

/// One span per char, borrowing slices of the target.
fn target_line(typing: &Typing) -> Line<'_> {
    let target = typing.target();
    let cursor = typing.cursor();
    let spans = target.char_indices().enumerate().map(|(i, (start, c))| {
        let text = &target[start..start + c.len_utf8()];
        let style = match typing.marks().get(i) {
            Some(Mark::Incorrect) => Style::new().fg(Color::Red),
            Some(Mark::Correct) => Style::new().fg(Color::DarkGray),
            None if i == cursor => Style::new().add_modifier(Modifier::REVERSED),
            None => Style::new(),
        };
        Span::styled(text, style)
    });
    Line::from_iter(spans)
}
