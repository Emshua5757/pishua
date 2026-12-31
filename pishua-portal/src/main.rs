use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use pishua_core::rates::Rate;
use pishua_portal::{
    cashier_lock::{CashierLock, read_cashiers},
    clock::run_clock,
    door::run_door,
    omada::OmadaLogin,
    portal::Portal,
    server::app,
    settings::Settings,
};
use tokio::net::TcpListener;

fn required_env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} must be set"))
}

#[tokio::main]
async fn main() {
    println!("PiShua {}", env!("CARGO_PKG_VERSION"));
    let cashier_network = std::env::var("PISHUA_CASHIER_NETWORK")
        .unwrap_or_else(|_| "127.0.0.0/8".to_string())
        .parse()
        .expect("PISHUA_CASHIER_NETWORK is invalid");
    let listen = std::env::var("PISHUA_LISTEN").unwrap_or_else(|_| "127.0.0.1:8080".to_string());

    let pins =
        std::env::var("PISHUA_PINS").expect("PISHUA_PINS must be set (e.g. Ana:111111,Ben:222222)");
    let cashiers = read_cashiers(&pins).expect("PISHUA_PINS is invalid");
    let cashier_lock = CashierLock::new(cashiers);

    let settings = Settings {
        download_kbps: 8000,
        upload_kbps: 3000,
        days_to_use: 30,
        cashier_network,
        pause_after: Duration::ZERO,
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

    let portal = Arc::new(Mutex::new(Portal::new(settings, cashier_lock)));

    if let Ok(address) = std::env::var("PISHUA_OMADA") {
        let login = OmadaLogin {
            address,
            name: required_env("PISHUA_OMADA_NAME"),
            password: required_env("PISHUA_OMADA_PASSWORD"),
            client_id: required_env("PISHUA_OMADA_CLIENT_ID"),
            client_secret: required_env("PISHUA_OMADA_CLIENT_SECRET"),
        };
        tokio::spawn(run_door(portal.clone(), login));
    }

    let listener = TcpListener::bind(&listen).await.unwrap();
    println!("Open http://{listen}");
    tokio::spawn(run_clock(portal.clone()));
    axum::serve(
        listener,
        app(portal).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();
}
