//! Rust types for the ViewWire protocol, generated from
//! `proto/viewwire/v1/viewwire.proto` at build time.

pub use prost::Message;

/// Version 1 of the protocol.
// Generated code: the operation oneof holds messages of very different
// sizes, which is how prost represents it.
#[allow(clippy::large_enum_variant)]
pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/viewwire.v1.rs"));
}
