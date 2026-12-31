use std::{
    collections::{HashMap, HashSet},
    net::IpAddr,
    time::Duration,
};

use chrono::{Days, NaiveDate};
use pishua_core::{
    rates::Rate,
    registry::{DeviceRegistry, RegistryError},
    session::Session,
    time_engine::PauseReason,
};

use crate::cashier_lock::CashierLock;
use crate::omada::{Arrival, Online, Pass};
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
    macs: HashMap<String, String>,
    arrivals: HashMap<String, Arrival>,
    away: HashMap<u32, Duration>,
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
            macs: HashMap::new(),
            arrivals: HashMap::new(),
            away: HashMap::new(),
            cashier_lock,
        }
    }

    pub fn arrive(&mut self, ip: &str, mut arrival: Arrival) {
        let mac = arrival.client_mac.to_ascii_uppercase();
        arrival.client_mac = mac.clone();
        self.macs.insert(ip.to_string(), mac.clone());
        self.arrivals.insert(mac, arrival);
    }

    pub fn mac_of(&self, ip: &str) -> String {
        self.macs.get(ip).cloned().unwrap_or_else(|| ip.to_string())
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

    pub fn pause(&mut self, mac: &str) {
        if let Some(device) = self.devices.find_by_mac(mac)
            && let Some(session) = self.sessions.get_mut(&device.id)
            && !session.remaining().is_zero()
        {
            session.pause(PauseReason::Customer);
        }
    }

    pub fn resume(&mut self, mac: &str) {
        if let Some(device) = self.devices.find_by_mac(mac)
            && let Some(session) = self.sessions.get_mut(&device.id)
        {
            session.resume(PauseReason::Customer);
        }
    }

    pub fn is_paused(&self, mac: &str) -> bool {
        if let Some(device) = self.devices.find_by_mac(mac)
            && let Some(session) = self.sessions.get(&device.id)
        {
            return session.is_paused_for(PauseReason::Customer);
        }
        false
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

    pub fn door_work(&self, passes: &[Pass]) -> DoorWork {
        let mut valid_macs = HashSet::new();
        let mut close = Vec::new();

        for pass in passes {
            if !pass.valid {
                continue;
            }
            let mac = pass.mac.to_ascii_uppercase();
            let keep_open = self
                .devices
                .find_by_mac(&mac)
                .and_then(|d| self.sessions.get(&d.id))
                .is_some_and(|s| {
                    !s.remaining().is_zero() && !s.is_paused_for(PauseReason::Customer)
                });
            if keep_open {
                valid_macs.insert(mac);
            } else {
                close.push(pass.id.clone());
            }
        }

        let mut open = Vec::new();
        for (mac, arrival) in &self.arrivals {
            if valid_macs.contains(mac) {
                continue;
            }
            let active = self
                .devices
                .find_by_mac(mac)
                .and_then(|d| self.sessions.get(&d.id))
                .is_some_and(Session::is_active);
            if active {
                open.push(Opening {
                    device: arrival.clone(),
                    download_kbps: self.settings.download_kbps,
                    upload_kbps: self.settings.upload_kbps,
                });
            }
        }

        DoorWork { open, close }
    }

    pub fn note_online(&mut self, online: &[Online], passed: Duration) {
        let mut seen = HashSet::new();
        for entry in online {
            let mac = entry.mac.to_ascii_uppercase();
            if !entry.ip.is_empty() {
                self.macs.insert(entry.ip.clone(), mac.clone());
            }
            seen.insert(mac);
        }

        for mac in &self.recent {
            let Some(device) = self.devices.find_by_mac(mac) else {
                continue;
            };
            let Some(session) = self.sessions.get_mut(&device.id) else {
                continue;
            };
            if seen.contains(mac) {
                self.away.remove(&device.id);
                session.resume(PauseReason::Away);
            } else {
                let gone = self.away.entry(device.id).or_insert(Duration::ZERO);
                *gone = gone.saturating_add(passed);
                if *gone >= self.settings.pause_after {
                    session.pause(PauseReason::Away);
                }
            }
        }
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

pub struct Opening {
    pub device: Arrival,
    pub download_kbps: u32,
    pub upload_kbps: u32,
}

pub struct DoorWork {
    pub open: Vec<Opening>,
    pub close: Vec<String>,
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

    #[test]
    fn a_device_is_known_by_its_mac() {
        let mut portal = test_portal();
        let arrival = |mac: &str, ip: &str| Arrival {
            client_mac: mac.to_string(),
            client_ip: ip.to_string(),
            ap_mac: "AA-00-00-00-00-01".to_string(),
            ssid_name: "Test Wi-Fi".to_string(),
            radio_id: "0".to_string(),
        };

        portal.arrive("10.0.0.1", arrival("aa-bb-cc-dd-ee-01", "10.0.0.1"));
        assert_eq!(portal.mac_of("10.0.0.1"), "AA-BB-CC-DD-EE-01");

        portal.arrive("10.0.0.7", arrival("aa-bb-cc-dd-ee-01", "10.0.0.7"));
        assert_eq!(portal.mac_of("10.0.0.7"), "AA-BB-CC-DD-EE-01");

        portal.note_online(
            &[Online {
                mac: "aa-bb-cc-dd-ee-01".to_string(),
                ip: "10.0.0.8".to_string(),
            }],
            Duration::from_secs(5),
        );
        assert_eq!(portal.mac_of("10.0.0.8"), "AA-BB-CC-DD-EE-01");

        assert_eq!(portal.mac_of("10.0.0.9"), "10.0.0.9");
    }

    fn door_portal() -> Portal {
        let mut portal = test_portal();
        let today = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        let arrival = |mac: &str, ip: &str| Arrival {
            client_mac: mac.to_string(),
            client_ip: ip.to_string(),
            ap_mac: "AA-00-00-00-00-01".to_string(),
            ssid_name: "Test Wi-Fi".to_string(),
            radio_id: "0".to_string(),
        };

        portal.arrive("10.0.0.1", arrival("AA-AA-AA-AA-AA-01", "10.0.0.1"));
        portal.recognize("AA-AA-AA-AA-AA-01"); // Mangga-1
        portal.sell("Mangga-1", 5, today).unwrap();

        portal.arrive("10.0.0.2", arrival("BB-BB-BB-BB-BB-02", "10.0.0.2"));
        portal.recognize("BB-BB-BB-BB-BB-02"); // Saging-2
        portal
    }

    #[test]
    fn the_door_opens_for_paid_time_only() {
        let portal = door_portal();

        let work = portal.door_work(&[]);
        assert_eq!(work.open.len(), 1);
        assert_eq!(work.open[0].device.client_mac, "AA-AA-AA-AA-AA-01");
        assert_eq!(work.open[0].download_kbps, 5000);
        assert_eq!(work.open[0].upload_kbps, 1500);
        assert!(work.close.is_empty());

        let old_pass = Pass {
            id: "old-1".to_string(),
            mac: "AA-AA-AA-AA-AA-01".to_string(),
            valid: false,
        };
        let work = portal.door_work(&[old_pass]);
        assert_eq!(work.open.len(), 1);
        assert!(work.close.is_empty());

        let valid_pass = Pass {
            id: "p-1".to_string(),
            mac: "aa-aa-aa-aa-aa-01".to_string(),
            valid: true,
        };
        let work = portal.door_work(&[valid_pass]);
        assert!(work.open.is_empty());
        assert!(work.close.is_empty());
    }

    #[test]
    fn the_door_closes_when_the_time_is_gone() {
        let mut portal = door_portal();
        portal.tick(Duration::from_hours(1));

        let passes = [
            Pass {
                id: "old".to_string(),
                mac: "AA-AA-AA-AA-AA-01".to_string(),
                valid: false,
            },
            Pass {
                id: "ana-valid".to_string(),
                mac: "AA-AA-AA-AA-AA-01".to_string(),
                valid: true,
            },
            Pass {
                id: "stranger".to_string(),
                mac: "FF-FF-FF-FF-FF-FF".to_string(),
                valid: true,
            },
        ];

        let work = portal.door_work(&passes);
        assert!(work.open.is_empty());
        assert_eq!(work.close, ["ana-valid", "stranger"]);

        assert!(portal.door_work(&[]).open.is_empty());
    }

    #[test]
    fn time_stops_after_ten_minutes_away() {
        let mut portal = door_portal();
        let ana_online = [Online {
            mac: "aa-aa-aa-aa-aa-01".to_string(),
            ip: "10.0.0.1".to_string(),
        }];
        let ana_pass = [Pass {
            id: "ana-1".to_string(),
            mac: "AA-AA-AA-AA-AA-01".to_string(),
            valid: true,
        }];

        // Cycle 1: 9 mins away -> 51 mins left; 10th min pauses -> 20 more mins takes 0
        for _ in 0..9 {
            portal.note_online(&[], Duration::from_mins(1));
            portal.tick(Duration::from_mins(1));
        }
        assert_eq!(
            portal.remaining("AA-AA-AA-AA-AA-01"),
            Duration::from_mins(51)
        );
        portal.note_online(&[], Duration::from_mins(1));
        portal.tick(Duration::from_mins(20));
        assert_eq!(
            portal.remaining("AA-AA-AA-AA-AA-01"),
            Duration::from_mins(51)
        );
        assert!(portal.door_work(&ana_pass).close.is_empty());
        assert!(portal.door_work(&ana_pass).open.is_empty());

        // Back online -> ticks again
        portal.note_online(&ana_online, Duration::from_mins(1));
        portal.tick(Duration::from_mins(1));
        assert_eq!(
            portal.remaining("AA-AA-AA-AA-AA-01"),
            Duration::from_mins(50)
        );

        // Cycle 2: proves "away" reset to 0 when she came back
        for _ in 0..9 {
            portal.note_online(&[], Duration::from_mins(1));
            portal.tick(Duration::from_mins(1));
        }
        assert_eq!(
            portal.remaining("AA-AA-AA-AA-AA-01"),
            Duration::from_mins(41)
        );
        portal.note_online(&[], Duration::from_mins(1));
        portal.tick(Duration::from_mins(20));
        assert_eq!(
            portal.remaining("AA-AA-AA-AA-AA-01"),
            Duration::from_mins(41)
        );
    }

    #[test]
    fn a_pause_keeps_the_time() {
        let mut portal = door_portal();
        let ana = "AA-AA-AA-AA-AA-01";
        portal.pause(ana);
        portal.pause(ana);
        assert!(portal.is_paused(ana));

        portal.tick(Duration::from_mins(20));
        assert_eq!(portal.remaining(ana), Duration::from_hours(1));

        portal.resume(ana);
        assert!(!portal.is_paused(ana));
        portal.tick(Duration::from_mins(20));
        assert_eq!(portal.remaining(ana), Duration::from_mins(40));
    }

    #[test]
    fn only_someone_with_time_can_pause() {
        let mut portal = door_portal();
        let ana = "AA-AA-AA-AA-AA-01";
        let ben = "BB-BB-BB-BB-BB-02";

        portal.pause(ben);
        portal.pause("FF-FF-FF-FF-FF-FF");
        assert!(!portal.is_paused(ben));
        assert!(!portal.is_paused(ana));

        portal.tick(Duration::from_hours(1));
        portal.pause(ana);
        assert!(!portal.is_paused(ana));
    }

    #[test]
    fn a_pause_closes_the_door() {
        let mut portal = door_portal();
        let ana = "AA-AA-AA-AA-AA-01";
        let valid_pass = [Pass {
            id: "ana-valid".to_string(),
            mac: ana.to_string(),
            valid: true,
        }];
        let old_pass = [Pass {
            id: "ana-old".to_string(),
            mac: ana.to_string(),
            valid: false,
        }];

        portal.pause(ana);
        let work = portal.door_work(&valid_pass);
        assert_eq!(work.close, ["ana-valid"]);
        assert!(work.open.is_empty());

        let work = portal.door_work(&old_pass);
        assert!(work.close.is_empty());
        assert!(work.open.is_empty());

        portal.resume(ana);
        let work = portal.door_work(&old_pass);
        assert_eq!(work.open.len(), 1);
        assert_eq!(work.open[0].device.client_mac, ana);
    }

    #[test]
    fn coming_back_does_not_end_a_pause() {
        let mut portal = door_portal();
        let ana = "AA-AA-AA-AA-AA-01";
        let ana_online = [Online {
            mac: ana.to_string(),
            ip: "10.0.0.1".to_string(),
        }];

        portal.note_online(&[], Duration::from_mins(30));
        assert!(!portal.is_paused(ana));

        portal.note_online(&ana_online, Duration::from_mins(1));
        portal.pause(ana);
        assert!(portal.is_paused(ana));

        portal.note_online(&[], Duration::from_mins(30));
        portal.note_online(&ana_online, Duration::from_mins(1));
        assert!(portal.is_paused(ana));

        portal.tick(Duration::from_mins(20));
        assert_eq!(portal.remaining(ana), Duration::from_hours(1));

        portal.resume(ana);
        portal.tick(Duration::from_mins(20));
        assert_eq!(portal.remaining(ana), Duration::from_mins(40));
    }
}
