use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use askama::Template;
use axum::Router;
use axum::extract::{ConnectInfo, Query, State, rejection::QueryRejection};
use axum::middleware::from_fn_with_state;
use axum::response::{Html, Redirect};
use axum::routing::{get, post};

use crate::cashier;
use crate::language::Language;
use crate::omada::Arrival;
use crate::paused_page::PausedPage;
use crate::portal::Portal;
use crate::time_page::TimePage;
use crate::time_text::time_text;
use crate::welcome::WelcomePage;

pub fn app(portal: SharedPortal) -> Router {
    Router::new()
        .route("/cashier", get(cashier::show_devices))
        .route(
            "/cashier/{short_name}",
            get(cashier::show_device).post(cashier::sell_time),
        )
        .route_layer(from_fn_with_state(portal.clone(), cashier::check_pin))
        .route(
            "/cashier/pin",
            get(cashier::show_pin).post(cashier::try_pin),
        )
        .route_layer(from_fn_with_state(portal.clone(), cashier::check_network))
        .route("/", get(show_welcome))
        .route("/time", get(tell_time))
        .route("/pause", post(pause_time))
        .route("/resume", post(resume_time))
        .with_state(portal)
}

async fn pause_time(
    State(portal): State<SharedPortal>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
) -> Redirect {
    let ip = address.ip().to_string();
    let mut portal = portal.lock().unwrap();
    let mac = portal.mac_of(&ip);
    portal.pause(&mac);
    Redirect::to("/")
}

async fn resume_time(
    State(portal): State<SharedPortal>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
) -> Redirect {
    let ip = address.ip().to_string();
    let mut portal = portal.lock().unwrap();
    let mac = portal.mac_of(&ip);
    portal.resume(&mac);
    Redirect::to("/")
}

async fn tell_time(
    State(portal): State<SharedPortal>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
) -> String {
    let ip = address.ip().to_string();
    let portal = portal.lock().unwrap();
    let mac = portal.mac_of(&ip);
    portal.remaining(&mac).as_secs().to_string()
}

async fn show_welcome(
    State(portal): State<SharedPortal>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
    arrival: Result<Query<Arrival>, QueryRejection>,
) -> Html<String> {
    let ip = address.ip().to_string();
    let (short_name, remaining, paused) = {
        let mut portal = portal.lock().unwrap();
        if let Ok(Query(arrival)) = arrival {
            portal.arrive(&ip, arrival);
        }
        let mac = portal.mac_of(&ip);
        (
            portal.recognize(&mac),
            portal.remaining(&mac),
            portal.is_paused(&mac),
        )
    };
    let words = Language::Ceb.words();
    let html = if remaining.is_zero() {
        WelcomePage { short_name, words }.render().unwrap()
    } else if paused {
        PausedPage {
            short_name,
            time: time_text(remaining),
            words,
        }
        .render()
        .unwrap()
    } else {
        TimePage {
            short_name,
            time: time_text(remaining),
            words,
            seconds: remaining.as_secs(),
        }
        .render()
        .unwrap()
    };

    Html(html)
}

pub type SharedPortal = Arc<Mutex<Portal>>;

#[cfg(test)]
mod tests {
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use std::time::Duration;

    use chrono::NaiveDate;
    use tower::ServiceExt;

    use super::*;

    fn test_portal() -> SharedPortal {
        Arc::new(Mutex::new(Portal::new(
            crate::settings::test_settings(),
            crate::cashier_lock::test_lock(),
        )))
    }

    fn test_app() -> Router {
        app(test_portal())
    }

    fn request_from(path: &str, ip: [u8; 4]) -> Request<Body> {
        Request::get(path)
            .extension(ConnectInfo(SocketAddr::from((ip, 1234))))
            .header("cookie", "cashier=ana-key")
            .body(Body::empty())
            .unwrap()
    }

    async fn open(app: &Router, path: &str, ip: [u8; 4]) -> String {
        let request = request_from(path, ip);
        let response = app.clone().oneshot(request).await.unwrap();
        let body = to_bytes(response.into_body(), 100000).await.unwrap();
        String::from_utf8(body.to_vec()).unwrap()
    }

    async fn visit(app: &Router, ip: [u8; 4]) -> String {
        open(app, "/", ip).await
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

    #[tokio::test]
    async fn a_phone_with_time_sees_its_time() {
        let portal = test_portal();
        let app = app(portal.clone());
        let expires = NaiveDate::from_ymd_opt(2027, 1, 30).unwrap();

        visit(&app, [127, 0, 0, 1]).await; // Ana = Mangga-1
        visit(&app, [127, 0, 0, 2]).await; // Ben = Saging-2
        portal
            .lock()
            .unwrap()
            .add_time("Saging-2", Duration::from_mins(90), expires)
            .unwrap();

        let ben = visit(&app, [127, 0, 0, 2]).await;
        assert!(ben.contains("1 hr 30 min"));
        assert!(ben.contains("data-seconds=\"5400\""));
        assert!(!ben.contains("Maghulog og sensilyo"));

        let ana = visit(&app, [127, 0, 0, 1]).await;
        assert!(ana.contains("Maghulog og sensilyo"));
        assert!(!ana.contains("Nahabilin nga oras"));
    }

    #[tokio::test]
    async fn the_first_page_comes_back_when_the_time_is_gone() {
        let portal = test_portal();
        let app = app(portal.clone());
        let expires = NaiveDate::from_ymd_opt(2027, 1, 30).unwrap();

        visit(&app, [127, 0, 0, 1]).await; // Ana = Mangga-1
        portal
            .lock()
            .unwrap()
            .add_time("Mangga-1", Duration::from_mins(10), expires)
            .unwrap();

        portal.lock().unwrap().tick(Duration::from_mins(9));
        let html = visit(&app, [127, 0, 0, 1]).await;
        assert!(html.contains("1 min"));
        assert!(!html.contains("Maghulog og sensilyo"));

        portal.lock().unwrap().tick(Duration::from_mins(1));
        let html = visit(&app, [127, 0, 0, 1]).await;
        assert!(html.contains("Maghulog og sensilyo"));
        assert!(!html.contains("Nahabilin nga oras"));
    }

    #[tokio::test]
    async fn each_phone_is_told_its_own_seconds() {
        let portal = test_portal();
        let app = app(portal.clone());
        let expires = NaiveDate::from_ymd_opt(2027, 1, 30).unwrap();

        visit(&app, [127, 0, 0, 1]).await; // Ana = Mangga-1
        visit(&app, [127, 0, 0, 2]).await; // Ben = Saging-2
        portal
            .lock()
            .unwrap()
            .add_time("Saging-2", Duration::from_mins(90), expires)
            .unwrap();

        assert_eq!(open(&app, "/time", [127, 0, 0, 2]).await, "5400");
        assert_eq!(open(&app, "/time", [127, 0, 0, 1]).await, "0");

        portal.lock().unwrap().tick(Duration::from_mins(10));
        assert_eq!(open(&app, "/time", [127, 0, 0, 2]).await, "4800");
    }

    #[tokio::test]
    async fn asking_for_the_time_gives_no_name() {
        let app = test_app();
        assert_eq!(open(&app, "/time", [127, 0, 0, 1]).await, "0");
        assert!(visit(&app, [127, 0, 0, 2]).await.contains("Mangga-1"));
    }

    #[tokio::test]
    async fn the_cashier_sees_the_devices() {
        let portal = test_portal();
        let app = app(portal.clone());
        let today = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();

        let empty = open(&app, "/cashier", [127, 0, 0, 1]).await;
        assert!(empty.contains("Wala pay ni-connect"));

        visit(&app, [127, 0, 0, 1]).await; // Mangga-1
        visit(&app, [127, 0, 0, 2]).await; // Saging-2
        portal.lock().unwrap().sell("Mangga-1", 20, today).unwrap();

        let html = open(&app, "/cashier", [127, 0, 0, 1]).await;
        assert!(html.find("Saging-2").unwrap() < html.find("Mangga-1").unwrap());
        assert!(html.contains("5 hr"));
        assert!(!html.contains("Wala pay ni-connect"));
    }

    #[tokio::test]
    async fn one_device_shows_its_time_and_the_prices() {
        let portal = test_portal();
        let app = app(portal.clone());
        let today = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();

        visit(&app, [127, 0, 0, 1]).await; // Mangga-1
        {
            let mut p = portal.lock().unwrap();
            p.sell("Mangga-1", 1, today).unwrap();
            p.sell("Mangga-1", 5, today).unwrap();
        }

        let html = open(&app, "/cashier/Mangga-1", [127, 0, 0, 1]).await;
        assert!(html.contains("1 hr 10 min"));
        assert!(html.contains("value=\"1\""));
        assert!(html.contains("value=\"5\""));
        assert!(html.contains("value=\"10\""));
        assert!(html.contains("value=\"20\""));
        assert!(html.contains("5 hr"));
    }

    #[tokio::test]
    async fn an_unknown_device_is_not_found() {
        let app = test_app();
        let request = request_from("/cashier/Ubas-99", [127, 0, 0, 1]);
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    async fn sell(app: &Router, name: &str, pesos: u32, ip: [u8; 4]) -> (StatusCode, String) {
        let request = Request::post(format!("/cashier/{name}"))
            .extension(ConnectInfo(SocketAddr::from((ip, 1234))))
            .header("cookie", "cashier=ana-key")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(format!("pesos={pesos}")))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let location = response
            .headers()
            .get("location")
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default();
        (status, location)
    }

    #[tokio::test]
    async fn a_sale_gives_time_and_goes_back_to_the_device() {
        let app = test_app();
        visit(&app, [127, 0, 0, 1]).await; // Mangga-1
        visit(&app, [127, 0, 0, 2]).await; // Saging-2

        let (status, location) = sell(&app, "Saging-2", 5, [127, 0, 0, 1]).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert_eq!(location, "/cashier/Saging-2");

        assert_eq!(open(&app, "/time", [127, 0, 0, 2]).await, "3600");
        assert_eq!(open(&app, "/time", [127, 0, 0, 1]).await, "0");
    }

    #[tokio::test]
    async fn a_wrong_price_or_device_is_refused() {
        let app = test_app();
        visit(&app, [127, 0, 0, 1]).await; // Mangga-1

        let (status, _) = sell(&app, "Mangga-1", 3, [127, 0, 0, 1]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        let (status, _) = sell(&app, "Ubas-99", 5, [127, 0, 0, 1]).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        assert_eq!(open(&app, "/time", [127, 0, 0, 1]).await, "0");
    }

    #[tokio::test]
    async fn customers_are_sent_to_the_first_page() {
        let app = test_app();
        visit(&app, [10, 0, 0, 5]).await; // Mangga-1

        for path in ["/cashier", "/cashier/Mangga-1", "/cashier/pin"] {
            let request = request_from(path, [10, 0, 0, 5]);
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::SEE_OTHER);
            assert_eq!(response.headers()["location"], "/");
        }

        let (status, location) = sell(&app, "Mangga-1", 5, [10, 0, 0, 5]).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert_eq!(location, "/");

        assert_eq!(open(&app, "/time", [10, 0, 0, 5]).await, "0");
    }

    #[tokio::test]
    async fn any_device_on_the_cashier_network_gets_in() {
        let app = test_app();
        assert!(
            open(&app, "/cashier", [127, 0, 0, 1])
                .await
                .contains("Pilia ang ngalan")
        );
        assert!(
            open(&app, "/cashier", [127, 0, 0, 77])
                .await
                .contains("Pilia ang ngalan")
        );
    }

    async fn post_pin(app: &Router, pin: &str) -> (StatusCode, String, String) {
        let request = Request::post("/cashier/pin")
            .extension(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 1234))))
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(format!("pin={pin}")))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let set_cookie = response
            .headers()
            .get("set-cookie")
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default();
        let body = to_bytes(response.into_body(), 100000).await.unwrap();
        (
            status,
            set_cookie,
            String::from_utf8(body.to_vec()).unwrap(),
        )
    }

    #[tokio::test]
    async fn nobody_gets_in_without_the_pin() {
        let app = test_app();
        visit(&app, [127, 0, 0, 1]).await; // Mangga-1

        for cookie in [None, Some("cashier="), Some("cashier=made-up")] {
            for (method, path) in [
                ("GET", "/cashier"),
                ("GET", "/cashier/Mangga-1"),
                ("POST", "/cashier/Mangga-1"),
            ] {
                let mut builder = Request::builder()
                    .method(method)
                    .uri(path)
                    .extension(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 1234))))
                    .header("content-type", "application/x-www-form-urlencoded");
                if let Some(c) = cookie {
                    builder = builder.header("cookie", c);
                }
                let request = builder.body(Body::from("pesos=5")).unwrap();
                let response = app.clone().oneshot(request).await.unwrap();
                assert_eq!(response.status(), StatusCode::SEE_OTHER);
                assert_eq!(response.headers()["location"], "/cashier/pin");
            }
        }
        assert_eq!(open(&app, "/time", [127, 0, 0, 1]).await, "0");
    }

    #[tokio::test]
    async fn the_right_pin_opens_the_cashier() {
        let app = test_app();
        let (status, set_cookie, _) = post_pin(&app, "222222").await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert!(set_cookie.contains("HttpOnly"));
        assert!(set_cookie.contains("SameSite=Strict"));
        assert!(set_cookie.contains("Path=/cashier"));

        let cookie = set_cookie.split(';').next().unwrap();
        let request = Request::get("/cashier")
            .extension(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 1234))))
            .header("cookie", cookie)
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn a_wrong_pin_says_so() {
        let portal = test_portal();
        let app = app(portal.clone());

        for _ in 0..4 {
            let (_, set_cookie, html) = post_pin(&app, "999999").await;
            assert!(html.contains("Sayop ang PIN"));
            assert!(set_cookie.is_empty());
        }
        let (_, set_cookie, html) = post_pin(&app, "999999").await;
        assert!(html.contains("Huwat og usa ka minuto"));
        assert!(set_cookie.is_empty());

        let (_, set_cookie, _) = post_pin(&app, "222222").await;
        assert!(set_cookie.is_empty());

        portal.lock().unwrap().tick(Duration::from_secs(60));
        let (status, set_cookie, _) = post_pin(&app, "222222").await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert!(set_cookie.starts_with("cashier="));
    }

    fn arrival_path(mac: &str, ip: &str) -> String {
        format!(
            "/?clientMac={mac}&clientIp={ip}&t=1767190000&site=5f01&redirectUrl=http%3A%2F%2Fexample.com&apMac=AA-00-00-00-00-01&ssidName=Test%20Wi-Fi&radioId=0"
        )
    }

    #[tokio::test]
    async fn omada_says_which_device_it_is() {
        let app = test_app();

        // Ana arrives from 10.0.0.5, then moves to 10.0.0.6
        let ana_1 = open(
            &app,
            &arrival_path("aa-aa-aa-aa-aa-aa", "10.0.0.5"),
            [10, 0, 0, 5],
        )
        .await;
        assert!(ana_1.contains("Mangga-1"));
        let ana_2 = open(
            &app,
            &arrival_path("AA-AA-AA-AA-AA-AA", "10.0.0.6"),
            [10, 0, 0, 6],
        )
        .await;
        assert!(ana_2.contains("Mangga-1"));

        // Ben gets 10.0.0.5
        let ben = open(
            &app,
            &arrival_path("bb-bb-bb-bb-bb-bb", "10.0.0.5"),
            [10, 0, 0, 5],
        )
        .await;
        assert!(ben.contains("Saging-2"));

        // Sell 5 pesos to Mangga-1
        let (status, _) = sell(&app, "Mangga-1", 5, [127, 0, 0, 1]).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert_eq!(open(&app, "/time", [10, 0, 0, 6]).await, "3600");
        assert_eq!(open(&app, "/time", [10, 0, 0, 5]).await, "0");

        // Plain "/" from 10.0.0.6 is still Ana
        assert!(visit(&app, [10, 0, 0, 6]).await.contains("Mangga-1"));
    }

    #[tokio::test]
    async fn the_buttons_pause_and_continue() {
        let app = test_app();
        open(
            &app,
            &arrival_path("AA-AA-AA-AA-AA-01", "10.0.0.5"),
            [10, 0, 0, 5],
        )
        .await; // Ana = Mangga-1
        visit(&app, [10, 0, 0, 6]).await; // Ben = Saging-2
        sell(&app, "Mangga-1", 5, [127, 0, 0, 1]).await;
        sell(&app, "Saging-2", 5, [127, 0, 0, 1]).await;

        let req = Request::post("/pause")
            .extension(ConnectInfo(SocketAddr::from(([10, 0, 0, 5], 1234))))
            .body(Body::empty())
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        assert_eq!(res.headers()["location"], "/");

        let ana = visit(&app, [10, 0, 0, 5]).await;
        assert!(ana.contains("Naka-pause ang imong oras"));
        assert!(ana.contains("1 hr"));
        assert!(
            !visit(&app, [10, 0, 0, 6])
                .await
                .contains("Naka-pause ang imong oras")
        );

        sell(&app, "Mangga-1", 5, [127, 0, 0, 1]).await;
        let ana = visit(&app, [10, 0, 0, 5]).await;
        assert!(ana.contains("Naka-pause ang imong oras"));
        assert!(ana.contains("2 hr"));

        let req = Request::post("/resume")
            .extension(ConnectInfo(SocketAddr::from(([10, 0, 0, 5], 1234))))
            .body(Body::empty())
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        assert_eq!(res.headers()["location"], "/");

        let ana = visit(&app, [10, 0, 0, 5]).await;
        assert!(!ana.contains("Naka-pause ang imong oras"));
        assert!(ana.contains("2 hr"));
    }

    #[tokio::test]
    async fn opening_a_link_does_not_pause() {
        let app = test_app();
        for path in ["/pause", "/resume"] {
            let res = app
                .clone()
                .oneshot(request_from(path, [10, 0, 0, 5]))
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::METHOD_NOT_ALLOWED);
        }
    }
}
