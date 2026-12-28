//! Render-only screens: a 3-row typing window and a centered results view.
use std::ops::Range;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::{App, Screen};
use crate::metrics::Results;
use crate::typing::{Mark, Typing};

const MAX_TEXT_WIDTH: u16 = 60;
/// Rows of target text shown at once; the cursor sits on the second.
const WINDOW_ROWS: usize = 3;
const LABEL_WIDTH: usize = 13;
const RESULTS_HINT: &str = "tab: restart   esc: quit";
const IDLE_HINT: &str = "start typing to begin   tab: restart";
const RUNNING_HINT: &str = "tab: restart";

/// Plain-ASCII title; README.md carries the same text.
const TITLE: [&str; 5] = [
    " _   _",
    "| |_| |_ _  _ _ _",
    "|  _|  _| || | '_|",
    " \\__|\\__|\\_, |_|",
    "         |__/",
];
const CREDIT: &str = "by Ryan Jay Leyva";
const ISSUES: &str = "Issues and bugs: https://github.com/ryanjayleyva/ttyr/issues";
const PROMPT: &str = "press enter to start";
/// Title, credit, issues, one blank row, prompt.
const WELCOME_ROWS: u16 = TITLE.len() as u16 + 4;

const CORRECT: Style = Style::new();
const INCORRECT: Style = Style::new().fg(Color::Red);
/// A wrong space has no glyph to colour, so it gets a background instead.
const INCORRECT_SPACE: Style = Style::new().bg(Color::Red);
const DIM: Style = Style::new().fg(Color::DarkGray);
const UNTYPED: Style = DIM;
/// Default foreground, so hints stay readable on light and dark themes alike.
const HINT: Style = Style::new().add_modifier(Modifier::DIM);
const ACCENT: Style = Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD);
const BOLD: Style = Style::new().add_modifier(Modifier::BOLD);

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    match app.screen() {
        Screen::Welcome => draw_welcome(frame, area),
        Screen::Idle => draw_typing(frame, area, app, IDLE_HINT),
        Screen::Running => draw_typing(frame, area, app, RUNNING_HINT),
        Screen::Results(r) => draw_results(frame, area, &r),
    }
}

fn draw_typing(frame: &mut Frame, area: Rect, app: &App, hint_text: &str) {
    // timer, gap, text rows, gap, hint
    let block = centered(area, MAX_TEXT_WIDTH, WINDOW_ROWS as u16 + 4);
    if block.width == 0 {
        return;
    }
    let [timer, _, text, _, hint] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(WINDOW_ROWS as u16),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(block);

    // Round up so the display reads 30 until the first second has passed.
    let secs = app.remaining().as_secs_f64().ceil() as u64;
    frame.render_widget(
        Paragraph::new(Span::styled(secs.to_string(), ACCENT)),
        timer,
    );

    let typing = app.typing();
    let target = typing.target();
    // The trailing space of a row is part of it, so wrap one column short.
    let rows = wrap_rows(target, usize::from(text.width).saturating_sub(1));
    let visible = window(
        &rows,
        cursor_row(&rows, byte_of_char(target, typing.cursor())),
    );
    for (i, row) in rows[visible].iter().enumerate() {
        let y = text.y + i as u16;
        if y >= text.bottom() {
            break;
        }
        let line = row_line(typing, row.clone());
        frame.render_widget(Paragraph::new(line), Rect::new(text.x, y, text.width, 1));
    }

    frame.render_widget(
        Paragraph::new(Span::styled(hint_text, HINT)).centered(),
        hint,
    );
}

/// Dedicated first screen: the title group centered both ways. When the group
/// does not fit whole, only the prompt is drawn; if that does not fit, nothing.
fn draw_welcome(frame: &mut Frame, area: Rect) {
    let title_w = TITLE.iter().map(|l| l.len()).max().unwrap_or(0) as u16;
    let wide = title_w.max(CREDIT.len() as u16).max(ISSUES.len() as u16);
    if area.width < PROMPT.len() as u16 || area.height == 0 {
        return;
    }
    if area.width < wide || area.height < WELCOME_ROWS {
        centered_line(frame, area, area.y + (area.height - 1) / 2, PROMPT);
        return;
    }
    let top = area.y + (area.height - WELCOME_ROWS) / 2;
    let title_x = area.x + (area.width - title_w) / 2;
    for (i, row) in TITLE.iter().enumerate() {
        let r = Rect::new(title_x, top + i as u16, title_w, 1);
        frame.render_widget(Paragraph::new(Span::styled(*row, BOLD)), r);
    }
    let below = top + TITLE.len() as u16;
    centered_line(frame, area, below, CREDIT);
    centered_line(frame, area, below + 1, ISSUES);
    centered_line(frame, area, below + 3, PROMPT);
}

/// One HINT-styled line centered horizontally on row `y`.
fn centered_line(frame: &mut Frame, area: Rect, y: u16, text: &str) {
    let r = centered(Rect::new(area.x, y, area.width, 1), text.len() as u16, 1);
    frame.render_widget(Paragraph::new(Span::styled(text, HINT)), r);
}

fn draw_results(frame: &mut Frame, area: Rect, r: &Results) {
    let rows = [
        ("wpm", r.wpm.to_string()),
        ("accuracy", format!("{}%", r.accuracy)),
        ("consistency", format!("{}%", r.consistency)),
    ];
    let value_width = rows.iter().map(|(_, v)| v.len()).max().unwrap_or(0);
    let block = centered(area, RESULTS_HINT.len() as u16, 5);
    let [stats, _, hint] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(block);
    // The stats are narrower than the hint, so center them on their own width.
    let stats = centered(stats, (LABEL_WIDTH + value_width) as u16, 3);
    let lines: Vec<Line> = rows.iter().map(|(l, v)| result_line(l, v)).collect();
    frame.render_widget(Paragraph::new(lines), stats);
    frame.render_widget(
        Paragraph::new(Span::styled(RESULTS_HINT, HINT)).centered(),
        hint,
    );
}

fn result_line(label: &str, value: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{label:<LABEL_WIDTH$}"), HINT),
        Span::styled(value.to_owned(), BOLD),
    ])
}

/// A `w` x `h` rect centered in `area`, shrunk to fit.
fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect::new(
        area.x + (area.width - w) / 2,
        area.y + (area.height - h) / 2,
        w,
        h,
    )
}

/// Splits `text` into rows of at most `width` chars (min 1), breaking after
/// spaces. A row keeps its trailing space; a word longer than `width` is hard-broken.
fn wrap_rows(text: &str, width: usize) -> Vec<Range<usize>> {
    let width = width.max(1);
    let mut rows = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let rest = &text[start..];
        let end = match rest.char_indices().nth(width) {
            None => text.len(),
            // The char just past the row is a space: the whole word fits.
            Some((off, ' ')) => start + off + 1,
            Some((off, _)) => match rest[..off].rfind(' ') {
                Some(sp) => start + sp + 1,
                None => start + off,
            },
        };
        rows.push(start..end);
        start = end;
    }
    rows
}

fn byte_of_char(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map_or(text.len(), |(b, _)| b)
}

/// Row holding byte `cursor`; the last row once the cursor is past the end.
fn cursor_row(rows: &[Range<usize>], cursor: usize) -> usize {
    rows.iter()
        .position(|r| cursor < r.end)
        .unwrap_or(rows.len().saturating_sub(1))
}

/// Rows to show: the cursor row is the second, or the first while at the top.
fn window(rows: &[Range<usize>], cursor_row: usize) -> Range<usize> {
    let start = cursor_row.saturating_sub(1).min(rows.len());
    start..(start + WINDOW_ROWS).min(rows.len())
}

fn char_style(c: char, i: usize, cursor: usize, marks: &[Mark]) -> Style {
    let base = match marks.get(i) {
        Some(Mark::Correct) => CORRECT,
        Some(Mark::Incorrect) if c == ' ' => INCORRECT_SPACE,
        Some(Mark::Incorrect) => INCORRECT,
        None => UNTYPED,
    };
    if i == cursor {
        base.add_modifier(Modifier::REVERSED)
    } else {
        base
    }
}

/// One span per run of equally styled chars, borrowing the target.
fn row_line(typing: &Typing, row: Range<usize>) -> Line<'_> {
    let target = typing.target();
    let (cursor, marks) = (typing.cursor(), typing.marks());
    let first = target[..row.start].chars().count();
    let mut spans = Vec::new();
    let mut run: Option<(usize, Style)> = None;
    for (i, (off, c)) in target[row.clone()].char_indices().enumerate() {
        let (at, style) = (row.start + off, char_style(c, first + i, cursor, marks));
        match run {
            Some((_, s)) if s == style => {}
            Some((from, s)) => {
                spans.push(Span::styled(&target[from..at], s));
                run = Some((at, style));
            }
            None => run = Some((at, style)),
        }
    }
    if let Some((from, s)) = run {
        spans.push(Span::styled(&target[from..row.end], s));
    }
    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;

    use super::*;
    use crate::event::Action;

    fn render(app: &App, w: u16, h: u16) -> Buffer {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| draw(f, app)).unwrap();
        term.backend().buffer().clone()
    }

    fn lines(buf: &Buffer) -> Vec<String> {
        (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    }

    fn dump(buf: &Buffer) -> String {
        lines(buf).join("\n")
    }

    /// An app past the welcome, on the plain typing screen.
    fn idle() -> App {
        let mut app = App::new();
        app.handle(Action::Start, Instant::now());
        app
    }

    fn typed(n: usize) -> (App, Instant) {
        let t0 = Instant::now();
        let mut app = idle();
        let chars: Vec<char> = app.typing().target().chars().take(n).collect();
        for c in chars {
            app.handle(Action::Char(c), t0);
        }
        (app, t0)
    }

    fn results_app() -> App {
        let (mut app, t0) = typed(50);
        app.tick(t0 + Duration::from_secs(31));
        app
    }

    fn text_of(s: &str, rows: &[Range<usize>]) -> Vec<String> {
        rows.iter().map(|r| s[r.clone()].to_owned()).collect()
    }

    #[test]
    fn wrap_breaks_at_word_boundaries() {
        let s = "aaa bbb ccc";
        assert_eq!(text_of(s, &wrap_rows(s, 7)), ["aaa bbb ", "ccc"]);
        assert_eq!(text_of(s, &wrap_rows(s, 4)), ["aaa ", "bbb ", "ccc"]);
    }

    #[test]
    fn wrap_exact_fit_and_one_over() {
        let s = "aaa bbb";
        assert_eq!(text_of(s, &wrap_rows(s, 7)), ["aaa bbb"]);
        assert_eq!(text_of(s, &wrap_rows(s, 3)), ["aaa ", "bbb"]);
        assert_eq!(text_of(s, &wrap_rows(s, 6)), ["aaa ", "bbb"]);
    }

    #[test]
    fn wrap_hard_breaks_long_words() {
        let s = "abcdefgh ij";
        assert_eq!(text_of(s, &wrap_rows(s, 3)), ["abc", "def", "gh ", "ij"]);
    }

    #[test]
    fn wrap_width_zero_and_one_terminate() {
        let s = "ab c";
        assert_eq!(text_of(s, &wrap_rows(s, 0)), ["a", "b ", "c"]);
        assert_eq!(wrap_rows(s, 1), wrap_rows(s, 0));
    }

    #[test]
    fn wrap_empty_and_single_word() {
        assert!(wrap_rows("", 10).is_empty());
        assert_eq!(text_of("word", &wrap_rows("word", 10)), ["word"]);
    }

    #[test]
    fn wrap_covers_text_without_gaps_on_any_str() {
        let s = "héllo wörld ünï  cødé ✓ end";
        for w in 0..12 {
            let rows = wrap_rows(s, w);
            let mut at = 0;
            for r in &rows {
                assert_eq!(r.start, at);
                assert!(s.is_char_boundary(r.end));
                at = r.end;
            }
            assert_eq!(at, s.len());
        }
    }

    #[test]
    fn window_follows_cursor_row() {
        let rows: Vec<Range<usize>> = (0..6).map(|i| i..i + 1).collect();
        assert_eq!(window(&rows, 0), 0..3);
        assert_eq!(window(&rows, 1), 0..3);
        assert_eq!(window(&rows, 3), 2..5);
        assert_eq!(window(&rows, 5), 4..6);
        assert_eq!(window(&rows[..2], 1), 0..2);
        assert_eq!(window(&[], 0), 0..0);
    }

    #[test]
    fn cursor_row_finds_row_and_clamps_at_end() {
        let rows = [0..4, 4..8];
        assert_eq!(cursor_row(&rows, 0), 0);
        assert_eq!(cursor_row(&rows, 3), 0);
        assert_eq!(cursor_row(&rows, 4), 1);
        assert_eq!(cursor_row(&rows, 8), 1);
        assert_eq!(cursor_row(&[], 0), 0);
    }

    #[test]
    fn styles_for_each_state() {
        let marks = [Mark::Correct, Mark::Incorrect, Mark::Incorrect];
        assert_eq!(char_style('a', 0, 3, &marks), CORRECT);
        assert_eq!(char_style('b', 1, 3, &marks), INCORRECT);
        assert_eq!(char_style(' ', 2, 3, &marks), INCORRECT_SPACE);
        assert_eq!(char_style('d', 4, 3, &marks), UNTYPED);
        let cur = char_style(' ', 3, 3, &marks);
        assert_eq!(cur, UNTYPED.add_modifier(Modifier::REVERSED));
    }

    #[test]
    fn row_line_merges_runs_and_marks_cursor() {
        let mut t = Typing::new("abc d");
        t.type_char('a');
        t.type_char('x');
        let line = row_line(&t, 0..5);
        let got: Vec<(&str, Style)> = line.spans.iter().map(|s| (&*s.content, s.style)).collect();
        assert_eq!(
            got,
            [
                ("a", CORRECT),
                ("b", INCORRECT),
                ("c", UNTYPED.add_modifier(Modifier::REVERSED)),
                (" d", UNTYPED),
            ]
        );
    }

    #[test]
    fn cursor_at_end_of_target_is_safe() {
        let mut t = Typing::new("ab");
        t.type_char('a');
        t.type_char('b');
        let line = row_line(&t, 0..2);
        assert_eq!(line.spans.len(), 1);
    }

    #[test]
    fn idle_shows_full_time_and_hint() {
        let out = dump(&render(&idle(), 80, 24));
        assert!(out.contains("30"));
        assert!(out.contains(IDLE_HINT));
    }

    #[test]
    fn hints_fit_the_text_block() {
        for hint in [IDLE_HINT, RUNNING_HINT] {
            assert!(hint.chars().count() <= usize::from(MAX_TEXT_WIDTH));
        }
    }

    #[test]
    fn results_show_no_typing_hint() {
        let out = dump(&render(&results_app(), 80, 24));
        assert!(!out.contains("start typing"));
    }

    #[test]
    fn running_shows_restart_hint_and_time() {
        let (mut app, t0) = typed(5);
        app.tick(t0 + Duration::from_millis(1500));
        let buf = render(&app, 80, 24);
        let out = lines(&buf);
        assert!(out.iter().any(|l| l.trim() == RUNNING_HINT));
        assert!(!dump(&buf).contains("start typing"));
        assert!(lines(&buf).iter().any(|l| l.trim() == "29"));
    }

    #[test]
    fn countdown_is_bold_yellow() {
        let buf = render(&idle(), 80, 24);
        let (y, l) = lines(&buf)
            .into_iter()
            .enumerate()
            .find(|(_, l)| l.trim() == "30")
            .unwrap();
        let x = l.find("30").unwrap() as u16;
        let cell = &buf[(x, y as u16)];
        assert_eq!(cell.fg, Color::Yellow);
        assert!(cell.modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn cursor_cell_is_reversed_on_screen() {
        let (app, _) = typed(3);
        let buf = render(&app, 80, 24);
        let reversed = buf
            .content
            .iter()
            .filter(|c| c.modifier.contains(Modifier::REVERSED))
            .count();
        assert_eq!(reversed, 1);
    }

    #[test]
    fn results_are_aligned_and_complete() {
        let out = lines(&render(&results_app(), 80, 24));
        let find = |p: &str| out.iter().find(|l| l.trim_start().starts_with(p)).unwrap();
        let (w, a, c) = (find("wpm"), find("accuracy"), find("consistency"));
        assert!(w.trim_end().ends_with("20"));
        assert!(a.trim_end().ends_with("100%"));
        let base = w.find("wpm").unwrap();
        assert_eq!(a.find("accuracy").unwrap(), base);
        assert_eq!(c.find("consistency").unwrap(), base);
        assert_eq!(w.find("20").unwrap(), base + LABEL_WIDTH);
        assert_eq!(a.find("100%").unwrap(), base + LABEL_WIDTH);
        assert!(out.iter().any(|l| l.contains(RESULTS_HINT)));
    }

    #[test]
    fn results_values_are_bold() {
        let buf = render(&results_app(), 80, 24);
        let out = lines(&buf);
        let y = out.iter().position(|l| l.contains("wpm")).unwrap();
        let x = out[y].find("20").unwrap() as u16;
        assert!(buf[(x, y as u16)].modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn tiny_and_odd_sizes_do_not_panic() {
        let (running, _) = typed(10);
        for app in [&App::new(), &idle(), &running, &results_app()] {
            for (w, h) in [(0, 0), (1, 1), (10, 2), (5, 0), (0, 5), (20, 10), (200, 50)] {
                render(app, w, h);
            }
        }
    }

    #[test]
    fn running_text_stays_within_three_rows_on_narrow_terminal() {
        let (app, _) = typed(300);
        let out = lines(&render(&app, 20, 10));
        assert!(out.iter().filter(|l| !l.is_empty()).count() <= 5);
    }

    #[test]
    fn row_line_styles_a_row_that_starts_past_zero() {
        let mut t = Typing::new("ab cd");
        for c in ['a', 'b', ' ', 'x'] {
            t.type_char(c);
        }
        let line = row_line(&t, 3..5);
        let got: Vec<(&str, Style)> = line.spans.iter().map(|s| (&*s.content, s.style)).collect();
        assert_eq!(
            got,
            [
                ("c", INCORRECT),
                ("d", UNTYPED.add_modifier(Modifier::REVERSED)),
            ]
        );
    }

    #[test]
    fn cursor_sits_on_second_text_row_once_scrolled() {
        let (app, _) = typed(300);
        let buf = render(&app, 20, 10);
        let timer_y = lines(&buf).iter().position(|l| l.trim() == "30").unwrap();
        let cursor_y = (0..buf.area.height)
            .find(|&y| {
                (0..buf.area.width).any(|x| buf[(x, y)].modifier.contains(Modifier::REVERSED))
            })
            .unwrap();
        assert_eq!(usize::from(cursor_y), timer_y + 3);
    }

    #[test]
    fn cursor_is_on_first_text_row_at_the_start() {
        let (app, _) = typed(1);
        let buf = render(&app, 20, 10);
        let timer_y = lines(&buf).iter().position(|l| l.trim() == "30").unwrap();
        let cursor_y = (0..buf.area.height)
            .find(|&y| {
                (0..buf.area.width).any(|x| buf[(x, y)].modifier.contains(Modifier::REVERSED))
            })
            .unwrap();
        assert_eq!(usize::from(cursor_y), timer_y + 2);
    }

    /// Column of the first char of `needle` on the first line containing it.
    fn column_of(buf: &Buffer, needle: &str) -> (u16, u16) {
        let (y, line) = lines(buf)
            .into_iter()
            .enumerate()
            .find(|(_, l)| l.contains(needle))
            .unwrap();
        (line.find(needle).unwrap() as u16, y as u16)
    }

    #[test]
    fn typing_hints_are_centered_on_screen() {
        let (running, _) = typed(3);
        for (app, hint) in [(idle(), IDLE_HINT), (running, RUNNING_HINT)] {
            let (x, _) = column_of(&render(&app, 80, 24), hint);
            assert_eq!(usize::from(x), (80 - hint.chars().count()) / 2);
        }
    }

    #[test]
    fn hints_use_default_color_with_dim_modifier() {
        let buf = render(&idle(), 80, 24);
        let (x, y) = column_of(&buf, IDLE_HINT);
        let cell = &buf[(x, y)];
        assert_eq!(cell.fg, Color::Reset);
        assert!(cell.modifier.contains(Modifier::DIM));
        let buf = render(&results_app(), 80, 24);
        let (x, y) = column_of(&buf, RESULTS_HINT);
        assert_eq!(buf[(x, y)].fg, Color::Reset);
        assert!(buf[(x, y)].modifier.contains(Modifier::DIM));
    }

    #[test]
    fn results_stats_and_hint_are_centered_on_screen() {
        let buf = render(&results_app(), 80, 24);
        let (stats_x, _) = column_of(&buf, "wpm");
        // "100%" is the widest value, so the stats block is LABEL_WIDTH + 4 wide.
        assert_eq!(usize::from(stats_x), (80 - (LABEL_WIDTH + 4)) / 2);
        let (hint_x, _) = column_of(&buf, RESULTS_HINT);
        assert_eq!(usize::from(hint_x), (80 - RESULTS_HINT.len()) / 2);
    }

    #[test]
    fn results_labels_share_the_hint_style() {
        let buf = render(&results_app(), 80, 24);
        for label in ["wpm", "accuracy", "consistency"] {
            let (x, y) = column_of(&buf, label);
            assert_eq!(buf[(x, y)].fg, Color::Reset, "{label}");
            assert!(buf[(x, y)].modifier.contains(Modifier::DIM), "{label}");
        }
    }

    #[test]
    fn title_is_small_plain_ascii() {
        assert!(TITLE.len() <= 5);
        for row in TITLE {
            assert!(row.is_ascii() && row.len() <= 24, "{row:?}");
        }
    }

    #[test]
    fn readme_carries_the_same_title() {
        let readme = include_str!("../README.md");
        let block = format!("```\n{}\n```\n", TITLE.join("\n"));
        assert!(readme.contains(&block));
        assert!(readme.contains(CREDIT));
        assert!(readme.contains(ISSUES));
    }

    fn welcome(w: u16, h: u16) -> Buffer {
        render(&App::new(), w, h)
    }

    #[test]
    fn welcome_shows_centered_and_styled_at_80x24() {
        let buf = welcome(80, 24);
        let out = lines(&buf);
        // 9 rows centered in 24: top row is (24 - 9) / 2.
        let top = (24 - usize::from(WELCOME_ROWS)) / 2;
        for (i, row) in TITLE.iter().enumerate() {
            assert_eq!(
                out[top + i],
                format!("{}{row}", " ".repeat((80 - 18) / 2)).trim_end()
            );
        }
        let below = top + TITLE.len();
        for (text, row) in [(CREDIT, below), (ISSUES, below + 1), (PROMPT, below + 3)] {
            let (x, y) = column_of(&buf, text);
            assert_eq!(
                (usize::from(x), usize::from(y)),
                ((80 - text.len()) / 2, row)
            );
            assert_eq!(buf[(x, y)].fg, Color::Reset);
            assert!(buf[(x, y)].modifier.contains(Modifier::DIM));
        }
        assert!(out[below + 2].is_empty());
        assert_eq!(out.iter().filter(|l| !l.is_empty()).count(), 8);
        let (tx, ty) = column_of(&buf, "|  _|");
        assert!(buf[(tx, ty)].modifier.contains(Modifier::BOLD));
        assert_eq!(buf[(tx, ty)].fg, Color::Reset);
    }

    #[test]
    fn welcome_has_no_typing_screen_content() {
        let app = App::new();
        let out = dump(&welcome(80, 24));
        let first_word = app.typing().target().split(' ').next().unwrap();
        assert!(!out.contains(first_word));
        assert!(!out.contains("30"));
        assert!(!out.contains(IDLE_HINT));
        assert!(!out.contains("tab: restart"));
    }

    #[test]
    fn idle_shows_no_welcome_text() {
        let (running, _) = typed(1);
        for app in [&idle(), &running, &results_app()] {
            let out = dump(&render(app, 80, 24));
            assert!(!out.contains(CREDIT) && !out.contains(ISSUES));
            assert!(!out.contains(PROMPT) && !out.contains(TITLE[3]));
        }
    }

    #[test]
    fn welcome_boundaries_show_full_group_or_only_prompt() {
        let wide = ISSUES.len() as u16;
        let full = |w, h| dump(&welcome(w, h)).contains(CREDIT);
        assert!(full(wide, WELCOME_ROWS));
        assert!(!full(wide, WELCOME_ROWS - 1));
        assert!(!full(wide - 1, WELCOME_ROWS));
        // Too small for the group: the prompt alone, centered, no title.
        for (w, h) in [(80, WELCOME_ROWS - 1), (wide - 1, 24), (40, 10)] {
            let buf = welcome(w, h);
            let out = lines(&buf);
            assert_eq!(out.iter().filter(|l| !l.is_empty()).count(), 1, "{w}x{h}");
            let (x, y) = column_of(&buf, PROMPT);
            assert_eq!(usize::from(x), (usize::from(w) - PROMPT.len()) / 2);
            assert_eq!(usize::from(y), (usize::from(h) - 1) / 2);
        }
    }

    #[test]
    fn welcome_draws_nothing_when_the_prompt_does_not_fit() {
        for (w, h) in [
            (PROMPT.len() as u16 - 1, 24),
            (80, 0),
            (0, 0),
            (1, 1),
            (10, 2),
        ] {
            assert!(dump(&welcome(w, h)).trim().is_empty(), "{w}x{h}");
        }
        assert!(dump(&welcome(PROMPT.len() as u16, 1)).contains(PROMPT));
    }
}
