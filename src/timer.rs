use std::time::{Duration, Instant};

/// Countdown driven by caller-supplied instants so tests need no real clock.
#[derive(Debug, Clone, Copy)]
pub struct Timer {
    duration: Duration,
    started_at: Option<Instant>,
}

impl Timer {
    pub fn new(duration: Duration) -> Self {
        Self {
            duration,
            started_at: None,
        }
    }

    /// First call wins; restarting means creating a new `Timer`.
    pub fn start(&mut self, now: Instant) {
        self.started_at.get_or_insert(now);
    }

    pub fn is_started(&self) -> bool {
        self.started_at.is_some()
    }

    pub fn elapsed(&self, now: Instant) -> Duration {
        self.started_at
            .map_or(Duration::ZERO, |start| now.saturating_duration_since(start))
            .min(self.duration)
    }

    pub fn remaining(&self, now: Instant) -> Duration {
        self.duration.saturating_sub(self.elapsed(now))
    }

    /// Expired at exactly the duration, so a keystroke on the boundary is rejected.
    pub fn is_expired(&self, now: Instant) -> bool {
        self.is_started() && self.elapsed(now) >= self.duration
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEN: Duration = Duration::from_secs(30);

    fn started(t0: Instant) -> Timer {
        let mut timer = Timer::new(LEN);
        timer.start(t0);
        timer
    }

    #[test]
    fn not_started() {
        let now = Instant::now();
        let timer = Timer::new(LEN);
        assert!(!timer.is_started());
        assert_eq!(timer.elapsed(now), Duration::ZERO);
        assert_eq!(timer.remaining(now), LEN);
        assert!(!timer.is_expired(now + LEN * 2));
    }

    #[test]
    fn just_started() {
        let t0 = Instant::now();
        let timer = started(t0);
        assert!(timer.is_started());
        assert_eq!(timer.elapsed(t0), Duration::ZERO);
        assert_eq!(timer.remaining(t0), LEN);
        assert!(!timer.is_expired(t0));
    }

    #[test]
    fn mid_run() {
        let t0 = Instant::now();
        let now = t0 + Duration::from_secs(10);
        let timer = started(t0);
        assert_eq!(timer.elapsed(now), Duration::from_secs(10));
        assert_eq!(timer.remaining(now), Duration::from_secs(20));
        assert!(!timer.is_expired(now));
    }

    #[test]
    fn just_before_boundary() {
        let t0 = Instant::now();
        let now = t0 + LEN - Duration::from_nanos(1);
        assert!(!started(t0).is_expired(now));
    }

    #[test]
    fn exactly_at_boundary() {
        let t0 = Instant::now();
        let now = t0 + LEN;
        let timer = started(t0);
        assert_eq!(timer.elapsed(now), LEN);
        assert_eq!(timer.remaining(now), Duration::ZERO);
        assert!(timer.is_expired(now));
    }

    #[test]
    fn past_boundary_clamps() {
        let t0 = Instant::now();
        let now = t0 + Duration::from_secs(45);
        let timer = started(t0);
        assert_eq!(timer.elapsed(now), LEN);
        assert_eq!(timer.remaining(now), Duration::ZERO);
        assert!(timer.is_expired(now));
    }

    #[test]
    fn now_before_start_saturates() {
        let t0 = Instant::now() + Duration::from_secs(5);
        let now = t0 - Duration::from_secs(3);
        let timer = started(t0);
        assert_eq!(timer.elapsed(now), Duration::ZERO);
        assert_eq!(timer.remaining(now), LEN);
        assert!(!timer.is_expired(now));
    }

    #[test]
    fn double_start_keeps_first() {
        let t0 = Instant::now();
        let mut timer = started(t0);
        timer.start(t0 + Duration::from_secs(20));
        assert_eq!(
            timer.elapsed(t0 + Duration::from_secs(25)),
            Duration::from_secs(25)
        );
    }
}
