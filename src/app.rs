use std::io;
use std::time::{Duration, Instant};

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event};

use crate::event::{self as input, Action};
use crate::metrics::{self, Results, Sampler};
use crate::text;
use crate::timer::Timer;
use crate::typing::Typing;
use crate::ui;

const TEST_SECS: u64 = 30;
const WORD_COUNT: usize = 200;
/// Upper bound on one poll so the countdown redraws without keyboard input.
const POLL_TIMEOUT: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// Just launched; the timer has not started. Never re-entered.
    Welcome,
    Idle,
    Running,
    Results(Results),
}

pub struct App {
    screen: Screen,
    typing: Typing,
    timer: Timer,
    sampler: Sampler,
    /// Last instant seen by `handle`/`tick`, so rendering needs no clock of its own.
    now: Instant,
    quit: bool,
}

impl App {
    pub fn new() -> Self {
        Self {
            screen: Screen::Welcome,
            ..Self::fresh(Instant::now())
        }
    }

    fn fresh(now: Instant) -> Self {
        Self {
            screen: Screen::Idle,
            typing: Typing::new(&text::generate(WORD_COUNT)),
            timer: Timer::new(Duration::from_secs(TEST_SECS)),
            sampler: Sampler::new(),
            now,
            quit: false,
        }
    }

    /// The single session reset: new text, timer and metrics.
    fn reset(&mut self) {
        *self = Self::fresh(self.now);
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    pub fn typing(&self) -> &Typing {
        &self.typing
    }

    pub fn remaining(&self) -> Duration {
        self.timer.remaining(self.now)
    }

    pub fn should_quit(&self) -> bool {
        self.quit
    }

    pub fn handle(&mut self, action: Action, now: Instant) {
        self.now = now;
        if action == Action::Quit {
            self.quit = true;
            return;
        }
        // A key at or after the deadline must not count even if `tick` has not run yet.
        self.expire_if_due(now);
        match (self.screen, action) {
            (Screen::Idle, Action::Char(c)) => {
                self.timer.start(now);
                self.typing.type_char(c);
                self.screen = Screen::Running;
            }
            (Screen::Running, Action::Char(c)) => self.typing.type_char(c),
            (Screen::Running, Action::Backspace) => self.typing.backspace(),
            (Screen::Welcome, Action::Start) => self.screen = Screen::Idle,
            (_, Action::Restart) => self.reset(),
            _ => {}
        }
    }

    pub fn tick(&mut self, now: Instant) {
        self.now = now;
        // Expire first: a late tick must not add a sample from beyond the test window.
        self.expire_if_due(now);
        if self.screen == Screen::Running {
            let elapsed = self.timer.elapsed(now).as_secs_f64();
            self.sampler.record(elapsed, self.typing.correct_chars());
        }
    }

    fn expire_if_due(&mut self, now: Instant) {
        if self.screen != Screen::Running || !self.timer.is_expired(now) {
            return;
        }
        let secs = TEST_SECS as f64;
        self.sampler.record(secs, self.typing.correct_chars());
        self.screen = Screen::Results(metrics::results(
            self.typing.correct_chars(),
            self.typing.correct_keystrokes(),
            self.typing.total_keystrokes(),
            secs,
            self.sampler.samples(),
        ));
    }
}

/// Draws, then waits for input at most `POLL_TIMEOUT`, until the user quits.
pub fn run(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    while !app.should_quit() {
        terminal.draw(|frame| ui::draw(frame, app))?;
        let mut ready = event::poll(POLL_TIMEOUT)?;
        while ready {
            // Resize needs no handling here: the next draw adapts to the new size.
            if let Event::Key(key) = event::read()?
                && let Some(action) = input::from_key(key)
            {
                app.handle(action, Instant::now());
            }
            ready = event::poll(Duration::ZERO)?;
        }
        app.tick(Instant::now());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(t0: Instant, s: f64) -> Instant {
        t0 + Duration::from_secs_f64(s)
    }

    /// Types the target's first `n` chars correctly at `now`.
    fn type_ok(app: &mut App, n: usize, now: Instant) {
        let chars: Vec<char> = app.typing().target().chars().take(n).collect();
        for c in chars {
            app.handle(Action::Char(c), now);
        }
    }

    fn running(t0: Instant) -> App {
        let mut app = App::fresh(t0);
        type_ok(&mut app, 1, t0);
        app
    }

    #[test]
    fn starts_idle_with_full_time() {
        let app = App::fresh(Instant::now());
        assert_eq!(app.screen(), Screen::Idle);
        assert_eq!(app.remaining(), Duration::from_secs(TEST_SECS));
        assert!(!app.should_quit());
    }

    #[test]
    fn new_app_is_welcome_with_full_time() {
        let app = App::new();
        assert_eq!(app.screen(), Screen::Welcome);
        assert_eq!(app.remaining(), Duration::from_secs(TEST_SECS));
    }

    #[test]
    fn start_leaves_welcome_and_keeps_the_text() {
        let t0 = Instant::now();
        let mut app = App::new();
        let text = app.typing().target().to_owned();
        app.handle(Action::Start, t0);
        assert_eq!(app.screen(), Screen::Idle);
        assert_eq!(app.typing().target(), text);
        assert_eq!(app.remaining(), Duration::from_secs(TEST_SECS));
    }

    #[test]
    fn restart_on_welcome_goes_idle_with_new_text() {
        let mut app = App::new();
        let text = app.typing().target().to_owned();
        app.handle(Action::Restart, Instant::now());
        assert_eq!(app.screen(), Screen::Idle);
        assert_ne!(app.typing().target(), text);
    }

    #[test]
    fn welcome_ignores_typing_and_tick() {
        let t0 = Instant::now();
        let mut app = App::new();
        let text = app.typing().target().to_owned();
        app.handle(Action::Char('a'), t0);
        app.handle(Action::Backspace, t0);
        app.tick(secs(t0, 100.0));
        assert_eq!(app.screen(), Screen::Welcome);
        assert_eq!(app.typing().target(), text);
        assert_eq!(app.typing().cursor(), 0);
        assert_eq!(app.typing().total_keystrokes(), 0);
        assert_eq!(app.remaining(), Duration::from_secs(TEST_SECS));
        // The ignored letter did not start the timer: the first char after Start does.
        app.handle(Action::Start, secs(t0, 100.0));
        assert_eq!(app.screen(), Screen::Idle);
        type_ok(&mut app, 1, secs(t0, 100.0));
        assert_eq!(app.screen(), Screen::Running);
        assert_eq!(app.remaining(), Duration::from_secs(TEST_SECS));
    }

    #[test]
    fn start_is_ignored_outside_welcome() {
        let t0 = Instant::now();
        let mut idle = App::fresh(t0);
        idle.handle(Action::Start, t0);
        assert_eq!(idle.screen(), Screen::Idle);

        let mut run = running(t0);
        run.handle(Action::Start, t0);
        assert_eq!(run.screen(), Screen::Running);
        assert_eq!(run.typing().cursor(), 1);

        let mut done = running(t0);
        done.tick(secs(t0, 30.0));
        let screen = done.screen();
        done.handle(Action::Start, secs(t0, 31.0));
        assert_eq!(done.screen(), screen);
    }

    #[test]
    fn quit_works_on_welcome() {
        let mut app = App::new();
        app.handle(Action::Quit, Instant::now());
        assert!(app.should_quit());
    }

    #[test]
    fn welcome_is_unreachable_after_leaving_it() {
        let t0 = Instant::now();
        let mut app = App::new();
        app.handle(Action::Start, t0);
        let script = [
            Action::Start,
            Action::Backspace,
            Action::Char('a'),
            Action::Char('b'),
            Action::Restart,
            Action::Restart,
            Action::Start,
            Action::Char('a'),
            Action::Restart,
            Action::Char('a'),
        ];
        for (i, action) in script.into_iter().enumerate() {
            app.handle(action, secs(t0, i as f64));
            assert_ne!(app.screen(), Screen::Welcome);
        }
        app.tick(secs(t0, 100.0));
        assert!(matches!(app.screen(), Screen::Results(_)));
        for action in [
            Action::Start,
            Action::Char('a'),
            Action::Restart,
            Action::Start,
        ] {
            app.handle(action, secs(t0, 101.0));
            assert_ne!(app.screen(), Screen::Welcome);
        }
    }

    #[test]
    fn no_action_returns_to_welcome_from_any_other_state() {
        let t0 = Instant::now();
        let actions = [
            Action::Char('a'),
            Action::Backspace,
            Action::Restart,
            Action::Start,
        ];
        let makers: [fn(Instant) -> App; 3] = [App::fresh, running, |t0| {
            let mut done = running(t0);
            done.tick(secs(t0, 30.0));
            done
        }];
        for make in makers {
            for action in actions {
                let mut app = make(t0);
                app.handle(action, secs(t0, 31.0));
                assert_ne!(app.screen(), Screen::Welcome);
            }
        }
    }

    #[test]
    fn idle_ignores_backspace_and_tick() {
        let t0 = Instant::now();
        let mut app = App::fresh(t0);
        let target = app.typing().target().to_owned();
        app.handle(Action::Backspace, t0);
        app.tick(secs(t0, 100.0));
        assert_eq!(app.screen(), Screen::Idle);
        assert_eq!(app.typing().target(), target);
        assert_eq!(app.typing().cursor(), 0);
    }

    #[test]
    fn idle_restart_rerolls_text_and_stays_idle() {
        let t0 = Instant::now();
        let mut app = App::fresh(t0);
        let old = app.typing().target().to_owned();
        app.handle(Action::Restart, t0);
        assert_eq!(app.screen(), Screen::Idle);
        assert_ne!(app.typing().target(), old);
        assert_eq!(app.remaining(), Duration::from_secs(TEST_SECS));
        // The timer is not running: a long wait leaves it Idle with full time.
        app.tick(secs(t0, 100.0));
        assert_eq!(app.screen(), Screen::Idle);
        assert_eq!(app.remaining(), Duration::from_secs(TEST_SECS));
    }

    #[test]
    fn first_char_starts_timer_and_is_typed() {
        let t0 = Instant::now();
        let app = running(t0);
        assert_eq!(app.screen(), Screen::Running);
        assert_eq!(app.typing().cursor(), 1);
        assert_eq!(app.remaining(), Duration::from_secs(TEST_SECS));
    }

    #[test]
    fn running_types_and_backspaces() {
        let t0 = Instant::now();
        let mut app = running(t0);
        app.handle(Action::Char('x'), secs(t0, 1.0));
        assert_eq!(app.typing().cursor(), 2);
        app.handle(Action::Backspace, secs(t0, 1.0));
        assert_eq!(app.typing().cursor(), 1);
    }

    #[test]
    fn running_restart_abandons_run_without_results() {
        let t0 = Instant::now();
        let mut app = running(t0);
        let old = app.typing().target().to_owned();
        type_next(&mut app, 5, secs(t0, 5.0));
        app.tick(secs(t0, 10.0));
        app.handle(Action::Restart, secs(t0, 12.0));
        assert_eq!(app.screen(), Screen::Idle);
        assert_eq!(app.typing().cursor(), 0);
        assert_eq!(app.typing().total_keystrokes(), 0);
        assert_ne!(app.typing().target(), old);
        assert_eq!(app.remaining(), Duration::from_secs(TEST_SECS));
        assert!(app.sampler.samples().is_empty());
        // A fresh timer starts at the next first char, long after the old one began.
        app.handle(Action::Char('a'), secs(t0, 100.0));
        assert_eq!(app.screen(), Screen::Running);
        assert_eq!(app.remaining(), Duration::from_secs(TEST_SECS));
        app.tick(secs(t0, 110.0));
        assert_eq!(app.remaining(), Duration::from_secs(20));
    }

    #[test]
    fn restart_then_typing_works_immediately() {
        let t0 = Instant::now();
        let mut app = running(t0);
        app.handle(Action::Restart, secs(t0, 1.0));
        type_ok(&mut app, 3, secs(t0, 1.0));
        assert_eq!(app.screen(), Screen::Running);
        assert_eq!(app.typing().cursor(), 3);
    }

    #[test]
    fn restart_around_the_deadline_ends_in_fresh_idle() {
        let deadline = Duration::from_secs(TEST_SECS);
        for at in [deadline - Duration::from_nanos(1), deadline, deadline * 2] {
            let t0 = Instant::now();
            let mut app = running(t0);
            type_next(&mut app, 5, t0);
            app.handle(Action::Restart, t0 + at);
            assert_eq!(app.screen(), Screen::Idle);
            assert_eq!(app.typing().cursor(), 0);
            assert_eq!(app.typing().total_keystrokes(), 0);
            assert!(app.sampler.samples().is_empty());
            assert_eq!(app.remaining(), deadline);
        }
    }

    #[test]
    fn repeated_restart_stays_idle_and_rerolls() {
        let t0 = Instant::now();
        let mut app = running(t0);
        let mut last = app.typing().target().to_owned();
        for _ in 0..3 {
            app.handle(Action::Restart, t0);
            assert_eq!(app.screen(), Screen::Idle);
            assert_ne!(app.typing().target(), last);
            last = app.typing().target().to_owned();
        }
    }

    #[test]
    fn backspace_at_zero_is_safe() {
        let t0 = Instant::now();
        let mut app = running(t0);
        app.handle(Action::Backspace, t0);
        app.handle(Action::Backspace, t0);
        assert_eq!(app.typing().cursor(), 0);
        assert_eq!(app.screen(), Screen::Running);
    }

    #[test]
    fn tick_counts_down_and_stays_running_before_deadline() {
        let t0 = Instant::now();
        let mut app = running(t0);
        app.tick(secs(t0, 10.0));
        assert_eq!(app.screen(), Screen::Running);
        assert_eq!(app.remaining(), Duration::from_secs(20));
        app.tick(secs(t0, 29.999));
        assert_eq!(app.screen(), Screen::Running);
    }

    #[test]
    fn tick_at_exactly_30s_expires() {
        let t0 = Instant::now();
        let mut app = running(t0);
        app.tick(secs(t0, TEST_SECS as f64));
        assert!(matches!(app.screen(), Screen::Results(_)));
        assert_eq!(app.remaining(), Duration::ZERO);
    }

    #[test]
    fn results_use_full_duration_and_typed_input() {
        let t0 = Instant::now();
        let mut app = App::fresh(t0);
        type_ok(&mut app, 50, t0);
        app.tick(secs(t0, 31.0));
        // 50 correct chars / 5 / 0.5 min = 20 wpm, all keystrokes correct.
        let Screen::Results(r) = app.screen() else {
            panic!("expected results");
        };
        assert_eq!(r.wpm, 20);
        assert_eq!(r.accuracy, 100);
    }

    #[test]
    fn keystroke_at_deadline_is_rejected_before_tick() {
        let t0 = Instant::now();
        let mut app = App::fresh(t0);
        type_ok(&mut app, 10, t0);
        let late = secs(t0, TEST_SECS as f64);
        app.handle(Action::Char('z'), late);
        assert!(matches!(app.screen(), Screen::Results(_)));
        assert_eq!(app.typing().cursor(), 10);
        assert_eq!(app.typing().total_keystrokes(), 10);
    }

    #[test]
    fn keystroke_just_before_deadline_counts() {
        let t0 = Instant::now();
        let mut app = running(t0);
        app.handle(Action::Char('z'), secs(t0, 29.999));
        assert_eq!(app.screen(), Screen::Running);
        assert_eq!(app.typing().cursor(), 2);
    }

    #[test]
    fn late_backspace_is_rejected() {
        let t0 = Instant::now();
        let mut app = running(t0);
        app.handle(Action::Backspace, secs(t0, 30.0));
        assert!(matches!(app.screen(), Screen::Results(_)));
        assert_eq!(app.typing().cursor(), 1);
    }

    #[test]
    fn results_ignore_typing_and_results_are_computed_once() {
        let t0 = Instant::now();
        let mut app = running(t0);
        app.tick(secs(t0, 30.0));
        let done = app.screen();
        app.handle(Action::Char('a'), secs(t0, 31.0));
        app.handle(Action::Backspace, secs(t0, 31.0));
        app.tick(secs(t0, 60.0));
        assert_eq!(app.screen(), done);
        assert_eq!(app.typing().cursor(), 1);
    }

    #[test]
    fn restart_from_results_gives_fresh_idle_state() {
        let t0 = Instant::now();
        let mut app = running(t0);
        let old = app.typing().target().to_owned();
        app.tick(secs(t0, 30.0));
        app.handle(Action::Restart, secs(t0, 31.0));
        assert_eq!(app.screen(), Screen::Idle);
        assert_eq!(app.typing().cursor(), 0);
        assert_eq!(app.typing().total_keystrokes(), 0);
        assert_eq!(app.remaining(), Duration::from_secs(TEST_SECS));
        assert_ne!(app.typing().target(), old);
        // The fresh timer starts on the next first char, not from the old one.
        app.handle(Action::Char('a'), secs(t0, 100.0));
        assert_eq!(app.screen(), Screen::Running);
    }

    #[test]
    fn quit_works_in_every_state() {
        let t0 = Instant::now();
        let mut idle = App::fresh(t0);
        idle.handle(Action::Quit, t0);
        assert!(idle.should_quit());

        let mut run = running(t0);
        run.handle(Action::Quit, t0);
        assert!(run.should_quit());

        let mut done = running(t0);
        done.tick(secs(t0, 30.0));
        done.handle(Action::Quit, secs(t0, 31.0));
        assert!(done.should_quit());
    }

    #[test]
    fn very_late_tick_expires_without_a_sample_past_the_window() {
        let t0 = Instant::now();
        let mut app = running(t0);
        type_ok(&mut app, 10, secs(t0, 1.0));
        app.tick(secs(t0, 1000.0));
        let Screen::Results(first) = app.screen() else {
            panic!("expected Results");
        };
        assert!(app.sampler.samples().len() <= TEST_SECS as usize);
        app.tick(secs(t0, 2000.0));
        assert_eq!(app.screen(), Screen::Results(first));
    }

    /// Types the next `n` target chars correctly, continuing from the cursor.
    fn type_next(app: &mut App, n: usize, now: Instant) {
        for _ in 0..n {
            let c = app
                .typing()
                .target()
                .chars()
                .nth(app.typing().cursor())
                .unwrap();
            app.handle(Action::Char(c), now);
        }
    }

    #[test]
    fn steady_typing_scores_high_consistency() {
        let t0 = Instant::now();
        let mut app = running(t0);
        for s in 1..=30 {
            type_next(&mut app, 10, secs(t0, f64::from(s) - 0.5));
            app.tick(secs(t0, f64::from(s)));
        }
        let Screen::Results(r) = app.screen() else {
            panic!("expected Results");
        };
        assert_eq!(r.wpm, 120);
        assert!(r.consistency >= 95, "consistency {}", r.consistency);
        assert_eq!(r.accuracy, 100);
    }

    #[test]
    fn corrected_typo_costs_accuracy_but_not_net_chars() {
        let t0 = Instant::now();
        let mut app = running(t0);
        app.handle(Action::Char('#'), secs(t0, 1.0));
        app.handle(Action::Backspace, secs(t0, 1.0));
        type_next(&mut app, 1, secs(t0, 1.0));
        app.tick(secs(t0, 31.0));
        let Screen::Results(r) = app.screen() else {
            panic!("expected Results");
        };
        // 2 correct of 3 keystrokes; 2 net correct chars over 30 s is under 1 wpm, rounded up.
        assert_eq!(r.accuracy, 67);
        assert_eq!(r.wpm, 1);
    }
}
