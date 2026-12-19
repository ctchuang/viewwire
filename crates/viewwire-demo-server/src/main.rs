//! Test server for the ViewWire web viewer.
//!
//! Serves the static viewer files and, on the same port, a WebSocket at
//! `/ws`. Each WebSocket connection runs its own instance of an app, chosen
//! by the `app` query parameter, which the viewer copies from the page URL:
//! `/?app=calculator` (the default) or `/?app=demo`.

mod calculator;
mod cards;
mod demo;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::extract::Query;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;
use viewwire_app::{App, Session};

/// How long to wait for the viewer to report its viewport before building
/// the app's first UI anyway.
const VIEWPORT_TIMEOUT: Duration = Duration::from_secs(2);

const USAGE: &str = "\
Usage: viewwire-demo-server [--listen ADDRESS] [--web-dir PATH]

  --listen ADDRESS   Address and port to listen on (default 0.0.0.0:8080)
  --web-dir PATH     Directory with index.html and pkg/ (default web)

Open /?app=calculator (the default) or /?app=demo.";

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
    let app = Router::new()
        .route("/ws", get(upgrade))
        .fallback_service(ServeDir::new(&config.web_dir))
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

/// Creates the app named by the `app` query parameter.
fn create_app(name: Option<&str>) -> Option<Box<dyn App>> {
    match name.unwrap_or("calculator") {
        "calculator" => Some(Box::new(calculator::Calculator::new())),
        "cards" => Some(Box::new(cards::Cards::new())),
        "demo" => {
            let seed = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(1);
            Some(Box::new(demo::Demo::new(seed)))
        }
        _ => None,
    }
}

async fn upgrade(
    socket: WebSocketUpgrade,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let Some(app) = create_app(query.get("app").map(String::as_str)) else {
        return (StatusCode::NOT_FOUND, "unknown app").into_response();
    };
    socket.on_upgrade(move |socket| run_session(socket, Session::new(app)))
}

/// Runs one session until the viewer disconnects.
async fn run_session(mut socket: WebSocket, mut session: Session) {
    // The viewer's first message is its viewport. Wait for it so that the
    // first UI is laid out for the right size.
    match tokio::time::timeout(VIEWPORT_TIMEOUT, socket.recv()).await {
        Ok(Some(Ok(message))) => {
            if !handle(&mut session, message) {
                return;
            }
        }
        Ok(_) => return,
        Err(_) => {}
    }
    session.start();
    if flush(&mut socket, &mut session).await.is_err() {
        return;
    }

    let mut ticker = session.tick_interval().map(|interval| {
        let mut ticker = tokio::time::interval(interval);
        ticker.reset();
        ticker
    });
    loop {
        let tick = async {
            match &mut ticker {
                Some(ticker) => ticker.tick().await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            _ = tick => session.tick(),
            message = socket.recv() => match message {
                Some(Ok(message)) => {
                    if !handle(&mut session, message) {
                        return;
                    }
                }
                _ => return,
            },
        }
        if flush(&mut socket, &mut session).await.is_err() {
            return;
        }
    }
}

/// Passes one WebSocket message to the session. Returns false if the
/// connection is closing.
fn handle(session: &mut Session, message: Message) -> bool {
    match message {
        Message::Binary(bytes) => {
            if let Err(error) = session.handle_message(&bytes) {
                eprintln!("dropped a message from the viewer: {error}");
            }
            true
        }
        Message::Close(_) => false,
        Message::Text(_) | Message::Ping(_) | Message::Pong(_) => true,
    }
}

/// Sends whatever the app changed.
async fn flush(socket: &mut WebSocket, session: &mut Session) -> Result<(), axum::Error> {
    match session.take_message() {
        Some(bytes) => socket.send(Message::Binary(bytes.into())).await,
        None => Ok(()),
    }
}
