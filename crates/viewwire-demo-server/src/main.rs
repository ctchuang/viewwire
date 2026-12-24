//! Test server for the ViewWire web display.
//!
//! Serves the static display files and, on the same port, a WebSocket at
//! `/ws`. Each WebSocket connection runs its own instance of the launcher,
//! a home screen that opens the example apps. Images the apps show that are
//! published elsewhere are downloaded and served by [`remote_images`].

mod calculator;
mod cards;
mod controls;
mod launcher;
mod list;
mod origin;
mod process;
mod remote_images;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeader;
use viewwire_sdk::Session;

use remote_images::{IMAGES, RemoteImages};

/// How long to wait for the display to report its viewport before building
/// the app's first UI anyway.
const VIEWPORT_TIMEOUT: Duration = Duration::from_secs(2);
/// How long a message may wait for the display to take it before the
/// session ends.
const SEND_TIMEOUT: Duration = Duration::from_secs(30);

const USAGE: &str = "\
Usage: viewwire-demo-server [--listen ADDRESS] [--web-dir PATH]

  --listen ADDRESS   Address and port to listen on (default 0.0.0.0:8080)
  --web-dir PATH     Directory with index.html and pkg/ (default web)

Open / for the launcher, which opens the example apps.";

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

fn main() {
    // The launcher starts this program again for each app it opens.
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--app") {
        let id = args.next().unwrap_or_default();
        match launcher::serve(&id) {
            Some(Ok(())) => return,
            Some(Err(error)) => eprintln!("{id}: {error}"),
            None => eprintln!("no app is called {id:?}"),
        }
        std::process::exit(1);
    }
    serve();
}

#[tokio::main]
async fn serve() {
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

    // During development the display is rebuilt often, so the browser must
    // not serve stale files from its cache. Remote images may be cached.
    let static_files = SetResponseHeader::overriding(
        ServeDir::new(&config.web_dir),
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache"),
    );
    let remote_images = RemoteImages::new(IMAGES);
    remote_images.prefetch(IMAGES);
    let app = Router::new()
        .route("/ws", get(upgrade))
        .merge(remote_images.routes(IMAGES))
        .fallback_service(static_files);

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

async fn upgrade(headers: HeaderMap, socket: WebSocketUpgrade) -> Response {
    if !origin::allowed(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    socket.on_upgrade(|socket| {
        run_session(socket, Session::new(launcher::Launcher::with_processes()))
    })
}

/// Runs one session until the display disconnects.
async fn run_session(mut socket: WebSocket, mut session: Session) {
    // The display's first message is its viewport. Wait for it so that the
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

    // The interval can change, for example when the launcher opens an app
    // that ticks, so it is checked after every event.
    let mut interval = None;
    let mut ticker = None;
    loop {
        if session.tick_interval() != interval {
            interval = session.tick_interval();
            ticker = interval.map(|interval| {
                let mut ticker = tokio::time::interval(interval);
                // After a slow send, tick once, not once per missed tick.
                ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                ticker.reset();
                ticker
            });
        }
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
                eprintln!("dropped a message from the display: {error}");
            }
            true
        }
        Message::Close(_) => false,
        Message::Text(_) | Message::Ping(_) | Message::Pong(_) => true,
    }
}

/// Sends whatever the app changed. Fails if the display has not taken the
/// message within [`SEND_TIMEOUT`], so that a display that stops reading
/// does not hold its session forever.
async fn flush(socket: &mut WebSocket, session: &mut Session) -> Result<(), axum::Error> {
    match session.take_message() {
        Some(bytes) => {
            let send = socket.send(Message::Binary(bytes.into()));
            tokio::time::timeout(SEND_TIMEOUT, send)
                .await
                .unwrap_or_else(|_| Err(axum::Error::new("the display stopped reading")))
        }
        None => Ok(()),
    }
}
