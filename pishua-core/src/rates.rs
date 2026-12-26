use std::time::Duration;

pub struct Rate {
    pub pesos: u32,
    pub time: Duration,
}

pub struct RateTable {
    rates: Vec<Rate>,
}
#[derive(PartialEq, Eq, Debug)]
pub struct Deal {
    pub extra_pesos: u32,
    pub extra_time: Duration,
}

impl RateTable {
    pub fn new(rates: Vec<Rate>) -> Self {
        Self { rates }
    }
    pub fn better_deal(&self, pesos: u32, max_extra: u32) -> Option<Deal> {
        let cache = self.build_cache(pesos + max_extra);
        for extra in 1..=max_extra as usize {
            if cache[pesos as usize + extra] > cache[pesos as usize] + cache[extra] {
                return Some(Deal {
                    extra_pesos: extra as u32,
                    extra_time: cache[pesos as usize + extra] - cache[pesos as usize],
                });
            }
        }
        None
    }
    pub fn best_time(&self, pesos: u32) -> Duration {
        self.build_cache(pesos)[pesos as usize]
    }

    fn build_cache(&self, pesos: u32) -> Vec<Duration> {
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
        cache
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rates_with(entries: &[(u32, Duration)]) -> RateTable {
        let mut rates = Vec::new();
        for &(pesos, time) in entries {
            rates.push(Rate { pesos, time });
        }
        RateTable::new(rates)
    }

    fn sample_rates() -> RateTable {
        rates_with(&[
            (1, Duration::from_mins(10)),
            (5, Duration::from_hours(1)),
            (10, Duration::from_hours(2)),
            (20, Duration::from_hours(5)),
        ])
    }

    #[test]
    fn check_best_time() {
        let rates = rates_with(&[
            (1, Duration::from_secs(5)),
            (5, Duration::from_secs(30)),
            (10, Duration::from_secs(65)),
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
        let rates = rates_with(&[
            (1, Duration::from_mins(10)),
            (5, Duration::from_mins(50)),
            (10, Duration::from_mins(150)),
            (15, Duration::from_mins(240)),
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
        let rates = rates_with(&[(5, Duration::from_hours(1))]);

        assert_eq!(rates.best_time(7), Duration::from_hours(1));
    }

    #[test]
    fn zero_peso_rate_is_ignored() {
        let rates = rates_with(&[(0, Duration::from_mins(10)), (5, Duration::from_hours(1))]);

        assert_eq!(rates.best_time(5), Duration::from_hours(1));
        assert_eq!(rates.best_time(3), Duration::ZERO);
    }

    #[test]
    fn zero_pesos_gives_no_time() {
        let rates = sample_rates();

        assert_eq!(rates.best_time(0), Duration::ZERO);
    }

    #[test]
    fn five_more_pesos_give_two_extra_hours() {
        let rates = sample_rates();
        assert_eq!(
            rates.better_deal(15, 10),
            Some(Deal {
                extra_pesos: 5,
                extra_time: Duration::from_hours(2)
            })
        )
    }

    #[test]
    fn no_deal_when_more_pesos_give_the_usual_time() {
        let rates = sample_rates();
        assert_eq!(rates.better_deal(0, 10), None);
        assert_eq!(rates.better_deal(5, 10), None);
    }
    #[test]
    fn a_deal_above_the_limit_is_not_shown() {
        let rates = sample_rates();
        assert_eq!(rates.better_deal(10, 9), None);
        assert_eq!(
            rates.better_deal(10, 10),
            Some(Deal {
                extra_pesos: 10,
                extra_time: Duration::from_hours(3)
            })
        )
    }
    #[test]
    fn leftover_pesos_can_be_completed() {
        let rates = rates_with(&[(5, Duration::from_hours(1))]);
        assert_eq!(
            rates.better_deal(3, 10),
            Some(Deal {
                extra_pesos: 2,
                extra_time: Duration::from_hours(1)
            })
        )
    }
}
