//! Test server for the ViewWire web display.
//!
//! Serves the static display files and, on the same port, a WebSocket at
//! `/ws`. Each WebSocket connection gets a launcher process of its own, a
//! home screen that opens the example apps, each in a process of its own
//! too. Images the apps show that are
//! published elsewhere are downloaded and served by [`remote_images`].

mod calculator;
mod cards;
mod controls;
mod launcher;
mod list;
mod origin;
mod process;
mod relay;
mod remote_images;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::Command;

use axum::Router;
use axum::extract::ws::WebSocketUpgrade;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use relay::Process;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeader;

use remote_images::{IMAGES, RemoteImages};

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
    // The server starts this program again as the launcher of each
    // connection, and a launcher starts it again for each app it opens.
    let mut args = std::env::args().skip(1);
    let served = match args.next().as_deref() {
        Some("--launcher") => {
            viewwire_sdk::serve::serve_on_stdin(launcher::Launcher::with_processes())
        }
        Some("--app") => {
            let id = args.next().unwrap_or_default();
            launcher::serve(&id).unwrap_or_else(|| {
                eprintln!("no app is called {id:?}");
                std::process::exit(2);
            })
        }
        _ => return serve(),
    };
    if let Err(error) = served {
        eprintln!("{error}");
        std::process::exit(1);
    }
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
    // This program again, as the launcher of this connection alone.
    let launcher = std::env::current_exe()
        .and_then(|program| Process::spawn(Command::new(program).arg("--launcher")));
    match launcher {
        Ok(launcher) => socket.on_upgrade(|socket| relay::run(socket, launcher)),
        Err(error) => {
            eprintln!("cannot start a launcher: {error}");
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}
