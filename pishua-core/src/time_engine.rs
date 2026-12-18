use std::time::Duration;

#[derive(Default)]
pub struct TimeEngine {
    remaining: Duration,
    paused: bool,
}

impl TimeEngine {
    pub fn new() -> Self {
        Self {
            remaining: Duration::ZERO,
            paused: false,
        }
    }
    pub fn with_remaining(remaining: Duration) -> Self {
        Self {
            remaining,
            paused: false,
        }
    }
    pub fn add(&mut self, amount: Duration) {
        self.remaining = self.remaining.saturating_add(amount);
    }
    pub fn tick(&mut self, elapsed: Duration) {
        if !self.paused {
            self.remaining = self.remaining.saturating_sub(elapsed);
        }
    }
    pub fn pause(&mut self) {
        self.paused = true;
    }
    pub fn resume(&mut self) {
        self.paused = false;
    }
    pub fn remaining(&self) -> Duration {
        self.remaining
    }
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn is_finished(&self) -> bool {
        self.remaining == Duration::from_secs(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_lowers_remaining() {
        let mut time_engine = TimeEngine::new();
        time_engine.add(Duration::from_secs(10));
        time_engine.tick(Duration::from_secs(7));
        assert_eq!(time_engine.remaining(), Duration::from_secs(3));
        assert!(!time_engine.is_paused());
        assert!(!time_engine.is_finished());
    }

    #[test]
    fn tick_stops_at_zero() {
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.tick(Duration::from_secs(15));
        assert!(time_engine.remaining().is_zero());
        assert!(!time_engine.is_paused());
        assert!(time_engine.is_finished());
    }

    #[test]
    fn tick_while_paused_changes_nothing() {
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.pause();
        time_engine.tick(Duration::from_secs(7));
        assert_eq!(time_engine.remaining(), Duration::from_secs(10));
        assert!(time_engine.is_paused());
    }

    #[test]
    fn resume_counts_again() {
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.pause();
        time_engine.resume();
        time_engine.tick(Duration::from_secs(7));
        assert_eq!(time_engine.remaining(), Duration::from_secs(3));
        assert!(!time_engine.is_paused());
    }

    #[test]
    fn add_while_paused_stays_paused() {
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.pause();
        time_engine.add(Duration::from_secs(5));
        assert_eq!(time_engine.remaining(), Duration::from_secs(15));
        assert!(time_engine.is_paused());
    }
}
