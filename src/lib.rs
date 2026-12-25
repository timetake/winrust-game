//! The platform-free part of rs-game: parsing launcher data into a game list, and grid navigation.
//! Everything here is plain Rust, so `cargo test` runs it on any OS.
/// alpha.76: what every `--version` prints after the program's name: the version, the git commit and the compiler, so a
/// result file or a support question names the exact build (both come from build.rs).
pub const BUILD: &str = concat!(env!("CARGO_PKG_VERSION"), " (commit ", env!("WINRUST_COMMIT"), ", ", env!("WINRUST_RUSTC"), ")");

pub mod bench;
pub mod display;
pub mod env;
#[cfg(windows)]
pub mod gpu;
pub mod inventory;
pub mod library;
pub mod menu;
pub mod nav;
#[cfg(windows)]
pub mod present;

/// alpha.163: GPU scheduling across GPUs as one word: on when any GPU has it on (the game's GPU is the one that counts,
/// and a second GPU that cannot do it does not change that), off when one could and none has it, else unsupported.
pub fn gpu_word(gpus: &[(bool, bool)]) -> &'static str {
    if gpus.iter().any(|g| g.1) {
        "on"
    } else if gpus.iter().any(|g| g.0) {
        "off"
    } else {
        "unsupported"
    }
}

#[test]
fn gpu_scheduling_word() {
    assert_eq!(gpu_word(&[(true, true), (false, false)]), "on");
    assert_eq!(gpu_word(&[(false, false), (true, false)]), "off");
    assert_eq!(gpu_word(&[]), "unsupported");
}
pub mod quick;
pub mod replay;
#[cfg(windows)]
pub mod sched;
pub mod session;
pub mod stats;
pub mod tune;
pub mod vdf;
pub mod vhd;
pub mod watch;
