use askama::Template;

use crate::language::Words;

#[derive(Template)]
#[template(path = "welcome.html")]
pub struct WelcomePage {
    pub short_name: String,
    pub words: Words,
}

#[cfg(test)]
mod tests {
    use crate::language::Language;

    use super::*;

    fn page(short_name: &str, lang: Language) -> WelcomePage {
        WelcomePage {
            short_name: short_name.to_string(),
            words: lang.words(),
        }
    }

    #[test]
    fn greets_each_customer_by_name() {
        let html = page("Mangga-7", Language::Ceb).render().unwrap();
        assert!(html.contains("Mangga-7"));
        let html = page("Saging-3", Language::Ceb).render().unwrap();
        assert!(html.contains("Saging-3"));
    }

    #[test]
    fn a_name_can_not_add_html() {
        let html = page("<b>ben</b>", Language::Ceb).render().unwrap();
        assert!(html.contains("ben"));
        assert!(!html.contains("<b>"));
    }

    #[test]
    fn is_a_phone_ready_page() {
        let html = page("Mangga-7", Language::Ceb)
            .render()
            .unwrap()
            .to_ascii_lowercase();
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("charset=\"utf-8\""));
        assert!(html.contains("name=\"viewport\""));
    }

    #[test]
    fn speaks_the_language_it_is_given() {
        let html = page("Mangga-7", Language::Eng).render().unwrap();
        assert!(html.contains("Hello, Mangga-7!"));
        assert!(html.contains("lang=\"en\""));
        assert!(!html.contains("Kumusta"));
        assert!(!html.contains("Maghulog og sensilyo"));

        let html = page("Mangga-7", Language::Ceb).render().unwrap();
        assert!(html.contains("Kumusta, Mangga-7!"));
        assert!(html.contains("lang=\"ceb\""));
        assert!(html.contains("Maghulog og sensilyo"));
        assert!(!html.contains("Hello"));
        assert!(!html.contains("Maghulog ng barya"));

        let html = page("Mangga-7", Language::Fil).render().unwrap();
        assert!(html.contains("Kumusta, Mangga-7!"));
        assert!(html.contains("lang=\"fil\""));
        assert!(html.contains("Maghulog ng barya"));
        assert!(!html.contains("Hello"));
        assert!(!html.contains("Maghulog og sensilyo"));
    }
    // No test will be written for layout since I might change the template
}
