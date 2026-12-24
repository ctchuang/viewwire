//! One launcher process for each display that connects.
//!
//! The server does not run the launcher itself. For each WebSocket it
//! starts a launcher as a child process, with one end of a connected pair
//! of Unix domain sockets as the child's standard input, and passes
//! messages between the two without looking into them. Users are thereby
//! kept apart by the operating system: no process holds the state of two.
//! There is no login yet, so every connection counts as another user.

use std::io;
use std::os::fd::OwnedFd;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use viewwire_sdk::stream::{Frames, frame};

/// How long a message may wait for the display to take it before the
/// session ends, so that a display that stops reading does not hold its
/// launcher forever.
const SEND_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a child may take to exit after its socket closed before it is
/// killed.
const EXIT_TIMEOUT: Duration = Duration::from_secs(2);

/// A child process speaking the protocol on its standard input.
pub struct Process {
    child: Child,
    stream: UnixStream,
    frames: Frames,
}

impl Process {
    /// Starts `command` with a socket as its standard input. Call it
    /// inside the Tokio runtime.
    pub fn spawn(command: &mut Command) -> io::Result<Process> {
        let (ours, theirs) = std::os::unix::net::UnixStream::pair()?;
        ours.set_nonblocking(true)?;
        let stream = UnixStream::from_std(ours)?;
        let child = command.stdin(Stdio::from(OwnedFd::from(theirs))).spawn()?;
        Ok(Process {
            child,
            stream,
            frames: Frames::new(),
        })
    }

    /// Sends one message to the child.
    pub async fn send(&mut self, message: &[u8]) -> io::Result<()> {
        let bytes = frame(message).map_err(io::Error::other)?;
        self.stream.write_all(&bytes).await
    }

    /// The child's next message, or `None` once it has closed its socket.
    /// If the future is dropped before it is ready, no message is lost.
    pub async fn receive(&mut self) -> io::Result<Option<Vec<u8>>> {
        let mut buffer = [0; 16 * 1024];
        loop {
            if let Some(message) = self.frames.next_message().map_err(io::Error::other)? {
                return Ok(Some(message));
            }
            // Reading is all that waits here, and it either completes or
            // has taken nothing from the socket.
            let len = self.stream.read(&mut buffer).await?;
            if len == 0 {
                return Ok(None);
            }
            self.frames.push(&buffer[..len]);
        }
    }

    /// Closes the socket, which tells the child to exit, and kills it if
    /// it has not within [`EXIT_TIMEOUT`]. Returns once the child is gone.
    pub async fn stop(self) {
        let Process {
            mut child, stream, ..
        } = self;
        drop(stream);
        let reap = move || {
            let deadline = std::time::Instant::now() + EXIT_TIMEOUT;
            while let Ok(None) = child.try_wait() {
                if std::time::Instant::now() >= deadline {
                    // Fails if the child has just exited, which is as good.
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        let _ = tokio::task::spawn_blocking(reap).await;
    }
}

/// Passes messages between a display and the launcher process started for
/// it, until either goes away.
pub async fn run(mut socket: WebSocket, mut launcher: Process) {
    loop {
        tokio::select! {
            message = socket.recv() => match message {
                Some(Ok(Message::Binary(bytes))) => {
                    if let Err(error) = launcher.send(&bytes).await {
                        eprintln!("launcher {}: {error}", launcher.child.id());
                        break;
                    }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                Some(Ok(Message::Text(_) | Message::Ping(_) | Message::Pong(_))) => {}
            },
            message = launcher.receive() => match message {
                Ok(Some(bytes)) => {
                    let send = socket.send(Message::Binary(bytes.into()));
                    match tokio::time::timeout(SEND_TIMEOUT, send).await {
                        Ok(Ok(())) => {}
                        _ => break,
                    }
                }
                Ok(None) => {
                    eprintln!("launcher {} exited", launcher.child.id());
                    break;
                }
                Err(error) => {
                    eprintln!("launcher {}: {error}", launcher.child.id());
                    break;
                }
            },
        }
    }
    launcher.stop().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A child that writes back whatever it reads from its socket.
    fn echo() -> Process {
        Process::spawn(Command::new("sh").args(["-c", "cat <&0 >&0"])).unwrap()
    }

    fn exists(pid: u32) -> bool {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }

    #[tokio::test]
    async fn messages_travel_to_a_child_and_back() {
        let mut process = echo();
        let large = vec![7; 1024 * 1024];
        process.send(b"first").await.unwrap();
        assert_eq!(process.receive().await.unwrap().unwrap(), b"first");
        // Larger than the socket's buffer: the child must read while this
        // side still writes, so the two run together.
        let pid = process.child.id();
        let (mut reader, mut writer) = process.stream.into_split();
        let bytes = frame(&large).unwrap();
        let write = async { writer.write_all(&bytes).await.unwrap() };
        let read = async {
            let mut back = vec![0; bytes.len()];
            reader.read_exact(&mut back).await.unwrap();
            back
        };
        let ((), back) = tokio::join!(write, read);
        assert_eq!(back, bytes);
        assert!(exists(pid));
    }

    #[tokio::test]
    async fn a_child_that_exits_ends_its_messages() {
        let mut process = Process::spawn(&mut Command::new("true")).unwrap();
        assert_eq!(process.receive().await.unwrap(), None);
    }

    #[tokio::test]
    async fn stopping_closes_the_socket_and_waits_for_the_child() {
        // `cat` exits when its input closes.
        let process = echo();
        let pid = process.child.id();
        process.stop().await;
        assert!(!exists(pid));

        // A child that ignores its input is killed.
        let process = Process::spawn(Command::new("sleep").arg("60")).unwrap();
        let pid = process.child.id();
        process.stop().await;
        assert!(!exists(pid));
    }
}
