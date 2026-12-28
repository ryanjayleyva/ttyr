//! Pure typing-test calculations. Callers supply elapsed time; nothing here reads a clock.

/// Chars per "word" in the standard WPM definition.
const CHARS_PER_WORD: f64 = 5.0;
/// Upper bound on stored samples so a very late `record` call cannot allocate unboundedly.
const MAX_SAMPLES: usize = 600;

/// Words per minute: `(correct_chars / 5) / minutes`. Zero for non-positive elapsed time.
pub fn wpm(correct_chars: usize, elapsed_secs: f64) -> f64 {
    if elapsed_secs.is_nan() || elapsed_secs <= 0.0 {
        return 0.0;
    }
    (correct_chars as f64 / CHARS_PER_WORD) / (elapsed_secs / 60.0)
}

/// Percentage of keystrokes that were correct; zero when nothing was typed.
pub fn accuracy(correct_keystrokes: usize, total_keystrokes: usize) -> f64 {
    if total_keystrokes == 0 {
        return 0.0;
    }
    (correct_keystrokes as f64 / total_keystrokes as f64 * 100.0).min(100.0)
}

/// `100 * (1 - stddev / mean)` clamped to 0..=100; zero for no samples or a zero mean.
pub fn consistency(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let n = samples.len() as f64;
    let mean = samples.iter().sum::<f64>() / n;
    if mean <= 0.0 {
        return 0.0;
    }
    // Population stddev (divide by n): the samples are the whole run, not a draw from a larger one.
    let variance = samples.iter().map(|s| (s - mean).powi(2)).sum::<f64>() / n;
    (100.0 * (1.0 - variance.sqrt() / mean)).clamp(0.0, 100.0)
}

/// Final scores, rounded to whole numbers for display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Results {
    pub wpm: u32,
    pub accuracy: u32,
    pub consistency: u32,
}

pub fn results(
    correct_chars: usize,
    correct_keystrokes: usize,
    total_keystrokes: usize,
    elapsed_secs: f64,
    samples: &[f64],
) -> Results {
    Results {
        wpm: wpm(correct_chars, elapsed_secs).round() as u32,
        accuracy: accuracy(correct_keystrokes, total_keystrokes).round() as u32,
        consistency: consistency(samples).round() as u32,
    }
}

/// Records one WPM sample per elapsed whole second.
#[derive(Debug, Default)]
pub struct Sampler {
    samples: Vec<f64>,
    /// Whole seconds already accounted for.
    seconds_done: usize,
    /// Correct-char total at the last boundary.
    last_total: usize,
}

impl Sampler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Call with the current elapsed time and running correct-char total. Each newly crossed
    /// second appends a sample; seconds skipped by a late call share the delta evenly.
    pub fn record(&mut self, elapsed_secs: f64, correct_chars_total: usize) {
        // `as` saturates: NaN and negatives become 0.
        let whole = elapsed_secs.floor() as usize;
        if whole <= self.seconds_done {
            return;
        }
        let crossed = whole - self.seconds_done;
        // Backspace can lower the total; a negative delta counts as no progress.
        let delta = correct_chars_total.saturating_sub(self.last_total);
        let per_second_chars = delta as f64 / crossed as f64;
        let sample = per_second_chars / CHARS_PER_WORD * 60.0;
        let room = MAX_SAMPLES.saturating_sub(self.samples.len());
        self.samples
            .extend(std::iter::repeat_n(sample, crossed.min(room)));
        self.seconds_done = whole;
        self.last_total = correct_chars_total;
    }

    pub fn samples(&self) -> &[f64] {
        &self.samples
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn wpm_known_value() {
        assert!(close(wpm(150, 30.0), 60.0));
    }

    #[test]
    fn wpm_zero_or_negative_elapsed_is_zero() {
        assert_eq!(wpm(100, 0.0), 0.0);
        assert_eq!(wpm(100, -1.0), 0.0);
        assert_eq!(wpm(100, f64::NAN), 0.0);
    }

    #[test]
    fn wpm_no_chars_is_zero() {
        assert_eq!(wpm(0, 30.0), 0.0);
    }

    #[test]
    fn accuracy_known_value() {
        assert!(close(accuracy(90, 100), 90.0));
        assert!(close(accuracy(100, 100), 100.0));
        assert_eq!(accuracy(0, 10), 0.0);
    }

    #[test]
    fn accuracy_no_keystrokes_is_zero() {
        assert_eq!(accuracy(0, 0), 0.0);
    }

    #[test]
    fn consistency_identical_samples_is_100() {
        assert!(close(consistency(&[50.0, 50.0, 50.0]), 100.0));
    }

    #[test]
    fn consistency_empty_is_zero() {
        assert_eq!(consistency(&[]), 0.0);
    }

    #[test]
    fn consistency_zero_mean_is_zero() {
        assert_eq!(consistency(&[0.0, 0.0, 0.0]), 0.0);
    }

    #[test]
    fn consistency_known_value() {
        // mean 50, population stddev 10 -> 80.
        assert!(close(consistency(&[40.0, 60.0]), 80.0));
    }

    #[test]
    fn consistency_clamps_to_zero() {
        // mean 10, stddev 10 * sqrt(9) = 30 -> raw is negative.
        let mut samples = vec![0.0; 9];
        samples.push(100.0);
        assert_eq!(consistency(&samples), 0.0);
    }

    #[test]
    fn results_rounds_to_whole_numbers() {
        let r = results(150, 90, 100, 30.0, &[40.0, 60.0]);
        assert_eq!(
            r,
            Results {
                wpm: 60,
                accuracy: 90,
                consistency: 80
            }
        );
        // 2/3 -> 66.67 rounds up; 6 chars in 30 s -> 2.4 wpm rounds down.
        let r = results(6, 2, 3, 30.0, &[]);
        assert_eq!(
            r,
            Results {
                wpm: 2,
                accuracy: 67,
                consistency: 0
            }
        );
    }

    #[test]
    fn sampler_starts_empty() {
        assert!(Sampler::new().samples().is_empty());
    }

    #[test]
    fn sampler_no_sample_before_first_boundary() {
        let mut s = Sampler::new();
        s.record(0.0, 0);
        s.record(0.99, 10);
        assert!(s.samples().is_empty());
    }

    #[test]
    fn sampler_samples_on_each_boundary() {
        let mut s = Sampler::new();
        s.record(1.0, 5); // 5 chars -> 1 word in a second -> 60 wpm
        s.record(1.5, 7); // same second, ignored
        s.record(2.0, 15); // 10 chars -> 120 wpm
        assert_eq!(s.samples(), &[60.0, 120.0]);
    }

    #[test]
    fn sampler_late_call_splits_delta_evenly() {
        let mut s = Sampler::new();
        s.record(3.2, 30); // 3 seconds, 10 chars each -> 120 wpm
        assert_eq!(s.samples(), &[120.0, 120.0, 120.0]);
        s.record(4.0, 35);
        assert_eq!(s.samples().len(), 4);
        assert!(close(s.samples()[3], 60.0));
    }

    #[test]
    fn sampler_backspace_clamps_to_zero_and_rebases() {
        let mut s = Sampler::new();
        s.record(1.0, 10);
        s.record(2.0, 4); // total fell: no negative sample
        s.record(3.0, 9); // measured from the lowered total
        assert_eq!(s.samples(), &[120.0, 0.0, 60.0]);
    }

    #[test]
    fn sampler_ignores_backwards_and_invalid_time() {
        let mut s = Sampler::new();
        s.record(2.0, 10);
        s.record(1.0, 20);
        s.record(f64::NAN, 20);
        s.record(-5.0, 20);
        assert_eq!(s.samples().len(), 2);
    }

    #[test]
    fn sampler_growth_is_bounded() {
        let mut s = Sampler::new();
        s.record(1e9, 1000);
        assert_eq!(s.samples().len(), MAX_SAMPLES);
        s.record(2e9, 2000);
        assert_eq!(s.samples().len(), MAX_SAMPLES);
    }

    #[test]
    fn accuracy_never_exceeds_100() {
        assert!(close(accuracy(5, 3), 100.0));
    }
}
