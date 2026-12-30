use askama::Template;

use crate::language::Words;

#[derive(Template)]
#[template(path = "time.html")]
pub struct TimePage {
    pub short_name: String,
    pub time: String,
    pub words: Words,
}

#[cfg(test)]
mod tests {
    use crate::language::Language;

    use super::*;

    fn page(short_name: &str, time: &str, lang: Language) -> TimePage {
        TimePage {
            short_name: short_name.to_string(),
            time: time.to_string(),
            words: lang.words(),
        }
    }

    #[test]
    fn shows_the_name_and_the_time() {
        let html = page("Mangga-1", "1 hr 30 min", Language::Ceb)
            .render()
            .unwrap();
        assert!(html.contains("Mangga-1"));
        assert!(html.contains("1 hr 30 min"));
    }

    #[test]
    fn speaks_the_language_it_is_given() {
        let html = page("Mangga-1", "10 min", Language::Eng).render().unwrap();
        assert!(html.contains("Hello, Mangga-1!"));
        assert!(html.contains("lang=\"en\""));
        assert!(html.contains("Time left"));
        assert!(!html.contains("Kumusta"));
        assert!(!html.contains("Nahabilin nga oras"));

        let html = page("Mangga-1", "10 min", Language::Ceb).render().unwrap();
        assert!(html.contains("Kumusta, Mangga-1!"));
        assert!(html.contains("lang=\"ceb\""));
        assert!(html.contains("Nahabilin nga oras"));
        assert!(!html.contains("Hello"));
        assert!(!html.contains("Natitirang oras"));

        let html = page("Mangga-1", "10 min", Language::Fil).render().unwrap();
        assert!(html.contains("Kumusta, Mangga-1!"));
        assert!(html.contains("lang=\"fil\""));
        assert!(html.contains("Natitirang oras"));
        assert!(!html.contains("Hello"));
        assert!(!html.contains("Nahabilin nga oras"));
    }
}
