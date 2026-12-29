use pishua_core::registry::DeviceRegistry;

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
#[derive(Default)]
pub struct Portal {
    devices: DeviceRegistry,
    last_number: u32,
}

impl Portal {
    fn short_name(number: u32) -> String {
        let fruit = FRUITS[(number - 1) as usize % FRUITS.len()];
        format!("{fruit}-{number}")
    }

    pub fn new() -> Self {
        Self {
            devices: DeviceRegistry::new(),
            last_number: 0,
        }
    }

    pub fn recognize(&mut self, mac: &str) -> String {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_phone_gets_the_next_name() {
        let mut portal = Portal::new();
        assert_eq!(portal.recognize("10.0.0.1"), "Mangga-1");
        assert_eq!(portal.recognize("10.0.0.2"), "Saging-2");
    }

    #[test]
    fn a_phone_keeps_its_name() {
        let mut portal = Portal::new();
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
        let mut portal = Portal::new();
        portal.devices.register("10.0.0.99", "Mangga-1").unwrap();
        assert_eq!(portal.recognize("10.0.0.1"), "Saging-2");
    }
}
