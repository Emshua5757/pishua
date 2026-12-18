use std::time::Duration;

pub struct Rate {
    pub pesos: u32,
    pub time: Duration,
}

pub struct RateTable {
    rates: Vec<Rate>,
}

impl RateTable {
    pub fn new(rates: Vec<Rate>) -> Self {
        Self { rates }
    }
    pub fn best_time(&self, pesos: u32) -> Duration {
        let pesos = pesos as usize;
        let mut cache = vec![Duration::ZERO; pesos + 1];
        for i in 1..=pesos {
            for rate in &self.rates {
                let cost = rate.pesos as usize;
                if cost <= i && cost > 0 {
                    cache[i] = cache[i].max(rate.time.saturating_add(cache[i - cost]));
                }
            }
        }
        cache[pesos]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_best_time() {
        let rates = RateTable::new(vec![
            Rate {
                pesos: 1,
                time: Duration::from_secs(5),
            },
            Rate {
                pesos: 5,
                time: Duration::from_secs(30),
            },
            Rate {
                pesos: 10,
                time: Duration::from_secs(65),
            },
        ]);

        assert_eq!(rates.best_time(1), Duration::from_secs(5));
        assert_eq!(rates.best_time(2), Duration::from_secs(10));
        assert_eq!(rates.best_time(5), Duration::from_secs(30));
        assert_eq!(rates.best_time(6), Duration::from_secs(35));
        assert_eq!(rates.best_time(10), Duration::from_secs(65));
        assert_eq!(rates.best_time(11), Duration::from_secs(70));
        assert_eq!(rates.best_time(16), Duration::from_secs(100));
    }

    #[test]
    fn biggest_first_is_not_always_best() {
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

        assert_eq!(rates.best_time(1), Duration::from_mins(10));
        assert_eq!(rates.best_time(2), Duration::from_mins(20));
        assert_eq!(rates.best_time(5), Duration::from_mins(50));
        assert_eq!(rates.best_time(6), Duration::from_mins(60));
        assert_eq!(rates.best_time(10), Duration::from_mins(150));
        assert_eq!(rates.best_time(11), Duration::from_mins(160));
        assert_eq!(rates.best_time(16), Duration::from_mins(250));
        assert_eq!(rates.best_time(20), Duration::from_mins(300));
        assert_eq!(rates.best_time(21), Duration::from_mins(310));
        assert_eq!(rates.best_time(25), Duration::from_mins(390));
        assert_eq!(rates.best_time(26), Duration::from_mins(400));
        assert_eq!(rates.best_time(30), Duration::from_mins(480));
        assert_eq!(rates.best_time(31), Duration::from_mins(490));
    }

    #[test]
    fn leftover_pesos_give_no_time() {
        let rates = RateTable::new(vec![Rate {
            pesos: 5,
            time: Duration::from_hours(1),
        }]);

        assert_eq!(rates.best_time(7), Duration::from_hours(1));
    }

    #[test]
    fn zero_peso_rate_is_ignored() {
        let rates = RateTable::new(vec![
            Rate {
                pesos: 0,
                time: Duration::from_mins(10),
            },
            Rate {
                pesos: 5,
                time: Duration::from_hours(1),
            },
        ]);

        assert_eq!(rates.best_time(5), Duration::from_hours(1));
        assert_eq!(rates.best_time(3), Duration::ZERO);
    }
    #[test]
    fn zero_pesos_gives_no_time() {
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

        assert_eq!(rates.best_time(0), Duration::ZERO);
    }
}
