use askama::Template;

#[derive(Template)]
#[template(path = "welcome.html")]
pub struct WelcomePage {
    pub short_name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(short_name: &str) -> WelcomePage {
        WelcomePage {
            short_name: short_name.to_string(),
        }
    }

    #[test]
    fn greets_each_customer_by_name() {
        let html = page("Mangga-7").render().unwrap();
        assert!(html.contains("Mangga-7"));
        let html = page("Saging-3").render().unwrap();
        assert!(html.contains("Saging-3"));
    }

    #[test]
    fn a_name_can_not_add_html() {
        let html = page("<b>ben</b>").render().unwrap();
        assert!(html.contains("ben"));
        assert!(!html.contains("<b>"));
    }
}
