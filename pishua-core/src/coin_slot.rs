use crate::insert_window::InsertWindow;
use std::time::Duration;

pub struct CoinSlot {
    window: Option<InsertWindow>,
    window_length: Duration,
    restart_on_coin: bool,
}

impl CoinSlot {
    pub fn new(window_length: Duration, restart_on_coin: bool) -> Self {
        Self {
            window: None,
            window_length,
            restart_on_coin,
        }
    }
    pub fn open(&mut self, device_id: u32) -> Result<(), CoinSlotError> {
        if let Some(window) = &self.window {
            if window.device_id() == device_id {
                return Ok(());
            }
            return Err(CoinSlotError::SlotInUse);
        }
        self.window = Some(InsertWindow::open(
            device_id,
            self.window_length,
            self.restart_on_coin,
        ));
        Ok(())
    }
    pub fn window(&self) -> Option<&InsertWindow> {
        self.window.as_ref()
    }
    pub fn add_coin(&mut self, device_id: u32, pesos: u32) -> Result<(), CoinSlotError> {
        let Some(window) = &mut self.window else {
            return Err(CoinSlotError::NoWindow);
        };
        if window.device_id() == device_id {
            window.add_coin(pesos);
            Ok(())
        } else {
            Err(CoinSlotError::WrongDevice)
        }
    }
    pub fn tick(&mut self, elapsed: Duration) -> Option<InsertWindow> {
        let window = self.window.as_mut()?;
        window.tick(elapsed);
        if window.is_open() {
            None
        } else {
            self.window.take()
        }
    }
    pub fn close(&mut self, device_id: u32) -> Result<InsertWindow, CoinSlotError> {
        let Some(mut window) = self.window.take() else {
            return Err(CoinSlotError::NoWindow);
        };
        if window.device_id() == device_id {
            window.close();
            Ok(window)
        } else {
            self.window = Some(window);
            Err(CoinSlotError::WrongDevice)
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum CoinSlotError {
    SlotInUse,
    NoWindow,
    WrongDevice,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_slot_is_free() {
        let coin_slot = CoinSlot::new(Duration::from_secs(30), true);
        assert!(coin_slot.window().is_none());
    }
    #[test]
    fn opens_for_the_first_customer() {
        let mut coin_slot = CoinSlot::new(Duration::from_secs(30), true);
        assert_eq!(coin_slot.open(1), Ok(()));
        assert_eq!(coin_slot.window().unwrap().device_id(), 1);
    }
    #[test]
    fn the_second_customer_has_to_wait() {
        let mut coin_slot = CoinSlot::new(Duration::from_secs(30), true);
        coin_slot.open(1).unwrap();
        assert_eq!(coin_slot.open(2), Err(CoinSlotError::SlotInUse));
        assert_eq!(coin_slot.window().unwrap().device_id(), 1);
    }
    #[test]
    fn coins_go_to_the_open_window() {
        let mut coin_slot = CoinSlot::new(Duration::from_secs(30), true);
        coin_slot.open(1).unwrap();
        assert_eq!(coin_slot.add_coin(1, 5), Ok(()));
        assert_eq!(coin_slot.window().unwrap().device_id(), 1);
        assert_eq!(coin_slot.window().unwrap().pesos(), 5);
        assert_eq!(coin_slot.add_coin(1, 10), Ok(()));
        assert_eq!(coin_slot.window().unwrap().device_id(), 1);
        assert_eq!(coin_slot.window().unwrap().pesos(), 15);
    }
    #[test]
    fn a_late_coin_does_not_go_to_the_next_customer() {
        let mut coin_slot = CoinSlot::new(Duration::from_secs(30), true);
        coin_slot.open(2).unwrap();
        assert_eq!(coin_slot.add_coin(1, 5), Err(CoinSlotError::WrongDevice));
        assert_eq!(coin_slot.window().unwrap().pesos(), 0);
        assert_eq!(coin_slot.add_coin(2, 5), Ok(()));
        assert_eq!(coin_slot.window().unwrap().pesos(), 5);
    }
    #[test]
    fn a_coin_without_a_window_is_refused() {
        let mut coin_slot = CoinSlot::new(Duration::from_secs(30), true);
        assert_eq!(coin_slot.add_coin(1, 5), Err(CoinSlotError::NoWindow));
        assert!(coin_slot.window().is_none());
    }
    #[test]
    fn running_out_hands_over_the_window_once() {
        let mut coin_slot = CoinSlot::new(Duration::from_secs(30), true);
        coin_slot.open(1).unwrap();
        assert_eq!(coin_slot.add_coin(1, 5), Ok(()));
        assert!(coin_slot.tick(Duration::from_secs(10)).is_none());
        let window = coin_slot.tick(Duration::from_secs(20)).unwrap();
        assert_eq!(window.device_id(), 1);
        assert_eq!(window.pesos(), 5);
        assert!(coin_slot.tick(Duration::from_secs(10)).is_none());
        assert!(coin_slot.window().is_none());
    }
    #[test]
    fn opening_twice_changes_nothing() {
        let mut coin_slot = CoinSlot::new(Duration::from_secs(30), true);
        coin_slot.open(1).unwrap();
        assert_eq!(coin_slot.add_coin(1, 5), Ok(()));
        assert!(coin_slot.tick(Duration::from_secs(10)).is_none());
        assert_eq!(coin_slot.open(1), Ok(()));
        assert_eq!(
            coin_slot.window().unwrap().closes_in(),
            Duration::from_secs(20)
        );
        assert_eq!(coin_slot.window().unwrap().pesos(), 5);
    }
    #[test]
    fn uses_the_settings_it_was_given() {
        let mut coin_slot = CoinSlot::new(Duration::from_secs(45), false);
        coin_slot.open(1).unwrap();
        assert!(coin_slot.tick(Duration::from_secs(10)).is_none());
        assert_eq!(coin_slot.add_coin(1, 5), Ok(()));
        assert_eq!(
            coin_slot.window().unwrap().closes_in(),
            Duration::from_secs(35)
        );

        let mut coin_slot = CoinSlot::new(Duration::from_secs(60), true);
        coin_slot.open(1).unwrap();
        assert!(coin_slot.tick(Duration::from_secs(20)).is_none());
        assert_eq!(
            coin_slot.window().unwrap().closes_in(),
            Duration::from_secs(40)
        );
        assert_eq!(coin_slot.add_coin(1, 5), Ok(()));
        assert_eq!(
            coin_slot.window().unwrap().closes_in(),
            Duration::from_secs(60)
        );
    }
    #[test]
    fn done_hands_over_the_window() {
        let mut coin_slot = CoinSlot::new(Duration::from_secs(60), true);
        coin_slot.open(1).unwrap();
        assert_eq!(coin_slot.add_coin(1, 5), Ok(()));
        let window = coin_slot.close(1).unwrap();
        assert_eq!(window.device_id(), 1);
        assert_eq!(window.pesos(), 5);
        assert!(!window.is_open());
        assert!(coin_slot.window().is_none());
    }
    #[test]
    fn only_the_owner_can_press_done() {
        let mut coin_slot = CoinSlot::new(Duration::from_secs(60), true);
        coin_slot.open(1).unwrap();
        assert_eq!(coin_slot.add_coin(1, 5), Ok(()));
        assert_eq!(coin_slot.close(2).err(), Some(CoinSlotError::WrongDevice));
        assert!(coin_slot.window().unwrap().is_open());
        assert_eq!(coin_slot.window().unwrap().device_id(), 1);
        let window = coin_slot.close(1).unwrap();
        assert_eq!(window.device_id(), 1);
        assert_eq!(window.pesos(), 5);
        assert!(!window.is_open());
        assert!(coin_slot.window().is_none());
        assert_eq!(coin_slot.close(2).err(), Some(CoinSlotError::NoWindow));
    }
}
