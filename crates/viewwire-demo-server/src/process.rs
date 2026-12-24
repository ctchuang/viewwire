//! Apps that run as processes of their own.
//!
//! The launcher starts an app as a child process, with one end of a
//! connected pair of Unix domain sockets as the child's standard input, and
//! speaks the ViewWire protocol with it over the other end. The child runs
//! `viewwire_sdk::serve`; here a [`ProcessLink`] gives a
//! [`RemoteApp`](viewwire_sdk::RemoteApp) the child's messages.

use std::io::{self, ErrorKind, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};

use viewwire_sdk::stream::{Frames, frame};
use viewwire_sdk::{Link, RemoteError};

/// How many bytes may wait for a child that is not reading before it is
/// stopped.
const MAX_PENDING: usize = 4 * 1024 * 1024;

/// A child process and the socket to it. Dropping it stops the child.
pub struct ProcessLink {
    child: Child,
    stream: UnixStream,
    frames: Frames,
    /// Bytes the socket has not taken yet.
    pending: Vec<u8>,
    closed: bool,
}

impl ProcessLink {
    /// Starts `command` with a socket as its standard input.
    pub fn spawn(command: &mut Command) -> io::Result<ProcessLink> {
        // Both ends are closed on exec, so a child gets only its own
        // socket, as its standard input, and none of its siblings'.
        let (ours, theirs) = UnixStream::pair()?;
        ours.set_nonblocking(true)?;
        let child = command.stdin(Stdio::from(OwnedFd::from(theirs))).spawn()?;
        Ok(ProcessLink {
            child,
            stream: ours,
            frames: Frames::new(),
            pending: Vec::new(),
            closed: false,
        })
    }

    /// Whether the child has exited or been stopped.
    #[cfg(test)]
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Stops the child, if it still runs.
    fn close(&mut self, why: &str) {
        if self.closed {
            return;
        }
        self.closed = true;
        eprintln!("app process {} stopped: {why}", self.child.id());
        // Fails if the child has exited already, which is as good.
        let _ = self.child.kill();
        // Collects the child, so that it does not stay as a zombie.
        let _ = self.child.wait();
    }

    /// Writes as much of what is pending as the socket takes now.
    fn flush(&mut self) {
        while !self.closed && !self.pending.is_empty() {
            match self.stream.write(&self.pending) {
                Ok(0) => self.close("its socket takes no more"),
                Ok(len) => {
                    self.pending.drain(..len);
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => self.close(&error.to_string()),
            }
        }
        if self.pending.len() > MAX_PENDING {
            self.close("it does not read its messages");
        }
    }

    /// Reads what the child has written so far.
    fn fill(&mut self) {
        let mut buffer = [0; 16 * 1024];
        while !self.closed {
            match self.stream.read(&mut buffer) {
                Ok(0) => self.close("it closed its socket"),
                Ok(len) => self.frames.push(&buffer[..len]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => self.close(&error.to_string()),
            }
        }
    }
}

impl Link for ProcessLink {
    fn send(&mut self, message: Vec<u8>) {
        if self.closed {
            return;
        }
        match frame(&message) {
            Ok(bytes) => self.pending.extend(bytes),
            Err(error) => self.close(&error.to_string()),
        }
        self.flush();
    }

    fn receive(&mut self) -> Option<Vec<u8>> {
        self.flush();
        loop {
            if self.closed {
                return None;
            }
            match self.frames.next_message() {
                Ok(Some(message)) => return Some(message),
                Ok(None) => {}
                Err(error) => {
                    self.close(&error.to_string());
                    return None;
                }
            }
            let before = self.frames.pending_len();
            self.fill();
            if self.frames.pending_len() == before {
                return None;
            }
        }
    }

    fn failed(&mut self, error: &RemoteError) {
        self.close(&error.to_string());
    }
}

impl Drop for ProcessLink {
    fn drop(&mut self) {
        self.close("its app was closed");
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    /// Waits for `link` to have a message or to close.
    fn wait(link: &mut ProcessLink) -> Option<Vec<u8>> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(message) = link.receive() {
                return Some(message);
            }
            if link.is_closed() {
                return None;
            }
            assert!(Instant::now() < deadline, "the child said nothing");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// A child that writes back whatever it reads from its socket.
    fn echo() -> ProcessLink {
        ProcessLink::spawn(Command::new("sh").args(["-c", "cat <&0 >&0"])).unwrap()
    }

    #[test]
    fn messages_travel_to_a_child_and_back() {
        let mut link = echo();
        link.send(b"first".to_vec());
        // Larger than the socket's buffer, so it is sent in pieces.
        let large = vec![7; 1024 * 1024];
        link.send(large.clone());
        assert_eq!(wait(&mut link).unwrap(), b"first");
        assert_eq!(wait(&mut link).unwrap(), large);
        assert_eq!(link.receive(), None);
        assert!(!link.is_closed());
    }

    #[test]
    fn a_child_that_exits_closes_the_link() {
        let mut link = ProcessLink::spawn(&mut Command::new("true")).unwrap();
        assert_eq!(wait(&mut link), None);
        assert!(link.is_closed());
        // Nothing happens to what is sent afterwards.
        link.send(b"late".to_vec());
        assert_eq!(link.receive(), None);
    }

    #[test]
    fn dropping_the_link_stops_the_child() {
        let link = echo();
        let pid = link.child.id();
        drop(link);
        // The child was collected, so its process is gone.
        assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    }

    #[test]
    fn a_child_that_does_not_read_is_stopped() {
        let mut link = ProcessLink::spawn(Command::new("sleep").arg("60")).unwrap();
        for _ in 0..6 {
            link.send(vec![0; 1024 * 1024]);
        }
        assert!(link.is_closed());
    }
}
