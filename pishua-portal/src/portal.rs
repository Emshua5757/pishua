use std::{collections::HashMap, net::IpAddr, time::Duration};

use chrono::{Days, NaiveDate};
use pishua_core::{
    rates::Rate,
    registry::{DeviceRegistry, RegistryError},
    session::Session,
};

use crate::cashier_lock::CashierLock;
use crate::settings::Settings;

const FRUITS: &[&str] = &[
    "Mangga",
    "Saging",
    "Lubi",
    "Kalamansi",
    "Pinya",
    "Mansanas",
    "Ubas",
    "Lansones",
];
pub struct Portal {
    devices: DeviceRegistry,
    last_number: u32,
    sessions: HashMap<u32, Session>,
    settings: Settings,
    recent: Vec<String>,
    pub cashier_lock: CashierLock,
}

impl Portal {
    fn short_name(number: u32) -> String {
        let fruit = FRUITS[(number - 1) as usize % FRUITS.len()];
        format!("{fruit}-{number}")
    }

    pub fn new(settings: Settings, cashier_lock: CashierLock) -> Self {
        Self {
            devices: DeviceRegistry::new(),
            last_number: 0,
            sessions: HashMap::new(),
            settings,
            recent: Vec::new(),
            cashier_lock,
        }
    }

    pub fn recognize(&mut self, mac: &str) -> String {
        self.recent.retain(|other| other != mac);
        self.recent.push(mac.to_string());

        if let Some(device) = self.devices.find_by_mac(mac) {
            return device.short_name.clone();
        }
        loop {
            self.last_number += 1;
            let name = Self::short_name(self.last_number);
            if self.devices.register(mac, &name).is_ok() {
                return name;
            }
        }
    }

    pub fn remaining(&self, mac: &str) -> Duration {
        if let Some(device) = self.devices.find_by_mac(mac)
            && let Some(session) = self.sessions.get(&device.id)
        {
            return session.remaining();
        }
        Duration::ZERO
    }

    pub fn add_time(
        &mut self,
        short_name: &str,
        amount: Duration,
        expires_on: NaiveDate,
    ) -> Result<(), RegistryError> {
        let Some(device) = self.devices.find_by_short_name(short_name) else {
            return Err(RegistryError::UnknownDevice);
        };
        if let Some(session) = self.sessions.get_mut(&device.id) {
            session.add_time(amount, expires_on);
            return Ok(());
        }
        self.sessions.insert(
            device.id,
            Session::new(
                device.id,
                device.id,
                amount,
                self.settings.download_kbps,
                self.settings.upload_kbps,
                expires_on,
            ),
        );
        Ok(())
    }

    pub fn tick(&mut self, elapsed: Duration) {
        self.cashier_lock.tick(elapsed);
        for session in self.sessions.values_mut() {
            session.tick(elapsed);
        }
    }

    pub fn device(&self, short_name: &str) -> Option<DeviceTime> {
        let device = self.devices.find_by_short_name(short_name)?;
        Some(DeviceTime {
            short_name: short_name.to_string(),
            remaining: self.remaining(&device.mac),
        })
    }

    pub fn recent_devices(&self) -> Vec<DeviceTime> {
        let mut list = Vec::new();
        for mac in self.recent.iter().rev() {
            if let Some(device) = self.devices.find_by_mac(mac) {
                let remaining = match self.sessions.get(&device.id) {
                    Some(session) => session.remaining(),
                    None => Duration::ZERO,
                };
                list.push(DeviceTime {
                    short_name: device.short_name.clone(),
                    remaining,
                })
            };
        }
        list
    }

    pub fn rates(&self) -> &[Rate] {
        &self.settings.rates
    }

    pub fn is_cashier_address(&self, ip: IpAddr) -> bool {
        self.settings.cashier_network.contains(&ip)
    }

    pub fn sell(
        &mut self,
        short_name: &str,
        pesos: u32,
        today: NaiveDate,
    ) -> Result<(), SellError> {
        let Some(rate) = self.settings.rates.iter().find(|r| r.pesos == pesos) else {
            return Err(SellError::NoSuchPrice);
        };
        let time = rate.time;
        let last_day = today + Days::new(self.settings.days_to_use);
        if self.add_time(short_name, time, last_day).is_err() {
            return Err(SellError::UnknownDevice);
        }
        Ok(())
    }
}

pub struct DeviceTime {
    pub short_name: String,
    pub remaining: Duration,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SellError {
    NoSuchPrice,
    UnknownDevice,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_portal() -> Portal {
        Portal::new(
            crate::settings::test_settings(),
            crate::cashier_lock::test_lock(),
        )
    }

    #[test]
    fn a_new_phone_gets_the_next_name() {
        let mut portal = test_portal();
        assert_eq!(portal.recognize("10.0.0.1"), "Mangga-1");
        assert_eq!(portal.recognize("10.0.0.2"), "Saging-2");
    }

    #[test]
    fn a_phone_keeps_its_name() {
        let mut portal = test_portal();
        assert_eq!(portal.recognize("10.0.0.1"), "Mangga-1");
        assert_eq!(portal.recognize("10.0.0.2"), "Saging-2");
        assert_eq!(portal.recognize("10.0.0.1"), "Mangga-1");
        assert_eq!(portal.recognize("10.0.0.3"), "Lubi-3");
    }

    #[test]
    fn the_fruits_start_over_but_the_numbers_do_not() {
        assert_eq!(Portal::short_name(8), "Lansones-8");
        assert_eq!(Portal::short_name(9), "Mangga-9");
    }

    #[test]
    fn a_taken_name_is_skipped() {
        let mut portal = test_portal();
        portal.devices.register("10.0.0.99", "Mangga-1").unwrap();
        assert_eq!(portal.recognize("10.0.0.1"), "Saging-2");
    }

    #[test]
    fn a_phone_starts_with_no_time() {
        let mut portal = test_portal();
        assert_eq!(portal.remaining("10.0.0.1"), Duration::ZERO);
        portal.recognize("10.0.0.1");
        assert_eq!(portal.remaining("10.0.0.1"), Duration::ZERO);
    }

    #[test]
    fn added_time_goes_to_that_phone_only() {
        let mut portal = test_portal();
        portal.recognize("10.0.0.1");
        assert_eq!(portal.remaining("10.0.0.1"), Duration::ZERO);
        portal.recognize("10.0.0.2");
        assert_eq!(portal.remaining("10.0.0.2"), Duration::ZERO);
        portal
            .add_time(
                "Saging-2",
                Duration::from_mins(10),
                NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(),
            )
            .unwrap();
        assert_eq!(portal.remaining("10.0.0.1"), Duration::ZERO);
        assert_eq!(portal.remaining("10.0.0.2"), Duration::from_mins(10));
        portal
            .add_time(
                "Saging-2",
                Duration::from_mins(5),
                NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(),
            )
            .unwrap();
        assert_eq!(portal.remaining("10.0.0.1"), Duration::ZERO);
        assert_eq!(portal.remaining("10.0.0.2"), Duration::from_mins(15));
    }

    #[test]
    fn an_unknown_name_is_an_error() {
        let mut portal = test_portal();
        assert_eq!(
            portal.add_time(
                "Ubas-99",
                Duration::from_mins(10),
                NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(),
            ),
            Err(RegistryError::UnknownDevice)
        );
        assert!(portal.sessions.is_empty());
    }

    #[test]
    fn a_session_gets_the_speeds_from_the_settings() {
        let mut portal = test_portal();
        portal.recognize("10.0.0.1");
        assert_eq!(portal.remaining("10.0.0.1"), Duration::ZERO);
        portal
            .add_time(
                "Mangga-1",
                Duration::from_mins(10),
                NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(),
            )
            .unwrap();
        assert_eq!(portal.remaining("10.0.0.1"), Duration::from_mins(10));
        let device = portal.devices.find_by_mac("10.0.0.1").unwrap();
        assert_eq!(
            portal.sessions.get(&device.id).unwrap().download_kbps(),
            5000
        );
        assert_eq!(portal.sessions.get(&device.id).unwrap().upload_kbps(), 1500);
    }

    #[test]
    fn a_tick_takes_time_from_everyone() {
        let mut portal = test_portal();
        portal.recognize("10.0.0.1");
        portal.recognize("10.0.0.2");
        assert_eq!(portal.remaining("10.0.0.1"), Duration::ZERO);
        assert_eq!(portal.remaining("10.0.0.2"), Duration::ZERO);
        portal
            .add_time(
                "Mangga-1",
                Duration::from_mins(10),
                NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(),
            )
            .unwrap();
        portal
            .add_time(
                "Saging-2",
                Duration::from_mins(5),
                NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(),
            )
            .unwrap();
        assert_eq!(portal.remaining("10.0.0.1"), Duration::from_mins(10));
        assert_eq!(portal.remaining("10.0.0.2"), Duration::from_mins(5));
        portal.tick(Duration::from_mins(4));
        assert_eq!(portal.remaining("10.0.0.1"), Duration::from_mins(6));
        assert_eq!(portal.remaining("10.0.0.2"), Duration::from_mins(1));
        portal.tick(Duration::from_mins(4));
        assert_eq!(portal.remaining("10.0.0.1"), Duration::from_mins(2));
        assert_eq!(portal.remaining("10.0.0.2"), Duration::ZERO);
        portal.tick(Duration::from_mins(4));
        assert_eq!(portal.remaining("10.0.0.1"), Duration::ZERO);
        assert_eq!(portal.remaining("10.0.0.2"), Duration::ZERO);
    }

    fn names(portal: &Portal) -> Vec<String> {
        let mut out = Vec::new();
        for device in portal.recent_devices() {
            out.push(device.short_name);
        }
        out
    }

    #[test]
    fn the_last_visitor_is_first() {
        let mut portal = test_portal();
        assert!(portal.recent_devices().is_empty());
        portal.recognize("10.0.0.1");
        portal.recognize("10.0.0.2");
        portal.recognize("10.0.0.3");
        assert_eq!(names(&portal), ["Lubi-3", "Saging-2", "Mangga-1"]);
        portal.recognize("10.0.0.1");
        assert_eq!(names(&portal), ["Mangga-1", "Lubi-3", "Saging-2"]);
    }

    #[test]
    fn a_sale_adds_the_time_of_that_price() {
        let mut portal = test_portal();
        portal.recognize("10.0.0.1");
        portal.recognize("10.0.0.2");
        let today = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        portal.sell("Mangga-1", 5, today).unwrap();
        assert_eq!(portal.remaining("10.0.0.1"), Duration::from_hours(1));
        portal.sell("Mangga-1", 20, today).unwrap();
        assert_eq!(portal.remaining("10.0.0.1"), Duration::from_hours(6));
        assert_eq!(portal.remaining("10.0.0.2"), Duration::ZERO);
    }

    #[test]
    fn sold_time_expires_after_30_days() {
        let mut portal = test_portal();
        portal.recognize("10.0.0.1");
        let today = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        portal.sell("Mangga-1", 5, today).unwrap();
        let id = portal.devices.find_by_mac("10.0.0.1").unwrap().id;
        assert_eq!(
            portal.sessions[&id].expires_on(),
            NaiveDate::from_ymd_opt(2027, 1, 30).unwrap()
        );
    }

    #[test]
    fn a_wrong_sale_adds_nothing() {
        let mut portal = test_portal();
        portal.recognize("10.0.0.1");
        let today = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        for pesos in [0, 3, 4_000_000_000] {
            assert_eq!(
                portal.sell("Mangga-1", pesos, today),
                Err(SellError::NoSuchPrice)
            );
        }
        assert_eq!(
            portal.sell("Ubas-99", 5, today),
            Err(SellError::UnknownDevice)
        );
        assert!(portal.sessions.is_empty());
    }
}
