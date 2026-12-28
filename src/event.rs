use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Char(char),
    Backspace,
    Restart,
    Start,
    Quit,
}

/// Maps a key event to an action; only key presses count (not release or repeat).
pub fn from_key(key: KeyEvent) -> Option<Action> {
    if key.kind != KeyEventKind::Press {
        return None;
    }
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    match key.code {
        KeyCode::Char('c' | 'C') if ctrl => Some(Action::Quit),
        KeyCode::Esc => Some(Action::Quit),
        KeyCode::Tab => Some(Action::Restart),
        KeyCode::Backspace => Some(Action::Backspace),
        KeyCode::Enter if !ctrl && !alt => Some(Action::Start),
        KeyCode::Char(c) if !ctrl && !alt => Some(Action::Char(c)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode, modifiers: KeyModifiers, kind: KeyEventKind) -> KeyEvent {
        KeyEvent::new_with_kind(code, modifiers, kind)
    }

    fn press(code: KeyCode) -> Option<Action> {
        from_key(key(code, KeyModifiers::NONE, KeyEventKind::Press))
    }

    #[test]
    fn plain_mappings() {
        assert_eq!(press(KeyCode::Char('a')), Some(Action::Char('a')));
        assert_eq!(press(KeyCode::Char(' ')), Some(Action::Char(' ')));
        assert_eq!(press(KeyCode::Backspace), Some(Action::Backspace));
        assert_eq!(press(KeyCode::Tab), Some(Action::Restart));
        assert_eq!(press(KeyCode::Enter), Some(Action::Start));
        assert_eq!(press(KeyCode::Esc), Some(Action::Quit));
    }

    #[test]
    fn unmapped_keys_are_ignored() {
        assert_eq!(press(KeyCode::Left), None);
        assert_eq!(press(KeyCode::F(1)), None);
    }

    #[test]
    fn only_press_counts() {
        for kind in [KeyEventKind::Release, KeyEventKind::Repeat] {
            assert_eq!(
                from_key(key(KeyCode::Char('a'), KeyModifiers::NONE, kind)),
                None
            );
            assert_eq!(from_key(key(KeyCode::Esc, KeyModifiers::NONE, kind)), None);
            assert_eq!(
                from_key(key(KeyCode::Enter, KeyModifiers::NONE, kind)),
                None
            );
        }
    }

    #[test]
    fn ctrl_c_quits_but_plain_c_types() {
        let ctrl_c = key(
            KeyCode::Char('c'),
            KeyModifiers::CONTROL,
            KeyEventKind::Press,
        );
        assert_eq!(from_key(ctrl_c), Some(Action::Quit));
        assert_eq!(press(KeyCode::Char('c')), Some(Action::Char('c')));
    }

    #[test]
    fn ctrl_shift_c_also_quits() {
        let k = key(
            KeyCode::Char('C'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
            KeyEventKind::Press,
        );
        assert_eq!(from_key(k), Some(Action::Quit));
    }

    #[test]
    fn modifiers() {
        let with = |m| from_key(key(KeyCode::Char('a'), m, KeyEventKind::Press));
        assert_eq!(with(KeyModifiers::SHIFT), Some(Action::Char('a')));
        assert_eq!(with(KeyModifiers::CONTROL), None);
        assert_eq!(with(KeyModifiers::ALT), None);
        assert_eq!(with(KeyModifiers::CONTROL | KeyModifiers::SHIFT), None);
    }

    #[test]
    fn enter_with_ctrl_or_alt_is_not_start() {
        for m in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
            assert_eq!(from_key(key(KeyCode::Enter, m, KeyEventKind::Press)), None);
        }
        let shift = key(KeyCode::Enter, KeyModifiers::SHIFT, KeyEventKind::Press);
        assert_eq!(from_key(shift), Some(Action::Start));
    }
}
