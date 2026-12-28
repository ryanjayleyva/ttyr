mod app;
mod event;
mod metrics;
mod text;
mod timer;
mod typing;
mod ui;

use std::io;

/// Sole owner of terminal cleanup. `ratatui::init` also installs a panic hook that restores
/// the terminal, so panics are covered too; Drop covers normal exit and errors from the loop.
struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        ratatui::restore();
    }
}

fn main() -> io::Result<()> {
    // Guard first: `try_init` can fail after enabling raw mode, and restore is safe to repeat.
    let _guard = TerminalGuard;
    let mut terminal = ratatui::try_init()?;
    app::run(&mut terminal, &mut app::App::new())
}
