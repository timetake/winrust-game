//! rs-game: a full-screen game library for WinRust. Run with no arguments for the library; `--list` prints the games it
//! finds; `--render out.bmp` draws one frame with sample games into a picture (CI uses it to check the drawing).
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
#[macro_use]
extern crate winrust_common;

#[cfg(windows)]
mod covers;
#[cfg(windows)]
mod mode;
#[cfg(windows)]
mod pad;
#[cfg(windows)]
mod procs;
#[cfg(windows)]
mod scan;
#[cfg(windows)]
mod ui;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") => println!("rs-game {}", env!("CARGO_PKG_VERSION")),
        Some("--list") => {
            for g in scan::all() {
                println!("{}\t{}\t{}", g.source.label(), g.name, g.launch);
            }
        }
        Some("--running") => {
            // is any process running from this folder (what the library follows after a start)
            let dir = args.get(1).map(|d| d.to_lowercase()).unwrap_or_default();
            println!("{}", if procs::any_in(&dir) { "yes" } else { "no" });
        }
        Some("--render") => {
            let out = args.get(1).map_or("rs-game.bmp", String::as_str);
            let (w, h) =
                (args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1920), args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1080));
            if let Err(e) = ui::render_sample(out, w, h) {
                eprintln!("render failed: {e}");
                std::process::exit(1);
            }
        }
        _ => ui::run(),
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("rs-game runs on Windows only");
}
