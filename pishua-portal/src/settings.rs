use std::time::Duration;

use ipnet::IpNet;
use pishua_core::rates::Rate;

pub struct Settings {
    pub download_kbps: u32,
    pub upload_kbps: u32,
    pub days_to_use: u64,
    pub rates: Vec<Rate>,
    pub cashier_network: IpNet,
    pub pause_after: Duration,
}

#[cfg(test)]
pub(crate) fn test_settings() -> Settings {
    Settings {
        download_kbps: 5000,
        upload_kbps: 1500,
        days_to_use: 30,
        cashier_network: "127.0.0.0/8".parse().unwrap(),
        pause_after: Duration::from_mins(10),
        rates: vec![
            Rate {
                pesos: 1,
                time: Duration::from_mins(10),
            },
            Rate {
                pesos: 5,
                time: Duration::from_hours(1),
            },
            Rate {
                pesos: 10,
                time: Duration::from_hours(2),
            },
            Rate {
                pesos: 20,
                time: Duration::from_hours(5),
            },
        ],
    }
}
