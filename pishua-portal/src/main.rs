use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use pishua_portal::{portal::Portal, server::app};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    let portal = Arc::new(Mutex::new(Portal::new()));
    let listener = TcpListener::bind("127.0.0.1:8080").await.unwrap();
    println!("Open http://127.0.0.1:8080");
    axum::serve(
        listener,
        app(portal).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();
}
