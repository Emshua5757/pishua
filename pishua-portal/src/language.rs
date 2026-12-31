use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Words {
    pub lang: String,
    // Every Page
    pub hello: String,
    pub seconds: String,
    // First Page
    pub your_name: String,
    pub insert_coin: String,
    pub insert_coin_small: String,
    // Coin Page
    pub drop_coins: String,
    pub closes_in: String,
    pub count_restarts: String,
    pub done: String,
    //When someone else is using the coin slot
    pub slot_busy: String,
    pub free_in: String,
    pub busy_longer: String,
    pub just_a_moment: String,
    pub opens_by_itself: String,
    // Time Page
    pub time_left: String,
    pub add_time: String,
    pub time_ran_out: String,
    pub thank_you: String,
    pub drop_again: String,
    // Pause
    pub pause: String,
    pub paused: String,
    pub paused_say: String,
    pub resume: String,
    // Cashier Pages
    pub choose_name: String,
    pub no_devices: String,
    pub back: String,
    pub enter_pin: String,
    pub open: String,
    pub wrong_pin: String,
    pub too_many_tries: String,
}

#[derive(Clone)]
pub enum Language {
    Ceb,
    Fil,
    Eng,
}

impl Language {
    pub fn words(&self) -> Words {
        let words = match self {
            Language::Ceb => include_str!("../words/ceb.toml"),
            Language::Fil => include_str!("../words/fil.toml"),
            Language::Eng => include_str!("../words/eng.toml"),
        };
        toml::from_str(words).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_every_word() {
        Language::Ceb.words();
        Language::Fil.words();
        Language::Eng.words();
    }

    #[test]
    fn each_language_uses_its_own_file() {
        assert_eq!(Language::Ceb.words().insert_coin, "Maghulog og sensilyo");
        assert_eq!(Language::Fil.words().insert_coin, "Maghulog ng barya");
        assert_eq!(Language::Eng.words().insert_coin, "Insert coin");
    }
}
