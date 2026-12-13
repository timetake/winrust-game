//! The platform-free part of rs-game: parsing launcher data into a game list, and grid navigation.
//! Everything here is plain Rust, so `cargo test` runs it on any OS.
pub mod bench;
pub mod display;
pub mod env;
pub mod library;
pub mod menu;
pub mod nav;
pub mod quick;
pub mod replay;
pub mod session;
pub mod stats;
pub mod tune;
pub mod vdf;
pub mod vhd;
pub mod watch;
