use std::{collections::HashMap, time::Duration};

const MAX_WRONG: u32 = 5;
const WAIT_TIME: Duration = Duration::from_secs(60);

#[derive(Debug, PartialEq, Eq)]
pub struct Cashier {
    pub name: String,
    pub pin: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CashierError {
    Unreadable,
    BadPin,
    SamePin,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PinError {
    Wrong,
    TooManyTries,
}

pub struct CashierLock {
    cashiers: Vec<Cashier>,
    wrong: u32,
    wait: Duration,
    keys: HashMap<String, String>,
}

pub fn read_cashiers(text: &str) -> Result<Vec<Cashier>, CashierError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(CashierError::Unreadable);
    }

    let mut cashiers = Vec::new();
    for entry in text.split(',') {
        let Some((name, pin)) = entry.split_once(':') else {
            return Err(CashierError::Unreadable);
        };
        let name = name.trim();
        let pin = pin.trim();
        if name.is_empty() {
            return Err(CashierError::Unreadable);
        }
        if pin.len() != 6 || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return Err(CashierError::BadPin);
        }
        if cashiers.iter().any(|c: &Cashier| c.pin == pin) {
            return Err(CashierError::SamePin);
        }
        cashiers.push(Cashier {
            name: name.to_string(),
            pin: pin.to_string(),
        });
    }
    Ok(cashiers)
}

impl CashierLock {
    pub fn new(cashiers: Vec<Cashier>) -> Self {
        Self {
            cashiers,
            wrong: 0,
            wait: Duration::ZERO,
            keys: HashMap::new(),
        }
    }

    pub fn try_pin(&mut self, pin: &str) -> Result<String, PinError> {
        if !self.wait.is_zero() {
            return Err(PinError::TooManyTries);
        }

        let Some(cashier) = self.cashiers.iter().find(|c| c.pin == pin) else {
            self.wrong += 1;
            if self.wrong >= MAX_WRONG {
                self.wrong = 0;
                self.wait = WAIT_TIME;
                return Err(PinError::TooManyTries);
            }
            return Err(PinError::Wrong);
        };

        self.wrong = 0;
        let key = format!("{:032x}", rand::random::<u128>());
        self.keys.insert(key.clone(), cashier.name.clone());
        Ok(key)
    }

    pub fn name_for(&self, key: &str) -> Option<&str> {
        self.keys.get(key).map(String::as_str)
    }

    pub fn tick(&mut self, elapsed: Duration) {
        self.wait = self.wait.saturating_sub(elapsed);
    }
}

#[cfg(test)]
pub fn test_lock() -> CashierLock {
    let mut lock = CashierLock::new(vec![
        Cashier {
            name: "Ana".to_string(),
            pin: "111111".to_string(),
        },
        Cashier {
            name: "Ben".to_string(),
            pin: "222222".to_string(),
        },
    ]);
    lock.keys.insert("ana-key".to_string(), "Ana".to_string());
    lock
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_pin_opens_for_its_own_person() {
        let mut lock = CashierLock::new(read_cashiers("Ana:111111,Ben:222222").unwrap());
        let ana_key = lock.try_pin("111111").unwrap();
        let ben_key = lock.try_pin("222222").unwrap();
        assert_eq!(lock.name_for(&ana_key), Some("Ana"));
        assert_eq!(lock.name_for(&ben_key), Some("Ben"));

        let ana_key_2 = lock.try_pin("111111").unwrap();
        assert_ne!(ana_key_2, ana_key);
        assert_eq!(lock.name_for(&ana_key_2), Some("Ana"));

        assert_eq!(lock.name_for("made-up"), None);
        assert_eq!(lock.name_for(""), None);
    }

    #[test]
    fn five_wrong_pins_mean_a_minute_of_waiting() {
        let mut lock = CashierLock::new(read_cashiers("Ana:111111,Ben:222222").unwrap());
        let ana_key = lock.try_pin("111111").unwrap();

        for _ in 0..4 {
            assert_eq!(lock.try_pin("999999"), Err(PinError::Wrong));
        }
        assert_eq!(lock.try_pin("999999"), Err(PinError::TooManyTries));
        assert_eq!(lock.try_pin("222222"), Err(PinError::TooManyTries));
        assert_eq!(lock.name_for(&ana_key), Some("Ana"));

        lock.tick(Duration::from_secs(59));
        assert_eq!(lock.try_pin("222222"), Err(PinError::TooManyTries));
        assert_eq!(lock.name_for(&ana_key), Some("Ana"));

        lock.tick(Duration::from_secs(1));
        assert!(lock.try_pin("222222").is_ok());
    }

    #[test]
    fn a_right_pin_forgets_the_wrong_ones() {
        let mut lock = CashierLock::new(read_cashiers("Ana:111111,Ben:222222").unwrap());
        for _ in 0..3 {
            for _ in 0..4 {
                assert_eq!(lock.try_pin("999999"), Err(PinError::Wrong));
            }
            assert!(lock.try_pin("111111").is_ok());
        }
    }

    #[test]
    fn a_bad_list_of_cashiers_is_refused() {
        assert_eq!(read_cashiers("Ana:111111,Ben:222222").unwrap().len(), 2);

        let spaced = read_cashiers("Ana:111111, Ben:222222").unwrap();
        assert_eq!(spaced.len(), 2);
        assert_eq!(spaced[1].name, "Ben");

        assert_eq!(read_cashiers(""), Err(CashierError::Unreadable));
        assert_eq!(read_cashiers("Ana"), Err(CashierError::Unreadable));
        assert_eq!(read_cashiers(":111111"), Err(CashierError::Unreadable));
        assert_eq!(read_cashiers("Ana:1234"), Err(CashierError::BadPin));
        assert_eq!(read_cashiers("Ana:12345a"), Err(CashierError::BadPin));
        assert_eq!(
            read_cashiers("Ana:111111,Ben:111111"),
            Err(CashierError::SamePin)
        );
    }
}
