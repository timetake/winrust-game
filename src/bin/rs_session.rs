//! rs-session: a game session. Waits for the game, changes a few things while it runs, puts them back when it ends.
//!
//! `rs-session run <game.exe> [--lean-shell] [--eco] [--standby] [--all]`
//!   --lean-shell  with WinRust's shell (no Explorer): end ShellAppRuntime, StartMenuExperienceHost and SearchHost
//!                 (about 230 MB) for the game; ShellAppRuntime is started again afterwards and brings the others back
//!   --eco         background programs that keep over half a core busy get efficiency mode (EcoQoS + idle priority),
//!                 as Windows' own efficiency mode does; never the game, anti-cheat, sound or voice chat
//!   --ecores      with --eco or --eco-list on a hybrid CPU (like the 13900K): the quieted programs may run only on
//!                 the efficiency cores (SetProcessDefaultCpuSets) until they are brought back; the game is never touched
//!   --standby     empties the standby list when free memory runs low (as ISLC does); needs administrator rights
//!   --eco-list a.exe,b.exe  efficiency mode for these programs for the whole game, busy or not; `--eco-list history`
//!                       takes the list `rs-session history` gives (or pick them from
//!                 session-report.txt); anti-cheat, sound, voice chat and graphics programs are refused
//!   --verbose     every 5 s, the three busiest background programs
//!   --display 1280x960 | game | game:1280x960  the stretched desktop for the game; `game` (alpha.162) takes the size Valorant's own
//!                 settings file is set to, read when the game starts
//!   --replay [2m] rs-replay keeps the last 2m (30s to 5m) for the whole game, saved with its hotkey; the options line
//!                 records it, so `history` shows frame times with and without recording (alpha.157)
//! `rs-session auto [same options] [--borderless] [--idle-after 600] [--idle-secs 60]`
//!   no game name: stays in the background (one check every 2 s, nothing else) and runs a session for whatever program
//!   goes exclusive fullscreen, ending it when that program exits; then waits for the next one. `--borderless` also
//!   counts borderless fullscreen, which Windows cannot tell apart from a fullscreen video.
//!   alpha.153: while it waits and nobody has touched the PC for --idle-after seconds, once in 20 hours, it measures
//!   --idle-secs of idle (rs-bench idle) into idle-auto.json and the M5 ranking into idle-rank.txt, read-only;
//!   with it, `rs-bench asked` into asked.txt (alpha.164) and up to 30 s of `rs-bench dpc` into dpc-auto.json
//!   (alpha.183), which `history` shows
//! At the end of every session: background CPU per program during the game, busiest first (v1.3, to decide from real
//! data what to pause next), also in %LOCALAPPDATA%\WinRust\session-report.txt.
//! `rs-session history`  across the last 60 games in session-history.txt (20 before alpha.210): the background programs busy in at least half
//!                       of them, with the `--eco-list` that would quiet them (v1.3, read-only)
//! `rs-session bundle [file.zip]`  (alpha.209) the `history` output and the files it reads, in one zip to send;
//!                       alpha.218: also `rs-tune tasks` and `rs-tune startup`
//!                       (default rs-session-data.zip in the current folder); read-only, nothing else is collected
//! `rs-session restore`  undoes what a session that did not end normally left behind
//!
//! Each change is written to %LOCALAPPDATA%\WinRust\session.txt as it is made and the file is deleted at the end.
//! Nothing touches the game process itself, its anti-cheat or any setting that outlives the session.

#[cfg(windows)]
fn main() {
    winrust_game::quiet_closed_pipe();
    std::process::exit(win::main(std::env::args().skip(1).collect()));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("rs-session runs on Windows only");
}

#[cfg(windows)]
mod win {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
    use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
    use windows_sys::Win32::System::Threading::*;
    use windows_sys::Win32::UI::Shell::SHQueryUserNotificationState;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    use winrust_common::{launch, mem, proc};
    use winrust_game::session::{
        Core, LEAN, Snap, State, auto_game, background, display_for, eco_list, history, history_list, hog, interrupts, keep, memory_line,
        paging_line, power_line, summary, system_line, timer_line,
    };

    const TICK: Duration = Duration::from_secs(1);
    const AUTO_TICK: Duration = Duration::from_secs(2);
    const ECO_EVERY: u32 = 5; // ticks
    const STANDBY_EVERY: u32 = 10;

    static STOP: AtomicBool = AtomicBool::new(false);
    /// --ecores on a hybrid CPU: the efficiency cores' CPU set IDs, the only cores a quieted program may then use
    static ECORES: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();

    /// (efficiency-core CPU set IDs, performance logical processors, efficiency logical processors)
    fn hybrid() -> (Vec<u32>, usize, usize) {
        use windows_sys::Win32::System::SystemInformation::GetSystemCpuSetInformation;
        let mut len = 0u32;
        unsafe { GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut len, std::ptr::null_mut(), 0) };
        let mut buf = vec![0u64; (len as usize).div_ceil(8)];
        if unsafe { GetSystemCpuSetInformation(buf.as_mut_ptr().cast(), len, &mut len, std::ptr::null_mut(), 0) } == 0 {
            return (vec![], 0, 0);
        }
        let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), len as usize) };
        winrust_game::session::cpu_sets(bytes)
    }

    unsafe extern "system" fn on_ctrl(_: u32) -> i32 {
        STOP.store(true, Ordering::SeqCst);
        1
    }

    fn state_file() -> PathBuf {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"WinRust\session.txt")
    }

    fn save(s: &State) {
        let f = state_file();
        if s.is_empty() {
            let _ = std::fs::remove_file(&f);
            return;
        }
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        if let Err(e) = std::fs::write(&f, s.text()) {
            eprintln!("rs-session: {}: {e}", f.display());
        }
    }

    fn runtime_exe() -> String {
        format!(r"{}\System32\ShellAppRuntime.exe", std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()))
    }

    fn ft(t: FILETIME) -> u64 {
        (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
    }

    /// (creation time, user + kernel time) of an open process.
    fn times(h: HANDLE) -> Option<(u64, u64)> {
        let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut c, mut e, mut k, mut u) = (z, z, z, z);
        (unsafe { GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) } != 0).then(|| (ft(c), ft(k) + ft(u)))
    }

    fn open(pid: u32) -> Option<HANDLE> {
        let h =
            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION | PROCESS_SET_LIMITED_INFORMATION, 0, pid) };
        (!h.is_null()).then_some(h)
    }

    /// Every process this user can read: (pid, exe, creation time, CPU time).
    fn snapshot() -> Vec<Snap> {
        let mut out = vec![];
        for (pid, name) in proc::list() {
            let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            if h.is_null() {
                continue;
            }
            if let Some((born, used)) = times(h) {
                out.push((pid, name, born, used));
            }
            unsafe { CloseHandle(h) };
        }
        out
    }

    use windows::Win32::System::Performance::{
        PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
        PdhGetFormattedCounterValue, PdhOpenQueryW,
    };

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQuerySystemInformation(class: u32, info: *mut core::ffi::c_void, len: u32, ret: *mut u32) -> i32;
        fn NtQueryTimerResolution(coarsest: *mut u32, finest: *mut u32, current: *mut u32) -> i32;
    }

    /// The active power plan's friendly name (alpha.99), or "unknown".
    fn power_plan() -> String {
        use windows_sys::Win32::System::Power::{PowerGetActiveScheme, PowerReadFriendlyName};
        unsafe {
            let mut g: *mut windows_sys::core::GUID = std::ptr::null_mut();
            if PowerGetActiveScheme(std::ptr::null_mut(), &mut g) != 0 || g.is_null() {
                return "unknown".into();
            }
            let mut buf = [0u16; 128];
            let mut len = (buf.len() * 2) as u32;
            let ok =
                PowerReadFriendlyName(std::ptr::null_mut(), g, std::ptr::null(), std::ptr::null(), buf.as_mut_ptr().cast(), &mut len) == 0;
            windows_sys::Win32::Foundation::LocalFree(g.cast());
            if !ok {
                return "unknown".into();
            }
            let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            String::from_utf16_lossy(&buf[..n])
        }
    }

    /// (processes, threads, committed MB) of the whole system.
    fn system() -> (u32, u32, u64) {
        use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
        let mut p: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
        p.cb = size_of::<PERFORMANCE_INFORMATION>() as u32;
        unsafe { GetPerformanceInfo(&mut p, p.cb) };
        (p.ProcessCount, p.ThreadCount, (p.CommitTotal * p.PageSize / (1 << 20)) as u64)
    }

    /// The documented counter \Memory\Pages Input/sec (pages read from disk to resolve hard page faults), opened once and
    /// read every few seconds; each read is the rate since the one before.
    fn paging() -> Option<(PDH_HQUERY, PDH_HCOUNTER)> {
        let (mut q, mut c) = (PDH_HQUERY::default(), PDH_HCOUNTER::default());
        unsafe {
            if PdhOpenQueryW(None, 0, &mut q) != 0 {
                return None;
            }
            if PdhAddEnglishCounterW(q, windows::core::w!("\\Memory\\Pages Input/sec"), 0, &mut c) != 0 || PdhCollectQueryData(q) != 0 {
                PdhCloseQuery(q);
                return None;
            }
        }
        Some((q, c))
    }

    fn paging_rate(p: (PDH_HQUERY, PDH_HCOUNTER)) -> Option<f64> {
        let mut v = PDH_FMT_COUNTERVALUE::default();
        unsafe {
            if PdhCollectQueryData(p.0) != 0 || PdhGetFormattedCounterValue(p.1, PDH_FMT_DOUBLE, None, &mut v) != 0 {
                return None;
            }
            Some(v.Anonymous.doubleValue)
        }
    }

    /// (available, total) physical memory in MB.
    fn ram() -> (u64, u64) {
        use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
        let mut p: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
        p.cb = size_of::<PERFORMANCE_INFORMATION>() as u32;
        unsafe { GetPerformanceInfo(&mut p, p.cb) };
        (((p.PhysicalAvailable * p.PageSize) >> 20) as u64, ((p.PhysicalTotal * p.PageSize) >> 20) as u64)
    }

    /// (current, finest possible, coarsest = Windows default), 100 ns units.
    fn timer() -> (u32, u32, u32) {
        let (mut max, mut min, mut cur) = (0, 0, 0);
        unsafe { NtQueryTimerResolution(&mut max, &mut min, &mut cur) };
        (cur, min, max)
    }

    /// SystemProcessorPerformanceInformation (class 8), per core, as rs-bench idle reads it.
    fn cores() -> Vec<Core> {
        #[derive(Clone, Copy, Default)]
        #[repr(C)]
        struct T {
            idle: i64,
            kernel: i64,
            user: i64,
            dpc: i64,
            interrupt: i64,
            interrupts: u32,
        }
        let mut v = vec![T::default(); 256];
        let mut got = 0u32;
        unsafe { NtQuerySystemInformation(8, v.as_mut_ptr().cast(), (v.len() * size_of::<T>()) as u32, &mut got) };
        v.truncate(got as usize / size_of::<T>());
        v.iter().map(|t| [t.kernel + t.user, t.dpc, t.interrupt]).collect()
    }

    fn now_ft() -> u64 {
        let mut t = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        unsafe { windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime(&mut t) };
        ft(t)
    }

    fn report_file() -> PathBuf {
        state_file().with_file_name("session-report.txt")
    }

    fn throttle(h: HANDLE, on: bool) {
        let bit = if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 };
        let s = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: bit, StateMask: bit };
        unsafe {
            SetProcessInformation(h, ProcessPowerThrottling, (&s as *const PROCESS_POWER_THROTTLING_STATE).cast(), size_of_val(&s) as u32)
        };
        // --ecores: only the efficiency cores while quieted; none (every core again) when it ends, also after a crash
        match ECORES.get().filter(|e| on && !e.is_empty()) {
            Some(e) => unsafe { SetProcessDefaultCpuSets(h, e.as_ptr(), e.len() as u32) },
            None => unsafe { SetProcessDefaultCpuSets(h, std::ptr::null(), 0) },
        };
    }

    /// Old priority back, only if the pid still is the same process.
    fn unthrottle(pid: u32, born: u64, prio: u32) {
        if let Some(h) = open(pid) {
            if times(h).is_some_and(|t| t.0 == born) {
                throttle(h, false);
                unsafe { SetPriorityClass(h, prio) };
            }
            unsafe { CloseHandle(h) };
        }
    }

    /// With the user's own token: straight from an unelevated session, borrowed from the session's shell host when elevated
    /// (an elevated ShellAppRuntime, or a "basic user" one from runas, would not host Store apps properly).
    fn start_runtime() -> bool {
        if proc::elevated() { launch::program(&runtime_exe()) } else { std::process::Command::new(runtime_exe()).spawn().is_ok() }
    }

    /// rs-display, next to this program.
    fn rs_display(args: &[&str]) -> Option<i32> {
        let exe = std::env::current_exe().ok()?.with_file_name("rs-display.exe");
        let st = std::process::Command::new(&exe).args(args).status();
        if let Err(e) = &st {
            eprintln!("rs-session: {}: {e}", exe.display());
        }
        st.ok()?.code()
    }

    fn undo(s: &mut State) {
        if s.display && rs_display(&["restore"]) == Some(0) {
            s.display = false;
        }
        for (pid, born, prio) in s.eco.drain(..) {
            unthrottle(pid, born, prio);
        }
        if s.runtime {
            if !proc::pids("ShellAppRuntime.exe").is_empty() || start_runtime() {
                s.runtime = false;
            } else {
                eprintln!("rs-session: could not start ShellAppRuntime; it starts again at the next sign-in");
            }
        }
        save(s);
    }

    fn running(game: &str) -> bool {
        !proc::pids(game).is_empty()
    }

    fn secs(t: Instant) -> String {
        format!("{:.1} s", t.elapsed().as_secs_f64())
    }

    pub fn main(args: Vec<String>) -> i32 {
        let flag = |f: &str| args.iter().any(|a| a == f || a == "--all");
        match args.first().map(String::as_str) {
            Some("--version") => {
                println!("rs-session {}", winrust_game::BUILD);
                0
            }
            Some("history") => {
                let hist = report_file().with_file_name("session-history.txt");
                if let Some(l) = winrust_game::session::span(&std::fs::read_to_string(&hist).unwrap_or_default()) {
                    println!("{l}");
                }
                // alpha.226: summary lines that belong in the closing "to look at" line
                let mut game_look = vec![];
                for l in summary(&std::fs::read_to_string(&hist).unwrap_or_default()) {
                    if l.starts_with("main screen refresh rate: went down") {
                        game_look.push("the game lowered the main screen's refresh rate".to_string());
                    }
                    if l.starts_with("second screen in ")
                        && l.split("went black in ")
                            .nth(1)
                            .and_then(|r| r.split(',').next()?.trim().parse::<u32>().ok())
                            .is_some_and(|n| n > 0)
                    {
                        game_look.push("the second screen went black in a session".to_string());
                    }
                    println!("{l}");
                }
                // alpha.155: the last idle snapshot's M5 ranking (rs-session auto, alpha.153)
                if let Some(l) = std::fs::read_to_string(report_file().with_file_name("idle-rank.txt"))
                    .ok()
                    .and_then(|t| t.lines().find(|l| l.starts_with("candidates left")).map(str::to_owned))
                {
                    println!("idle snapshot (M5): {l}");
                }
                // alpha.191: what rs-env install did, at rest before it against the latest idle snapshot
                if let (Ok(b), Ok(n)) = (
                    std::fs::read_to_string(report_file().with_file_name("idle-before-install.json")),
                    std::fs::read_to_string(report_file().with_file_name("idle-auto.json")),
                ) {
                    winrust_game::session::since_install(&b, &n).iter().for_each(|l| println!("{l}"));
                }
                let (mut problems, mut asked) = (0, 0);
                // alpha.201: the anti-cheat prerequisites as they are now (rs-tune check, read-only), so trimming that
                // touched them would show in normal use; rs-tune never changes them
                if let Some(t) = sibling_out("rs-tune.exe", &["check"]) {
                    let mut l = t.lines().filter(|l| !l.trim().is_empty());
                    if let Some(first) = l.next() {
                        println!("anti-cheat prerequisites now: {first}");
                        for x in l.filter(|x| x.starts_with("PROBLEM") || x.starts_with("note")) {
                            println!("  {x}");
                            if x.starts_with("PROBLEM") {
                                problems += 1;
                            }
                        }
                    }
                }
                // alpha.206: the at-rest numbers across the stored idle snapshots
                if let Ok(t) = std::fs::read_to_string(report_file().with_file_name("idle-history.txt")) {
                    winrust_game::session::idle_trend(&t).iter().for_each(|l| println!("{l}"));
                }
                // alpha.187: Windows' own boot times, read with the idle snapshot
                if let Ok(j) = std::fs::read_to_string(report_file().with_file_name("boot-auto.json")) {
                    println!("{}", winrust_game::session::boot_line(&j));
                }
                // alpha.183: the idle DPC/ISR snapshot taken with it
                if let Ok(j) = std::fs::read_to_string(report_file().with_file_name("dpc-auto.json")) {
                    for l in winrust_game::bench::dpc_summary(&j) {
                        println!("idle snapshot DPC/ISR: {l}");
                    }
                }
                // alpha.164: what the minimal start may be missing (rs-bench asked, written with the idle snapshot)
                if let Ok(t) = std::fs::read_to_string(report_file().with_file_name("asked.txt")) {
                    let l: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).collect();
                    match l.first() {
                        Some(f) if f.starts_with("no turned-off service") => println!("turned-off services asked for: none"),
                        Some(_) => {
                            println!("turned-off services asked for (each line says how to add it back; or leave it off):");
                            l.iter().take(10).for_each(|x| println!("  {x}"));
                            asked = l.len();
                        }
                        None => {}
                    }
                }
                // alpha.221: a display below the highest refresh rate it offers (rs-display status, read only)
                let mut slow = 0;
                if let Some(t) = sibling_out("rs-display.exe", &["status"]) {
                    for l in t.lines().filter(|l| l.contains(" Hz, but offers ")) {
                        println!("refresh rate: {}", l.trim());
                        slow += 1;
                    }
                }
                // alpha.243: scheduled tasks nobody has looked at that start on their own and ran in the last week here
                // (rs-tune tasks, read only): the ones worth a source next
                let mut ran = vec![];
                if let Some(t) = sibling_out("rs-tune.exe", &["tasks", "--untested", "--own"]) {
                    ran = winrust_game::tune::ran_this_week(&t);
                    if !ran.is_empty() {
                        println!(
                            "scheduled tasks that start on their own, ran in the last 7 days and have no source yet: {}",
                            ran.iter().take(8).cloned().collect::<Vec<_>>().join(", ")
                        );
                    }
                }
                // alpha.203: one closing line with what is worth a look, so the long list need not be read through
                let mut look = game_look;
                if problems > 0 {
                    look.push(format!("{problems} anti-cheat problem(s) above"));
                }
                if asked > 0 {
                    look.push(format!("{asked} turned-off service(s) a program asked for"));
                }
                if slow > 0 {
                    look.push(format!("{slow} display(s) below their highest refresh rate"));
                }
                if !ran.is_empty() {
                    look.push(format!("{} scheduled task(s) without a source ran this week", ran.len()));
                }
                // alpha.240: the newest game had Properties > Compatibility settings (alpha.239), which can change how it
                // goes fullscreen; rs-display game lists them as Windows keeps them
                if winrust_game::session::newest_option(&std::fs::read_to_string(&hist).unwrap_or_default(), "compat-settings").as_deref()
                    == Some("set")
                {
                    look.push("the game has compatibility settings (rs-display game lists them)".to_string());
                }
                println!("to look at: {}", if look.is_empty() { "nothing".to_string() } else { look.join("; ") });
                0
            }
            Some("bundle") => {
                let out = std::path::PathBuf::from(args.get(1).map_or("rs-session-data.zip", String::as_str));
                let dir = report_file().with_file_name("");
                let Ok(exe) = std::env::current_exe() else { return 1 };
                let hist = std::process::Command::new(&exe).arg("history").output().map(|o| o.stdout).unwrap_or_default();
                if std::fs::write(dir.join("history.txt"), &hist).is_err() {
                    eprintln!("cannot write {}", dir.join("history.txt").display());
                    return 1;
                }
                // alpha.218: with it, the scheduled tasks and the sign-in programs as rs-tune lists them (read only), so
                // the next trimming can be chosen from what this PC runs
                // alpha.231: and the displays (sizes, refresh rates, HDR, MPO) and the anti-cheat prerequisites
                for (file, prog, arg) in [
                    ("tasks.txt", "rs-tune.exe", "tasks"),
                    ("startup.txt", "rs-tune.exe", "startup"),
                    ("displays.txt", "rs-display.exe", "status"),
                    ("anti-cheat.txt", "rs-tune.exe", "check"),
                    // alpha.238: Valorant's own display settings against the desktop, and its compatibility settings
                    ("game-settings.txt", "rs-display.exe", "game"),
                    // alpha.244: what this Windows is made of (packages, features, apps, services, drivers and their
                    // dependencies; rs-vhd inventory, read only, needs an admin terminal, takes about a minute), so the
                    // minimal-system work can start from this PC and not only the CI image
                    ("inventory.json", "rs-vhd.exe", "inventory"),
                ] {
                    // a file only when there is something in it (no game settings file: nothing for game-settings.txt)
                    if let Some(t) = sibling_out(prog, &[arg]).filter(|t| !t.is_empty()) {
                        let _ = std::fs::write(dir.join(file), t);
                    }
                }
                let names: Vec<&str> = BUNDLE.iter().copied().filter(|f| dir.join(f).is_file()).collect();
                let out = std::path::absolute(&out).unwrap_or(out);
                let _ = std::fs::remove_file(&out);
                let ok = std::process::Command::new("tar.exe")
                    .arg("-a")
                    .arg("-cf")
                    .arg(&out)
                    .arg("-C")
                    .arg(&dir)
                    .args(&names)
                    .status()
                    .is_ok_and(|s| s.success());
                if !ok {
                    eprintln!("tar.exe could not write {}", out.display());
                    return 1;
                }
                println!("{} file(s) in {}: {}", names.len(), out.display(), names.join(", "));
                // alpha.233: what the zip holds, so it is clear before it is sent
                println!(
                    "it holds program, service and task names, sign-in programs with their command lines, display settings (Windows' and the game's), Windows' own packages, features and drivers, and the measured numbers; no documents, passwords or browsing data"
                );
                0
            }
            Some("restore") => {
                let mut s = State::parse(&std::fs::read_to_string(state_file()).unwrap_or_default());
                if s.is_empty() {
                    println!("nothing to restore");
                    return 0;
                }
                let n = s.eco.len();
                undo(&mut s);
                println!(
                    "restored: {n} programs out of efficiency mode{}{}",
                    if s.runtime { "" } else { ", ShellAppRuntime running" },
                    if s.display { "; the display was NOT restored (run rs-display restore)" } else { "" }
                );
                if s.is_empty() { 0 } else { 1 }
            }
            Some(cmd @ ("run" | "auto")) if cmd == "auto" || args.len() >= 2 && !args[1].starts_with("--") => {
                let game = (cmd == "run").then(|| args[1].as_str());
                let displays = match display_for(&args, game) {
                    Ok(d) => d,
                    Err(e) => {
                        eprintln!("rs-session: {e}");
                        return 2;
                    }
                };
                // --eco-list history: the list `rs-session history` gives, read from the last games
                let args: Vec<String> = match args.iter().position(|a| a == "--eco-list") {
                    Some(i) if args.get(i + 1).is_some_and(|v| v == "history") => {
                        let h = std::fs::read_to_string(report_file().with_file_name("session-history.txt")).unwrap_or_default();
                        let l = history_list(&h).join(",");
                        println!(
                            "--eco-list history: {}",
                            if l.is_empty() { "no program busy in half the games, none listed" } else { &l }
                        );
                        let mut a = args.clone();
                        a[i + 1] = l;
                        a
                    }
                    _ => args.clone(),
                };
                let (listed, refused) = eco_list(&args);
                for r in &refused {
                    println!("--eco-list: {r} left alone (anti-cheat, sound, voice chat or graphics driver)");
                }
                let o = Opts {
                    listed,
                    lean: flag("--lean-shell"),
                    eco: flag("--eco"),
                    standby: flag("--standby"),
                    ecores: args.iter().any(|a| a == "--ecores"), // not in --all until measured
                    verbose: args.iter().any(|a| a == "--verbose"),
                    displays,
                    replay: args
                        .iter()
                        .position(|a| a == "--replay")
                        .map(|i| args.get(i + 1).filter(|v| !v.starts_with("--")).cloned().unwrap_or_else(|| "2m".into())),
                };
                match game {
                    Some(g) => run(g, &o),
                    None => {
                        // alpha.153: --idle-after S (default 600) and --idle-secs S (default 60) set the idle snapshot
                        let num = |name: &str, d: u64| {
                            args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(d)
                        };
                        auto(&o, args.iter().any(|a| a == "--borderless"), (num("--idle-after", 600), num("--idle-secs", 60)))
                    }
                }
            }
            _ => {
                eprintln!(
                    "usage: rs-session run <game.exe> [--display 1280x960|game|game:1280x960] | auto [--borderless] [--display game.exe=1280x960|game|game:1280x960]  [--lean-shell] [--eco] [--eco-list a.exe,b.exe] [--ecores] [--standby] [--all] | history | restore"
                );
                2
            }
        }
    }

    fn start() {
        unsafe { SetConsoleCtrlHandler(Some(on_ctrl), 1) };
        // alpha.169: rs-session itself in efficiency mode (EcoQoS, Microsoft's SetProcessInformation /
        // ProcessPowerThrottling): its 2 s checks and the event reader then run slow and, on a hybrid CPU, on the
        // efficiency cores, away from the game. Priority stays normal, so the programs it starts are not lowered.
        let s = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        };
        let ok = unsafe {
            SetProcessInformation(
                GetCurrentProcess(),
                ProcessPowerThrottling,
                (&s as *const PROCESS_POWER_THROTTLING_STATE).cast(),
                size_of_val(&s) as u32,
            )
        } != 0;
        println!("rs-session itself: efficiency mode {}", if ok { "on" } else { "not available" });
        let mut s = State::parse(&std::fs::read_to_string(state_file()).unwrap_or_default());
        if !s.is_empty() {
            println!("an earlier session did not end normally: restoring it first");
            undo(&mut s);
        }
    }

    /// The exe name of the foreground window's program when Windows reports it as a fullscreen game.
    /// alpha.268: the process list is the one `auto` already took this tick, and it is read only when Windows reports a
    /// fullscreen program (before, every 2-second tick took a second snapshot of all processes for this).
    fn fullscreen_game(borderless: bool, procs: &[(u32, String)]) -> Option<String> {
        let mut quns = 0;
        if unsafe { SHQueryUserNotificationState(&mut quns) } != 0 || !auto_game(quns, borderless, "game.exe") {
            return None;
        }
        let mut fg = 0u32;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut fg) };
        let exe = procs.iter().find(|p| p.0 == fg).map(|p| p.1.clone())?;
        auto_game(quns, borderless, &exe).then_some(exe)
    }

    struct Opts {
        /// --eco-list: efficiency mode for the whole game, busy or not
        listed: Vec<String>,
        lean: bool,
        eco: bool,
        standby: bool,
        /// --ecores: quieted programs also kept to the efficiency cores (CPU Sets) on a hybrid CPU
        ecores: bool,
        verbose: bool,
        /// (game exe, desktop size): set the stretched desktop as soon as that game starts, before it goes fullscreen
        displays: Vec<(String, String)>,
        /// alpha.157 --replay [len]: rs-replay records for the whole game (save with its hotkey), stopped at the end
        replay: Option<String>,
    }

    /// alpha.153: milliseconds since the last keyboard or mouse input in this session.
    fn idle_ms() -> u64 {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
        let mut li = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if unsafe { GetLastInputInfo(&mut li) } == 0 {
            return 0;
        }
        u64::from(unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount() }.wrapping_sub(li.dwTime))
    }

    /// alpha.153 (M5 data without a test): while auto waits and nobody has touched the PC for `after` seconds, once in
    /// 20 hours, rs-bench measures `secs` seconds of idle into idle-auto.json and ranks the programs into idle-rank.txt
    /// (what `rs-bench rank` gives), next to the session reports. Read-only.
    fn idle_snapshot(secs: u64) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            let dir = report_file().with_file_name("");
            let (json, rank) = (dir.join("idle-auto.json"), dir.join("idle-rank.txt"));
            let Ok(exe) = std::env::current_exe().map(|e| e.with_file_name("rs-bench.exe")) else { return };
            let ok = std::process::Command::new(&exe)
                .args(["idle", &secs.to_string(), "--env", "physical", "--label", "rs-session auto, nobody at the PC"])
                .arg("--out")
                .arg(&json)
                .stdout(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            // alpha.206: one line per snapshot in idle-history.txt (the last 60), for the trend in `history`
            if ok && let Ok(j) = std::fs::read_to_string(&json) {
                let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                if let Some(line) = winrust_game::session::idle_history_line(&j, unix) {
                    let h = dir.join("idle-history.txt");
                    let _ = std::fs::write(
                        &h,
                        winrust_game::session::idle_history_add(&std::fs::read_to_string(&h).unwrap_or_default(), &line, 60),
                    );
                }
            }
            if ok && let Ok(out) = std::process::Command::new(&exe).arg("rank").arg(&json).output() {
                let _ = std::fs::write(&rank, out.stdout);
                println!("idle snapshot: {} and {}", json.display(), rank.display());
            }
            // alpha.164 (add what is needed): turned-off services something tried to start, from the System log
            if let Ok(out) = std::process::Command::new(&exe).arg("asked").output() {
                let _ = std::fs::write(dir.join("asked.txt"), out.stdout);
            }
            // alpha.183 (DPC/ISR sources without a test): the slowest drivers' deferred calls while nobody is at the PC,
            // up to 30 s of the kernel's own trace (needs administrator rights, as the sign-in task has)
            // alpha.187: and the boot times Windows measured itself (read-only, its Diagnostics-Performance log)
            let _ = std::process::Command::new(&exe)
                .args(["boot", "--out"])
                .arg(dir.join("boot-auto.json"))
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
            let _ = std::process::Command::new(&exe)
                .args(["dpc", &secs.min(30).to_string(), "--out"])
                .arg(dir.join("dpc-auto.json"))
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        })
    }

    fn auto(o: &Opts, borderless: bool, (idle_after, idle_secs): (u64, u64)) -> i32 {
        // alpha.264: started by the sign-in task, the console window is this process's own (the VM showed it on the
        // desktop all day): close it. Run from a terminal, other processes share the console, and the output stays.
        let mut ids = [0u32; 2];
        if unsafe { windows_sys::Win32::System::Console::GetConsoleProcessList(ids.as_mut_ptr(), 2) } == 1 {
            launch::detach_console();
        }
        start();
        println!("watching for a fullscreen game (exclusive{})", if borderless { " or borderless" } else { "" });
        let mut worst = 0;
        let mut snap: Option<std::thread::JoinHandle<()>> = None;
        while !STOP.load(Ordering::SeqCst) {
            let due = || {
                std::fs::metadata(report_file().with_file_name("idle-auto.json"))
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_none_or(|age| age > Duration::from_secs(20 * 3600))
            };
            if snap.as_ref().is_none_or(|h| h.is_finished()) && idle_ms() >= idle_after * 1000 && due() {
                snap = Some(idle_snapshot(idle_secs));
            }
            // a game with a --display size is caught when it starts, so its desktop is ready before it goes fullscreen
            // alpha.193: Valorant is caught by name too, so a game in windowed fullscreen (which Windows does not report as
            // a fullscreen game) still gets its session
            // alpha.268: one process snapshot per tick for every check (before: one per listed game, plus one more)
            let procs = proc::list();
            let up = |g: &String| procs.iter().any(|p| p.1.eq_ignore_ascii_case(g));
            let listed = o.displays.iter().map(|d| d.0.clone()).chain(KNOWN_GAMES.iter().map(|g| g.to_string())).find(up);
            if let Some(game) = listed.or_else(|| fullscreen_game(borderless, &procs)) {
                worst = worst.max(session(&game, o));
            }
            std::thread::sleep(AUTO_TICK);
        }
        worst
    }

    /// The standard output of another WinRust program in this folder (read-only commands for `history`).
    fn sibling_out(prog: &str, args: &[&str]) -> Option<String> {
        let out = std::process::Command::new(std::env::current_exe().ok()?.with_file_name(prog)).args(args).output().ok()?;
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// alpha.209: what `bundle` puts in the zip (all under %LOCALAPPDATA%\WinRust, all written by WinRust itself).
    const BUNDLE: &[&str] = &[
        "history.txt",
        "tasks.txt",
        "startup.txt",
        "displays.txt",
        "anti-cheat.txt",
        "game-settings.txt",
        "inventory.json",
        "session-history.txt",
        "session-report.txt",
        "idle-auto.json",
        "idle-rank.txt",
        "idle-history.txt",
        "idle-before-install.json",
        "asked.txt",
        "dpc-auto.json",
        "boot-auto.json",
    ];

    /// Games `auto` starts a session for by name, whatever their window mode (Valorant's game process).
    const KNOWN_GAMES: &[&str] = &["VALORANT-Win64-Shipping.exe"];

    fn run(game: &str, o: &Opts) -> i32 {
        start();
        println!("waiting for {game}");
        while !running(game) {
            if STOP.load(Ordering::SeqCst) {
                return 0;
            }
            std::thread::sleep(TICK);
        }
        session(game, o)
    }

    fn session(game: &str, o: &Opts) -> i32 {
        let (lean, eco, standby, verbose) = (o.lean, o.eco, o.standby, o.verbose);
        let mut s = State::default();
        if o.ecores {
            let (e, p, n) = hybrid();
            if e.is_empty() {
                println!("--ecores: this CPU has one kind of core ({p} logical processors); efficiency mode only");
            } else {
                println!("--ecores: quieted programs run on the {n} efficiency-core logical processors only (of {})", p + n);
                let _ = ECORES.set(e);
            }
        }
        // alpha.177: the game's own settings against the stretched desktop, kept for the report and `history`
        let mut game_lines: Vec<String> = vec![];
        let size = o.displays.iter().find(|d| d.0.eq_ignore_ascii_case(game)).and_then(|(_, size)| {
            if size != "game" && !size.starts_with("game:") {
                return Some(size.clone());
            }
            let got = winrust_game::display::valorant_settings(game)
                .and_then(|f| std::fs::read_to_string(f).ok())
                .and_then(|t| winrust_game::display::game_size(&t));
            match winrust_game::session::display_size(size, got) {
                Some(s) => Some(s),
                None => {
                    println!(
                        "{game}: --display game: no resolution in the game's settings file, or the game is in windowed fullscreen (which takes the desktop's size: give a size for that case, like --display {game}=game:1280x960); desktop left as it is"
                    );
                    None
                }
            }
        });
        if let Some(size) = size.as_deref() {
            s.display = true;
            save(&s); // recorded before the change
            match rs_display(&["set", size]) {
                Some(0 | 1) => {
                    println!("{game}: desktop {size} stretched");
                    // alpha.159: whether the game's own setting matches, so Alt+Tab needs no mode change
                    if let Some((w, h)) = winrust_game::display::parse_size(size)
                        && let Some(f) = winrust_game::display::valorant_settings(game)
                        && let Ok(ini) = std::fs::read_to_string(&f)
                    {
                        for l in winrust_game::display::game_settings(&ini, w, h) {
                            println!("{game}: game setting {l}");
                            game_lines.push(format!("display: game setting {l}"));
                        }
                    }
                }
                _ => {
                    println!("{game}: rs-display set {size} failed; the session goes on without it");
                    undo(&mut s);
                }
            }
        }
        let lean = lean && {
            let explorer = !proc::shell_explorers().is_empty();
            if explorer {
                println!("--lean-shell skipped: Explorer is the shell and would start them again (WinRust's shell needed)");
            }
            !explorer
        };
        let standby = standby && {
            let ok = mem::lists().is_some();
            if !ok {
                println!("--standby skipped: needs administrator rights");
            }
            ok
        };
        // alpha.152: the display watch runs for the whole game, so the session records whether the second screen went
        // black on Alt+Tab and how long each Alt+Tab took
        let stop = report_file().with_file_name("watch-stop");
        let _ = std::fs::remove_file(&stop);
        // alpha.190: in every session, stretched or not, so history can set the two side by side
        let watcher = Some(()).map(|_| {
            let exe = std::env::current_exe().ok()?.with_file_name("rs-display.exe");
            std::process::Command::new(exe)
                .args(["watch", "--until-file", &stop.to_string_lossy()])
                .stdout(std::process::Stdio::null())
                .spawn()
                .ok()
        });
        let replay = o.replay.as_ref().and_then(|len| {
            let exe = std::env::current_exe().ok()?.with_file_name("rs-replay.exe");
            let c = std::process::Command::new(&exe).args(["run", "--len", len]).stdout(std::process::Stdio::null()).spawn();
            match c {
                Ok(c) => {
                    println!("{game}: rs-replay keeps the last {len} (save with its hotkey, ctrl+alt+f10)");
                    Some(c)
                }
                Err(e) => {
                    println!("{game}: rs-replay did not start ({e}); the session goes on without it");
                    None
                }
            }
        });
        let start = Instant::now();
        // alpha.150: the game's frame times for the whole session, from DXGI's own events (administrator only)
        let gpids = proc::pids(game);
        let trace = winrust_game::present::start(&gpids);
        let (began, before, cores0, sys0, plan0) = (now_ft(), snapshot(), cores(), system(), power_plan());
        println!("{game} started: session on (lean-shell {lean}, eco {eco}, standby {standby})");

        let me = std::process::id();
        let total = mem::total_ram();
        let mut cpu: std::collections::HashMap<u32, u64> = Default::default();
        let (mut ended, mut purged, mut last_purge, mut tick) = (0, 0, None::<Instant>, 0u32);
        let (_, finest, default) = timer();
        let mut timer_seen = (u32::MAX, 0u32);
        let mut low_ram = ram();
        let pager = paging();
        let mut paged: Vec<f64> = vec![];
        while running(game) && !STOP.load(Ordering::SeqCst) {
            if lean {
                // ShellAppRuntime first: it starts the other two again
                for exe in LEAN.iter().rev() {
                    for pid in proc::pids(exe) {
                        if *exe == "ShellAppRuntime.exe" && !s.runtime {
                            s.runtime = true;
                            save(&s);
                        }
                        proc::kill(pid);
                        ended += 1;
                    }
                }
            }
            if (eco || !o.listed.is_empty()) && tick % ECO_EVERY == 0 {
                let mut fg = 0u32;
                unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut fg) };
                // brought to the front: full speed again
                if let Some(i) = s.eco.iter().position(|e| e.0 == fg) {
                    let (p, b, c) = s.eco.remove(i);
                    unthrottle(p, b, c);
                    save(&s);
                }
                let mut seen = std::collections::HashMap::new();
                let mut busiest: Vec<(u64, String)> = vec![];
                for (pid, name) in proc::list() {
                    if pid <= 4 || pid == me || pid == fg || keep(&name) || name.eq_ignore_ascii_case(game) {
                        continue;
                    }
                    let Some(h) = open(pid) else { continue }; // protected, or another user's
                    if let Some((born, used)) = times(h) {
                        seen.insert(pid, used);
                        if let Some(&was) = cpu.get(&pid) {
                            busiest.push((used.saturating_sub(was), name.clone()));
                        }
                        let listed = o.listed.iter().any(|l| l.eq_ignore_ascii_case(&name));
                        let busy = listed
                            || eco
                                && cpu.get(&pid).is_some_and(|&was| hog(used.saturating_sub(was), (TICK * ECO_EVERY).as_millis() as u64));
                        if busy && !s.eco.iter().any(|e| e.0 == pid) {
                            let prio = unsafe { GetPriorityClass(h) };
                            if prio != 0 && prio != REALTIME_PRIORITY_CLASS {
                                s.eco.push((pid, born, prio));
                                save(&s); // recorded before the change
                                throttle(h, true);
                                unsafe { SetPriorityClass(h, IDLE_PRIORITY_CLASS) };
                                println!(
                                    "{}: efficiency mode for {name} (pid {pid}{})",
                                    secs(start),
                                    if listed { ", --eco-list" } else { "" }
                                );
                            }
                        }
                    }
                    unsafe { CloseHandle(h) };
                }
                if verbose && !busiest.is_empty() {
                    busiest.sort_by_key(|b| std::cmp::Reverse(b.0));
                    let top: Vec<String> =
                        busiest.iter().take(3).map(|(d, n)| format!("{n} {:.0}%", *d as f64 / (ECO_EVERY as f64 * 100_000.0))).collect();
                    println!("{}: busiest {}", secs(start), top.join(", "));
                }
                let before = s.eco.len();
                s.eco.retain(|e| seen.contains_key(&e.0)); // exited
                if s.eco.len() != before {
                    save(&s);
                }
                cpu = seen;
            }
            if standby
                && tick % STANDBY_EVERY == 0
                && last_purge.is_none_or(|t| t.elapsed() >= Duration::from_secs(60))
                && let Some(l) = mem::lists().filter(|&l| mem::should_purge(l, total))
                && mem::purge_standby().is_ok()
            {
                purged += 1;
                last_purge = Some(Instant::now());
                println!("{}: standby list emptied (free {} MB, standby {} MB)", secs(start), l.free >> 20, l.standby >> 20);
            }
            if tick % ECO_EVERY == 0 {
                let t = timer().0;
                timer_seen = (timer_seen.0.min(t), timer_seen.1.max(t));
                low_ram.0 = low_ram.0.min(ram().0);
                if let Some(r) = pager.and_then(paging_rate) {
                    paged.push(r);
                }
            }
            tick += 1;
            std::thread::sleep(TICK);
        }
        let after = snapshot();
        let mut lines = background(&before, &after, began, start.elapsed().as_secs_f64(), game);
        lines.push(winrust_game::session::dwm_line(&before, &after, start.elapsed().as_secs_f64()));
        lines.extend(game_lines);
        // alpha.184: the game's display mode, read from its settings file (Valorant), so history compares the modes
        let mode = winrust_game::display::valorant_settings(game)
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|t| winrust_game::display::game_mode(&t))
            .map_or(String::new(), |m| format!(", game-mode {m}"));
        // alpha.151: what this session ran with, so `history` can compare frame times between option sets
        lines.push(format!(
            "options: lean-shell {lean}, eco {eco}, ecores {}, standby {standby}, eco-list {}, display {}, gpu-scheduling {}, windows-game-mode {}, windowed-optimizations {}, compat-settings {}{mode}, replay {}",
            o.ecores,
            if o.listed.is_empty() { "none".to_string() } else { o.listed.join(",") },
            s.display,
            winrust_game::gpu::scheduling_word(),
            // alpha.213: Windows' Game Mode switch (Settings, Gaming, Game Mode), read only, so history compares it too;
            // "default" when the switch was never touched
            match winrust_common::reg::get_dword(r"HKCU\Software\Microsoft\GameBar", "AutoGameModeEnabled") {
                Some(0) => "off",
                Some(_) => "on",
                None => "default",
            },
            // alpha.214: Windows 11's "Optimizations for windowed games" switch, read only (matters in windowed fullscreen)
            winrust_game::gpu::windowed_optimizations(
                winrust_common::reg::get_text(r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences", "DirectXUserGlobalSettings").as_deref()
            ),
            // alpha.239: whether the game has Properties > Compatibility settings (AppCompatFlags\Layers), so history
            // compares sessions with and without them
            winrust_game::display::compat_word(game, &winrust_game::display::layers()),
            o.replay.as_deref().unwrap_or("off")
        ));
        lines.extend(interrupts(&cores0, &cores()));
        lines.push(system_line(sys0, system()));
        lines.push(power_line(&plan0, &power_plan()));
        lines.push(memory_line(low_ram.0, low_ram.1));
        if let Some(p) = pager {
            unsafe { PdhCloseQuery(p.0) };
            if let Some(l) = paging_line(&paged) {
                lines.push(l);
            }
        }
        if timer_seen.1 > 0 {
            lines.push(timer_line(timer_seen, (finest, default)));
        }
        if let Some(Some(mut w)) = watcher {
            let _ = std::fs::write(&stop, "");
            let t = Instant::now();
            while w.try_wait().ok().flatten().is_none() && t.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = w.kill();
            let _ = std::fs::remove_file(&stop);
            let log = std::fs::read_to_string(report_file().with_file_name("display-watch.txt")).unwrap_or_default();
            lines.extend(winrust_game::session::watch_lines(&log));
        }
        if let Some(mut r) = replay {
            let exe = std::env::current_exe().map(|e| e.with_file_name("rs-replay.exe")).unwrap_or_default();
            let _ = std::process::Command::new(&exe).arg("stop").output();
            let t = Instant::now();
            while r.try_wait().ok().flatten().is_none() && t.elapsed() < Duration::from_secs(15) {
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = r.kill();
        }
        let mut lost = 0;
        lines.push(winrust_game::session::frames_line(trace.map(|t| {
            let (ev, freq, l) = t.stop();
            lost = l;
            winrust_game::bench::present_intervals(&ev, freq, &gpids).map_or(vec![], |p| p.1)
        })));
        // alpha.169: the watcher runs in efficiency mode; if that ever made it fall behind, the trace says so here
        if lost > 0 {
            lines.push(format!("frames: the trace lost {lost} event(s), so the numbers above miss some frames"));
        }
        let n = s.eco.len();
        undo(&mut s);
        for l in &lines {
            println!("{l}");
        }
        let _ = std::fs::write(report_file(), format!("{game}\r\n{}\r\n", lines.join("\r\n")));
        // the last 60 sessions (alpha.210; 20 before), newest first, so the choice of --eco-list can rest on more than one game
        // and each option still has 3 sessions a side for the frame-time verdict after a few weeks of normal play
        let st = unsafe {
            let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
            windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
            t
        };
        let head = format!("== {}-{:02}-{:02} {:02}:{:02} {game}", st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute);
        let hist = report_file().with_file_name("session-history.txt");
        let old = std::fs::read_to_string(&hist).unwrap_or_default();
        let _ = std::fs::write(&hist, history(&old, &format!("{head}\r\n{}", lines.join("\r\n")), 60));
        println!(
            "{game} ended after {}: session off; shell processes ended {ended}, efficiency mode undone for {n}, standby purges {purged}{}",
            secs(start),
            if s.runtime { "; ShellAppRuntime NOT restarted" } else { "" }
        );
        if s.display {
            println!("the display was NOT restored: run rs-display restore");
        }
        if s.is_empty() { 0 } else { 1 }
    }
}
