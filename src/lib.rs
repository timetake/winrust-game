//! The platform-free part of rs-game: parsing launcher data into a game list, and grid navigation.
//! Everything here is plain Rust, so `cargo test` runs it on any OS.
/// alpha.76: what every `--version` prints after the program's name: the version, the git commit and the compiler, so a
/// result file or a support question names the exact build (both come from build.rs).
pub const BUILD: &str = concat!(env!("CARGO_PKG_VERSION"), " (commit ", env!("WINRUST_COMMIT"), ", ", env!("WINRUST_RUSTC"), ")");

pub mod bench;
pub mod display;
pub mod env;
pub mod inventory;
pub mod library;
pub mod menu;
pub mod nav;
#[cfg(windows)]
pub mod present;
pub mod quick;
pub mod replay;
pub mod session;
pub mod stats;
pub mod tune;
pub mod vdf;
pub mod vhd;
pub mod watch;
