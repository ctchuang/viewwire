//! Running an app as a process of its own, for a host in another process.
//!
//! The host starts the app with one end of a connected pair of Unix domain
//! sockets as its standard input. A socket carries bytes both ways, so the
//! app reads and writes on that one descriptor, and its standard output
//! and standard error stay free for logs. Messages are framed as
//! [`stream`](crate::stream) describes.

use std::io::{self, ErrorKind, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use crate::stream::{Frames, frame};
use crate::{IntoSceneGraphApp, Session};

/// How long to wait for the host to report the viewport before building
/// the app's first UI anyway.
const VIEWPORT_TIMEOUT: Duration = Duration::from_secs(2);
/// How long a message may wait for the host to take it before the app
/// gives up.
const SEND_TIMEOUT: Duration = Duration::from_secs(30);

/// Runs `app` for the host at the other end of standard input, until the
/// host closes it. An app's `main` needs nothing else.
///
/// Fails at once if standard input is not a socket, as when the program is
/// started from a shell.
pub fn serve_on_stdin(app: impl IntoSceneGraphApp) -> io::Result<()> {
    let stdin = io::stdin().as_fd().try_clone_to_owned()?;
    let stream = UnixStream::from(stdin);
    // Fails on anything but a socket.
    stream.peer_addr()?;
    serve(stream, app)
}

/// Runs `app` for the host at the other end of `stream`, until the host
/// closes it.
pub fn serve(mut stream: UnixStream, app: impl IntoSceneGraphApp) -> io::Result<()> {
    let mut session = Session::new(app);
    let mut frames = Frames::new();
    stream.set_write_timeout(Some(SEND_TIMEOUT))?;

    // The host's first message is its viewport. Wait for it so that the
    // first UI is laid out for the right size.
    let deadline = Instant::now() + VIEWPORT_TIMEOUT;
    let mut started = false;
    let mut next_tick: Option<Instant> = None;
    let mut interval = None;
    loop {
        let wake = if started { next_tick } else { Some(deadline) };
        let closed = !read(&mut stream, &mut frames, wake)?;
        let mut received = false;
        while let Some(message) = frames.next_message().map_err(io::Error::other)? {
            received = true;
            if let Err(error) = session.handle_message(&message) {
                eprintln!("dropped a message from the host: {error}");
            }
        }
        if closed {
            return Ok(());
        }
        if !started {
            if !received && Instant::now() < deadline {
                continue;
            }
            started = true;
            session.start();
        } else if next_tick.is_some_and(|at| Instant::now() >= at) {
            session.tick();
            // After a slow send, tick once, not once per missed tick.
            next_tick = interval.map(|interval| Instant::now() + interval);
        }
        // The interval can change, for example when an animation ends.
        if session.tick_interval() != interval {
            interval = session.tick_interval();
            next_tick = interval.map(|interval| Instant::now() + interval);
        }
        if let Some(message) = session.take_message() {
            stream.write_all(&frame(&message).map_err(io::Error::other)?)?;
        }
    }
}

/// Reads what has arrived into `frames`, waiting for something until
/// `wake`, or forever without one. Returns false once the host has closed
/// the stream.
fn read(stream: &mut UnixStream, frames: &mut Frames, wake: Option<Instant>) -> io::Result<bool> {
    let timeout = match wake {
        Some(wake) => {
            let left = wake.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(true);
            }
            Some(left)
        }
        None => None,
    };
    stream.set_read_timeout(timeout)?;
    let mut buffer = [0; 16 * 1024];
    match stream.read(&mut buffer) {
        Ok(0) => Ok(false),
        Ok(len) => {
            frames.push(&buffer[..len]);
            Ok(true)
        }
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
            ) =>
        {
            Ok(true)
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use prost::Message;
    use viewwire_protocol::v1::{
        AppToDisplay, DisplayToApp, Viewport, app_to_display, display_to_app,
    };

    use super::*;
    use crate::{Props, SceneGraphApp, SceneProxy, rect};

    /// Shows a root the size of its viewport, and replaces it on every
    /// tick.
    struct Blinker;

    impl SceneGraphApp for Blinker {
        fn start(&mut self, ui: &mut SceneProxy) {
            let (width, height) = ui.viewport();
            let root = ui.create_layer(Props::new().frame(rect(0.0, 0.0, width, height)));
            ui.set_root(root);
        }

        fn tick_interval(&self) -> Option<Duration> {
            Some(Duration::from_millis(5))
        }

        fn tick(&mut self, ui: &mut SceneProxy) {
            self.start(ui);
        }
    }

    /// The next message from the app, as the host reads it.
    fn next(host: &mut UnixStream, frames: &mut Frames) -> AppToDisplay {
        loop {
            if let Some(message) = frames.next_message().unwrap() {
                return AppToDisplay::decode(&message[..]).unwrap();
            }
            let mut buffer = [0; 4096];
            let len = host.read(&mut buffer).unwrap();
            assert_ne!(len, 0, "the app closed the stream");
            frames.push(&buffer[..len]);
        }
    }

    #[test]
    fn an_app_is_served_over_a_socket_until_the_host_closes_it() {
        let (mut host, app) = UnixStream::pair().unwrap();
        let served = std::thread::spawn(move || {
            let blinker: Box<dyn SceneGraphApp> = Box::new(Blinker);
            serve(app, blinker)
        });

        // The viewport arrives in two pieces, and the first UI is for it.
        let viewport = display_to_app::Body::Viewport(Viewport {
            width: 320.0,
            height: 240.0,
        });
        let message = DisplayToApp {
            body: Some(viewport),
        };
        let bytes = frame(&message.encode_to_vec()).unwrap();
        host.write_all(&bytes[..3]).unwrap();
        host.write_all(&bytes[3..]).unwrap();

        let mut frames = Frames::new();
        let width = |message: AppToDisplay| {
            let Some(app_to_display::Body::Transaction(transaction)) = message.body else {
                panic!("not a transaction");
            };
            let Some(viewwire_protocol::v1::operation::Kind::SetLayer(set)) =
                &transaction.operations[0].kind
            else {
                panic!("not a layer");
            };
            set.properties.as_ref().unwrap().frame.unwrap().width
        };
        assert_eq!(width(next(&mut host, &mut frames)), 320.0);
        // Ticks arrive without the host saying anything.
        assert_eq!(width(next(&mut host, &mut frames)), 320.0);

        drop(host);
        served.join().unwrap().unwrap();
    }
}
