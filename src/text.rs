use rand::RngExt;

const WORDS: &str = include_str!("../assets/words.txt");

/// Returns `word_count` random words joined by single spaces.
pub fn generate(word_count: usize) -> String {
    let words: Vec<&str> = WORDS.lines().collect();
    let mut rng = rand::rng();
    let mut out: Vec<&str> = Vec::with_capacity(word_count);
    let mut prev: Option<usize> = None;
    for _ in 0..word_count {
        let idx = match prev {
            // Draw from len-1 slots and skip over `p` so the same word never repeats back to back.
            Some(p) => {
                let i = rng.random_range(0..words.len() - 1);
                if i >= p { i + 1 } else { i }
            }
            None => rng.random_range(0..words.len()),
        };
        out.push(words[idx]);
        prev = Some(idx);
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn word_list_is_valid() {
        let lines: Vec<&str> = WORDS.lines().collect();
        assert!(lines.len() >= 400);
        for w in &lines {
            assert!(!w.is_empty());
            assert!(w.bytes().all(|b| b.is_ascii_lowercase()), "bad word: {w}");
        }
        let unique: HashSet<&&str> = lines.iter().collect();
        assert_eq!(unique.len(), lines.len());
    }

    #[test]
    fn zero_words_is_empty() {
        assert_eq!(generate(0), "");
    }

    #[test]
    fn one_word_has_no_spaces() {
        let t = generate(1);
        assert!(!t.is_empty() && !t.contains(' '));
    }

    #[test]
    fn generates_requested_count() {
        for n in [1, 2, 200] {
            assert_eq!(generate(n).split(' ').count(), n);
        }
    }

    #[test]
    fn only_lowercase_and_single_spaces() {
        let t = generate(200);
        assert!(t.chars().all(|c| c.is_ascii_lowercase() || c == ' '));
        assert!(!t.contains("  "));
        assert!(!t.starts_with(' ') && !t.ends_with(' '));
    }

    #[test]
    fn no_immediate_repeats() {
        let t = generate(2000);
        let w: Vec<&str> = t.split(' ').collect();
        assert!(w.windows(2).all(|p| p[0] != p[1]));
    }

    #[test]
    fn word_list_favours_colemak_dh_home_row() {
        const HOME_ROW: &str = "arstgmneio";
        let letters = WORDS.chars().filter(char::is_ascii_lowercase);
        let total = letters.clone().count();
        let home = letters.filter(|c| HOME_ROW.contains(*c)).count();
        // The list is hand-curated; this guards the bias against careless edits.
        assert!(home * 100 >= total * 70, "home row share {home}/{total}");
    }
}
