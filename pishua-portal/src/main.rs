use pishua_portal::server::app;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    let listener = TcpListener::bind("127.0.0.1:8080").await.unwrap();
    println!("Open http://127.0.0.1:8080");
    axum::serve(listener, app()).await.unwrap();
}
