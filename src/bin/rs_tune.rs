//! rs-tune: the reversible trimming profile. Nothing changes without `--yes`, and `restore` puts every change back.
//!
//! `rs-tune list [safe|recommended|aggressive]`     what the tier would change on this machine (read-only)
//! `rs-tune apply <tier> [--yes]`                   without --yes only prints the plan; with it (as admin) changes start modes
//! `rs-tune restore`                                puts back every recorded start mode, newest first
//! `rs-tune check`                                  anti-cheat prerequisites; exit code 1 when one is broken or was lost
//!
//! Every change is written to a journal (WinRust's format, in Program Files so only an admin can edit it) before it is made.

#[cfg(windows)]
fn main() {
    std::process::exit(win::main(std::env::args().skip(1).collect()));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("rs-tune runs on Windows only");
}

#[cfg(windows)]
mod win {
    use std::fs;
    use std::io::Write;
    use std::path::PathBuf;
    use winrust_common::journal::{Entry, parse_all};
    use winrust_common::svc;
    use winrust_game::tune::{Guard, KEEP, SERVICES, Tier, plan};

    fn dir() -> PathBuf {
        PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into())).join(r"WinRust\journal")
    }
    fn journal() -> PathBuf {
        dir().join("game-tune.txt")
    }
    fn baseline() -> PathBuf {
        dir().join("game-tune-guard.txt")
    }

    fn current(name: &str) -> Option<String> {
        svc::start_mode(name).map(str::to_owned)
    }

    fn entries() -> Result<Vec<Entry>, String> {
        match fs::read_to_string(journal()) {
            Ok(t) => parse_all(&t).map_err(|l| format!("{}: bad line {l}", journal().display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
            Err(e) => Err(format!("{}: {e}", journal().display())),
        }
    }

    /// Writes the old mode down before the change; a service already in the journal keeps its original.
    fn record(e: Entry) -> Result<(), String> {
        if entries()?.iter().any(|x| x.same(&e)) {
            return Ok(());
        }
        let line = e.line().ok_or("cannot record the old start mode")?;
        fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
        let mut f =
            fs::OpenOptions::new().create(true).append(true).open(journal()).map_err(|e| format!("{}: {e}", journal().display()))?;
        writeln!(f, "{line}").and_then(|_| f.sync_all()).map_err(|e| e.to_string())
    }

    mod guard {
        use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
        use windows_sys::Win32::System::TpmBaseServices::{TPM_DEVICE_INFO, Tbsi_GetDeviceInfo};
        use winrust_game::tune::Guard;

        #[link(name = "ntdll")]
        unsafe extern "system" {
            fn NtQuerySystemInformation(class: u32, info: *mut core::ffi::c_void, len: u32, ret: *mut u32) -> i32;
        }

        pub fn read() -> Guard {
            // SYSTEM_CODEINTEGRITY_INFORMATION (class 103): { Length, CodeIntegrityOptions }
            let mut ci = [8u32, 0];
            unsafe { NtQuerySystemInformation(103, ci.as_mut_ptr().cast(), 8, std::ptr::null_mut()) };
            let key: Vec<u16> = r"SYSTEM\CurrentControlSet\Control\SecureBoot\State".encode_utf16().chain([0]).collect();
            let name: Vec<u16> = "UEFISecureBootEnabled".encode_utf16().chain([0]).collect();
            let (mut sb, mut len) = (0u32, 4u32);
            unsafe {
                RegGetValueW(
                    HKEY_LOCAL_MACHINE,
                    key.as_ptr(),
                    name.as_ptr(),
                    RRF_RT_REG_DWORD,
                    std::ptr::null_mut(),
                    (&mut sb as *mut u32).cast(),
                    &mut len,
                )
            };
            let mut tpm = TPM_DEVICE_INFO { structVersion: 1, ..Default::default() };
            let tpm2 = unsafe { Tbsi_GetDeviceInfo(size_of::<TPM_DEVICE_INFO>() as u32, (&mut tpm as *mut TPM_DEVICE_INFO).cast()) } == 0
                && tpm.tpmVersion == 2;
            Guard::new(ci[1], sb == 1, tpm2)
        }
    }

    fn tier(args: &[String], i: usize, default: Option<Tier>) -> Result<Tier, String> {
        args.get(i).and_then(|t| Tier::parse(t)).or(default).ok_or_else(|| "tier: safe, recommended or aggressive".to_owned())
    }

    fn check() -> i32 {
        let g = guard::read();
        let before = fs::read_to_string(baseline()).ok().and_then(|t| Guard::parse(t.trim()));
        println!("{}", g.line());
        if let Some(b) = before {
            println!("before rs-tune: {}", b.line());
        }
        let p = g.problems(before);
        for x in &p {
            println!("PROBLEM: {x}");
        }
        if !g.hvci || !g.secure_boot || !g.tpm2 {
            println!("note: Vanguard may require Secure Boot, TPM 2.0 and memory integrity (HVCI); rs-tune never changes them");
        }
        i32::from(!p.is_empty())
    }

    fn run(args: &[String]) -> Result<i32, String> {
        match args.first().map(String::as_str) {
            Some("--version") => println!("rs-tune {}", env!("CARGO_PKG_VERSION")),
            Some("list") => {
                let t = tier(args, 1, Some(Tier::Recommended))?;
                let todo = plan(t, current);
                println!("tier {} on this machine: {} change(s), applied after a restart\n", t.name(), todo.len());
                for s in SERVICES.iter().filter(|s| s.tier <= t) {
                    let now = current(s.name);
                    let mark = if todo.iter().any(|(x, _)| x.name == s.name) { "*" } else { " " };
                    println!(
                        "{mark} {:<20} {:<12} -> {:<9} [{}] {}；代价：{}",
                        s.name,
                        now.as_deref().unwrap_or("(none)"),
                        s.to,
                        s.tier.name(),
                        s.why,
                        s.cost
                    );
                }
                println!("\n* = would change. never touched: {}", KEEP.iter().map(|k| k.0).collect::<Vec<_>>().join(", "));
            }
            Some("apply") => {
                let t = tier(args, 1, None)?;
                let todo = plan(t, current);
                if !args.iter().any(|a| a == "--yes") {
                    for (s, from) in &todo {
                        println!("would set {} {from} -> {}", s.name, s.to);
                    }
                    println!("dry run: nothing changed. Run `rs-tune apply {} --yes` as administrator to apply.", t.name());
                    return Ok(0);
                }
                let g = guard::read();
                if !baseline().exists() {
                    fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
                    fs::write(baseline(), g.line() + "\n").map_err(|e| format!("{}: {e}", baseline().display()))?;
                }
                let mut failed = vec![];
                for (s, from) in &todo {
                    record(Entry::Svc { name: s.name.into(), mode: from.clone() })?;
                    if svc::set_start(s.name, s.to) {
                        println!("set {} {from} -> {}", s.name, s.to);
                    } else {
                        failed.push(s.name);
                    }
                }
                if !failed.is_empty() {
                    println!("could not change (run as administrator?): {}", failed.join(", "));
                }
                println!("{} change(s) recorded in {}; undo: rs-tune restore", todo.len() - failed.len(), journal().display());
                return Ok(i32::from(!failed.is_empty()));
            }
            Some("restore") => {
                let mut failed = vec![];
                for e in entries()?.iter().rev() {
                    if let Entry::Svc { name, mode } = e {
                        if svc::start_mode(name).is_none() || svc::set_start(name, mode) {
                            println!("restored {name} -> {mode}");
                        } else {
                            failed.push(name.clone());
                        }
                    }
                }
                if !failed.is_empty() {
                    return Err(format!(
                        "could not restore (run as administrator?): {}; the journal is kept for a retry",
                        failed.join(", ")
                    ));
                }
                let _ = fs::remove_file(journal());
                let _ = fs::remove_file(baseline());
                println!("everything restored");
            }
            Some("check") => return Ok(check()),
            _ => {
                eprintln!("usage: rs-tune list [tier] | apply <safe|recommended|aggressive> [--yes] | restore | check");
                return Ok(2);
            }
        }
        Ok(0)
    }

    pub fn main(args: Vec<String>) -> i32 {
        run(&args).unwrap_or_else(|e| {
            eprintln!("rs-tune: {e}");
            1
        })
    }
}
