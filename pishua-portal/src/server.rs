use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use askama::Template;
use axum::Router;
use axum::extract::{ConnectInfo, State};
use axum::response::Html;
use axum::routing::get;

use crate::language::Language;
use crate::portal::Portal;
use crate::welcome::WelcomePage;

pub fn app(portal: SharedPortal) -> Router {
    Router::new()
        .route("/", get(show_welcome))
        .with_state(portal)
}

async fn show_welcome(
    State(portal): State<SharedPortal>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
) -> Html<String> {
    let ip = address.ip().to_string();
    let short_name = portal.lock().unwrap().recognize(&ip);
    Html(
        WelcomePage {
            short_name,
            words: Language::Ceb.words(),
        }
        .render()
        .unwrap(),
    )
}

pub type SharedPortal = Arc<Mutex<Portal>>;

#[cfg(test)]
mod tests {
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;

    use super::*;

    fn test_app() -> Router {
        let portal = Arc::new(Mutex::new(Portal::new(crate::settings::Settings {
            download_kbps: 8000,
            upload_kbps: 3000,
        })));
        app(portal)
    }

    fn request_from(path: &str, ip: [u8; 4]) -> Request<Body> {
        Request::get(path)
            .extension(ConnectInfo(SocketAddr::from((ip, 1234))))
            .body(Body::empty())
            .unwrap()
    }

    async fn visit(app: &Router, ip: [u8; 4]) -> String {
        let request = request_from("/", ip);
        let response = app.clone().oneshot(request).await.unwrap();
        let body = to_bytes(response.into_body(), 100000).await.unwrap();
        String::from_utf8(body.to_vec()).unwrap()
    }

    #[tokio::test]
    async fn each_phone_sees_its_own_name() {
        let app = test_app();
        assert!(visit(&app, [127, 0, 0, 1]).await.contains("Mangga-1"));
        assert!(visit(&app, [127, 0, 0, 2]).await.contains("Saging-2"));
        assert!(visit(&app, [127, 0, 0, 1]).await.contains("Mangga-1"));
        assert!(visit(&app, [127, 0, 0, 3]).await.contains("Lubi-3"));
    }

    #[tokio::test]
    async fn the_front_page_opens() {
        let request = request_from("/", [127, 0, 0, 1]);
        let response = test_app().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 100000).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains("Mangga-1"))
    }

    #[tokio::test]
    async fn the_front_page_is_sent_as_html() {
        let request = request_from("/", [127, 0, 0, 1]);
        let response = test_app().oneshot(request).await.unwrap();
        let kind = response.headers()["content-type"].to_str().unwrap();
        assert!(kind.starts_with("text/html;"));
    }

    #[tokio::test]
    async fn a_wrong_address_is_not_found() {
        let request = Request::get("/hello").body(Body::empty()).unwrap();
        let response = test_app().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
