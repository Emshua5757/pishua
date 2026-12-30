use crate::server::SharedPortal;
use std::time::Duration;
use tokio::time::{Instant, interval};

pub async fn run_clock(portal: SharedPortal) {
    let mut every_second = interval(Duration::from_secs(1));
    let mut start = Instant::now();
    loop {
        every_second.tick().await;
        let now = Instant::now();
        let passed = now - start;
        start = now;
        portal.lock().unwrap().tick(passed);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::NaiveDate;
    use std::sync::Mutex;

    use crate::{portal::Portal, settings::Settings};

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn the_clock_takes_time_away() {
        let settings = Settings {
            download_kbps: 8000,
            upload_kbps: 3000,
        };
        let portal = Arc::new(Mutex::new(Portal::new(settings)));
        portal.lock().unwrap().recognize("10.0.0.1");
        portal
            .lock()
            .unwrap()
            .add_time(
                "Mangga-1",
                Duration::from_mins(10),
                NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(),
            )
            .unwrap();
        tokio::spawn(run_clock(portal.clone()));
        tokio::time::sleep(Duration::from_millis(5500)).await;
        assert_eq!(
            portal.lock().unwrap().remaining("10.0.0.1"),
            Duration::from_secs(9 * 60 + 55)
        );
    }
}
