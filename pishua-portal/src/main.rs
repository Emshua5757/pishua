use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use pishua_core::rates::Rate;
use pishua_portal::{clock::run_clock, portal::Portal, server::app, settings::Settings};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    let settings = Settings {
        download_kbps: 8000,
        upload_kbps: 3000,
        days_to_use: 30,
        rates: vec![
            Rate {
                pesos: 1,
                time: Duration::from_mins(10),
            },
            Rate {
                pesos: 5,
                time: Duration::from_hours(1),
            },
            Rate {
                pesos: 10,
                time: Duration::from_hours(2),
            },
            Rate {
                pesos: 20,
                time: Duration::from_hours(5),
            },
        ],
    };
    let portal = Arc::new(Mutex::new(Portal::new(settings)));
    let listener = TcpListener::bind("127.0.0.1:8080").await.unwrap();
    println!("Open http://127.0.0.1:8080");
    tokio::spawn(run_clock(portal.clone()));
    axum::serve(
        listener,
        app(portal).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();
}
