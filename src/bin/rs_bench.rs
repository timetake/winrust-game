//! rs-bench: read-only measurements for the game environment. It changes nothing on the machine.
//!
//! `rs-bench idle [seconds] [--env ci|physical] [--label text] [--out file]`  system snapshot as JSON
//! `rs-bench frames <presentmon.csv> [--app game.exe] [--out file]`            frame-time statistics as JSON
//! `rs-bench diff <before.json> <after.json>`                                  change of every shared number
//! `rs-bench targets <stock-dir> <new-dir>`                                   METRICS.md idle targets met or not, from two `all` folders
//! `rs-bench ab a1.csv a2.csv .. vs b1.csv b2.csv .. [--app game.exe] [--replay]`  A/B over repeated PresentMon runs (or frames JSONs):
//!     means, spread, and whether the change is bigger than the spread
//! `rs-bench present [seconds] [--app game.exe] [--out file]`               (alpha.149) frame times from DXGI's own Present events,
//!     no PresentMon needed (administrator): the same JSON as `frames`, for `ab`; without --app, the program that presented most
//! `rs-bench asked [events.xml]`                                             (alpha.148) turned-off services something tried to start,
//!     from the System log, each with its group and the command that adds it back (add-on-demand on a minimal image)
//! `rs-bench boot [--file events.xml] [--out file]`                            last boot time and what Windows marked slow
//! `rs-bench drivers [--out file]`                                             drivers that start with Windows or run, with maker
//! `rs-bench services [--out file]`                                            services that start with Windows or run, with maker
//! `rs-bench dpc [seconds] [--out file]` | `rs-bench dpc <dpc.json>`                                      DPC and ISR run times in microseconds (kernel trace, admin),
//!     against Microsoft's 100 us / 25 us limits, with the drivers that ran longest
//! `rs-bench rank <idle.json>`                                               (M5) programs by memory and by CPU while idle, each marked
//!     stays (part of NT, security, anti-cheat), shell, service host, or candidate for a Rust replacement
//! `rs-bench memory [seconds] [--out file]` | `rs-bench memory <memory.json>`   hard page faults (disk reads), pages written out,
//!     available, standby and committed memory, one sample a second (PDH Memory counters; no administrator needed)
//! `rs-bench dwm [seconds] [--out file]` | `rs-bench dwm <dwm.json>`         the desktop compositor's CPU (percent of one core) and
//!     its GPU 3D engine, one sample a second (process times and PDH GPU Engine counters; no administrator needed)
//! `rs-bench all [seconds] [--out dir] [--label text]`                         drivers, services, boot, idle (60 s) and DPC/ISR into one folder,
//!     plus not-microsoft.txt: the running drivers and services, and the switched-on sign-in programs, from other makers

use winrust_game::bench::{
    ab, boot_report, diff, dpc_summary, dwm_summary, frame_stats, game_targets, js, list_diff, memory_summary, power_diff,
    presentmon_frames, presentmon_modes, rank, replay_targets, startup_diff, targets,
};
#[cfg(windows)]
use winrust_game::bench::{dpc_report, driver_report, dwm_report, memory_report, not_microsoft, service_report, startup_report};

fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn emit(json: &str, args: &[String]) {
    match opt(args, "--out") {
        Some(p) => std::fs::write(&p, format!("{json}\n")).unwrap_or_else(|e| fail(&format!("{p}: {e}"))),
        None => println!("{json}"),
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("rs-bench: {msg}");
    std::process::exit(1)
}

fn read(p: &str) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| fail(&format!("{p}: {e}")))
}

/// The frame statistics of one PresentMon CSV, as the JSON `rs-bench frames` writes.
fn frames_json(path: &str, app: Option<&str>) -> String {
    let ms = presentmon_frames(&read(path), app).unwrap_or_else(|e| fail(&format!("{path}: {e}")));
    let s = frame_stats(&ms).unwrap_or_else(|| fail(&format!("{path}: fewer than 10 frames")));
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let winrust_game::bench::Present { modes, composed, display: lat, input } = presentmon_modes(&read(path), app);
    let num = |v: Option<f64>| v.map_or("null".into(), |v| format!("{v:.2}"));
    let modes = modes.iter().map(|(m, p)| format!("{}: {p:.1}", js(m))).collect::<Vec<_>>().join(", ");
    format!(
        "{{\n  \"tool\": \"rs-bench {}\",\n  \"kind\": \"frames\",\n  \"file\": {},\n  \"app\": {},\n  \"frames\": {},\n  \"avg_fps\": {:.1},\n  \"low1_fps\": {:.1},\n  \"low01_fps\": {:.1},\n  \"p50_ms\": {:.2},\n  \"p99_ms\": {:.2},\n  \"stdev_ms\": {:.2},\n  \"stutters\": {},\n  \"composed_pct\": {},\n  \"display_latency_ms\": {},\n  \"input_latency_ms\": {},\n  \"present_modes\": {{{modes}}}\n}}",
        env!("CARGO_PKG_VERSION"),
        js(name),
        js(app.unwrap_or("")),
        s.frames,
        s.avg_fps,
        s.low1_fps,
        s.low01_fps,
        s.p50_ms,
        s.p99_ms,
        s.stdev_ms,
        s.stutters,
        num(composed),
        num(lat),
        num(input)
    )
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") => println!("rs-bench {}", winrust_game::BUILD),
        #[cfg(windows)]
        Some("idle") => {
            let secs = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(30u64);
            let env = opt(&args, "--env").unwrap_or_else(|| "unknown".into());
            emit(&sys::idle(secs, &env, &opt(&args, "--label").unwrap_or_default()), &args);
        }
        Some("frames") => {
            let path = args.get(1).unwrap_or_else(|| fail("frames needs a PresentMon CSV"));
            #[cfg_attr(not(windows), allow(unused_mut))]
            let mut j = frames_json(path, opt(&args, "--app").as_deref());
            // --plan-now (alpha.104, frames.cmd right after PresentMon): the power plan the run was recorded on
            #[cfg(windows)]
            if args.iter().any(|a| a == "--plan-now") {
                j = j.replacen(
                    "\"kind\": \"frames\",\n",
                    &format!("\"kind\": \"frames\",\n  \"power_plan\": {},\n", js(&sys::power_plan())),
                    1,
                );
            }
            emit(&j, &args);
        }
        // the summary lines of a saved dpc.json
        Some("dpc") if args.get(1).is_some_and(|p| std::path::Path::new(p).is_file()) => {
            dpc_summary(&read(&args[1])).iter().for_each(|l| println!("{l}"))
        }
        // DPC and ISR run times for a while (administrator prompt); the summary lines go to the screen
        #[cfg(windows)]
        Some("dpc") => {
            let secs = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(30u64);
            let (all, lost) = sys::dpc(secs).unwrap_or_else(|e| fail(&e));
            let j = dpc_report(secs as f64, &all, lost, env!("CARGO_PKG_VERSION"));
            emit(&j, &args);
            for l in dpc_summary(&j) {
                eprintln!("{l}");
            }
        }
        Some("memory") if args.get(1).is_some_and(|p| std::path::Path::new(p).is_file()) => {
            memory_summary(&read(&args[1])).iter().for_each(|l| println!("{l}"))
        }
        #[cfg(windows)]
        Some("memory") => {
            let secs = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(30u64);
            let j = memory_report(&sys::memory(secs).unwrap_or_else(|e| fail(&e)), env!("CARGO_PKG_VERSION"));
            emit(&j, &args);
            memory_summary(&j).iter().for_each(|l| eprintln!("{l}"));
        }
        Some("dwm") if args.get(1).is_some_and(|p| std::path::Path::new(p).is_file()) => {
            dwm_summary(&read(&args[1])).iter().for_each(|l| println!("{l}"))
        }
        #[cfg(windows)]
        Some("dwm") => {
            let secs = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(30u64);
            let j = dwm_report(&sys::dwm(secs).unwrap_or_else(|e| fail(&e)), env!("CARGO_PKG_VERSION"));
            emit(&j, &args);
            dwm_summary(&j).iter().for_each(|l| eprintln!("{l}"));
        }
        // M5 (alpha.114): programs by memory and idle CPU, each marked stays / shell / service host / candidate
        Some("rank") if args.len() >= 2 => rank(&read(&args[1])).iter().for_each(|l| println!("{l}")),
        // alpha.149: frame times from DXGI's own events, no PresentMon; the same JSON as `frames`
        #[cfg(windows)]
        Some("present") => {
            let secs = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(60u64);
            let app = opt(&args, "--app");
            let want: Vec<u32> = app.as_deref().map_or(vec![], winrust_common::proc::pids);
            if app.is_some() && want.is_empty() {
                fail(&format!("{} is not running", app.as_deref().unwrap_or("")));
            }
            let (ev, freq, lost) = sys::presents(secs).unwrap_or_else(|e| fail(&e));
            let (pid, ms) = winrust_game::bench::present_intervals(&ev, freq, &want)
                .unwrap_or_else(|| fail("no Direct3D program presented a frame during the trace"));
            let s = frame_stats(&ms).unwrap_or_else(|| fail("fewer than 10 frames"));
            let exe = winrust_common::proc::list().into_iter().find(|p| p.0 == pid).map_or(format!("pid {pid}"), |p| p.1);
            let j = format!(
                "{{\n  \"tool\": \"rs-bench {}\",\n  \"kind\": \"frames\",\n  \"source\": \"etw-dxgi\",\n  \"app\": {},\n  \"pid\": {pid},\n  \"seconds\": {secs},\n  \"events_lost\": {lost},\n  \"frames\": {},\n  \"avg_fps\": {:.1},\n  \"low1_fps\": {:.1},\n  \"low01_fps\": {:.1},\n  \"p50_ms\": {:.2},\n  \"p99_ms\": {:.2},\n  \"stdev_ms\": {:.2},\n  \"stutters\": {}\n}}",
                env!("CARGO_PKG_VERSION"),
                js(&exe),
                s.frames,
                s.avg_fps,
                s.low1_fps,
                s.low01_fps,
                s.p50_ms,
                s.p99_ms,
                s.stdev_ms,
                s.stutters
            );
            emit(&j, &args);
        }
        // alpha.148: add-on-demand on a minimal image; read-only
        #[cfg(windows)]
        Some("asked") => {
            let q = "*[System[Provider[@Name='Service Control Manager'] and (EventID=7000 or EventID=7001)]]";
            let xml = match args.get(1).filter(|_| args.get(1).is_some_and(|a| a != "--out")) {
                Some(f) => read(f),
                None => {
                    let out = std::process::Command::new("wevtutil")
                        .args(["qe", "System", &format!("/q:{q}"), "/c:2000", "/rd:true", "/f:xml"])
                        .output()
                        .unwrap_or_else(|e| fail(&format!("wevtutil: {e}")));
                    String::from_utf8_lossy(&out.stdout).into_owned()
                }
            };
            let lines = winrust_game::inventory::asked_for(&winrust_game::bench::parse_events(&xml), &sys::display_names());
            if lines.is_empty() {
                println!("no turned-off service was asked for (System log, Service Control Manager events 7000 and 7001)");
            }
            lines.iter().for_each(|l| println!("{l}"));
        }
        Some("boot") => {
            let (xml, log) = match opt(&args, "--file") {
                Some(p) => (read(&p), "file"),
                None => boot_events().unwrap_or_else(|e| fail(&e)),
            };
            emit(&boot_report(&xml, log, env!("CARGO_PKG_VERSION")), &args);
        }
        #[cfg(windows)]
        Some("drivers") => emit(&driver_report(&sys::drivers(), env!("CARGO_PKG_VERSION")), &args),
        #[cfg(windows)]
        Some("services") => emit(&service_report(&sys::services(), env!("CARGO_PKG_VERSION")), &args),
        #[cfg(windows)]
        Some("startup") => emit(&startup_report(&sys::startup(), env!("CARGO_PKG_VERSION")), &args),
        // everything read-only in one go, for the physical tests: one folder to send back
        #[cfg(windows)]
        Some("all") => {
            let dir = opt(&args, "--out").unwrap_or_else(|| "rs-bench-results".into());
            let secs = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(60u64);
            std::fs::create_dir_all(&dir).unwrap_or_else(|e| fail(&format!("{dir}: {e}")));
            let put = |name: &str, json: &str| {
                std::fs::write(format!("{dir}/{name}"), format!("{json}\n")).unwrap_or_else(|e| fail(&format!("{dir}/{name}: {e}")));
                println!("{dir}/{name}");
            };
            let (dj, sj) =
                (driver_report(&sys::drivers(), env!("CARGO_PKG_VERSION")), service_report(&sys::services(), env!("CARGO_PKG_VERSION")));
            put("drivers.json", &dj);
            put("services.json", &sj);
            let tj = startup_report(&sys::startup(), env!("CARGO_PKG_VERSION"));
            put("startup.json", &tj);
            // the short list to read first: what runs and is not from Microsoft
            let mut nm = not_microsoft("drivers", &dj);
            nm.extend(not_microsoft("services", &sj));
            nm.extend(not_microsoft("startup", &tj));
            std::fs::write(format!("{dir}/not-microsoft.txt"), nm.join("\r\n") + "\r\n").unwrap_or_else(|e| fail(&format!("{dir}: {e}")));
            println!("{dir}/not-microsoft.txt");
            match boot_events() {
                Ok((xml, log)) => put("boot.json", &boot_report(&xml, log, env!("CARGO_PKG_VERSION"))),
                Err(e) => println!("boot.json skipped: {e}"),
            }
            println!("measuring the idle machine for {secs} s: leave it alone");
            put(
                "idle.json",
                &sys::idle(secs, &opt(&args, "--env").unwrap_or_else(|| "physical".into()), &opt(&args, "--label").unwrap_or_default()),
            );
            // after the idle snapshot, not during it, so the trace does not count in the idle CPU
            let ds = secs.min(30);
            println!("measuring DPC and ISR run times on the idle machine for {ds} s");
            match sys::dpc(ds) {
                Ok((all, lost)) => {
                    let j = dpc_report(ds as f64, &all, lost, env!("CARGO_PKG_VERSION"));
                    put("dpc.json", &j);
                    dpc_summary(&j).iter().for_each(|l| println!("  {l}"));
                }
                Err(e) => println!("dpc.json skipped: {e}"),
            }
            println!("measuring memory and hard page faults on the idle machine for {ds} s");
            match sys::memory(ds) {
                Ok(m) => {
                    let j = memory_report(&m, env!("CARGO_PKG_VERSION"));
                    put("memory.json", &j);
                    memory_summary(&j).iter().for_each(|l| println!("  {l}"));
                }
                Err(e) => println!("memory.json skipped: {e}"),
            }
            println!("measuring what the desktop compositor (dwm.exe) uses on the idle machine for {ds} s");
            match sys::dwm(ds) {
                Ok(d) => {
                    let j = dwm_report(&d, env!("CARGO_PKG_VERSION"));
                    put("dwm.json", &j);
                    dwm_summary(&j).iter().for_each(|l| println!("  {l}"));
                }
                Err(e) => println!("dwm.json skipped: {e}"),
            }
        }
        // two `all` folders, stock Windows first: METRICS.md section 1, each idle target met or not
        // alpha.118: two A/B side folders (abtest's ab\<side>): the in-game memory and DWM targets of METRICS.md section 2
        Some("game-targets") if args.len() >= 3 => {
            let f = |d: &str, n: &str| std::fs::read_to_string(format!("{d}/{n}")).ok();
            let (ma, mb) = (f(&args[1], "memory-game.json"), f(&args[2], "memory-game.json"));
            let (da, db) = (f(&args[1], "dwm-game.json"), f(&args[2], "dwm-game.json"));
            let pair = |a: &Option<String>, b: &Option<String>| match (a, b) {
                (Some(x), Some(y)) => Some((x.clone(), y.clone())),
                _ => None,
            };
            let (m, d) = (pair(&ma, &mb), pair(&da, &db));
            for l in game_targets(m.as_ref().map(|(a, b)| (a.as_str(), b.as_str())), d.as_ref().map(|(a, b)| (a.as_str(), b.as_str()))) {
                println!("{l}");
            }
        }
        Some("targets") if args.len() >= 3 => {
            let f = |d: &str, n: &str| std::fs::read_to_string(format!("{d}/{n}")).ok();
            let (a, b) = (f(&args[1], "idle.json"), f(&args[2], "idle.json"));
            let (Some(a), Some(b)) = (a, b) else { fail("both folders need idle.json (from rs-bench all)") };
            let boot = (f(&args[1], "boot.json"), f(&args[2], "boot.json"));
            let boot = match &boot {
                (Some(x), Some(y)) => Some((x.as_str(), y.as_str())),
                _ => None,
            };
            for l in targets(&a, &b, boot) {
                println!("{l}");
            }
        }
        // two `all` folders (before and after a change, or stock Windows and the WinRust image): every file both have
        Some("diff") if args.len() >= 3 && std::path::Path::new(&args[1]).is_dir() => {
            let mut any = false;
            for f in ["idle.json", "boot.json", "drivers.json", "services.json", "startup.json", "dpc.json", "memory.json", "dwm.json"] {
                let (a, b) = (format!("{}/{f}", args[1]), format!("{}/{f}", args[2]));
                if std::path::Path::new(&a).is_file() && std::path::Path::new(&b).is_file() {
                    println!("{f}");
                    let (a, b) = (read(&a), read(&b));
                    table(&a, &b);
                    let names = match f {
                        "drivers.json" | "services.json" => list_diff(&a, &b),
                        "startup.json" => startup_diff(&a, &b),
                        "idle.json" => power_diff(&a, &b).into_iter().collect(),
                        _ => vec![],
                    };
                    for l in names {
                        println!("  {l}");
                    }
                    any = true;
                } else {
                    println!("{f}: not in both folders, skipped");
                }
            }
            if !any {
                fail("the two folders have no result file in common");
            }
        }
        Some("diff") if args.len() >= 3 => table(&read(&args[1]), &read(&args[2])),
        // repeated runs on each side: rs-bench ab a1.json a2.json a3.json vs b1.json b2.json b3.json
        Some("ab") if args.iter().any(|a| a == "vs") => {
            // PresentMon CSVs are read straight away (with --app), JSON from `rs-bench frames` as they are
            let app = opt(&args, "--app");
            let replay = args.iter().any(|a| a == "--replay");
            let files: Vec<&String> =
                args.iter().skip(1).filter(|a| *a != "--app" && *a != "--replay" && Some(*a) != app.as_ref()).collect();
            let at = files.iter().position(|a| *a == "vs").unwrap_or(0);
            let load = |f: &&String| if f.to_ascii_lowercase().ends_with(".csv") { frames_json(f, app.as_deref()) } else { read(f) };
            let (a, b): (Vec<String>, Vec<String>) = (files[..at].iter().map(load).collect(), files[at + 1..].iter().map(load).collect());
            if a.is_empty() || b.is_empty() {
                fail("usage: rs-bench ab [--replay] a1.json a2.json ... vs b1.json b2.json ...");
            }
            for l in ab(&a, &b) {
                println!("{l}");
            }
            // --replay (alpha.71): A without rs-replay, B with it, against METRICS section 4
            if replay {
                replay_targets(&a, &b).iter().for_each(|l| println!("{l}"));
            }
        }
        _ => {
            eprintln!(
                "usage: rs-bench idle [seconds] [--env ci|physical] [--label x] [--out f] | frames <csv> [--app exe] [--plan-now] | diff <a> <b> (two files, or two `all` folders) | ab a1.csv .. vs b1.csv .. [--app exe] (or frames JSONs) | boot [--file xml] [--out f] | drivers [--out f] | services [--out f] | startup [--out f] | dpc [seconds] [--out f] | memory [seconds] [--out f] | dwm [seconds] [--out f] | rank <idle.json> | game-targets <side a> <side b> | all [seconds] [--out dir] [--label x]"
            )
        }
    }
}

fn table(a: &str, b: &str) {
    println!("{:<22}{:>12}{:>12}{:>10}", "metric", "before", "after", "change");
    for (k, a, b, pct) in diff(a, b) {
        println!("{k:<22}{a:>12.2}{b:>12.2}{pct:>+9.1}%");
    }
}

/// The newest 200 boot events from Windows' own boot diagnostics log. Reading it needs an administrator prompt. Windows
/// Server has no such log: then the report says "absent" instead of failing.
fn boot_events() -> Result<(String, &'static str), String> {
    let log = "Microsoft-Windows-Diagnostics-Performance/Operational";
    let exists = std::process::Command::new("wevtutil").args(["gl", log]).output().is_ok_and(|o| o.status.success());
    if !exists {
        return Ok((String::new(), "absent"));
    }
    let out = std::process::Command::new("wevtutil")
        .args(["qe", log, "/q:*[System[EventID>=100 and EventID<=103]]", "/c:200", "/rd:true", "/f:xml"])
        .output()
        .map_err(|e| format!("wevtutil: {e}"))?;
    if !out.status.success() {
        return Err(format!("cannot read {log} (run as administrator): {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok((String::from_utf8_lossy(&out.stdout).into_owned(), "ok"))
}

#[cfg(windows)]
mod sys {
    use std::ptr::null;
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::ProcessStatus::{
        GetPerformanceInfo, K32GetProcessMemoryInfo, PERFORMANCE_INFORMATION, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Services::*;
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    use windows_sys::Win32::System::Threading::{GetSystemTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    use winrust_game::bench::{is_shell, js};

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct CpuTimes {
        idle: i64,
        kernel: i64,
        user: i64,
        dpc: i64,
        interrupt: i64,
        interrupts: u32,
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQuerySystemInformation(class: u32, info: *mut core::ffi::c_void, len: u32, ret: *mut u32) -> i32;
        fn NtQueryTimerResolution(coarsest: *mut u32, finest: *mut u32, current: *mut u32) -> i32;
    }

    /// Sum over all logical processors of SystemProcessorPerformanceInformation (class 8).
    fn cpu() -> (CpuTimes, usize) {
        let mut v = vec![CpuTimes::default(); 256];
        let mut got = 0u32;
        let size = (v.len() * size_of::<CpuTimes>()) as u32;
        unsafe { NtQuerySystemInformation(8, v.as_mut_ptr().cast(), size, &mut got) };
        let n = got as usize / size_of::<CpuTimes>();
        let mut t = CpuTimes::default();
        for c in &v[..n] {
            t.idle += c.idle;
            t.kernel += c.kernel;
            t.user += c.user;
            t.dpc += c.dpc;
            t.interrupt += c.interrupt;
        }
        (t, n)
    }

    fn ft(f: FILETIME) -> i64 {
        ((f.dwHighDateTime as i64) << 32) | f.dwLowDateTime as i64
    }

    fn system_times() -> (i64, i64) {
        let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        unsafe { GetSystemTimes(&mut i, &mut k, &mut u) };
        (ft(i), ft(k) + ft(u)) // kernel time includes idle
    }

    fn running_services() -> Vec<String> {
        let mut out = vec![];
        unsafe {
            let scm = OpenSCManagerW(null(), null(), SC_MANAGER_ENUMERATE_SERVICE);
            if scm.is_null() {
                return out;
            }
            let mut buf = vec![0u8; 256 * 1024];
            let (mut need, mut count, mut resume) = (0u32, 0u32, 0u32);
            let ok = EnumServicesStatusExW(
                scm,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_ACTIVE,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut need,
                &mut count,
                &mut resume,
                null(),
            );
            if ok != 0 {
                let items = std::slice::from_raw_parts(buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(), count as usize);
                for s in items {
                    let p = s.lpServiceName;
                    let len = (0..).take_while(|&i| *p.add(i) != 0).count();
                    out.push(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)));
                }
            }
            CloseServiceHandle(scm);
        }
        out.sort_by_key(|s| s.to_lowercase());
        out
    }

    /// Sign-in programs from the Run and RunOnce keys and the Startup folders, with their makers (read-only). A
    /// shortcut in a Startup folder is listed as the shortcut itself, without a maker.
    pub fn startup() -> Vec<winrust_game::bench::Startup> {
        use windows_sys::Win32::System::Com::CoTaskMemFree;
        use windows_sys::Win32::System::Registry::*;
        use windows_sys::Win32::UI::Shell::{FOLDERID_CommonStartup, FOLDERID_Startup, SHGetKnownFolderPath};
        let mut out = vec![];
        let var = |n: &str| std::env::var(n).ok();
        // Task Manager's on/off: StartupApproved\Run, Run32 (WOW6432Node) and StartupFolder, read as `rs-tune startup` does
        let approved = |root: HKEY, sub: &str, name: &str| -> bool {
            let key = w(&format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\{sub}"));
            let mut b = [0u8; 16];
            let mut len = b.len() as u32;
            let r = unsafe {
                RegGetValueW(root, key.as_ptr(), w(name).as_ptr(), RRF_RT_REG_BINARY, null_mut(), b.as_mut_ptr().cast(), &mut len)
            };
            winrust_game::tune::startup_on((r == 0).then_some(&b[..(len as usize).min(b.len())]))
        };
        let keys = [
            (HKEY_LOCAL_MACHINE, "HKLM", r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run"),
            (HKEY_LOCAL_MACHINE, "HKLM", r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce"),
            (HKEY_LOCAL_MACHINE, "HKLM", r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run"),
            (HKEY_LOCAL_MACHINE, "HKLM", r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\RunOnce"),
            (HKEY_CURRENT_USER, "HKCU", r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run"),
            (HKEY_CURRENT_USER, "HKCU", r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce"),
        ];
        for (root, rn, key) in keys {
            let mut hk: HKEY = null_mut();
            if unsafe { RegOpenKeyExW(root, w(key).as_ptr(), 0, KEY_READ, &mut hk) } != 0 {
                continue;
            }
            let place = format!(r"{rn}\{key}");
            for i in 0.. {
                let (mut name, mut data) = ([0u16; 512], [0u16; 2048]);
                let (mut nl, mut dl, mut ty) = (name.len() as u32, size_of_val(&data) as u32, 0u32);
                let r = unsafe { RegEnumValueW(hk, i, name.as_mut_ptr(), &mut nl, null(), &mut ty, data.as_mut_ptr().cast(), &mut dl) };
                if r != 0 {
                    break;
                }
                if ty != REG_SZ && ty != REG_EXPAND_SZ {
                    continue;
                }
                let d = &data[..(dl as usize / 2).min(data.len())];
                let cmd = String::from_utf16_lossy(&d[..d.iter().position(|&c| c == 0).unwrap_or(d.len())]);
                let file = winrust_game::bench::service_file(Some(&winrust_game::bench::expand(&cmd, var)), None);
                let name = String::from_utf16_lossy(&name[..nl as usize]);
                let on = match (key.ends_with("Run"), key.contains("WOW6432Node")) {
                    (false, _) => true,
                    (true, wow) => approved(root, if wow { "Run32" } else { "Run" }, &name),
                };
                out.push(winrust_game::bench::Startup { place: place.clone(), name, company: company(&file), file, on });
            }
            unsafe { RegCloseKey(hk) };
        }
        for (id, place, root) in [
            (FOLDERID_Startup, "Startup folder (this user)", HKEY_CURRENT_USER),
            (FOLDERID_CommonStartup, "Startup folder (all users)", HKEY_LOCAL_MACHINE),
        ] {
            let mut p = null_mut();
            if unsafe { SHGetKnownFolderPath(&id, 0, null_mut(), &mut p) } != 0 {
                continue;
            }
            let dir = unsafe { String::from_utf16_lossy(std::slice::from_raw_parts(p, (0..).take_while(|&i| *p.add(i) != 0).count())) };
            unsafe { CoTaskMemFree(p.cast()) };
            for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let file = e.path().to_string_lossy().into_owned();
                let company = if name.to_ascii_lowercase().ends_with(".lnk") { String::new() } else { company(&file) };
                let on = approved(root, "StartupFolder", &name);
                out.push(winrust_game::bench::Startup { place: place.into(), name, file, company, on });
            }
        }
        for (path, at, prog, on) in boot_tasks() {
            let file = winrust_game::bench::service_file(Some(&winrust_game::bench::expand(&prog, var)), None);
            out.push(winrust_game::bench::Startup { place: at.into(), name: path, company: company(&file), file, on });
        }
        out
    }

    /// Scheduled tasks with a boot or sign-in trigger (alpha.96), walked through the Task Scheduler's COM interface from
    /// the root folder, hidden tasks included: (path, at, program of the first "start a program" action, enabled).
    fn boot_tasks() -> Vec<(String, &'static str, String, bool)> {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
        use windows::Win32::System::TaskScheduler::*;
        use windows::Win32::System::Variant::VARIANT;
        use windows::core::{BSTR, Interface};
        fn walk(f: &ITaskFolder, out: &mut Vec<(String, &'static str, String, bool)>) {
            unsafe {
                if let Ok(ts) = f.GetTasks(TASK_ENUM_HIDDEN.0) {
                    for i in 1..=ts.Count().unwrap_or(0) {
                        let Ok(t) = ts.get_Item(&VARIANT::from(i)) else { continue };
                        let Ok(d) = t.Definition() else { continue };
                        let mut at = None;
                        if let Ok(tr) = d.Triggers() {
                            let mut n = 0;
                            let _ = tr.Count(&mut n);
                            for j in 1..=n {
                                let mut ty = TASK_TRIGGER_TYPE2::default();
                                if tr.get_Item(j).and_then(|x| x.Type(&mut ty)).is_ok() {
                                    at = at.or(match ty {
                                        TASK_TRIGGER_BOOT => Some("scheduled task (at boot)"),
                                        TASK_TRIGGER_LOGON => Some("scheduled task (at sign-in)"),
                                        _ => None,
                                    });
                                }
                            }
                        }
                        let Some(at) = at else { continue };
                        let mut prog = String::new();
                        if let Ok(ac) = d.Actions() {
                            let mut n = 0;
                            let _ = ac.Count(&mut n);
                            for j in 1..=n {
                                let mut p = BSTR::new();
                                if ac.get_Item(j).and_then(|a| a.cast::<IExecAction>()).and_then(|e| e.Path(&mut p)).is_ok() {
                                    prog = String::from_utf16_lossy(&p);
                                    break;
                                }
                            }
                        }
                        let on = t.Enabled().is_ok_and(|v| v.as_bool());
                        out.push((t.Path().map(|p| String::from_utf16_lossy(&p)).unwrap_or_default(), at, prog, on));
                    }
                }
                if let Ok(fs) = f.GetFolders(0) {
                    for i in 1..=fs.Count().unwrap_or(0) {
                        if let Ok(sub) = fs.get_Item(&VARIANT::from(i)) {
                            walk(&sub, out);
                        }
                    }
                }
            }
        }
        let mut out = vec![];
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(s) = CoCreateInstance::<_, ITaskService>(&TaskScheduler, None, CLSCTX_INPROC_SERVER) else { return out };
            let v = VARIANT::default();
            if s.Connect(&v, &v, &v, &v).is_ok()
                && let Ok(root) = s.GetFolder(&BSTR::from("\\"))
            {
                walk(&root, &mut out);
            }
        }
        out
    }

    /// Every kernel driver service with its start type, state, file and maker (read-only).
    pub fn drivers() -> Vec<winrust_game::bench::Driver> {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        listed(SERVICE_DRIVER)
            .into_iter()
            .map(|(name, running)| {
                let key = format!(r"SYSTEM\CurrentControlSet\Services\{name}");
                let file = winrust_game::bench::driver_file(reg_str(&key, "ImagePath").as_deref(), &name, &root);
                winrust_game::bench::Driver { start: reg_dword(&key, "Start").unwrap_or(3), company: company(&file), running, file, name }
            })
            .collect()
    }

    /// Every Windows service (not drivers) with its start type, state, program (or svchost DLL) and maker (read-only).
    pub fn services() -> Vec<winrust_game::bench::Driver> {
        listed(SERVICE_WIN32)
            .into_iter()
            .map(|(name, running)| {
                let key = format!(r"SYSTEM\CurrentControlSet\Services\{name}");
                let dll = reg_str(&format!(r"{key}\Parameters"), "ServiceDll");
                let file = winrust_game::bench::service_file(reg_str(&key, "ImagePath").as_deref(), dll.as_deref());
                winrust_game::bench::Driver { start: reg_dword(&key, "Start").unwrap_or(3), company: company(&file), running, file, name }
            })
            .collect()
    }

    /// The services of one kind (drivers or Windows services) and whether each is running.
    /// alpha.148: (key name, display name) of every Windows service, for reading Service Control Manager events.
    pub fn display_names() -> Vec<(String, String)> {
        listed_full(SERVICE_WIN32).into_iter().map(|(n, _, d)| (n, d)).collect()
    }

    fn listed(kind: u32) -> Vec<(String, bool)> {
        listed_full(kind).into_iter().map(|(n, r, _)| (n, r)).collect()
    }

    fn listed_full(kind: u32) -> Vec<(String, bool, String)> {
        use windows_sys::Win32::Foundation::{ERROR_MORE_DATA, GetLastError};
        let mut names = vec![];
        unsafe {
            let scm = OpenSCManagerW(null(), null(), SC_MANAGER_ENUMERATE_SERVICE);
            if scm.is_null() {
                return vec![];
            }
            // at most 256 KB per call (a larger buffer is refused); the rest comes with the resume handle
            let mut buf = vec![0u8; 256 * 1024];
            let mut resume = 0u32;
            loop {
                let (mut need, mut count) = (0u32, 0u32);
                let ok = EnumServicesStatusExW(
                    scm,
                    SC_ENUM_PROCESS_INFO,
                    kind,
                    SERVICE_STATE_ALL,
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    &mut need,
                    &mut count,
                    &mut resume,
                    null(),
                );
                let more = ok == 0 && GetLastError() == ERROR_MORE_DATA;
                let items = std::slice::from_raw_parts(buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(), count as usize);
                let text = |p: *mut u16| {
                    let len = (0..).take_while(|&i| *p.add(i) != 0).count();
                    String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
                };
                for s in items {
                    names.push((text(s.lpServiceName), s.ServiceStatusProcess.dwCurrentState == SERVICE_RUNNING, text(s.lpDisplayName)));
                }
                if !more {
                    break;
                }
            }
            CloseServiceHandle(scm);
        }
        names
    }

    /// The CompanyName in a file's version information, or "" when it has none.
    fn company(file: &str) -> String {
        use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
        let f = w(file);
        unsafe {
            let size = GetFileVersionInfoSizeW(f.as_ptr(), null_mut());
            if size == 0 {
                return String::new();
            }
            let mut data = vec![0u8; size as usize];
            if GetFileVersionInfoW(f.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 {
                return String::new();
            }
            let (mut p, mut n) = (null_mut(), 0u32);
            let tr = if VerQueryValueW(data.as_ptr().cast(), w(r"\VarFileInfo\Translation").as_ptr(), &mut p, &mut n) != 0 && n >= 4 {
                let t = *(p as *const [u16; 2]);
                format!("{:04x}{:04x}", t[0], t[1])
            } else {
                "040904b0".into()
            };
            let q = w(&format!(r"\StringFileInfo\{tr}\CompanyName"));
            if VerQueryValueW(data.as_ptr().cast(), q.as_ptr(), &mut p, &mut n) == 0 || n == 0 {
                return String::new();
            }
            let s = std::slice::from_raw_parts(p as *const u16, n as usize);
            String::from_utf16_lossy(s).trim_end_matches('\0').trim().to_owned()
        }
    }

    fn working_set(pid: u32) -> Option<usize> {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let mut c = PROCESS_MEMORY_COUNTERS { cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
            let ok = K32GetProcessMemoryInfo(h, &mut c, c.cb) != 0;
            CloseHandle(h);
            ok.then_some(c.WorkingSetSize)
        }
    }

    fn os_build() -> String {
        let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        let b = reg_str(key, "CurrentBuildNumber").unwrap_or_default();
        let ubr = reg_dword(key, "UBR").map(|u| format!(".{u}")).unwrap_or_default();
        format!("{}{b}{ubr}", reg_str(key, "DisplayVersion").map(|d| d + " ").unwrap_or_default())
    }

    fn reg_str(key: &str, name: &str) -> Option<String> {
        use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
        let (k, n) = (w(key), w(name));
        let mut buf = [0u16; 256];
        let mut len = (buf.len() * 2) as u32;
        let r = unsafe {
            RegGetValueW(HKEY_LOCAL_MACHINE, k.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut len)
        };
        // an expanded REG_EXPAND_SZ can report the unexpanded size: the string ends at its first NUL
        let s = &buf[..(len as usize / 2).min(buf.len())];
        (r == 0).then(|| String::from_utf16_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())]))
    }

    fn reg_dword(key: &str, name: &str) -> Option<u32> {
        use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
        let (k, n) = (w(key), w(name));
        let (mut v, mut len) = (0u32, 4u32);
        let r = unsafe {
            RegGetValueW(HKEY_LOCAL_MACHINE, k.as_ptr(), n.as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&mut v as *mut u32).cast(), &mut len)
        };
        (r == 0).then_some(v)
    }

    use std::ptr::null_mut;
    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    /// alpha.119: the active plan's heterogeneous thread scheduling policies (plugged in): SCHEDPOLICY for long-running
    /// threads and SHORTSCHEDPOLICY for short ones, in the processor subgroup (GUIDs as `powercfg /qh` shows them;
    /// values in Microsoft's "Configuration for hetero power scheduling" pages). -1 where the plan has no value.
    pub fn sched_policies() -> (i64, i64) {
        use windows_sys::Win32::System::Power::{PowerGetActiveScheme, PowerReadACValueIndex};
        use windows_sys::core::GUID;
        const SUB_PROCESSOR: GUID = GUID::from_u128(0x54533251_82be_4824_96c1_47b60b740d00);
        const SCHEDPOLICY: GUID = GUID::from_u128(0x93b8b6dc_0698_4d1c_9ee4_0644e900c85d);
        const SHORTSCHEDPOLICY: GUID = GUID::from_u128(0xbae08b81_2d5e_4688_ad6a_13243356654b);
        unsafe {
            let mut g: *mut GUID = null_mut();
            if PowerGetActiveScheme(null_mut(), &mut g) != 0 || g.is_null() {
                return (-1, -1);
            }
            let read = |s: &GUID| {
                let mut v = 0u32;
                if PowerReadACValueIndex(null_mut(), g, &SUB_PROCESSOR, s, &mut v) == 0 { v as i64 } else { -1 }
            };
            let r = (read(&SCHEDPOLICY), read(&SHORTSCHEDPOLICY));
            windows_sys::Win32::Foundation::LocalFree(g.cast());
            r
        }
    }

    /// The active power plan's friendly name (alpha.101, as rs-session's), or "unknown".
    pub fn power_plan() -> String {
        use windows_sys::Win32::System::Power::{PowerGetActiveScheme, PowerReadFriendlyName};
        unsafe {
            let mut g: *mut windows_sys::core::GUID = null_mut();
            if PowerGetActiveScheme(null_mut(), &mut g) != 0 || g.is_null() {
                return "unknown".into();
            }
            let mut buf = [0u16; 128];
            let mut len = (buf.len() * 2) as u32;
            let ok = PowerReadFriendlyName(null_mut(), g, std::ptr::null(), std::ptr::null(), buf.as_mut_ptr().cast(), &mut len) == 0;
            windows_sys::Win32::Foundation::LocalFree(g.cast());
            if !ok {
                return "unknown".into();
            }
            let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            String::from_utf16_lossy(&buf[..n])
        }
    }

    // DPC and ISR events land here from the trace thread: (is ISR, run time in QPC ticks, routine address)
    static SEEN: std::sync::Mutex<Vec<(bool, u64, u64)>> = std::sync::Mutex::new(Vec::new());

    /// alpha.149: (process id, QPC time stamp) of every DXGI Present call seen by `presents`.
    static PRESENTS: std::sync::Mutex<Vec<(u32, i64)>> = std::sync::Mutex::new(Vec::new());

    unsafe extern "system" fn on_present(r: *mut windows_sys::Win32::System::Diagnostics::Etw::EVENT_RECORD) {
        let h = unsafe { &(*r).EventHeader };
        // Microsoft-Windows-DXGI, event 42: Present_Start (what PresentMon's MsBetweenPresents is measured between)
        let g = h.ProviderId;
        if (g.data1, g.data2, g.data3) == (0xca11c036, 0x0102, 0x4a2d) && h.EventDescriptor.Id == 42 {
            PRESENTS.lock().unwrap().push((h.ProcessId, h.TimeStamp));
        }
    }

    /// alpha.149: a user-mode trace of Microsoft-Windows-DXGI for `secs` seconds (administrator): every Present call with
    /// its process and time, the QPC frequency, and how many events the trace lost.
    pub type Presents = (Vec<(u32, i64)>, i64, u32);

    pub fn presents(secs: u64) -> Result<Presents, String> {
        use windows_sys::Win32::System::Diagnostics::Etw::*;
        use windows_sys::Win32::System::Performance::QueryPerformanceFrequency;
        const DXGI: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9);
        let mut name: Vec<u16> = "WinRustPresent".encode_utf16().chain([0]).collect();
        let size = size_of::<EVENT_TRACE_PROPERTIES>() + name.len() * 2;
        let mut buf = vec![0u64; size.div_ceil(8)];
        let p = buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
        let fresh = |p: *mut EVENT_TRACE_PROPERTIES| unsafe {
            std::ptr::write_bytes(p as *mut u8, 0, size);
            (*p).Wnode.BufferSize = size as u32;
            (*p).LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        };
        unsafe {
            fresh(p);
            ControlTraceW(CONTROLTRACE_HANDLE { Value: 0 }, name.as_ptr(), p, EVENT_TRACE_CONTROL_STOP);
            fresh(p);
            (*p).Wnode.Flags = WNODE_FLAG_TRACED_GUID;
            (*p).Wnode.ClientContext = 1; // QueryPerformanceCounter time stamps
            (*p).LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
            (*p).BufferSize = 256;
            (*p).MinimumBuffers = 16;
            (*p).MaximumBuffers = 128;
            (*p).FlushTimer = 1;
            let mut h = CONTROLTRACE_HANDLE { Value: 0 };
            match StartTraceW(&mut h, name.as_ptr(), p) {
                0 => {}
                5 => return Err("starting the trace was refused: run rs-bench from an administrator prompt".into()),
                e => return Err(format!("starting the trace failed (error {e})")),
            }
            let e = EnableTraceEx2(h, &DXGI, EVENT_CONTROL_CODE_ENABLE_PROVIDER, TRACE_LEVEL_VERBOSE as u8, 0, 0, 0, null());
            if e != 0 {
                fresh(p);
                ControlTraceW(h, null(), p, EVENT_TRACE_CONTROL_STOP);
                return Err(format!("enabling the DXGI provider failed (error {e})"));
            }
            PRESENTS.lock().unwrap().clear();
            let mut log: EVENT_TRACE_LOGFILEW = std::mem::zeroed();
            log.LoggerName = name.as_mut_ptr();
            log.Anonymous1.ProcessTraceMode =
                PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD | PROCESS_TRACE_MODE_RAW_TIMESTAMP;
            log.Anonymous2.EventRecordCallback = Some(on_present);
            let t = OpenTraceW(&mut log);
            let reader = std::thread::spawn(move || ProcessTrace(&t, 1, null(), null()));
            std::thread::sleep(std::time::Duration::from_secs(secs));
            fresh(p);
            ControlTraceW(h, null(), p, EVENT_TRACE_CONTROL_STOP);
            let lost = (*p).EventsLost + (*p).RealTimeBuffersLost;
            let _ = reader.join();
            CloseTrace(t);
            let mut f = 0i64;
            QueryPerformanceFrequency(&mut f);
            Ok((std::mem::take(&mut *PRESENTS.lock().unwrap()), f, lost))
        }
    }

    unsafe extern "system" fn on_event(r: *mut windows_sys::Win32::System::Diagnostics::Etw::EVENT_RECORD) {
        // PerfInfo events (DPC class: 66 thread DPC, 68 DPC, 69 timer DPC; ISR class: 67); payload starts with
        // InitialTime (entry time, same clock as the event time stamp) and Routine
        const PERFINFO: u128 = 0xce1dbfb4_137e_4da6_87b0_3f59aa102cbc;
        let r = unsafe { &*r };
        let h = &r.EventHeader;
        let isr = match h.EventDescriptor.Opcode {
            66 | 68 | 69 => false,
            67 => true,
            _ => return,
        };
        let g = h.ProviderId;
        if (g.data1, g.data2, g.data3, g.data4) != (0xce1dbfb4, 0x137e, 0x4da6, (PERFINFO as u64).to_be_bytes()) || r.UserDataLength < 16 {
            return;
        }
        let d = r.UserData as *const u64;
        let (start, routine) = unsafe { (d.read_unaligned(), d.add(1).read_unaligned()) };
        let ticks = (h.TimeStamp as u64).saturating_sub(start);
        SEEN.lock().unwrap().push((isr, ticks, routine));
    }

    /// The driver file a kernel address belongs to: the loaded driver with the highest base at or below it.
    fn driver_names() -> Vec<(u64, String)> {
        use windows_sys::Win32::System::ProcessStatus::{EnumDeviceDrivers, GetDeviceDriverBaseNameW};
        let mut bases = vec![null_mut::<core::ffi::c_void>(); 4096];
        let mut need = 0u32;
        let mut out = vec![];
        unsafe {
            if EnumDeviceDrivers(bases.as_mut_ptr(), (bases.len() * 8) as u32, &mut need) == 0 {
                return out;
            }
            for &b in &bases[..(need as usize / 8).min(bases.len())] {
                let mut name = [0u16; 260];
                let n = GetDeviceDriverBaseNameW(b, name.as_mut_ptr(), name.len() as u32) as usize;
                if !b.is_null() && n > 0 {
                    out.push((b as u64, String::from_utf16_lossy(&name[..n]).to_lowercase()));
                }
            }
        }
        out.sort();
        out
    }

    /// Every DPC and ISR for `secs` seconds, from a kernel trace session of our own (needs an administrator prompt).
    /// Returns the run times and how many events the trace lost.
    /// One sample a second for `secs` seconds of the Memory object's counters, by their English names (any display language).
    pub fn memory(secs: u64) -> Result<Vec<winrust_game::bench::MemSample>, String> {
        use windows_sys::Win32::System::Performance::*;
        const PATHS: [&str; 9] = [
            r"\Memory\Page Reads/sec",
            r"\Memory\Pages Input/sec",
            r"\Memory\Pages Output/sec",
            r"\Memory\Available Bytes",
            r"\Memory\Standby Cache Core Bytes",
            r"\Memory\Standby Cache Normal Priority Bytes",
            r"\Memory\Standby Cache Reserve Bytes",
            r"\Memory\Modified Page List Bytes",
            r"\Memory\Committed Bytes",
        ];
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let mut q: PDH_HQUERY = std::ptr::null_mut();
        if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut q) } != 0 {
            return Err("PdhOpenQuery failed".into());
        }
        let mut c = [std::ptr::null_mut(); 9];
        for (i, p) in PATHS.iter().enumerate() {
            let r = unsafe { PdhAddEnglishCounterW(q, w(p).as_ptr(), 0, &mut c[i]) };
            if r != 0 {
                unsafe { PdhCloseQuery(q) };
                return Err(format!("{p}: PDH error {r:#x}"));
            }
        }
        // rates need two collections; the first only sets the start
        unsafe { PdhCollectQueryData(q) };
        let mut all = vec![];
        for _ in 0..secs {
            std::thread::sleep(std::time::Duration::from_secs(1));
            unsafe { PdhCollectQueryData(q) };
            let v: Vec<f64> = c
                .iter()
                .map(|&h| {
                    let mut out = PDH_FMT_COUNTERVALUE::default();
                    unsafe {
                        PdhGetFormattedCounterValue(h, PDH_FMT_DOUBLE, std::ptr::null_mut(), &mut out);
                        out.Anonymous.doubleValue
                    }
                })
                .collect();
            all.push(winrust_game::bench::MemSample {
                page_reads: v[0],
                pages_input: v[1],
                pages_output: v[2],
                available: v[3],
                standby: v[4] + v[5] + v[6],
                modified: v[7],
                committed: v[8],
            });
        }
        unsafe { PdhCloseQuery(q) };
        Ok(all)
    }

    /// One sample a second for `secs` seconds of dwm.exe: CPU from its process times (every session's dwm added up)
    /// and its GPU 3D engine utilization from PDH's GPU Engine counters (instances named pid_<pid>_..._engtype_3D).
    pub fn dwm(secs: u64) -> Result<Vec<winrust_game::bench::DwmSample>, String> {
        use windows_sys::Win32::System::Performance::*;
        let pids: Vec<u32> =
            winrust_common::proc::list().into_iter().filter(|(_, n)| n.eq_ignore_ascii_case("dwm.exe")).map(|(p, _)| p).collect();
        if pids.is_empty() {
            return Err("dwm.exe is not running".into());
        }
        let busy = || pids.iter().filter_map(|&p| proc_times(p)).map(|t| t.1).sum::<u64>();
        let path: Vec<u16> = r"\GPU Engine(*engtype_3D)\Utilization Percentage".encode_utf16().chain([0]).collect();
        let mut q: PDH_HQUERY = std::ptr::null_mut();
        let mut c: PDH_HCOUNTER = std::ptr::null_mut();
        let gpu = unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut q) == 0 && PdhAddEnglishCounterW(q, path.as_ptr(), 0, &mut c) == 0 };
        let prefixes: Vec<String> = pids.iter().map(|p| format!("pid_{p}_")).collect();
        let gpu_now = || -> Option<f64> {
            let (mut size, mut count) = (0u32, 0u32);
            unsafe { PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut()) };
            if size == 0 {
                return Some(0.0);
            }
            let mut buf = vec![0u64; (size as usize).div_ceil(8)];
            let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if unsafe { PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut count, items) } != 0 {
                return None;
            }
            let mut sum = 0.0;
            for i in 0..count as usize {
                let it = unsafe { &*items.add(i) };
                let name = unsafe {
                    String::from_utf16_lossy(std::slice::from_raw_parts(it.szName, (0..).take_while(|&k| *it.szName.add(k) != 0).count()))
                };
                if prefixes.iter().any(|p| name.starts_with(p.as_str())) {
                    sum += unsafe { it.FmtValue.Anonymous.doubleValue };
                }
            }
            Some(sum)
        };
        if gpu {
            unsafe { PdhCollectQueryData(q) };
        }
        let mut all = vec![];
        let mut b0 = busy();
        for _ in 0..secs {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let b1 = busy();
            let g = gpu.then(|| unsafe { PdhCollectQueryData(q) }).and_then(|_| gpu_now());
            all.push(winrust_game::bench::DwmSample { cpu_pct: b1.saturating_sub(b0) as f64 / 1e5, gpu_3d_pct: g });
            b0 = b1;
        }
        if !q.is_null() {
            unsafe { PdhCloseQuery(q) };
        }
        Ok(all)
    }

    pub fn dpc(secs: u64) -> Result<(Vec<winrust_game::bench::Latency>, u32), String> {
        use windows_sys::Win32::System::Diagnostics::Etw::*;
        use windows_sys::Win32::System::Performance::QueryPerformanceFrequency;
        let mut name: Vec<u16> = "WinRustDpc".encode_utf16().chain([0]).collect();
        let size = size_of::<EVENT_TRACE_PROPERTIES>() + name.len() * 2;
        let mut buf = vec![0u64; size.div_ceil(8)];
        let p = buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
        let fresh = |p: *mut EVENT_TRACE_PROPERTIES| unsafe {
            std::ptr::write_bytes(p as *mut u8, 0, size);
            (*p).Wnode.BufferSize = size as u32;
            (*p).LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        };
        unsafe {
            // a session left over from a run that was cut short
            fresh(p);
            ControlTraceW(CONTROLTRACE_HANDLE { Value: 0 }, name.as_ptr(), p, EVENT_TRACE_CONTROL_STOP);
            fresh(p);
            (*p).Wnode.Flags = WNODE_FLAG_TRACED_GUID;
            (*p).Wnode.ClientContext = 1; // QueryPerformanceCounter clock, as Microsoft's DPC/ISR example asks
            (*p).Wnode.Guid = windows_sys::core::GUID::from_u128(0x5f0e8b1a_6c2d_4e57_9a3b_d1c4e2f70a61); // our own, not SystemTraceControlGuid
            (*p).LogFileMode = EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_SYSTEM_LOGGER_MODE;
            (*p).EnableFlags = EVENT_TRACE_FLAG_DPC | EVENT_TRACE_FLAG_INTERRUPT;
            (*p).BufferSize = 1024;
            (*p).MinimumBuffers = 64;
            (*p).MaximumBuffers = 512;
            (*p).FlushTimer = 1;
            let mut h = CONTROLTRACE_HANDLE { Value: 0 };
            match StartTraceW(&mut h, name.as_ptr(), p) {
                0 => {}
                5 => return Err("starting the kernel trace was refused: run rs-bench from an administrator prompt".into()),
                e => return Err(format!("starting the kernel trace failed (error {e})")),
            }
            SEEN.lock().unwrap().clear();
            let mut log: EVENT_TRACE_LOGFILEW = std::mem::zeroed();
            log.LoggerName = name.as_mut_ptr();
            log.Anonymous1.ProcessTraceMode =
                PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD | PROCESS_TRACE_MODE_RAW_TIMESTAMP;
            log.Anonymous2.EventRecordCallback = Some(on_event);
            let t = OpenTraceW(&mut log);
            let reader = std::thread::spawn(move || ProcessTrace(&t, 1, null(), null()));
            std::thread::sleep(std::time::Duration::from_secs(secs));
            fresh(p);
            ControlTraceW(h, null(), p, EVENT_TRACE_CONTROL_STOP);
            let lost = (*p).EventsLost + (*p).RealTimeBuffersLost;
            let _ = reader.join();
            CloseTrace(t);
            let mut f = 0i64;
            QueryPerformanceFrequency(&mut f);
            let drivers = driver_names();
            let seen = std::mem::take(&mut *SEEN.lock().unwrap());
            if seen.is_empty() {
                return Err("the kernel trace ran but delivered no DPC or ISR events".into());
            }
            // addresses read as 0 or below every driver when Windows hides them: say unknown
            let owner = |a: u64| match drivers.partition_point(|d| d.0 <= a) {
                i if i == 0 || a == 0 => "unknown".to_string(),
                i => drivers[i - 1].1.clone(),
            };
            let out = seen
                .into_iter()
                .map(|(isr, ticks, routine)| winrust_game::bench::Latency {
                    isr,
                    us: ticks as f64 * 1e6 / f.max(1) as f64,
                    driver: owner(routine),
                })
                .collect();
            Ok((out, lost))
        }
    }

    /// Watch the idle machine for `secs` seconds, then describe it.
    /// (creation time, user + kernel time) of a process, in 100 ns units.
    fn proc_times(pid: u32) -> Option<(u64, u64)> {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::GetProcessTimes;
        let ft = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
            let (mut c, mut e, mut k, mut u) = (z, z, z, z);
            let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) != 0;
            CloseHandle(h);
            ok.then(|| (ft(c), ft(k) + ft(u)))
        }
    }

    pub fn idle(secs: u64, env: &str, label: &str) -> String {
        let (c0, cpus) = cpu();
        let (i0, t0) = system_times();
        let p0: std::collections::HashMap<u32, (u64, u64)> =
            winrust_common::proc::list().iter().filter_map(|(pid, _)| Some((*pid, proc_times(*pid)?))).collect();
        std::thread::sleep(std::time::Duration::from_secs(secs));
        // M5 (alpha.114): CPU each program used during the idle window, its instances added up
        let mut used: Vec<(String, u64, usize)> = vec![];
        for (pid, n) in winrust_common::proc::list() {
            if let (Some(&(born, was)), Some((b, now))) = (p0.get(&pid), proc_times(pid))
                && born == b
            {
                match used.iter_mut().find(|u| u.0.eq_ignore_ascii_case(&n)) {
                    Some(u) => (u.1, u.2) = (u.1 + now.saturating_sub(was), u.2 + 1),
                    None => used.push((n, now.saturating_sub(was), 1)),
                }
            }
        }
        used.sort_by_key(|u| std::cmp::Reverse(u.1));
        let top_cpu: Vec<String> = used
            .iter()
            .filter(|u| u.1 > 0)
            .take(15)
            .map(|(n, t, c)| format!("    {{\"name\": {}, \"cpu_ms\": {}, \"instances\": {c}}}", js(n), t / 10_000))
            .collect();
        let (c1, _) = cpu();
        let (i1, t1) = system_times();
        let total = (t1 - t0).max(1) as f64;
        let busy = 100.0 * (1.0 - (i1 - i0) as f64 / total);
        let ctotal = ((c1.kernel + c1.user) - (c0.kernel + c0.user)).max(1) as f64;
        let dpc = 100.0 * (c1.dpc - c0.dpc) as f64 / ctotal;
        let isr = 100.0 * (c1.interrupt - c0.interrupt) as f64 / ctotal;
        // the system timer at the end of the sample: below the Windows default (15.6 ms) some program asked for a finer one
        // with timeBeginPeriod (alpha.82; read only)
        let timer = {
            let (mut max, mut min, mut cur) = (0, 0, 0);
            unsafe { NtQueryTimerResolution(&mut max, &mut min, &mut cur) };
            cur as f64 / 10_000.0
        };

        let mut p = PERFORMANCE_INFORMATION { cb: size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
        unsafe { GetPerformanceInfo(&mut p, p.cb) };
        let mb = |pages: usize| pages * p.PageSize / (1 << 20);

        let procs = winrust_common::proc::list();
        let svchost = procs.iter().filter(|(_, n)| n.eq_ignore_ascii_case("svchost.exe")).count();
        let mut top: Vec<(String, usize)> = procs.iter().filter_map(|(pid, n)| Some((n.clone(), working_set(*pid)?))).collect();
        let shell: Vec<&(String, usize)> = top.iter().filter(|(n, _)| is_shell(n)).collect();
        let shell_mb = shell.iter().map(|t| t.1).sum::<usize>() as f64 / 1048576.0;
        let mut shell_names: Vec<String> =
            shell.iter().map(|(n, ws)| format!("{{\"name\": {}, \"ws_mb\": {:.1}}}", js(n), *ws as f64 / 1048576.0)).collect();
        shell_names.sort();
        let shell_procs = shell.len();
        top.sort_by_key(|t| std::cmp::Reverse(t.1));
        let top: Vec<String> =
            top.iter().take(15).map(|(n, ws)| format!("    {{\"name\": {}, \"ws_mb\": {:.1}}}", js(n), *ws as f64 / 1048576.0)).collect();
        let svcs = running_services();
        let names: Vec<String> = svcs.iter().map(|s| js(s)).collect();

        format!(
            "{{\n  \"tool\": \"rs-bench {}\",\n  \"kind\": \"idle\",\n  \"env\": {},\n  \"label\": {},\n  \"os\": {},\n  \"seconds\": {secs},\n  \"cpus\": {cpus},\n  \"ram_total_mb\": {},\n  \"processes\": {},\n  \"threads\": {},\n  \"handles\": {},\n  \"svchost\": {svchost},\n  \"shell_procs\": {shell_procs},\n  \"shell_ws_mb\": {shell_mb:.1},\n  \"shell\": [{}],\n  \"services_running\": {},\n  \"commit_mb\": {},\n  \"ram_used_mb\": {},\n  \"kernel_nonpaged_mb\": {},\n  \"cpu_busy_pct\": {busy:.2},\n  \"dpc_pct\": {dpc:.3},\n  \"isr_pct\": {isr:.3},\n  \"timer_ms\": {timer:.3},\n  \"power_plan\": {},\n  \"sched_policy\": {},\n  \"short_sched_policy\": {},\n  \"uptime_s\": {},\n  \"top_working_set\": [\n{}\n  ],\n  \"top_cpu\": [\n{}\n  ],\n  \"services\": [{}]\n}}",
            env!("CARGO_PKG_VERSION"),
            js(env),
            js(label),
            js(&os_build()),
            mb(p.PhysicalTotal),
            p.ProcessCount,
            p.ThreadCount,
            p.HandleCount,
            shell_names.join(", "),
            svcs.len(),
            mb(p.CommitTotal),
            mb(p.PhysicalTotal - p.PhysicalAvailable),
            mb(p.KernelNonpaged),
            js(&power_plan()),
            sched_policies().0,
            sched_policies().1,
            unsafe { GetTickCount64() } / 1000,
            top.join(",\n"),
            top_cpu.join(",\n"),
            names.join(", "),
        )
    }
}
