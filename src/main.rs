mod app;
mod event;
mod metrics;
mod text;
mod timer;
mod typing;
mod ui;

use std::io::{self, IsTerminal};

/// Sole owner of terminal cleanup. `ratatui::init` also installs a panic hook that restores
/// the terminal, so panics are covered too; Drop covers normal exit and errors from the loop.
struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        ratatui::restore();
    }
}

fn main() -> io::Result<()> {
    // Exit before the guard exists so nothing is written to a pipe or file.
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        eprintln!("ttyr needs an interactive terminal");
        std::process::exit(2);
    }
    // Guard first: `try_init` can fail after enabling raw mode, and restore is safe to repeat.
    let _guard = TerminalGuard;
    let mut terminal = ratatui::try_init()?;
    app::run(&mut terminal, &mut app::App::new())
}
