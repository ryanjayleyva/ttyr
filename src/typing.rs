/// Result of comparing one typed char with the target char at its position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Correct,
    Incorrect,
}

/// Tracks typed input against a target; marks cover positions `0..cursor`.
pub struct Typing {
    target: String,
    chars: Vec<char>,
    marks: Vec<Mark>,
    correct_chars: usize,
    total_keystrokes: usize,
    correct_keystrokes: usize,
}

impl Typing {
    pub fn new(target: &str) -> Self {
        Self {
            target: target.to_owned(),
            chars: target.chars().collect(),
            marks: Vec::new(),
            correct_chars: 0,
            total_keystrokes: 0,
            correct_keystrokes: 0,
        }
    }

    pub fn type_char(&mut self, c: char) {
        let Some(&expected) = self.chars.get(self.marks.len()) else {
            return;
        };
        let mark = if c == expected {
            self.correct_keystrokes += 1;
            self.correct_chars += 1;
            Mark::Correct
        } else {
            Mark::Incorrect
        };
        self.total_keystrokes += 1;
        self.marks.push(mark);
    }

    /// Keystroke counters are deliberately untouched: accuracy counts corrected mistakes.
    pub fn backspace(&mut self) {
        if self.marks.pop() == Some(Mark::Correct) {
            self.correct_chars -= 1;
        }
    }

    pub fn cursor(&self) -> usize {
        self.marks.len()
    }

    pub fn target(&self) -> &str {
        &self.target
    }

    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    pub fn correct_chars(&self) -> usize {
        self.correct_chars
    }

    pub fn total_keystrokes(&self) -> usize {
        self.total_keystrokes
    }

    pub fn correct_keystrokes(&self) -> usize {
        self.correct_keystrokes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(target: &str, input: &str) -> Typing {
        let mut t = Typing::new(target);
        input.chars().for_each(|c| t.type_char(c));
        t
    }

    #[test]
    fn marks_correct_and_incorrect() {
        let t = typed("abc", "axc");
        assert_eq!(t.marks(), [Mark::Correct, Mark::Incorrect, Mark::Correct]);
        assert_eq!(t.cursor(), 3);
        assert_eq!(t.correct_chars(), 2);
        assert_eq!(t.target(), "abc");
    }

    #[test]
    fn backspace_at_zero_is_noop() {
        let mut t = Typing::new("abc");
        t.backspace();
        assert_eq!(t.cursor(), 0);
        assert!(t.marks().is_empty());
        assert_eq!(t.total_keystrokes(), 0);
    }

    #[test]
    fn backspace_then_retype() {
        let mut t = typed("ab", "x");
        t.backspace();
        assert_eq!(t.cursor(), 0);
        assert!(t.marks().is_empty());
        t.type_char('a');
        assert_eq!(t.marks(), [Mark::Correct]);
        assert_eq!(t.correct_chars(), 1);
    }

    #[test]
    fn backspace_adjusts_correct_chars() {
        let mut t = typed("abc", "axc");
        t.backspace();
        assert_eq!(t.correct_chars(), 1);
        t.backspace();
        assert_eq!(t.correct_chars(), 1);
        t.backspace();
        assert_eq!(t.correct_chars(), 0);
    }

    #[test]
    fn counters_survive_backspace() {
        let mut t = typed("ab", "ax");
        t.backspace();
        t.backspace();
        assert_eq!(t.total_keystrokes(), 2);
        assert_eq!(t.correct_keystrokes(), 1);
        assert_eq!(t.correct_chars(), 0);
    }

    #[test]
    fn input_at_end_is_ignored_and_uncounted() {
        let mut t = typed("ab", "ab");
        t.type_char('c');
        assert_eq!(t.cursor(), 2);
        assert_eq!(t.marks().len(), 2);
        assert_eq!(t.total_keystrokes(), 2);
        assert_eq!(t.correct_keystrokes(), 2);
    }

    #[test]
    fn backspace_at_end_reopens_last_position() {
        let mut t = typed("ab", "ab");
        t.backspace();
        t.type_char('b');
        assert_eq!(t.cursor(), 2);
        assert_eq!(t.total_keystrokes(), 3);
    }

    #[test]
    fn empty_target_ignores_everything() {
        let mut t = Typing::new("");
        t.type_char('a');
        t.backspace();
        assert_eq!(t.cursor(), 0);
        assert_eq!(t.total_keystrokes(), 0);
        assert_eq!(t.correct_chars(), 0);
    }

    #[test]
    fn repeated_input_against_repeated_target() {
        let t = typed("aaa", "aaxa");
        assert_eq!(t.marks(), [Mark::Correct, Mark::Correct, Mark::Incorrect]);
        assert_eq!(t.total_keystrokes(), 3);
        assert_eq!(t.correct_keystrokes(), 2);
    }

    #[test]
    fn indexes_by_char_not_byte() {
        let t = typed("éa", "éa");
        assert_eq!(t.marks(), [Mark::Correct, Mark::Correct]);
    }
}
