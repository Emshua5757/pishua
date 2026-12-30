use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use pishua_portal::{clock::run_clock, portal::Portal, server::app, settings::Settings};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    let settings = Settings {
        download_kbps: 8000,
        upload_kbps: 3000,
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
