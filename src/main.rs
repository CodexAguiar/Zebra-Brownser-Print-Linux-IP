use axum::{
    Json, Router,
    response::IntoResponse,
    routing::{get, post},
};
use tower_http::cors::{Any, CorsLayer};

use zebra_browser_print_network::*;

use serde::{Deserialize, Serialize};

struct HttpError(anyhow::Error);
type Result<T> = core::result::Result<T, HttpError>;

impl IntoResponse for HttpError {
    fn into_response(self) -> axum::response::Response {
        eprintln!("Req error: {}", self.0);
        (
            hyper::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Something went wrong: {}", self.0),
        )
            .into_response()
    }
}

impl<T: Into<anyhow::Error>> From<T> for HttpError {
    fn from(value: T) -> Self {
        Self(value.into())
    }
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/default", get(default_device))
        .route("/available", get(available_devices))
        .route("/write", post(write))
        .layer(CorsLayer::new().allow_origin(Any).allow_methods(Any));

    // Security: bind ONLY to localhost. This service exists to answer the
    // browser running on this same machine; it must never be reachable from
    // the rest of the store's network. (The original project bound
    // 0.0.0.0:9100, which is reachable from any device on the LAN.)
    let listener = tokio::net::TcpListener::bind("127.0.0.1:9100")
        .await
        .expect("could not bind 127.0.0.1:9100 - is another Browser Print instance running?");

    println!(
        "zebra-browser-print-network listening on {} (printers config: {})",
        listener.local_addr().unwrap(),
        config_path()
    );
    axum::serve(listener, app).await.unwrap();
}

async fn default_device() -> Json<String> {
    let devices = Device::list();
    Json(devices.first().map(|d| d.name.clone()).unwrap_or_default())
}

#[derive(Serialize, Debug)]
pub struct AvailableDevice {
    pub printer: Vec<Device>,
    pub other: Vec<Device>,
}

async fn available_devices() -> Result<Json<AvailableDevice>> {
    Ok(Json(AvailableDevice {
        other: vec![],
        printer: Device::list(),
    }))
}

async fn write(body: String) -> Result<()> {
    let write: WriteRequest = serde_json::from_str(&body)?;
    let mut stream = write.device.connect()?;
    println!("Print job started for {}", write.device.name);
    send_zpl(&mut stream, &write.data)?;
    Ok(())
}

#[derive(Serialize, Deserialize)]
pub struct WriteRequest {
    pub device: Device,
    pub data: String,
}
