use std::{collections::HashSet, time::Duration};

#[derive(Default)]
pub struct TimeEngine {
    remaining: Duration,
    pause_reasons: HashSet<PauseReason>,
}

impl TimeEngine {
    pub fn new() -> Self {
        Self {
            remaining: Duration::ZERO,
            pause_reasons: HashSet::new(),
        }
    }
    pub fn with_remaining(remaining: Duration) -> Self {
        Self {
            remaining,
            pause_reasons: HashSet::new(),
        }
    }
    pub fn add(&mut self, amount: Duration) {
        self.remaining = self.remaining.saturating_add(amount);
    }
    pub fn tick(&mut self, elapsed: Duration) {
        if !self.is_paused() {
            self.remaining = self.remaining.saturating_sub(elapsed);
        }
    }
    pub fn clear(&mut self) {
        self.remaining = Duration::ZERO;
    }
    pub fn pause(&mut self, pause_reason: PauseReason) {
        self.pause_reasons.insert(pause_reason);
    }
    pub fn resume(&mut self, pause_reason: PauseReason) {
        self.pause_reasons.remove(&pause_reason);
    }
    pub fn remaining(&self) -> Duration {
        self.remaining
    }
    pub fn is_paused(&self) -> bool {
        !self.pause_reasons.is_empty()
    }
    pub fn is_paused_for(&self, pause_reason: PauseReason) -> bool {
        self.pause_reasons.contains(&pause_reason)
    }
    pub fn is_finished(&self) -> bool {
        self.remaining == Duration::ZERO
    }
}

#[derive(Copy, Debug, Clone, PartialEq, Eq, Hash)]
pub enum PauseReason {
    Customer,
    Away,
    InternetDown,
    ApDown,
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
        time_engine.pause(PauseReason::Customer);
        time_engine.tick(Duration::from_secs(7));
        assert_eq!(time_engine.remaining(), Duration::from_secs(10));
        assert!(time_engine.is_paused());
    }

    #[test]
    fn resume_counts_again() {
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.pause(PauseReason::Customer);
        time_engine.resume(PauseReason::Customer);
        time_engine.tick(Duration::from_secs(7));
        assert_eq!(time_engine.remaining(), Duration::from_secs(3));
        assert!(!time_engine.is_paused());
    }

    #[test]
    fn add_while_paused_stays_paused() {
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.pause(PauseReason::Customer);
        time_engine.add(Duration::from_secs(5));
        assert_eq!(time_engine.remaining(), Duration::from_secs(15));
        assert!(time_engine.is_paused());
    }

    #[test]
    fn ending_one_reason_keeps_the_other() {
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.pause(PauseReason::Customer);
        time_engine.pause(PauseReason::Away);
        time_engine.resume(PauseReason::Away);
        time_engine.tick(Duration::from_secs(3));
        assert_eq!(time_engine.remaining(), Duration::from_secs(10));
    }
    #[test]
    fn counts_again_when_all_reasons_end() {
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.pause(PauseReason::Customer);
        time_engine.pause(PauseReason::Away);
        time_engine.resume(PauseReason::Away);
        time_engine.resume(PauseReason::Customer);
        time_engine.tick(Duration::from_secs(3));
        assert_eq!(time_engine.remaining(), Duration::from_secs(7));
    }
    #[test]
    fn same_reason_twice_ends_once() {
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.pause(PauseReason::Customer);
        time_engine.pause(PauseReason::Customer);
        time_engine.resume(PauseReason::Customer);
        time_engine.tick(Duration::from_secs(3));
        assert_eq!(time_engine.remaining(), Duration::from_secs(7));
    }
    #[test]
    fn resuming_another_reason_does_nothing() {
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.pause(PauseReason::Customer);
        time_engine.resume(PauseReason::Away);
        time_engine.tick(Duration::from_secs(3));
        assert_eq!(time_engine.remaining(), Duration::from_secs(10));
    }
    #[test]
    fn every_reason_stops_the_clock() {
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.pause(PauseReason::ApDown);
        time_engine.tick(Duration::from_secs(3));
        assert_eq!(time_engine.remaining(), Duration::from_secs(10));
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.pause(PauseReason::Away);
        time_engine.tick(Duration::from_secs(3));
        assert_eq!(time_engine.remaining(), Duration::from_secs(10));
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.pause(PauseReason::Customer);
        time_engine.tick(Duration::from_secs(3));
        assert_eq!(time_engine.remaining(), Duration::from_secs(10));
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.pause(PauseReason::InternetDown);
        time_engine.tick(Duration::from_secs(3));
        assert_eq!(time_engine.remaining(), Duration::from_secs(10));
    }
    #[test]
    fn knows_why_it_is_paused() {
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        assert!(!time_engine.is_paused_for(PauseReason::ApDown));
        assert!(!time_engine.is_paused_for(PauseReason::Away));
        assert!(!time_engine.is_paused_for(PauseReason::Customer));
        assert!(!time_engine.is_paused_for(PauseReason::InternetDown));
        time_engine.pause(PauseReason::Customer);
        assert!(!time_engine.is_paused_for(PauseReason::ApDown));
        assert!(!time_engine.is_paused_for(PauseReason::Away));
        assert!(time_engine.is_paused_for(PauseReason::Customer));
        assert!(!time_engine.is_paused_for(PauseReason::InternetDown));
    }
    #[test]
    fn clear_empties_the_time_but_keeps_the_pause() {
        let mut time_engine = TimeEngine::with_remaining(Duration::from_secs(10));
        time_engine.pause(PauseReason::InternetDown);
        assert!(time_engine.is_paused_for(PauseReason::InternetDown));
        time_engine.clear();
        assert!(time_engine.is_paused());
        assert!(time_engine.is_finished());
    }
}
