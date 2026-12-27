use std::collections::HashMap;

#[derive(Debug, PartialEq, Eq)]
pub struct Device {
    pub id: u32,
    pub mac: String,
    pub short_name: String,
}

#[derive(Default)]
pub struct DeviceRegistry {
    devices: HashMap<u32, Device>,
    by_mac: HashMap<String, u32>,
    by_short_name: HashMap<String, u32>,
    next_id: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RegistryError {
    ShortNameTaken,
    UnknownDevice,
}

impl DeviceRegistry {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn register(&mut self, mac: &str, short_name: &str) -> Result<u32, RegistryError> {
        if let Some(&id) = self.by_mac.get(mac) {
            return Ok(id);
        }
        if self.by_short_name.contains_key(short_name) {
            return Err(RegistryError::ShortNameTaken);
        }
        self.next_id += 1;
        let id = self.next_id;
        self.devices.insert(
            id,
            Device {
                id,
                mac: mac.to_string(),
                short_name: short_name.to_string(),
            },
        );
        self.by_mac.insert(mac.to_string(), id);
        self.by_short_name.insert(short_name.to_string(), id);
        Ok(id)
    }

    pub fn find_by_mac(&self, mac: &str) -> Option<&Device> {
        let id = self.by_mac.get(mac)?;
        self.devices.get(id)
    }

    pub fn find_by_short_name(&self, short_name: &str) -> Option<&Device> {
        let id = self.by_short_name.get(short_name)?;
        self.devices.get(id)
    }

    pub fn rename(&mut self, id: u32, new_name: &str) -> Result<(), RegistryError> {
        let Some(device) = self.devices.get_mut(&id) else {
            return Err(RegistryError::UnknownDevice);
        };
        if let Some(owner) = self.by_short_name.get(new_name) {
            if owner == &id {
                return Ok(());
            }
            return Err(RegistryError::ShortNameTaken);
        }
        self.by_short_name.remove(&device.short_name);
        self.by_short_name.insert(new_name.to_string(), id);
        device.short_name = new_name.to_string();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_device_both_ways() {
        let mut device_registry = DeviceRegistry::new();
        let laptop = device_registry
            .register("AA:BB:CC:DD:EE:01", "laptop")
            .unwrap();
        let desktop = device_registry
            .register("AA:BB:CC:DD:EE:02", "desktop")
            .unwrap();
        assert_eq!(
            device_registry.find_by_mac("AA:BB:CC:DD:EE:01").unwrap().id,
            laptop
        );
        assert_eq!(
            device_registry.find_by_mac("AA:BB:CC:DD:EE:02").unwrap().id,
            desktop
        );
        assert_eq!(
            device_registry
                .find_by_short_name("laptop")
                .unwrap()
                .short_name,
            "laptop"
        );
        assert_eq!(
            device_registry
                .find_by_short_name("desktop")
                .unwrap()
                .short_name,
            "desktop"
        );
    }
    #[test]
    fn same_mac_is_the_same_device() {
        let mut device_registry = DeviceRegistry::new();
        let laptop = device_registry
            .register("AA:BB:CC:DD:EE:01", "laptop")
            .unwrap();
        let same_laptop = device_registry
            .register("AA:BB:CC:DD:EE:01", "same_laptop")
            .unwrap();
        assert_eq!(laptop, same_laptop);
        assert_eq!(
            device_registry
                .find_by_short_name("laptop")
                .unwrap()
                .short_name,
            "laptop"
        );
        assert_eq!(device_registry.find_by_short_name("same_laptop"), None);
    }
    #[test]
    fn short_name_is_used_only_once() {
        let mut device_registry = DeviceRegistry::new();
        let laptop = device_registry
            .register("AA:BB:CC:DD:EE:01", "laptop")
            .unwrap();
        let another_laptop = device_registry.register("AA:BB:CC:DD:EE:02", "laptop");
        assert_eq!(another_laptop, Err(RegistryError::ShortNameTaken));
        assert_eq!(
            device_registry.find_by_short_name("laptop").unwrap().id,
            laptop
        );
        assert_eq!(device_registry.find_by_mac("AA:BB:CC:DD:EE:02"), None);
    }
    #[test]
    fn rename_updates_every_lookup() {
        let mut device_registry = DeviceRegistry::new();
        let laptop = device_registry
            .register("AA:BB:CC:DD:EE:01", "laptop")
            .unwrap();
        device_registry.rename(laptop, "tablet").unwrap();
        assert_eq!(device_registry.find_by_short_name("laptop"), None);
        assert_eq!(
            device_registry
                .find_by_short_name("tablet")
                .unwrap()
                .short_name,
            "tablet"
        );
        assert_eq!(
            device_registry.find_by_short_name("tablet"),
            device_registry.find_by_mac("AA:BB:CC:DD:EE:01")
        );
    }
    #[test]
    fn rename_to_a_taken_name_fails() {
        let mut device_registry = DeviceRegistry::new();
        let laptop = device_registry
            .register("AA:BB:CC:DD:EE:01", "laptop")
            .unwrap();
        let desktop = device_registry
            .register("AA:BB:CC:DD:EE:02", "desktop")
            .unwrap();
        assert_eq!(
            device_registry.rename(desktop, "laptop"),
            Err(RegistryError::ShortNameTaken)
        );
        assert_eq!(
            device_registry.find_by_mac("AA:BB:CC:DD:EE:01").unwrap().id,
            laptop
        );
        assert_eq!(
            device_registry.find_by_mac("AA:BB:CC:DD:EE:02").unwrap().id,
            desktop
        );
        assert_eq!(
            device_registry
                .find_by_short_name("laptop")
                .unwrap()
                .short_name,
            "laptop"
        );
        assert_eq!(
            device_registry
                .find_by_short_name("desktop")
                .unwrap()
                .short_name,
            "desktop"
        );
    }
    #[test]
    fn rename_to_its_own_name_is_fine() {
        let mut device_registry = DeviceRegistry::new();
        let laptop = device_registry
            .register("AA:BB:CC:DD:EE:01", "laptop")
            .unwrap();
        assert_eq!(device_registry.rename(laptop, "laptop"), Ok(()));
        assert_eq!(
            device_registry.find_by_mac("AA:BB:CC:DD:EE:01").unwrap().id,
            laptop
        );
        assert_eq!(
            device_registry
                .find_by_short_name("laptop")
                .unwrap()
                .short_name,
            "laptop"
        );
    }
    #[test]
    fn rename_unknown_device_fails() {
        let mut device_registry = DeviceRegistry::new();
        assert_eq!(
            device_registry.rename(99, "laptop"),
            Err(RegistryError::UnknownDevice)
        );
        assert_eq!(device_registry.find_by_short_name("laptop"), None)
    }
}
