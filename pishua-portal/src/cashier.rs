use std::net::SocketAddr;

use askama::Template;
use axum::{
    Extension,
    extract::{ConnectInfo, Form, Path, Request, State},
    http::StatusCode,
    middleware::Next,
    response::{Html, IntoResponse, Redirect, Response},
};
use axum_extra::extract::{
    CookieJar,
    cookie::{Cookie, SameSite},
};
use chrono::Local;
use serde::Deserialize;

use crate::{
    cashier_lock::PinError,
    language::{Language, Words},
    portal::{DeviceTime, SellError},
    server::SharedPortal,
    time_text::time_text,
};

const COOKIE_NAME: &str = "cashier";

#[derive(Clone)]
pub struct Seller(pub String);

#[derive(Template)]
#[template(path = "cashier_pin.html")]
pub struct PinPage {
    pub problem: String,
    pub words: Words,
}

#[derive(Deserialize)]
pub struct PinForm {
    pin: String,
}

pub struct DeviceRow {
    pub short_name: String,
    pub time: String,
}

pub struct Price {
    pub pesos: u32,
    pub time: String,
}

#[derive(Template)]
#[template(path = "cashier.html")]
pub struct DevicesPage {
    pub devices: Vec<DeviceRow>,
    pub words: Words,
}

#[derive(Template)]
#[template(path = "cashier_device.html")]
pub struct DevicePage {
    pub device: DeviceRow,
    pub prices: Vec<Price>,
    pub words: Words,
}

#[derive(Deserialize)]
pub struct Sale {
    pesos: u32,
}

pub async fn sell_time(
    State(portal): State<SharedPortal>,
    Path(short_name): Path<String>,
    Extension(Seller(seller)): Extension<Seller>,
    Form(sale): Form<Sale>,
) -> Result<Redirect, StatusCode> {
    let today = Local::now().date_naive();
    match portal.lock().unwrap().sell(&short_name, sale.pesos, today) {
        Ok(()) => {
            println!("{seller} sold {} pesos to {short_name}", sale.pesos);
            Ok(Redirect::to(&format!("/cashier/{short_name}")))
        }
        Err(SellError::NoSuchPrice) => Err(StatusCode::BAD_REQUEST),
        Err(SellError::UnknownDevice) => Err(StatusCode::NOT_FOUND),
    }
}

pub async fn show_pin() -> Html<String> {
    pin_page(String::new())
}

fn pin_page(problem: String) -> Html<String> {
    Html(
        PinPage {
            problem,
            words: Language::Ceb.words(),
        }
        .render()
        .unwrap(),
    )
}

pub async fn try_pin(
    State(portal): State<SharedPortal>,
    cookies: CookieJar,
    Form(form): Form<PinForm>,
) -> Response {
    let result = portal.lock().unwrap().cashier_lock.try_pin(&form.pin);
    let words = Language::Ceb.words();
    match result {
        Ok(key) => {
            let cookie = Cookie::build((COOKIE_NAME, key))
                .path("/cashier")
                .http_only(true)
                .same_site(SameSite::Strict);
            (cookies.add(cookie), Redirect::to("/cashier")).into_response()
        }
        Err(PinError::Wrong) => pin_page(words.wrong_pin).into_response(),
        Err(PinError::TooManyTries) => pin_page(words.too_many_tries).into_response(),
    }
}

pub async fn check_pin(
    State(portal): State<SharedPortal>,
    cookies: CookieJar,
    mut request: Request,
    next: Next,
) -> Response {
    let Some(cookie) = cookies.get(COOKIE_NAME) else {
        return Redirect::to("/cashier/pin").into_response();
    };
    let name = portal
        .lock()
        .unwrap()
        .cashier_lock
        .name_for(cookie.value())
        .map(str::to_string);
    let Some(name) = name else {
        return Redirect::to("/cashier/pin").into_response();
    };
    request.extensions_mut().insert(Seller(name));
    next.run(request).await
}

pub async fn check_network(
    State(portal): State<SharedPortal>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    let allowed = portal.lock().unwrap().is_cashier_address(address.ip());
    if !allowed {
        return Redirect::to("/").into_response();
    }
    next.run(request).await
}

fn device_row(device: DeviceTime) -> DeviceRow {
    DeviceRow {
        short_name: device.short_name,
        time: time_text(device.remaining),
    }
}

pub async fn show_devices(State(portal): State<SharedPortal>) -> Html<String> {
    let recent = portal.lock().unwrap().recent_devices();
    let mut devices = Vec::new();
    for device in recent {
        devices.push(device_row(device));
    }
    let page = DevicesPage {
        devices,
        words: Language::Ceb.words(),
    };
    Html(page.render().unwrap())
}

pub async fn show_device(
    State(portal): State<SharedPortal>,
    Path(short_name): Path<String>,
) -> Result<Html<String>, StatusCode> {
    let (device, prices) = {
        let portal = portal.lock().unwrap();
        let device = portal.device(&short_name).ok_or(StatusCode::NOT_FOUND)?;
        let mut prices = Vec::new();
        for rate in portal.rates() {
            prices.push(Price {
                pesos: rate.pesos,
                time: time_text(rate.time),
            });
        }
        (device_row(device), prices)
    };
    let page = DevicePage {
        device,
        prices,
        words: Language::Ceb.words(),
    };
    Ok(Html(page.render().unwrap()))
}
