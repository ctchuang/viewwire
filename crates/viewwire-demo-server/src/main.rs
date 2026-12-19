//! Test server for the ViewWire web viewer.
//!
//! Serves the static viewer files and, on the same port, a WebSocket at
//! `/ws`. Each WebSocket connection runs its own instance of the demo app.

mod demo;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderValue, header};
use axum::response::Response;
use axum::routing::get;
use prost::Message as _;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;
use viewwire_protocol::v1::{AppToViewer, Transaction, app_to_viewer::Body};

use demo::Demo;

const STEP_INTERVAL: Duration = Duration::from_millis(1600);

const USAGE: &str = "\
Usage: viewwire-demo-server [--listen ADDRESS] [--web-dir PATH]

  --listen ADDRESS   Address and port to listen on (default 0.0.0.0:8080)
  --web-dir PATH     Directory with index.html and pkg/ (default web)";

struct Config {
    listen: SocketAddr,
    web_dir: PathBuf,
}

impl Config {
    fn from_args() -> Result<Config, String> {
        let mut config = Config {
            listen: SocketAddr::from(([0, 0, 0, 0], 8080)),
            web_dir: PathBuf::from("web"),
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or(format!("{arg} needs a value"));
            match arg.as_str() {
                "--listen" => {
                    let value = value()?;
                    config.listen = value
                        .parse()
                        .map_err(|e| format!("invalid address {value}: {e}"))?;
                }
                "--web-dir" => config.web_dir = PathBuf::from(value()?),
                "-h" | "--help" => {
                    println!("{USAGE}");
                    std::process::exit(0);
                }
                other => return Err(format!("unknown argument {other}\n\n{USAGE}")),
            }
        }
        Ok(config)
    }
}

#[tokio::main]
async fn main() {
    let config = match Config::from_args() {
        Ok(config) => config,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    if !config.web_dir.join("pkg").is_dir() {
        eprintln!(
            "warning: {} has no pkg/ directory; run scripts/build-web.sh first",
            config.web_dir.display()
        );
    }

    // During development the viewer is rebuilt often, so the browser must
    // not serve stale files from its cache.
    let static_files = ServeDir::new(&config.web_dir);
    let app = Router::new()
        .route("/ws", get(upgrade))
        .fallback_service(static_files)
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-cache"),
        ));

    let listener = match tokio::net::TcpListener::bind(config.listen).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("cannot listen on {}: {error}", config.listen);
            std::process::exit(1);
        }
    };
    println!(
        "Serving {} on http://{} (WebSocket at /ws)",
        config.web_dir.display(),
        config.listen
    );
    if let Err(error) = axum::serve(listener, app).await {
        eprintln!("server error: {error}");
        std::process::exit(1);
    }
}

async fn upgrade(socket: WebSocketUpgrade) -> Response {
    socket.on_upgrade(run_session)
}

/// Runs one demo session until the viewer disconnects.
async fn run_session(mut socket: WebSocket) {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    let mut demo = Demo::new(seed);
    if send(&mut socket, demo.initial()).await.is_err() {
        return;
    }

    let mut ticker = tokio::time::interval(STEP_INTERVAL);
    // The first tick completes immediately; let the initial scene show first.
    ticker.tick().await;
    loop {
        tokio::select! {
            _ = ticker.tick() => {
                if send(&mut socket, demo.step()).await.is_err() {
                    return;
                }
            }
            message = socket.recv() => match message {
                // The viewer sends nothing yet; anything else ends the session.
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                _ => return,
            },
        }
    }
}

async fn send(socket: &mut WebSocket, transaction: Transaction) -> Result<(), axum::Error> {
    let message = AppToViewer {
        body: Some(Body::Transaction(transaction)),
    };
    socket
        .send(Message::Binary(message.encode_to_vec().into()))
        .await
}
