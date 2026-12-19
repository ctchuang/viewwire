//! Rust types for the ViewWire protocol, generated from
//! `proto/viewwire/v1/viewwire.proto` at build time.

pub use prost::Message;

/// Version 1 of the protocol.
pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/viewwire.v1.rs"));
}
