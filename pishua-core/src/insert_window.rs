use std::time::Duration;

pub struct InsertWindow {
    device_id: u32,
    pesos: u32,
    closes_in: Duration,
    length: Duration,
    restart_on_coin: bool,
}

impl InsertWindow {
    pub fn open(device_id: u32, length: Duration, restart_on_coin: bool) -> Self {
        Self {
            device_id,
            pesos: 0,
            closes_in: length,
            length,
            restart_on_coin,
        }
    }
    pub fn is_open(&self) -> bool {
        !self.closes_in.is_zero()
    }
    pub fn add_coin(&mut self, pesos: u32) {
        self.pesos = self.pesos.saturating_add(pesos);
        if !self.is_open() {
            return;
        }
        if self.restart_on_coin {
            self.closes_in = self.length;
        }
    }
    pub fn tick(&mut self, elapsed: Duration) {
        self.closes_in = self.closes_in.saturating_sub(elapsed);
    }
    pub fn close(&mut self) {
        self.closes_in = Duration::ZERO;
    }
    pub fn device_id(&self) -> u32 {
        self.device_id
    }
    pub fn closes_in(&self) -> Duration {
        self.closes_in
    }
    pub fn pesos(&self) -> u32 {
        self.pesos
    }
}

#[cfg(test)]
mod tests {
    use crate::rates::{Rate, RateTable};

    use super::*;

    #[test]
    fn a_new_window_is_open_and_empty() {
        let window = InsertWindow::open(1, Duration::from_secs(30), true);
        assert_eq!(window.device_id(), 1);
        assert_eq!(window.pesos(), 0);
        assert_eq!(window.closes_in, Duration::from_secs(30));
        assert!(window.is_open());
    }
    #[test]
    fn coins_add_up() {
        let mut window = InsertWindow::open(1, Duration::from_secs(30), true);
        window.add_coin(5);
        window.add_coin(10);
        window.add_coin(1);
        window.add_coin(20);
        assert_eq!(window.pesos(), 36);
    }
    #[test]
    fn a_coin_restarts_the_countdown() {
        let mut window = InsertWindow::open(1, Duration::from_secs(30), true);
        window.tick(Duration::from_secs(20));
        assert_eq!(window.closes_in(), Duration::from_secs(10));
        window.add_coin(5);
        assert_eq!(window.closes_in(), Duration::from_secs(30));
    }
    #[test]
    fn a_coin_does_not_restart_when_turned_off() {
        let mut window = InsertWindow::open(1, Duration::from_secs(30), false);
        window.tick(Duration::from_secs(20));
        assert_eq!(window.closes_in(), Duration::from_secs(10));
        window.add_coin(5);
        assert_eq!(window.closes_in(), Duration::from_secs(10));
        assert_eq!(window.pesos(), 5);
    }
    #[test]
    fn closes_when_time_runs_out() {
        let mut window = InsertWindow::open(1, Duration::from_secs(30), true);
        window.add_coin(5);
        window.tick(Duration::from_mins(1));
        assert_eq!(window.closes_in(), Duration::ZERO);
        assert!(!window.is_open());
        assert_eq!(window.pesos(), 5);
    }
    #[test]
    fn done_closes_it_early() {
        let mut window = InsertWindow::open(1, Duration::from_secs(30), true);
        window.add_coin(5);
        window.close();
        assert_eq!(window.closes_in(), Duration::ZERO);
        assert!(!window.is_open());
        assert_eq!(window.pesos(), 5);
    }
    #[test]
    fn a_late_coin_counts_but_does_not_reopen() {
        let mut window = InsertWindow::open(1, Duration::from_secs(30), true);
        window.add_coin(5);
        window.tick(Duration::from_secs(20));
        window.add_coin(1);
        window.tick(Duration::from_mins(1));
        window.add_coin(5);
        assert_eq!(window.closes_in(), Duration::ZERO);
        assert!(!window.is_open());
        assert_eq!(window.pesos(), 11);
    }
    #[test]
    fn coins_in_one_window_get_the_best_rate() {
        let mut window = InsertWindow::open(1, Duration::from_secs(30), true);
        let rates = RateTable::new(vec![
            Rate {
                pesos: 1,
                time: Duration::from_mins(10),
            },
            Rate {
                pesos: 5,
                time: Duration::from_mins(50),
            },
            Rate {
                pesos: 10,
                time: Duration::from_mins(150),
            },
            Rate {
                pesos: 15,
                time: Duration::from_mins(240),
            },
        ]);

        for _ in 0..20 {
            window.add_coin(1);
        }
        assert_eq!(rates.best_time(window.pesos()), Duration::from_mins(300));
    }
}
