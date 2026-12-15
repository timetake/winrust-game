// v2.0 (alpha.72): the git commit the programs are built from, for rs-vhd's build.txt and `rs-vhd --version`, so an
// image says which source to rebuild to check its programs (docs/reproducible.md). "unknown" outside a git checkout.
fn main() {
    let commit = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| s.len() == 40)
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=WINRUST_COMMIT={commit}");
    // alpha.73: and the compiler (`rustc -V`), since the same commit only gives the same bytes with the same Rust
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let compiler = std::process::Command::new(rustc)
        .arg("-V")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| s.starts_with("rustc "))
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=WINRUST_RUSTC={compiler}");
    for p in [".git/HEAD", ".git/refs/heads", ".git/packed-refs"] {
        println!("cargo:rerun-if-changed={p}");
    }
}
