use askama::Template;
use axum::{
    extract::{Form, Path, State},
    http::StatusCode,
    response::{Html, Redirect},
};
use chrono::Local;
use serde::Deserialize;

use crate::{
    language::{Language, Words},
    portal::{DeviceTime, SellError},
    server::SharedPortal,
    time_text::time_text,
};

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
    Form(sale): Form<Sale>,
) -> Result<Redirect, StatusCode> {
    let today = Local::now().date_naive();
    match portal.lock().unwrap().sell(&short_name, sale.pesos, today) {
        Ok(()) => Ok(Redirect::to(&format!("/cashier/{short_name}"))),
        Err(SellError::NoSuchPrice) => Err(StatusCode::BAD_REQUEST),
        Err(SellError::UnknownDevice) => Err(StatusCode::NOT_FOUND),
    }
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
