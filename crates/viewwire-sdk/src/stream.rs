//! Carrying messages over a byte stream.
//!
//! A transport such as WebSocket delivers whole messages. A byte stream,
//! such as a Unix domain socket between two processes, does not say where
//! one message ends, so each message is preceded by its length in bytes as
//! a 32-bit little-endian integer.
//!
//! Nothing here reads or writes: [`frame`] makes the bytes to write, and a
//! [`Frames`] is given the bytes that were read, in pieces of any size.

use std::fmt;

/// The longest message a stream carries, in bytes. A longer one cannot be
/// told from a stream that lost its place, so it ends the connection.
pub const MAX_MESSAGE_LEN: usize = 16 * 1024 * 1024;

/// The bytes of the length before each message.
const PREFIX_LEN: usize = 4;

/// A message's length says it is longer than [`MAX_MESSAGE_LEN`]. Nothing
/// after it in the stream can be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageTooLong {
    pub len: usize,
}

impl fmt::Display for MessageTooLong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a message of {} bytes is longer than the {MAX_MESSAGE_LEN} a stream carries",
            self.len
        )
    }
}

impl std::error::Error for MessageTooLong {}

/// The bytes to write to a stream for one message: its length, then the
/// message.
pub fn frame(message: &[u8]) -> Result<Vec<u8>, MessageTooLong> {
    if message.len() > MAX_MESSAGE_LEN {
        return Err(MessageTooLong { len: message.len() });
    }
    let mut bytes = Vec::with_capacity(PREFIX_LEN + message.len());
    // Fits: the limit is far below what 32 bits hold.
    bytes.extend_from_slice(&(message.len() as u32).to_le_bytes());
    bytes.extend_from_slice(message);
    Ok(bytes)
}

/// Finds the messages in the bytes read from a stream.
///
/// Everything from the other end is untrusted: a length is checked before
/// any memory is set aside for its message.
#[derive(Debug, Default)]
pub struct Frames {
    /// Bytes read that are not part of a whole message yet.
    pending: Vec<u8>,
}

impl Frames {
    pub fn new() -> Frames {
        Frames::default()
    }

    /// Adds bytes read from the stream.
    pub fn push(&mut self, bytes: &[u8]) {
        self.pending.extend_from_slice(bytes);
    }

    /// How many bytes have arrived that are not returned yet.
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// The next whole message, or `None` until more bytes arrive. After an
    /// error, close the stream.
    pub fn next_message(&mut self) -> Result<Option<Vec<u8>>, MessageTooLong> {
        let Some(prefix) = self.pending.first_chunk::<PREFIX_LEN>() else {
            return Ok(None);
        };
        let len = u32::from_le_bytes(*prefix) as usize;
        if len > MAX_MESSAGE_LEN {
            return Err(MessageTooLong { len });
        }
        let end = PREFIX_LEN + len;
        if self.pending.len() < end {
            return Ok(None);
        }
        let message = self.pending[PREFIX_LEN..end].to_vec();
        self.pending.drain(..end);
        Ok(Some(message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_preceded_by_its_length() {
        assert_eq!(frame(b"abc").unwrap(), [3, 0, 0, 0, b'a', b'b', b'c']);
        assert_eq!(frame(b"").unwrap(), [0, 0, 0, 0]);
    }

    #[test]
    fn messages_are_found_however_the_bytes_arrive() {
        let mut stream = frame(b"first").unwrap();
        stream.extend(frame(b"").unwrap());
        stream.extend(frame(b"third").unwrap());

        // All at once.
        let mut frames = Frames::new();
        frames.push(&stream);
        assert_eq!(frames.next_message().unwrap().unwrap(), b"first");
        assert_eq!(frames.next_message().unwrap().unwrap(), b"");
        assert_eq!(frames.next_message().unwrap().unwrap(), b"third");
        assert_eq!(frames.next_message().unwrap(), None);

        // A byte at a time.
        let mut frames = Frames::new();
        let mut found = Vec::new();
        for byte in &stream {
            frames.push(std::slice::from_ref(byte));
            while let Some(message) = frames.next_message().unwrap() {
                found.push(message);
            }
        }
        assert_eq!(found, [&b"first"[..], b"", b"third"]);
    }

    #[test]
    fn a_message_that_is_too_long_is_refused() {
        let too_long = vec![0; MAX_MESSAGE_LEN + 1];
        assert_eq!(
            frame(&too_long),
            Err(MessageTooLong {
                len: MAX_MESSAGE_LEN + 1
            })
        );
        assert!(frame(&too_long[1..]).is_ok());

        // The length alone is refused, before its message arrives.
        let mut frames = Frames::new();
        frames.push(&(MAX_MESSAGE_LEN as u32 + 1).to_le_bytes());
        assert_eq!(
            frames.next_message(),
            Err(MessageTooLong {
                len: MAX_MESSAGE_LEN + 1
            })
        );
    }
}
