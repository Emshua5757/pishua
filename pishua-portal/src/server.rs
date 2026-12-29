use askama::Template;
use axum::Router;
use axum::response::Html;
use axum::routing::get;

use crate::language::Language;
use crate::welcome::WelcomePage;

pub fn app() -> Router {
    Router::new().route("/", get(show_welcome))
}

async fn show_welcome() -> Html<String> {
    Html(
        WelcomePage {
            short_name: "Mangga-7".to_string(),
            words: Language::Ceb.words(),
        }
        .render()
        .unwrap(),
    )
}

#[cfg(test)]
mod tests {
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;

    use super::*;

    #[tokio::test]
    async fn the_front_page_greets_the_customer() {
        assert!(show_welcome().await.0.contains("Mangga-7"));
    }

    #[tokio::test]
    async fn the_front_page_opens() {
        let request = Request::get("/").body(Body::empty()).unwrap();
        let response = app().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 100000).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains("Mangga-7"))
    }

    #[tokio::test]
    async fn the_front_page_is_sent_as_html() {
        let request = Request::get("/").body(Body::empty()).unwrap();
        let response = app().oneshot(request).await.unwrap();
        let kind = response.headers()["content-type"].to_str().unwrap();

        assert!(kind.starts_with("text/html;"));
    }

    #[tokio::test]
    async fn a_wrong_address_is_not_found() {
        let request = Request::get("/hello").body(Body::empty()).unwrap();
        let response = app().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
