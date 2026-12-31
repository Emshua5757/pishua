use chrono::NaiveDate;

use crate::time_engine::{PauseReason, TimeEngine};
use std::time::Duration;

pub struct Session {
    id: u32,
    device_id: u32,
    time: TimeEngine,
    download_kbps: u32,
    upload_kbps: u32,
    expires_on: NaiveDate,
}

impl Session {
    pub fn new(
        id: u32,
        device_id: u32,
        paid_time: Duration,
        download_kbps: u32,
        upload_kbps: u32,
        expires_on: NaiveDate,
    ) -> Self {
        Self {
            id,
            device_id,
            time: TimeEngine::with_remaining(paid_time),
            download_kbps,
            upload_kbps,
            expires_on,
        }
    }

    pub fn remaining(&self) -> Duration {
        self.time.remaining()
    }
    pub fn id(&self) -> u32 {
        self.id
    }
    pub fn device_id(&self) -> u32 {
        self.device_id
    }
    pub fn download_kbps(&self) -> u32 {
        self.download_kbps
    }
    pub fn upload_kbps(&self) -> u32 {
        self.upload_kbps
    }
    pub fn expires_on(&self) -> NaiveDate {
        self.expires_on
    }
    pub fn is_active(&self) -> bool {
        !self.time.is_finished() && !self.time.is_paused()
    }

    pub fn add_time(&mut self, amount: Duration, expires_on: NaiveDate) {
        self.time.add(amount);
        self.expires_on = expires_on.max(self.expires_on);
    }
    pub fn tick(&mut self, elapsed: Duration) {
        self.time.tick(elapsed);
    }
    pub fn change_device(&mut self, device_id: u32) {
        self.device_id = device_id;
    }
    pub fn pause(&mut self, pause_reason: PauseReason) {
        self.time.pause(pause_reason);
    }
    pub fn resume(&mut self, pause_reason: PauseReason) {
        self.time.resume(pause_reason);
    }
    pub fn is_paused_for(&self, pause_reason: PauseReason) -> bool {
        self.time.is_paused_for(pause_reason)
    }
    pub fn set_speed(&mut self, download_kbps: u32, upload_kbps: u32) {
        self.download_kbps = download_kbps;
        self.upload_kbps = upload_kbps;
    }

    pub fn expire(&mut self, today: NaiveDate) {
        if today > self.expires_on {
            self.time.clear();
        }
    }
}
#[cfg(test)]
mod tests {

    use super::*;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    fn sample_session() -> Session {
        Session::new(7, 3, Duration::from_hours(1), 5000, 2000, date(2027, 1, 31))
    }

    #[test]
    fn a_new_session_remembers_everything() {
        let session = sample_session();
        assert_eq!(session.id(), 7);
        assert_eq!(session.device_id(), 3);
        assert_eq!(session.remaining(), Duration::from_hours(1));
        assert_eq!(session.download_kbps(), 5000);
        assert_eq!(session.upload_kbps(), 2000);
        assert_eq!(session.expires_on(), date(2027, 1, 31));
        assert!(session.is_active());
    }

    #[test]
    fn paying_again_adds_to_what_is_left() {
        let mut session = sample_session();
        session.tick(Duration::from_mins(40));
        assert_eq!(session.remaining(), Duration::from_mins(20));
        assert!(session.is_active());
        session.add_time(Duration::from_hours(2), date(2027, 1, 31));
        assert_eq!(session.remaining(), Duration::from_mins(140));
        assert!(session.is_active());
    }

    #[test]
    fn paying_after_zero_continues_the_session() {
        let mut session = Session::new(
            1,
            1,
            Duration::from_mins(30),
            10000,
            5000,
            date(2027, 1, 31),
        );
        session.tick(Duration::from_mins(45));
        assert!(!session.is_active());
        session.add_time(Duration::from_hours(3), date(2027, 1, 31));
        assert!(session.is_active());
        assert_eq!(session.remaining(), Duration::from_hours(3));
    }

    #[test]
    fn pausing_keeps_time() {
        let mut session = sample_session();
        session.pause(PauseReason::Away);
        assert!(!session.is_active());
        session.tick(Duration::from_mins(40));
        assert_eq!(session.remaining(), Duration::from_hours(1));
        session.resume(PauseReason::Away);
        session.tick(Duration::from_mins(20));
        assert_eq!(session.remaining(), Duration::from_mins(40));
    }

    #[test]
    fn resuming_during_an_outage_still_waits() {
        let mut session = sample_session();
        session.pause(PauseReason::Away);
        session.tick(Duration::from_mins(40));
        assert_eq!(session.remaining(), Duration::from_hours(1));
        session.pause(PauseReason::InternetDown);
        session.tick(Duration::from_mins(40));
        assert_eq!(session.remaining(), Duration::from_hours(1));
        session.resume(PauseReason::Away);
        session.tick(Duration::from_mins(40));
        assert_eq!(session.remaining(), Duration::from_hours(1));
        session.resume(PauseReason::InternetDown);
        session.tick(Duration::from_mins(20));
        assert_eq!(session.remaining(), Duration::from_mins(40));
    }

    #[test]
    fn a_new_phone_changes_only_the_device() {
        let mut session = sample_session();
        assert_eq!(session.id(), 7);
        assert_eq!(session.device_id(), 3);
        assert_eq!(session.remaining(), Duration::from_hours(1));
        assert_eq!(session.download_kbps(), 5000);
        assert_eq!(session.upload_kbps(), 2000);
        assert!(session.is_active());
        session.change_device(9);
        assert_eq!(session.id(), 7);
        assert_eq!(session.device_id(), 9);
        assert_eq!(session.remaining(), Duration::from_hours(1));
        assert_eq!(session.download_kbps(), 5000);
        assert_eq!(session.upload_kbps(), 2000);
        assert!(session.is_active());
    }

    #[test]
    fn a_new_speed_changes_both_ways() {
        let mut session = sample_session();
        assert_eq!(session.id(), 7);
        assert_eq!(session.device_id(), 3);
        assert_eq!(session.remaining(), Duration::from_hours(1));
        assert_eq!(session.download_kbps(), 5000);
        assert_eq!(session.upload_kbps(), 2000);
        assert!(session.is_active());
        session.set_speed(10000, 4000);
        assert_eq!(session.id(), 7);
        assert_eq!(session.device_id(), 3);
        assert_eq!(session.remaining(), Duration::from_hours(1));
        assert_eq!(session.download_kbps(), 10000);
        assert_eq!(session.upload_kbps(), 4000);
        assert!(session.is_active());
    }

    #[test]
    fn paying_again_moves_the_date() {
        let mut session = sample_session();
        assert!(session.is_active());
        session.add_time(Duration::from_hours(2), date(2027, 2, 20));
        assert!(session.is_active());
        assert_eq!(session.remaining(), Duration::from_hours(3));
        assert_eq!(session.expires_on(), date(2027, 2, 20));
    }

    #[test]
    fn an_earlier_date_never_shortens_it() {
        let mut session = sample_session();
        assert!(session.is_active());
        session.add_time(Duration::from_hours(2), date(2026, 5, 21));
        assert!(session.is_active());
        assert_eq!(session.remaining(), Duration::from_hours(3));
        assert_eq!(session.expires_on(), date(2027, 1, 31));
    }

    #[test]
    fn time_lasts_through_the_last_day() {
        let mut session = sample_session();
        session.add_time(Duration::from_hours(1), date(2027, 3, 31));
        assert!(session.is_active());
        session.expire(date(2027, 3, 31));
        assert_eq!(session.remaining(), Duration::from_hours(2));
        session.expire(date(2027, 4, 1));
        assert_eq!(session.remaining(), Duration::ZERO);
        assert!(!session.is_active());
    }

    #[test]
    fn a_paused_session_expires_too() {
        let mut session = sample_session();
        assert!(session.is_active());
        session.pause(PauseReason::Away);
        assert!(!session.is_active());
        assert_eq!(session.remaining(), Duration::from_hours(1));
        session.expire(date(2027, 2, 1));
        assert!(!session.is_active());
        assert!(session.time.is_finished());
        session.add_time(Duration::from_hours(2), date(2027, 3, 31));
        assert!(!session.is_active());
        session.resume(PauseReason::Away);
        assert!(session.is_active());
        assert_eq!(session.remaining(), Duration::from_hours(2));
    }

    #[test]
    fn paying_after_expiry_gives_only_the_new_time() {
        let mut session = sample_session();
        session.expire(date(2027, 2, 3));
        assert!(!session.is_active());
        assert!(session.time.is_finished());
        session.add_time(Duration::from_hours(3), date(2027, 3, 3));
        session.expire(date(2027, 2, 3));
        assert!(session.is_active());
        assert!(!session.time.is_finished());
        assert_eq!(session.remaining(), Duration::from_hours(3));
        assert_eq!(session.expires_on(), date(2027, 3, 3));
    }
}
