use askama::Template;
use axum::Router;
use axum::response::Html;
use axum::routing::get;

use crate::welcome::WelcomePage;

pub fn app() -> Router {
    Router::new().route("/", get(show_welcome))
}

async fn show_welcome() -> Html<String> {
    Html(
        WelcomePage {
            short_name: "Mangga-7".to_string(),
        }
        .render()
        .unwrap(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_front_page_greets_the_customer() {
        assert!(show_welcome().await.0.contains("Mangga-7"));
    }
}
