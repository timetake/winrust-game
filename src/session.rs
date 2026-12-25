//! rs-session's rules and its state file. A game session changes things only while the game runs; the state file
//! records each change as it is made, so `rs-session restore` can undo them after a crash or a reboot-free kill.

/// Started again by ShellAppRuntime whenever they are ended; with Explorer gone (WinRust's shell) nothing else needs them
/// during a game. ShellAppRuntime is what lets Store apps open without Explorer, so it comes back when the game ends.
pub const LEAN: [&str; 3] = ["StartMenuExperienceHost.exe", "SearchHost.exe", "ShellAppRuntime.exe"];

/// Never put into efficiency mode: the system, sound, the screen, anti-cheat, voice chat and streaming, the shell.
const KEEP: &[&str] = &[
    "system",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "dwm.exe",
    "audiodg.exe",
    "fontdrvhost.exe",
    "svchost.exe",
    "msmpeng.exe",
    "topbar.exe",
    "reshell.exe",
    "rs-shell.exe",
    "vgc.exe",
    "vgtray.exe",
    "riotclientservices.exe",
    "easyanticheat.exe",
    "easyanticheat_eos.exe",
    "beservice.exe",
    "beservice_x64.exe",
    "faceitclient.exe",
    "faceitservice.exe",
    "discord.exe",
    "obs64.exe",
    "obs32.exe",
    "teamspeak.exe",
    "ts3client_win64.exe",
    "mumble.exe",
    "nvcontainer.exe",
    "nvdisplay.container.exe",
    "amdrsserv.exe",
    "rs-session.exe",
];

pub fn keep(exe: &str) -> bool {
    KEEP.iter().any(|k| k.eq_ignore_ascii_case(exe))
}

/// v1.3 `--eco-list a.exe,b.exe`: programs the user picked (from session-report.txt) that get efficiency mode for the
/// whole game, busy or not. Programs on the keep list (anti-cheat, sound, voice chat, GPU) are refused and named.
pub fn eco_list(args: &[String]) -> (Vec<String>, Vec<String>) {
    let list = args.iter().position(|a| a == "--eco-list").and_then(|i| args.get(i + 1));
    list.map_or("", |s| s.as_str())
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| if s.to_ascii_lowercase().ends_with(".exe") { s.to_owned() } else { format!("{s}.exe") })
        .partition(|s| !keep(s))
}

/// `--eco-list history`: the programs `rs-session history` would name for `--eco-list`, from session-history.txt.
pub fn history_list(hist: &str) -> Vec<String> {
    summary(hist)
        .iter()
        .find_map(|l| l.trim_start().strip_prefix("to quiet them: --eco-list ")?.split(' ').next().map(str::to_owned))
        .map_or(vec![], |l| l.split(',').map(str::to_owned).collect())
}

/// `SHQueryUserNotificationState` values: 3 is a Direct3D exclusive-fullscreen app (what a game in "fullscreen" mode
/// reports), 2 is any other app covering the whole screen, which is also a fullscreen video or a presentation.
pub const QUNS_BUSY: i32 = 2;
pub const QUNS_RUNNING_D3D_FULL_SCREEN: i32 = 3;

/// Whether `rs-session auto` starts a session for the foreground program: always for exclusive fullscreen, for
/// borderless only when asked (`--borderless`), never for the shell itself or a program on the keep list.
pub fn auto_game(quns: i32, borderless: bool, exe: &str) -> bool {
    let fullscreen = quns == QUNS_RUNNING_D3D_FULL_SCREEN || (borderless && quns == QUNS_BUSY);
    fullscreen && !exe.is_empty() && !keep(exe) && !exe.eq_ignore_ascii_case("explorer.exe")
}

/// `--display` values: `1280x960` for `run`, `game.exe=1280x960` (any number of them) for `auto`.
/// alpha.211: the desktop size a `--display` value asks for once the game's settings file is read: `game` takes the
/// file's size, `game:WxH` the file's size or WxH when it has none, anything else is the size itself.
pub fn display_size(value: &str, from_file: Option<(u32, u32)>) -> Option<String> {
    match (value.strip_prefix("game:"), value == "game", from_file) {
        (_, _, Some((w, h))) if value == "game" || value.starts_with("game:") => Some(format!("{w}x{h}")),
        (Some(fallback), _, None) => Some(fallback.to_owned()),
        (None, true, None) => None,
        _ => Some(value.to_owned()),
    }
}

pub fn display_for(args: &[String], game: Option<&str>) -> Result<Vec<(String, String)>, String> {
    let mut out = vec![];
    for (i, a) in args.iter().enumerate() {
        if a != "--display" {
            continue;
        }
        let v = args.get(i + 1).ok_or("--display needs a value")?;
        let (exe, size) = match (game, v.split_once('=')) {
            (Some(g), None) => (g.to_owned(), v.as_str()),
            (None, Some((e, s))) if !e.is_empty() => (e.to_owned(), s),
            _ => return Err(format!("--display {v}: use {}", if game.is_some() { "1280x960" } else { "game.exe=1280x960" })),
        };
        // alpha.162 `game`: the size the game itself is set to, read when it starts (Valorant's settings file)
        // alpha.211 `game:1280x960`: the game's size, or this one when the file has none (windowed fullscreen)
        let fixed = size.strip_prefix("game:").unwrap_or(if size == "game" { "" } else { size });
        if !fixed.is_empty() {
            crate::display::parse_size(fixed).ok_or(format!("--display {v}: not a size like 1280x960, game or game:1280x960"))?;
        }
        out.push((exe, size.to_owned()));
    }
    Ok(out)
}

/// Used more than half a core over the tick (CPU time in 100 ns units, tick in milliseconds).
pub fn hog(cpu_delta: u64, tick_ms: u64) -> bool {
    cpu_delta > tick_ms * 10_000 / 2
}

/// One process at a moment: (pid, exe, creation time, user + kernel time), times in 100 ns units.
pub type Snap = (u32, String, u64, u64);

/// alpha.191: the system at rest before `rs-env install` changed anything against the latest idle snapshot, both from
/// `rs-bench idle` JSON: what installing WinRust Game did to processes, threads and memory, from normal use.
pub fn since_install(before: &str, now: &str) -> Vec<String> {
    let (b, n) = (crate::bench::json_numbers(before), crate::bench::json_numbers(now));
    let get = |v: &[(String, f64)], k: &str| v.iter().find(|x| x.0 == k).map(|x| x.1);
    let mut out = vec![];
    // alpha.251: with METRICS.md's target for each (a share of the number before; tasks only have to go down), so the
    // line says whether it is met. One measurement each side, so it is a first look, not the verdict
    for (k, label, unit, target) in [
        ("processes", "processes", "", 0.6),
        ("threads", "threads", "", 0.7),
        ("services_running", "services running", "", 0.7),
        ("tasks_enabled", "scheduled tasks enabled", "", 1.0),
        ("commit_mb", "memory committed", " MB", 0.7),
        ("ram_used_mb", "RAM in use", " MB", 0.7),
    ] {
        if let (Some(x), Some(y)) = (get(&b, k), get(&n, k)) {
            let goal = if target < 1.0 { format!("target {:.0}% or less", target * 100.0) } else { "target lower".into() };
            let met = if target < 1.0 { y <= x * target } else { y < x };
            out.push(format!(
                "  {label}: {x:.0}{unit} -> {y:.0}{unit} ({:+.0}%; {goal}: {})",
                (y - x) / x.max(1.0) * 100.0,
                if met { "met" } else { "not met" }
            ));
        }
    }
    // alpha.200: what WinRust's own background tools cost now (rs-session, rs-replay), so the saving is net of them
    if let (Some(p), Some(m)) = (get(&n, "winrust_tools"), get(&n, "winrust_tools_ws_mb")) {
        out.push(format!("  WinRust's own background tools now: {p:.0} process(es), {m:.1} MB (included in the numbers above)"));
    }
    // alpha.195: which services stopped running and which are new, by name, so the change can be traced to a group
    // (or to something installed since)
    let svcs = |j: &str| -> Vec<String> {
        j.split("\"services\": [")
            .nth(1)
            .and_then(|r| r.split(']').next())
            .map(|r| r.split(',').map(|x| x.trim().trim_matches('"').to_string()).filter(|x| !x.is_empty()).collect())
            .unwrap_or_default()
    };
    let (sb, sn) = (svcs(before), svcs(now));
    let list = |v: Vec<&String>| {
        let n = v.len();
        let mut l: Vec<&str> = v.into_iter().take(12).map(String::as_str).collect();
        l.sort_unstable();
        format!("{n}{}{}", if n > 0 { ": " } else { "" }, l.join(", ") + if n > 12 { ", …" } else { "" })
    };
    if !sb.is_empty() && !sn.is_empty() {
        let gone: Vec<&String> = sb.iter().filter(|x| !sn.iter().any(|y| y.eq_ignore_ascii_case(x))).collect();
        let new: Vec<&String> = sn.iter().filter(|x| !sb.iter().any(|y| y.eq_ignore_ascii_case(x))).collect();
        out.push(format!("  services no longer running {}", list(gone)));
        out.push(format!("  services running now that were not {}", list(new)));
    }
    if !out.is_empty() {
        out.insert(0, "since rs-env install (at rest before it, against the latest idle snapshot; one measurement each):".into());
    }
    out
}

/// alpha.206: one line per idle snapshot for idle-history.txt: Unix time, then the at-rest numbers that trimming moves.
pub fn idle_history_line(json: &str, unix: u64) -> Option<String> {
    let n = crate::bench::json_numbers(json);
    let get = |k: &str| n.iter().find(|x| x.0 == k).map(|x| x.1);
    let v: Vec<String> = IDLE_KEYS.iter().map(|k| get(k).map(|x| format!("{x:.0}"))).collect::<Option<_>>()?;
    Some(format!("{unix} {}", v.join(" ")))
}

const IDLE_KEYS: [&str; 5] = ["processes", "threads", "services_running", "commit_mb", "ram_used_mb"];

/// The last `keep` lines of idle-history.txt with `line` added.
pub fn idle_history_add(text: &str, line: &str, keep: usize) -> String {
    let mut l: Vec<&str> = text.lines().filter(|x| !x.trim().is_empty()).collect();
    l.push(line);
    let start = l.len().saturating_sub(keep);
    l[start..].iter().map(|x| format!("{x}\n")).collect()
}

/// alpha.206: how the at-rest numbers moved across the stored idle snapshots (oldest against newest), so something
/// installed later that adds background programs shows up without a test.
pub fn idle_trend(text: &str) -> Vec<String> {
    let rows: Vec<Vec<f64>> = text
        .lines()
        .filter_map(|l| l.split_whitespace().map(|x| x.parse().ok()).collect::<Option<Vec<f64>>>())
        .filter(|r| r.len() == 6)
        .collect();
    let (Some(a), Some(b)) = (rows.first(), rows.last()) else { return vec![] };
    if rows.len() < 2 {
        return vec![];
    }
    let days = (b[0] - a[0]) / 86400.0;
    let mut out = vec![format!("idle snapshots over {days:.0} day(s) ({} snapshots, oldest -> newest):", rows.len())];
    for (i, (label, unit)) in
        [("processes", ""), ("threads", ""), ("services running", ""), ("memory committed", " MB"), ("RAM in use", " MB")]
            .iter()
            .enumerate()
    {
        let (x, y) = (a[i + 1], b[i + 1]);
        out.push(format!("  {label}: {x:.0}{unit} -> {y:.0}{unit} ({:+.0}%)", (y - x) / x.max(1.0) * 100.0));
    }
    out
}

/// alpha.187: the boot times Windows itself measured (Diagnostics-Performance event 100, `rs-bench boot` JSON) as one
/// history line, so a trimmed system's effect on boot shows from normal use.
pub fn boot_line(json: &str) -> String {
    let num = |k: &str| json.split(&format!("\"{k}\": ")).nth(1).and_then(|r| r.split([',', '\n']).next()?.trim().parse::<u64>().ok());
    let recent: Vec<&str> = json
        .split("\"recent_boot_ms\": [")
        .nth(1)
        .and_then(|r| r.split(']').next())
        .map(|r| r.split(',').map(str::trim).filter(|x| !x.is_empty()).collect())
        .unwrap_or_default();
    match num("boot_events") {
        Some(0) | None => "boot: Windows has no boot measurement in its log yet".into(),
        Some(_) => {
            let slow = json
                .split("\"slow\": [")
                .nth(1)
                .and_then(|r| r.split("\"name\": ").nth(1))
                .and_then(|r| r.split(", \"total_ms\"").next())
                .map_or(String::new(), |n| format!("; slowest to start: {}", n.trim_matches('"')));
            format!(
                "boot (Windows' own measurement): last {} ms, the {} before it: {} ms{slow}",
                num("boot_ms").unwrap_or(0),
                recent.len().saturating_sub(1),
                recent.iter().skip(1).copied().collect::<Vec<_>>().join(", ")
            )
        }
    }
}

/// alpha.184: desktop composition's own CPU over the game, from the two snapshots (100 ns units), as one report line.
/// With the game in exclusive fullscreen or independent flip DWM has little to do; a composed window costs it more.
pub fn dwm_line(before: &[Snap], after: &[Snap], secs: f64) -> String {
    let used = |v: &[Snap]| v.iter().filter(|x| x.1.eq_ignore_ascii_case("dwm.exe")).map(|x| (x.0, x.2, x.3)).collect::<Vec<_>>();
    let (b, a) = (used(before), used(after));
    let d: u64 = a.iter().map(|x| x.2.saturating_sub(b.iter().find(|y| y.0 == x.0 && y.1 == x.1).map_or(0, |y| y.2))).sum();
    format!("DWM during the game: {:.1}% of one core", d as f64 / 1e7 / secs.max(0.001) * 100.0)
}

/// v1.3: what ran next to the game. CPU time each program used between the session's two snapshots, summed per exe,
/// busiest first, with how many of its processes started during the game. Programs that started and ended within the
/// session are not seen (two snapshots only, so the session costs nothing extra while the game runs).
pub fn background(before: &[Snap], after: &[Snap], started: u64, secs: f64, game: &str) -> Vec<String> {
    let mut per: Vec<(String, u64, u32)> = vec![];
    for (pid, exe, born, used) in after {
        let was = before.iter().find(|b| b.0 == *pid && b.2 == *born).map_or(0, |b| b.3);
        let new = (*born >= started) as u32;
        let d = used.saturating_sub(was);
        match per.iter_mut().find(|p| p.0.eq_ignore_ascii_case(exe)) {
            Some(p) => {
                p.1 += d;
                p.2 += new;
            }
            None => per.push((exe.clone(), d, new)),
        }
    }
    per.sort_by_key(|p| std::cmp::Reverse(p.1));
    let pct = |d: u64| d as f64 / 1e7 / secs.max(1.0) * 100.0;
    let (g, rest): (Vec<_>, Vec<_>) = per.into_iter().partition(|p| p.0.eq_ignore_ascii_case(game));
    let other: u64 = rest.iter().map(|p| p.1).sum();
    let mut out = vec![format!(
        "background CPU over {secs:.0} s: {:.1} s in all ({:.1}% of one core); the game itself {:.1} s",
        other as f64 / 1e7,
        pct(other),
        g.iter().map(|p| p.1).sum::<u64>() as f64 / 1e7
    )];
    for (exe, d, new) in rest.iter().take(10).filter(|p| p.1 > 0) {
        let n = if *new > 0 { format!(", {new} started during the game") } else { String::new() };
        out.push(format!("  {exe:<32} {:>7.1} s  {:>5.1}%{n}", *d as f64 / 1e7, pct(*d)));
    }
    let late: Vec<&str> = rest.iter().filter(|p| p.2 > 0 && p.1 == 0).map(|p| p.0.as_str()).collect();
    if !late.is_empty() {
        out.push(format!("  also started during the game: {}", late.join(", ")));
    }
    // the closing of the loop: the busy ones efficiency mode may take (1% of one core or more, not on the keep list)
    let busy: Vec<&str> = rest
        .iter()
        .filter(|p| pct(p.1) >= 1.0 && !keep(&p.0) && p.0.to_ascii_lowercase().ends_with(".exe"))
        .filter(|p| !p.0.to_ascii_lowercase().starts_with("rs-"))
        .take(5)
        .map(|p| p.0.as_str())
        .collect();
    if !busy.is_empty() {
        out.push(format!("  to quiet them next time: --eco-list {} (only if nothing in the game needs them)", busy.join(",")));
    }
    out
}

/// One core's counters from `NtQuerySystemInformation(SystemProcessorPerformanceInformation)`, in 100 ns units:
/// kernel + user time (kernel includes idle), DPC time, interrupt time.
pub type Core = [i64; 3];

/// v1.3: time the CPUs spent in DPCs and interrupt handlers while the game ran, the same measure as `dpc_pct` +
/// `isr_pct` in `rs-bench idle`. Drivers run there ahead of every thread, the game's too, so a high figure points at a
/// driver (network, audio, storage, GPU) rather than at a program. The busiest core matters as much as the average:
/// one core taken by DPCs stalls whatever game thread is scheduled on it. Unindented, so `summary` skips the line.
pub fn interrupts(before: &[Core], after: &[Core]) -> Option<String> {
    let d: Vec<[i64; 3]> = before.iter().zip(after).map(|(b, a)| [a[0] - b[0], a[1] - b[1], a[2] - b[2]]).collect();
    let total: i64 = d.iter().map(|c| c[0]).sum();
    if d.is_empty() || total <= 0 {
        return None;
    }
    let pct = |x: i64, of: i64| 100.0 * x as f64 / of.max(1) as f64;
    let (dpc, isr): (i64, i64) = (d.iter().map(|c| c[1]).sum(), d.iter().map(|c| c[2]).sum());
    let (core, worst) = d.iter().enumerate().map(|(i, c)| (i, pct(c[1] + c[2], c[0]))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    Some(format!(
        "DPC + interrupts during the game: {:.2}% of all CPU time (DPC {:.2}%, interrupts {:.2}%), busiest core {core} at {worst:.2}%; compare with dpc_pct + isr_pct from rs-bench idle",
        pct(dpc + isr, total),
        pct(dpc, total),
        pct(isr, total)
    ))
}

/// v1.3: the system timer resolution seen while the game ran, sampled every 5 s with `NtQueryTimerResolution`
/// (100 ns units): `seen` is (finest, coarsest) of the samples, `limits` is (finest the hardware allows, Windows
/// default). The timer runs at the finest any program asked for with `timeBeginPeriod`; per Microsoft's
/// documentation of that function, since Windows 10 2004 only the programs that asked get it, and since Windows 11 a
/// minimized or hidden one may not. So a coarse value here means nothing asked; a fine one does not prove it was the
/// game. A measurement only: the session changes no timer.
pub fn timer_line(seen: (u32, u32), limits: (u32, u32)) -> String {
    let ms = |t: u32| t as f64 / 10_000.0;
    format!(
        "system timer resolution while the game ran: {:.2} to {:.2} ms (finest possible {:.2} ms, Windows default {:.2} ms)",
        ms(seen.0),
        ms(seen.1),
        ms(limits.0),
        ms(limits.1)
    )
}

/// v1.3: processes, threads and committed memory (MB) of the whole system when the game started and when it ended
/// (GetPerformanceInfo), the idle metrics of METRICS.md section 1 seen around a game. Unindented, so `summary` skips it.
pub fn system_line(start: (u32, u32, u64), end: (u32, u32, u64)) -> String {
    format!(
        "system when the game started / ended: {} / {} processes, {} / {} threads, {} / {} MB committed",
        start.0, end.0, start.1, end.1, start.2, end.2
    )
}

/// The active power plan when the game started and ended (alpha.99), by its friendly name: a plan like Balanced or a
/// maker's own can hold the CPU at lower clocks, which shows as worse lows; this only reads it, nothing is changed.
pub fn power_line(start: &str, end: &str) -> String {
    if start == end {
        format!("power plan while the game ran: {start}")
    } else {
        format!("power plan when the game started / ended: {start} / {end}")
    }
}

/// The lowest available RAM seen while the game ran (alpha.88), (MB, total MB): when it gets near zero Windows pages
/// out, which shows as stutter; the game's own memory is not read, so its process is not opened.
pub fn memory_line(lowest: u64, total: u64) -> String {
    format!("lowest available RAM while the game ran: {lowest} MB of {total} MB ({:.0}%)", lowest as f64 * 100.0 / total.max(1) as f64)
}

/// Hard page reads while the game ran (alpha.91), from \Memory\Pages Input/sec read every few seconds: average and
/// highest. With the lowest-RAM line it tells stutter from paging apart from other causes. None without samples.
pub fn paging_line(rates: &[f64]) -> Option<String> {
    let max = rates.iter().copied().reduce(f64::max)?;
    Some(format!(
        "hard page reads while the game ran: {:.0} pages/s on average, {max:.0} at most ({} samples)",
        rates.iter().sum::<f64>() / rates.len() as f64,
        rates.len()
    ))
}

/// session-history.txt: the newest report first, then the older ones, at most `keep` in all. Each report starts with a
/// line "== <when> <game>".
pub fn history(old: &str, new: &str, keep: usize) -> String {
    let mut blocks: Vec<String> = vec![new.trim_end().to_owned()];
    for l in old.lines() {
        if l.starts_with("== ") {
            blocks.push(String::new());
        }
        if blocks.len() > 1 {
            let b = blocks.last_mut().unwrap();
            b.push_str(l);
            b.push_str("\r\n");
        }
    }
    blocks.truncate(keep.max(1));
    blocks.iter().map(|b| b.trim_end().to_owned() + "\r\n").collect()
}

/// v1.3: across the games in session-history.txt, the background programs that were busy (1% of one core or more) in at
/// least half of them, most often first: firmer ground for `--eco-list` than a single game.
/// alpha.212: how much the history holds, newest and oldest game, so it is clear whether the verdicts below can be
/// there yet (each option needs 3 games a side).
pub fn span(hist: &str) -> Option<String> {
    let heads: Vec<&str> = hist.lines().filter_map(|l| l.strip_prefix("== ")).collect();
    let when = |h: &str| h.rsplit_once(' ').map_or(h.to_string(), |(t, _)| t.to_string());
    Some(format!(
        "{} game(s) recorded, newest {} , oldest {} (each option needs 3 games a side for a verdict)",
        heads.len(),
        when(heads.first()?),
        when(heads.last()?)
    ))
    .map(|s| s.replace(" ,", ","))
}

pub fn summary(hist: &str) -> Vec<String> {
    let mut out = busy(hist);
    out.extend(frames_by_options(hist));
    out.extend(frames_by_option_key(hist));
    // alpha.155: the second-screen verdicts, alpha.190 split into stretched sessions and the others (the watch runs in
    // every session since then); a session with no options line ran before alpha.151, when only stretched ones watched
    let kind = |b: &str| {
        if b.lines().any(|l| l.starts_with("options: ") && l.contains(", display false")) { "not stretched" } else { "stretched" }
    };
    for k in ["stretched", "not stretched"] {
        let screens: Vec<&str> = hist
            .split("== ")
            .skip(1)
            .filter(|b| kind(b) == k)
            .flat_map(|b| b.lines().filter_map(|l| l.strip_prefix("display: second screen: ")))
            .collect();
        let (black, kept) = (
            screens.iter().filter(|l| l.starts_with("went black")).count(),
            screens.iter().filter(|l| l.contains("never went black")).count(),
        );
        if black + kept > 0 {
            out.push(format!(
                "second screen in {} {k} session(s) with two displays: went black in {black}, never in {kept} (the screen recording is still the acceptance test)",
                black + kept
            ));
        }
    }
    // alpha.184: desktop composition's CPU during the games, by the game's display mode where the options line has it
    let mut dwm: Vec<(String, f64)> = vec![];
    for b in hist.split("== ").skip(1) {
        let mode =
            b.lines().find_map(|l| l.strip_prefix("options: ")).and_then(|o| o.split(", ").find_map(|p| p.strip_prefix("game-mode ")));
        if let Some(v) = b.lines().find_map(|l| l.strip_prefix("DWM during the game: ")?.split('%').next()?.parse::<f64>().ok()) {
            dwm.push((mode.unwrap_or("not recorded").to_owned(), v));
        }
    }
    let mut modes: Vec<&str> = dwm.iter().map(|d| d.0.as_str()).collect();
    modes.sort_unstable();
    modes.dedup();
    for m in modes {
        let mut v: Vec<f64> = dwm.iter().filter(|d| d.0 == m).map(|d| d.1).collect();
        v.sort_by(f64::total_cmp);
        out.push(format!("DWM during {} game(s), game display mode {m}: {:.1}% of one core typical", v.len(), v[v.len() / 2]));
    }
    // alpha.177: the game's own settings in the stretched sessions: in how many something did not match the desktop
    let blocks: Vec<&str> = hist.split("== ").skip(1).filter(|b| b.contains("display: game setting ")).collect();
    if !blocks.is_empty() {
        let off: Vec<&str> = blocks
            .iter()
            .filter(|b| b.lines().any(|l| l.starts_with("display: game setting ") && !l.trim_end().ends_with("ok")))
            .copied()
            .collect();
        out.push(format!(
            "game settings in {} stretched session(s): all matched the desktop in {}{}",
            blocks.len(),
            blocks.len() - off.len(),
            if off.is_empty() { String::new() } else { "; run rs-display game to see what to change".into() }
        ));
    }
    // alpha.165: Alt+Tab across the sessions: how fast the program came to the front, and in how many sessions an
    // Alt+Tab changed a display mode (the cause of a screen going black or stuttering); alpha.190 by kind of session
    for k in ["stretched", "not stretched"] {
        let tabs: Vec<(Option<f64>, bool)> = hist
            .split("== ")
            .skip(1)
            .filter(|b| kind(b) == k)
            .flat_map(|b| b.lines().filter_map(|l| l.strip_prefix("display: Alt+Tab: ")))
            .filter(|l| !l.starts_with("0 seen"))
            .map(|l| {
                let typ = l.split("front after ").nth(1).and_then(|r| r.split(" ms").next()?.parse().ok());
                let changed = l.split("; ").find(|p| p.ends_with("changed a display") || p.contains("changed a display,"));
                (typ, changed.is_some_and(|c| !c.starts_with("0 ")))
            })
            .collect();
        if tabs.is_empty() {
            continue;
        }
        let mut typ: Vec<f64> = tabs.iter().filter_map(|t| t.0).collect();
        typ.sort_by(f64::total_cmp);
        let hint = tabs.iter().any(|t| t.1) && k == "stretched";
        out.push(format!(
            "Alt+Tab in {} {k} session(s): program at the front after {} typical; a display mode changed in {} of them{}",
            tabs.len(),
            if typ.is_empty() { "-".into() } else { format!("{:.0} ms", typ[typ.len() / 2]) },
            tabs.iter().filter(|t| t.1).count(),
            if hint { " (check rs-display game: the game's resolution or mode is not the desktop's)" } else { "" }
        ));
    }
    // alpha.80: the DPC + interrupt line of each game (alpha.79 on), across the games that have one
    let v: Vec<(f64, f64)> = hist
        .lines()
        .filter_map(|l| {
            let r = l.strip_prefix("DPC + interrupts during the game: ")?;
            let all = r.split('%').next()?.parse().ok()?;
            let core = r.split(" at ").nth(1)?.split('%').next()?.parse().ok()?;
            Some((all, core))
        })
        .collect();
    if !v.is_empty() {
        out.push(format!(
            "DPC + interrupts in {} game(s): {:.2}% of all CPU time on average, {:.2}% at most; one core up to {:.2}%",
            v.len(),
            v.iter().map(|x| x.0).sum::<f64>() / v.len() as f64,
            v.iter().map(|x| x.0).fold(0.0, f64::max),
            v.iter().map(|x| x.1).fold(0.0, f64::max)
        ));
    }
    // alpha.87: the timer and system lines (alpha.81, alpha.85) the same way
    let timers: Vec<(f64, f64)> = hist
        .lines()
        .filter_map(|l| {
            let r = l.strip_prefix("system timer resolution while the game ran: ")?;
            let (a, b) = r.split_once(" to ")?;
            Some((a.parse().ok()?, b.split(' ').next()?.parse().ok()?))
        })
        .collect();
    if !timers.is_empty() {
        out.push(format!(
            "system timer in {} game(s): {:.2} to {:.2} ms",
            timers.len(),
            timers.iter().map(|t| t.0).fold(f64::MAX, f64::min),
            timers.iter().map(|t| t.1).fold(0.0, f64::max)
        ));
    }
    let low: Vec<u64> =
        hist.lines().filter_map(|l| l.strip_prefix("lowest available RAM while the game ran: ")?.split(' ').next()?.parse().ok()).collect();
    if let Some(m) = low.iter().min() {
        out.push(format!("lowest available RAM in {} game(s): {m} MB", low.len()));
    }
    let paged: Vec<f64> =
        hist.lines().filter_map(|l| l.strip_prefix("hard page reads while the game ran: ")?.split(' ').next()?.parse().ok()).collect();
    if let Some(m) = paged.iter().copied().reduce(f64::max) {
        out.push(format!(
            "hard page reads in {} game(s): {:.0} pages/s on average, {m:.0} in the worst game",
            paged.len(),
            paged.iter().sum::<f64>() / paged.len() as f64
        ));
    }
    // alpha.100: which power plan the games started on (alpha.99 line), most used first
    let mut plans: Vec<(String, usize)> = vec![];
    for l in hist.lines() {
        let p = match (l.strip_prefix("power plan while the game ran: "), l.strip_prefix("power plan when the game started / ended: ")) {
            (Some(p), _) => p,
            (_, Some(r)) => r.split(" / ").next().unwrap_or(r),
            _ => continue,
        };
        match plans.iter_mut().find(|x| x.0 == p) {
            Some(x) => x.1 += 1,
            None => plans.push((p.to_string(), 1)),
        }
    }
    if !plans.is_empty() {
        plans.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let n: usize = plans.iter().map(|p| p.1).sum();
        let list: Vec<String> = plans.iter().map(|(p, c)| format!("{p} {c}")).collect();
        out.push(format!("power plan at the start of {n} game(s): {}", list.join(", ")));
    }
    let grew: Vec<(i64, i64)> = hist
        .lines()
        .filter_map(|l| {
            let f: Vec<i64> = l
                .strip_prefix("system when the game started / ended: ")?
                .split(|c: char| !c.is_ascii_digit())
                .filter_map(|x| x.parse().ok())
                .collect();
            (f.len() == 6).then(|| (f[1] - f[0], f[3] - f[2]))
        })
        .collect();
    if !grew.is_empty() {
        let n = grew.len() as f64;
        out.push(format!(
            "during a game, on average across {} game(s): {:+.0} processes, {:+.0} threads",
            grew.len(),
            grew.iter().map(|g| g.0 as f64).sum::<f64>() / n,
            grew.iter().map(|g| g.1 as f64).sum::<f64>() / n
        ));
    }
    // alpha.225: the main screen's refresh rate across the sessions whose watch saw its signal change
    let down = hist.lines().filter(|l| l.starts_with("display: main screen: went down")).collect::<Vec<_>>();
    let stayed = hist.lines().filter(|l| l.starts_with("display: main screen: refresh rate stayed")).count();
    if !down.is_empty() || stayed > 0 {
        out.push(match down.first() {
            Some(first) => format!(
                "main screen refresh rate: went down in {} of {} session(s); newest: {}",
                down.len(),
                down.len() + stayed,
                first.trim_start_matches("display: main screen: ")
            ),
            None => format!("main screen refresh rate: stayed the same in all {stayed} session(s) where its signal changed"),
        });
    }
    out
}

/// alpha.240: one option's value in the newest session that recorded it (the history is newest first).
pub fn newest_option(hist: &str, key: &str) -> Option<String> {
    hist.lines()
        .filter_map(|l| l.strip_prefix("options: "))
        .find_map(|o| o.trim().split(", ").find_map(|p| p.strip_prefix(key)?.strip_prefix(' ').map(str::to_owned)))
}

/// alpha.210: the newest games `busy` looks at.
const BUSY_GAMES: usize = 20;

fn busy(hist: &str) -> Vec<String> {
    let mut games = 0usize;
    let mut seen: Vec<(String, usize, f64)> = vec![]; // program, games busy in, sum of %
    for l in hist.lines() {
        if l.starts_with("== ") {
            // alpha.210: the history keeps 60 games now; what is busy in the background is judged on the newest 20
            // (newest first), so a program removed weeks ago drops out of the --eco-list
            if games == BUSY_GAMES {
                break;
            }
            games += 1;
            continue;
        }
        let f: Vec<&str> = l.split_whitespace().collect();
        let (Some(exe), Some(&"s"), Some(p)) = (f.first(), f.get(2), f.get(3).and_then(|p| p.strip_suffix('%'))) else { continue };
        let (Ok(_), Ok(p)) = (f[1].parse::<f64>(), p.parse::<f64>()) else { continue };
        if games == 0 || !l.starts_with("  ") || p < 1.0 {
            continue;
        }
        match seen.iter_mut().find(|s| s.0.eq_ignore_ascii_case(exe)) {
            Some(s) => {
                s.1 += 1;
                s.2 += p;
            }
            None => seen.push((exe.to_string(), 1, p)),
        }
    }
    if games == 0 {
        return vec!["no games in session-history.txt yet".into()];
    }
    let mut often: Vec<_> = seen.into_iter().filter(|s| s.1 * 2 >= games).collect();
    often.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.total_cmp(&a.2)));
    if often.is_empty() {
        return vec![format!("no background program was busy in half of the {games} game(s)")];
    }
    let mut out = vec![format!("{games} game(s); busy in the background (1% of one core or more) in at least half of them:")];
    for (exe, k, sum) in &often {
        // alpha.207: what the program is (M5 classes), so a vendor recorder or a part of Windows is told apart
        let class = crate::bench::m5_class(exe);
        let note = if class == "candidate" { String::new() } else { format!("  ({class})") };
        out.push(format!("  {exe:<32} in {k} of {games}, {:.1}% on average{note}", sum / *k as f64));
    }
    let quiet: Vec<&str> = often
        .iter()
        .map(|s| s.0.as_str())
        .filter(|e| !keep(e) && e.to_ascii_lowercase().ends_with(".exe") && !e.to_ascii_lowercase().starts_with("rs-"))
        .take(5)
        .collect();
    if !quiet.is_empty() {
        out.push(format!("  to quiet them: --eco-list {} (only if nothing in the game needs them)", quiet.join(",")));
    }
    out
}

/// What a running session changed.
#[derive(Debug, Default, PartialEq)]
pub struct State {
    /// ShellAppRuntime was running before the session ended it: start it again on restore.
    pub runtime: bool,
    /// (pid, creation time, old priority class) of each process put into efficiency mode.
    pub eco: Vec<(u32, u64, u32)>,
    /// `rs-display set` ran for the game: `rs-display restore` on the way out.
    pub display: bool,
}

impl State {
    pub fn text(&self) -> String {
        let mut t = String::new();
        if self.runtime {
            t += "runtime\n";
        }
        if self.display {
            t += "display\n";
        }
        for (pid, born, prio) in &self.eco {
            t += &format!("eco {pid} {born} {prio}\n");
        }
        t
    }

    pub fn parse(t: &str) -> State {
        let mut s = State::default();
        for l in t.lines() {
            let w: Vec<&str> = l.split_whitespace().collect();
            match w.as_slice() {
                ["runtime"] => s.runtime = true,
                ["display"] => s.display = true,
                ["eco", a, b, c] => {
                    if let (Ok(a), Ok(b), Ok(c)) = (a.parse(), b.parse(), c.parse()) {
                        s.eco.push((a, b, c));
                    }
                }
                _ => {}
            }
        }
        s
    }

    pub fn is_empty(&self) -> bool {
        !self.runtime && !self.display && self.eco.is_empty()
    }
}

/// From GetSystemCpuSetInformation's buffer: the CPU set IDs of the efficiency cores, and how many logical processors
/// are performance and efficiency. EfficiencyClass: a higher value is a faster, less efficient core (Microsoft's
/// SYSTEM_CPU_SET_INFORMATION). No IDs when the CPU is not hybrid.
pub fn cpu_sets(buf: &[u8]) -> (Vec<u32>, usize, usize) {
    let mut sets: Vec<(u32, u8)> = vec![];
    let mut off = 0;
    while off + 19 <= buf.len() {
        let size = u32::from_le_bytes(buf[off..off + 4].try_into().unwrap()) as usize;
        // Type 0: CpuSetInformation
        if buf[off + 4..off + 8] == [0; 4] {
            sets.push((u32::from_le_bytes(buf[off + 8..off + 12].try_into().unwrap()), buf[off + 18]));
        }
        if size == 0 {
            break;
        }
        off += size;
    }
    let top = sets.iter().map(|s| s.1).max().unwrap_or(0);
    let e: Vec<u32> = sets.iter().filter(|s| s.1 < top).map(|s| s.0).collect();
    let n = e.len();
    (e, sets.len() - n, n)
}

/// alpha.152: the end of an `rs-display watch` log (display-watch.txt) as session report lines: from its summary line
/// ("N change(s), M signal change(s) ...") on, which holds the verdicts on the second screen and the Alt+Tab times.
pub fn watch_lines(log: &str) -> Vec<String> {
    let lines: Vec<&str> = log.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    match lines.iter().rposition(|l| l.contains(" signal change(s) ")) {
        Some(i) => lines[i..].iter().map(|l| format!("display: {l}")).collect(),
        None => vec!["display: the watch wrote no summary".into()],
    }
}

/// alpha.189: one option at a time, the other options mixed: a game's sessions split by the value of one key of the
/// options line (replay, game-mode, eco, ...), each value against the most played one, when both have at least 3
/// sessions. More sessions per side than whole option sets get, so a difference can show sooner; the other options are
/// not held equal, and the line says so.
/// (game, the options line as key/value pairs, 1% low)
type KeyRow = (String, Vec<(String, String)>, f64);

pub fn frames_by_option_key(hist: &str) -> Vec<String> {
    let mut rows: Vec<KeyRow> = vec![];
    for block in hist.split("== ").skip(1) {
        let game = block.lines().next().unwrap_or("").split(' ').nth(2).unwrap_or("").to_owned();
        let Some(opts) = block.lines().find_map(|l| l.strip_prefix("options: ")) else { continue };
        let kv: Vec<(String, String)> =
            opts.trim().split(", ").filter_map(|p| p.split_once(' ')).map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
        let Some(f) = block.lines().find_map(|l| l.strip_prefix("frames (DXGI events): ")) else { continue };
        if let Some(l1) = f.split("1% low ").nth(1).and_then(|r| r.split(" fps").next()?.trim().parse::<f64>().ok()) {
            rows.push((game, kv, l1));
        }
    }
    let mut out = vec![];
    let mut games: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    games.sort_unstable();
    games.dedup();
    for g in games {
        let mine: Vec<&KeyRow> = rows.iter().filter(|r| r.0 == g).collect();
        let mut keys: Vec<&str> = mine.iter().flat_map(|r| r.1.iter().map(|x| x.0.as_str())).collect();
        keys.sort_unstable();
        keys.dedup();
        for k in keys {
            // value -> 1% lows of the sessions with it
            let mut by: Vec<(&str, Vec<f64>)> = vec![];
            for r in &mine {
                if let Some(v) = r.1.iter().find(|x| x.0 == k).map(|x| x.1.as_str()) {
                    match by.iter_mut().find(|b| b.0 == v) {
                        Some(b) => b.1.push(r.2),
                        None => by.push((v, vec![r.2])),
                    }
                }
            }
            by.retain(|b| b.1.len() >= 3);
            if by.len() < 2 {
                continue;
            }
            by.iter_mut().for_each(|b| b.1.sort_by(f64::total_cmp));
            let base = by.iter().max_by_key(|b| b.1.len()).cloned().unwrap();
            for x in by.iter().filter(|b| b.0 != base.0) {
                let (mx, mb) = (x.1[x.1.len() / 2], base.1[base.1.len() / 2]);
                let apart = x.1[0] > base.1[base.1.len() - 1] || x.1[x.1.len() - 1] < base.1[0];
                let c = (1..=x.1.len()).fold(1.0, |c, i| c * (base.1.len() + i) as f64 / i as f64);
                let chance = (c / 2.0).round();
                out.push(format!(
                    "{g}, {k} {} against {k} {} ({} vs {} sessions, other options mixed): 1% low {:+.1}% ({})",
                    x.0,
                    base.0,
                    x.1.len(),
                    base.1.len(),
                    (mx - mb) / mb.max(0.001) * 100.0,
                    match (apart, chance >= 20.0) {
                        (true, true) => format!("outside the spread: a real difference, by chance only 1 in {chance}"),
                        (true, false) => format!("outside the spread, but by chance 1 in {chance}: play more games each way"),
                        _ => "within the spread: not shown to differ yet".into(),
                    }
                ));
            }
        }
    }
    out
}

/// alpha.151: the A/B that normal play gives. For each game in session-history.txt, its sessions grouped by the options
/// they ran with (the `options:` line), each group with how many sessions and the median average FPS, 1% low and 0.1% low
/// of their frames lines, and the 1% low's range so a difference smaller than the spread is not read as a gain.
pub fn frames_by_options(hist: &str) -> Vec<String> {
    // (game, options, avg, low1, low01)
    let mut rows: Vec<(String, String, f64, f64, f64)> = vec![];
    for block in hist.split("== ").skip(1) {
        let game = block.lines().next().unwrap_or("").split(' ').nth(2).unwrap_or("").to_owned();
        let opts = block.lines().find_map(|l| l.strip_prefix("options: ")).unwrap_or("(not recorded)").trim().to_owned();
        let Some(f) = block.lines().find_map(|l| l.strip_prefix("frames (DXGI events): ")) else { continue };
        let num = |key: &str| f.split(key).nth(1)?.split(" fps").next()?.trim().parse::<f64>().ok();
        if let (Some(a), Some(l1), Some(l01)) = (num("average "), num("1% low "), num("0.1% low ")) {
            rows.push((game, opts, a, l1, l01));
        }
    }
    let median = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let mut out = vec![];
    let mut games: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    games.dedup();
    games.sort_unstable();
    games.dedup();
    for g in games {
        out.push(format!("frames of {g} by session options (DXGI events, median over sessions):"));
        let mut opts: Vec<&str> = rows.iter().filter(|r| r.0 == g).map(|r| r.1.as_str()).collect();
        opts.sort_unstable();
        opts.dedup();
        // (options, sessions, median average, median 1% low, lowest 1% low, highest 1% low)
        let mut groups: Vec<(&str, usize, f64, f64, f64, f64)> = vec![];
        for o in opts {
            let v: Vec<&(String, String, f64, f64, f64)> = rows.iter().filter(|r| r.0 == g && r.1 == o).collect();
            let l1: Vec<f64> = v.iter().map(|r| r.3).collect();
            groups.push((
                o,
                v.len(),
                median(v.iter().map(|r| r.2).collect()),
                median(l1.clone()),
                l1.iter().cloned().fold(f64::MAX, f64::min),
                l1.iter().cloned().fold(0.0, f64::max),
            ));
            out.push(format!(
                "  {o}: {} session(s), average {:.1} fps, 1% low {:.1} fps ({:.1} to {:.1}), 0.1% low {:.1} fps",
                v.len(),
                median(v.iter().map(|r| r.2).collect()),
                median(l1.clone()),
                l1.iter().cloned().fold(f64::MAX, f64::min),
                l1.iter().cloned().fold(0.0, f64::max),
                median(v.iter().map(|r| r.4).collect())
            ));
        }
        // alpha.161: each option set against the one with the most sessions, when both have at least 2: a change of the
        // median 1% low counts only when the two groups' 1% low ranges do not overlap
        if let Some(base) = groups.iter().filter(|x| x.1 >= 2).max_by_key(|x| x.1).copied() {
            for x in groups.iter().filter(|x| x.1 >= 2 && x.0 != base.0) {
                let pct = |a: f64, b: f64| (a - b) / b.max(0.001) * 100.0;
                let apart = x.4 > base.5 || x.5 < base.4;
                // alpha.170: only the options that differ, so the line says what was compared
                let (a, b): (Vec<&str>, Vec<&str>) = (x.0.split(", ").collect(), base.0.split(", ").collect());
                let only = |l: &[&str], o: &[&str]| {
                    let d: Vec<&str> = l.iter().filter(|p| !o.contains(p)).copied().collect();
                    if d.is_empty() { "(same)".to_string() } else { d.join(", ") }
                };
                out.push(format!(
                    "  {} against {}: average {:+.1}%, 1% low {:+.1}% ({})",
                    only(&a, &b),
                    only(&b, &a),
                    pct(x.2, base.2),
                    pct(x.3, base.3),
                    if apart {
                        // alpha.171: how often two groups this size land fully apart by chance alone (any order of the
                        // sessions equally likely): 2 in C(n+m, n); 2 against 2 is 1 in 3, 3 against 3 is 1 in 10
                        let c = (1..=x.1).fold(1.0, |c, i| c * (base.1 + i) as f64 / i as f64);
                        let n = (c / 2.0).round();
                        if n >= 20.0 {
                            format!("outside the spread: a real difference, by chance only 1 in {n}")
                        } else {
                            format!("outside the spread, but by chance 1 in {n}: play more games each way")
                        }
                    } else {
                        "within the spread: not shown to differ yet".to_string()
                    }
                ));
            }
        }
    }
    out
}

/// alpha.150: the game's frame times over the whole session, from DXGI's Present events (no PresentMon), as one report
/// line; `None` with the reason when there are none. The same numbers as `rs-bench frames`, so sessions can be compared
/// across the history without a separate test.
pub fn frames_line(ms: Result<Vec<f64>, String>) -> String {
    match ms.map(|m| crate::bench::frame_stats(&m)) {
        Ok(Some(f)) => format!(
            "frames (DXGI events): {} frames, average {:.1} fps, 1% low {:.1} fps, 0.1% low {:.1} fps, p99 {:.2} ms, {} stutters",
            f.frames, f.avg_fps, f.low1_fps, f.low01_fps, f.p99_ms, f.stutters
        ),
        Ok(None) => "frames (DXGI events): fewer than 10 frames presented (not a Direct3D game through DXGI?)".into(),
        Err(e) => format!("frames (DXGI events): not measured ({e})"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn newest_option_reads_the_newest() {
        let h = "== b\r\noptions: eco true, compat-settings set, replay off\r\n== a\r\noptions: eco false, compat-settings none\r\n";
        assert_eq!(newest_option(h, "compat-settings").as_deref(), Some("set"));
        assert_eq!(newest_option(h, "eco").as_deref(), Some("true"));
        assert_eq!(newest_option("== a\r\noptions: eco false\r\n", "compat-settings"), None);
    }

    #[test]
    fn second_screen_summary() {
        use super::*;
        let h = "== 2026-12-23 20:00 val.exe\r\ndisplay: second screen: \\\\.\\DISPLAY2 never went black: target met\r\n== 2026-12-22 20:00 val.exe\r\ndisplay: second screen: went black (\\\\.\\DISPLAY2 1 time(s)): target not met\r\n== 2026-12-21 20:00 val.exe\r\ndisplay: second screen: only one display is on, so this run cannot check it\r\n";
        assert!(
            summary(h)
                .iter()
                .any(|l| l.starts_with("second screen in 2 stretched session(s) with two displays: went black in 1, never in 1"))
        );
    }

    #[test]
    fn idle_history() {
        let j = "{\n  \"processes\": 150,\n  \"threads\": 1500,\n  \"services_running\": 90,\n  \"commit_mb\": 4000,\n  \"ram_used_mb\": 5000\n}";
        assert_eq!(idle_history_line(j, 100).as_deref(), Some("100 150 1500 90 4000 5000"));
        assert_eq!(idle_history_line("{}", 100), None);
        let t = idle_history_add("1 a\n2 b\n3 c\n", "4 d", 3);
        assert_eq!(t, "2 b\n3 c\n4 d\n");
        let t = "100 150 1500 90 4000 5000\n172900 165 1600 95 4400 5200\n";
        let tr = idle_trend(t);
        assert_eq!(tr[0], "idle snapshots over 2 day(s) (2 snapshots, oldest -> newest):");
        assert_eq!(tr[1], "  processes: 150 -> 165 (+10%)");
        assert!(idle_trend("100 1 2 3 4 5\n").is_empty());
    }

    #[test]
    fn before_and_after_install() {
        let b = "{\n  \"processes\": 160,\n  \"threads\": 2000,\n  \"commit_mb\": 4000\n}";
        let n = "{\n  \"processes\": 120,\n  \"threads\": 1500,\n  \"commit_mb\": 2800\n}";
        let l = since_install(b, n);
        assert_eq!(l.len(), 4, "{l:?}");
        assert_eq!(l[1], "  processes: 160 -> 120 (-25%; target 60% or less: not met)");
        assert_eq!(l[3], "  memory committed: 4000 MB -> 2800 MB (-30%; target 70% or less: met)");
        assert!(since_install("{}", n).is_empty());
        let b = "{\n  \"processes\": 10,\n  \"services\": [\"SysMain\", \"WSearch\", \"Dhcp\"]\n}";
        let n = "{\n  \"processes\": 9,\n  \"services\": [\"Dhcp\", \"vgc\"]\n}";
        let l = since_install(b, n);
        assert_eq!(l[2], "  services no longer running 2: SysMain, WSearch");
        assert_eq!(l[3], "  services running now that were not 1: vgc");
        let n = "{\n  \"processes\": 9,\n  \"winrust_tools\": 2,\n  \"winrust_tools_ws_mb\": 14.5\n}";
        assert_eq!(since_install(b, n)[2], "  WinRust's own background tools now: 2 process(es), 14.5 MB (included in the numbers above)");
    }

    #[test]
    fn boot_history_line() {
        let j = "{\n  \"boot_events\": 3,\n  \"boot_ms\": 21000,\n  \"recent_boot_ms\": [21000, 25000, 30000],\n  \"slow\": [{\"kind\": \"driver\", \"name\": \"Some Driver\", \"total_ms\": 900, \"delay_ms\": 800}]\n}";
        assert_eq!(
            boot_line(j),
            "boot (Windows' own measurement): last 21000 ms, the 2 before it: 25000, 30000 ms; slowest to start: Some Driver"
        );
        assert_eq!(
            boot_line("{\n  \"boot_events\": 0,\n  \"recent_boot_ms\": []\n}"),
            "boot: Windows has no boot measurement in its log yet"
        );
    }

    #[test]
    fn one_option_at_a_time() {
        let f = |l: f64| {
            format!("frames (DXGI events): 900 frames, average 200.0 fps, 1% low {l:.1} fps, 0.1% low 100.0 fps, p99 5.00 ms, 0 stutters")
        };
        let mut h = String::new();
        for (i, (mode, eco, l)) in [
            ("exclusive", "false", 150.0),
            ("exclusive", "true", 152.0),
            ("exclusive", "false", 151.0),
            ("windowed-fullscreen", "true", 140.0),
            ("windowed-fullscreen", "false", 141.0),
            ("windowed-fullscreen", "true", 139.0),
            ("exclusive", "true", 153.0),
        ]
        .iter()
        .enumerate()
        {
            h += &format!("== 2026-12-{:02} 20:00 val.exe\r\noptions: eco {eco}, game-mode {mode}\r\n{}\r\n", 10 + i, f(*l));
        }
        let v = frames_by_option_key(&h);
        let m: Vec<&String> = v.iter().filter(|l| l.contains("game-mode")).collect();
        assert_eq!(m.len(), 1, "{v:?}");
        assert!(
            m[0].starts_with(
                "val.exe, game-mode windowed-fullscreen against game-mode exclusive (3 vs 4 sessions, other options mixed): 1% low -"
            ),
            "{}",
            m[0]
        );
        assert!(m[0].ends_with("(outside the spread, but by chance 1 in 18: play more games each way)"), "{}", m[0]);
        assert!(v.iter().any(|l| l.contains(", eco ") && l.contains("within the spread")), "{v:?}");
    }

    #[test]
    fn dwm_cost() {
        let b = vec![(4, "dwm.exe".to_string(), 1, 1_000_000), (9, "x.exe".to_string(), 1, 0)];
        let a = vec![(4, "dwm.exe".to_string(), 1, 21_000_000), (9, "x.exe".to_string(), 1, 50_000_000)];
        assert_eq!(dwm_line(&b, &a, 20.0), "DWM during the game: 10.0% of one core");
        let h = "== a\r\noptions: eco false, game-mode exclusive\r\nDWM during the game: 1.0% of one core\r\n== b\r\noptions: eco false, game-mode windowed-fullscreen\r\nDWM during the game: 6.5% of one core\r\n== c\r\nDWM during the game: 2.0% of one core\r\n";
        let s = summary(h);
        assert!(s.contains(&"DWM during 1 game(s), game display mode windowed-fullscreen: 6.5% of one core typical".to_string()), "{s:?}");
        assert!(s.contains(&"DWM during 1 game(s), game display mode not recorded: 2.0% of one core typical".to_string()));
    }

    #[test]
    fn game_settings_summary() {
        let h = "== a\r\ndisplay: game setting resolution 1280x960: same as the desktop, ok\r\n== b\r\ndisplay: game setting letterbox: on, black bars at the sides; turn Letterbox off in the game for the stretch\r\n== c\r\nother\r\n";
        assert!(
            summary(h)
                .iter()
                .any(|l| l
                    == "game settings in 2 stretched session(s): all matched the desktop in 1; run rs-display game to see what to change"),
            "{:?}",
            summary(h)
        );
    }

    #[test]
    fn alt_tab_by_kind() {
        let h = "== a\r\noptions: eco false, display false, replay off\r\ndisplay: Alt+Tab: 2 seen; program at the front after 300 ms typical, 400 ms at most; 2 changed a display, the slowest settled after 1500 ms\r\n== b\r\noptions: eco false, display true, replay off\r\ndisplay: Alt+Tab: 2 seen; program at the front after 50 ms typical, 60 ms at most; 0 changed a display\r\n";
        let s = summary(h);
        assert!(
            s.contains(
                &"Alt+Tab in 1 not stretched session(s): program at the front after 300 ms typical; a display mode changed in 1 of them"
                    .to_string()
            ),
            "{s:?}"
        );
        assert!(s.contains(
            &"Alt+Tab in 1 stretched session(s): program at the front after 50 ms typical; a display mode changed in 0 of them".to_string()
        ));
    }

    #[test]
    fn alt_tab_summary() {
        let h = "== a\r\ndisplay: Alt+Tab: 3 seen; program at the front after 40 ms typical, 60 ms at most; 0 changed a display\r\n== b\r\ndisplay: Alt+Tab: 2 seen; program at the front after 80 ms typical, 90 ms at most; 1 changed a display, the slowest settled after 900 ms\r\n== c\r\ndisplay: Alt+Tab: 0 seen; none brought a program to the front; 0 changed a display\r\n";
        let s = summary(h);
        assert!(
            s.iter().any(|l| l.starts_with(
                "Alt+Tab in 2 stretched session(s): program at the front after 80 ms typical; a display mode changed in 1 of them (check"
            )),
            "{s:?}"
        );
    }

    #[test]
    fn display_watch_tail() {
        use super::*;
        let log = "watching 2 display(s)\r\n+1.000 s  Alt+Tab\r\n3 change(s), 0 signal change(s) (a signal change is a screen going black), 10 program switch(es)\r\nAlt+Tab: 5 seen; typical 120 ms\r\nsecond screen: DISPLAY2 never went black\r\n";
        assert_eq!(
            watch_lines(log),
            [
                "display: 3 change(s), 0 signal change(s) (a signal change is a screen going black), 10 program switch(es)",
                "display: Alt+Tab: 5 seen; typical 120 ms",
                "display: second screen: DISPLAY2 never went black"
            ]
        );
        assert_eq!(watch_lines("watching"), ["display: the watch wrote no summary"]);
    }

    #[test]
    fn frames_grouped_by_options() {
        use super::*;
        let f = |a: f64, l: f64| {
            format!("frames (DXGI events): 500 frames, average {a:.1} fps, 1% low {l:.1} fps, 0.1% low 50.0 fps, p99 9.00 ms, 0 stutters")
        };
        let h = format!(
            "== 2026-12-23 20:00 val.exe\r\noptions: eco true\r\n{}\r\n== 2026-12-22 20:00 val.exe\r\noptions: eco false\r\n{}\r\n== 2026-12-21 20:00 val.exe\r\noptions: eco true\r\n{}\r\n== 2026-12-20 20:00 val.exe\r\nbackground CPU over 5 s\r\n",
            f(240.0, 150.0),
            f(230.0, 120.0),
            f(250.0, 160.0)
        );
        let o = frames_by_options(&h);
        assert_eq!(o[0], "frames of val.exe by session options (DXGI events, median over sessions):");
        assert_eq!(o[1], "  eco false: 1 session(s), average 230.0 fps, 1% low 120.0 fps (120.0 to 120.0), 0.1% low 50.0 fps");
        assert_eq!(o[2], "  eco true: 2 session(s), average 250.0 fps, 1% low 160.0 fps (150.0 to 160.0), 0.1% low 50.0 fps");
        assert_eq!(o.len(), 3);
        // two sessions each way: ranges 120-125 and 150-160 do not overlap
        let h2 = format!("{h}== 2026-12-19 20:00 val.exe\r\noptions: eco false\r\n{}\r\n", f(232.0, 125.0));
        let o2 = frames_by_options(&h2);
        assert_eq!(o2.len(), 4, "{o2:?}");
        assert!(
            o2[3].contains("against") && o2[3].ends_with("(outside the spread, but by chance 1 in 3: play more games each way)"),
            "{}",
            o2[3]
        );
        assert!(o2[3].starts_with("  eco "), "{}", o2[3]);
        let mut hl = h2.clone();
        hl = hl
            .replace("options: eco true", "options: lean-shell false, eco true, replay off")
            .replace("options: eco false", "options: lean-shell false, eco false, replay off");
        let o3 = frames_by_options(&hl);
        assert!(o3[3].starts_with("  eco true against eco false: ") || o3[3].starts_with("  eco false against eco true: "), "{}", o3[3]);
    }

    #[test]
    fn frames_report_line() {
        use super::*;
        let l = frames_line(Ok(vec![10.0; 100]));
        assert!(l.starts_with("frames (DXGI events): 100 frames, average 100.0 fps, 1% low 100.0 fps"), "{l}");
        assert!(frames_line(Ok(vec![10.0; 3])).contains("fewer than 10"));
        assert_eq!(frames_line(Err("x".into())), "frames (DXGI events): not measured (x)");
    }

    #[test]
    fn hybrid_cpu_sets() {
        let entry = |id: u32, class: u8| {
            let mut e = vec![0u8; 32];
            e[0..4].copy_from_slice(&32u32.to_le_bytes());
            e[8..12].copy_from_slice(&id.to_le_bytes());
            e[18] = class;
            e
        };
        let buf: Vec<u8> = [entry(256, 1), entry(257, 1), entry(258, 0), entry(259, 0), entry(260, 0)].concat();
        assert_eq!(super::cpu_sets(&buf), (vec![258, 259, 260], 2, 3));
        let flat: Vec<u8> = [entry(256, 0), entry(257, 0)].concat();
        assert_eq!(super::cpu_sets(&flat), (vec![], 2, 0));
        assert_eq!(super::cpu_sets(&[]), (vec![], 0, 0));
    }
    #[test]
    fn session_history() {
        let a = super::history("", "== 12-14 10:00 a.exe\r\nx", 3);
        assert_eq!(a, "== 12-14 10:00 a.exe\r\nx\r\n");
        let b = super::history(&a, "== 12-14 11:00 b.exe\r\ny", 3);
        let c = super::history(&b, "== 12-14 12:00 c.exe\r\nz", 3);
        let d = super::history(&c, "== 12-14 13:00 d.exe\r\nw", 3);
        assert_eq!(d, "== 12-14 13:00 d.exe\r\nw\r\n== 12-14 12:00 c.exe\r\nz\r\n== 12-14 11:00 b.exe\r\ny\r\n");
    }

    #[test]
    fn main_refresh_summary() {
        let h = "== 2026-12-25 20:00 v.exe\r\ndisplay: main screen: went down to 60 Hz during the run (from 240 Hz); set the game to 240 Hz, or it plays slower than the monitor allows\r\n== 2026-12-24 20:00 v.exe\r\ndisplay: main screen: refresh rate stayed at 240 Hz\r\n";
        let s = summary(h);
        assert!(
            s.iter().any(|l| l.starts_with("main screen refresh rate: went down in 1 of 2 session(s); newest: went down to 60 Hz")),
            "{s:?}"
        );
    }

    #[test]
    fn history_span() {
        let h = "== 2026-12-25 20:00 VALORANT-Win64-Shipping.exe\r\nx\r\n== 2026-12-20 19:00 VALORANT-Win64-Shipping.exe\r\n";
        assert_eq!(
            span(h).as_deref(),
            Some("2 game(s) recorded, newest 2026-12-25 20:00, oldest 2026-12-20 19:00 (each option needs 3 games a side for a verdict)")
        );
        assert_eq!(span(""), None);
    }

    #[test]
    fn display_values() {
        let a = |v: &str| vec!["--display".to_string(), v.to_string()];
        assert!(display_for(&a("game:1280x960"), Some("v.exe")).is_ok());
        assert!(display_for(&a("game:12x"), Some("v.exe")).is_err());
        assert_eq!(display_size("game:1280x960", None).as_deref(), Some("1280x960"));
        assert_eq!(display_size("game:1280x960", Some((1440, 1080))).as_deref(), Some("1440x1080"));
        assert_eq!(display_size("game", None), None);
        assert_eq!(display_size("1280x960", Some((1, 1))).as_deref(), Some("1280x960"));
    }

    #[test]
    fn busy_newest_twenty() {
        let mut h = String::new();
        for i in 0..20 {
            h += &format!("== 12-{i:02} g.exe\r\n  new.exe 6.0 s    1.0%\r\n");
        }
        for i in 0..30 {
            h += &format!("== 11-{i:02} g.exe\r\n  old.exe 6.0 s    1.0%\r\n");
        }
        let b = busy(&h);
        assert!(b[0].starts_with("20 game(s)"), "{b:?}");
        assert!(b.iter().any(|l| l.contains("new.exe")) && !b.iter().any(|l| l.contains("old.exe")), "{b:?}");
    }

    #[test]
    fn history_summary() {
        let h = "== 12-14 13:00 g.exe\r\nbackground CPU over 600 s: 9.0 s in all (1.5% of one core); the game itself 300.0 s\r\n  updater.exe                         6.0 s    1.0%\r\n  chrome.exe                         30.0 s    5.0%\r\n  to quiet them next time: --eco-list chrome.exe\r\n== 12-14 12:00 g.exe\r\n  chrome.exe                         18.0 s    3.0%\r\n  audiodg.exe                        12.0 s    2.0%\r\n== 12-14 11:00 g.exe\r\n  audiodg.exe                        12.0 s    2.0%\r\n  updater.exe                         3.0 s    0.5%\r\n";
        assert_eq!(
            super::summary(h),
            vec![
                "3 game(s); busy in the background (1% of one core or more) in at least half of them:",
                "  chrome.exe                       in 2 of 3, 4.0% on average",
                "  audiodg.exe                      in 2 of 3, 2.0% on average  (stays: audio)",
                "  to quiet them: --eco-list chrome.exe (only if nothing in the game needs them)",
            ]
        );
        assert_eq!(super::summary(""), vec!["no games in session-history.txt yet"]);
        // alpha.87: a whole report as rs-session writes it; the measurement lines are not taken for programs
        let full = "== 12-15 11:00 g.exe\r\nbackground CPU over 60 s: 0.0 s in all (0.0% of one core); the game itself 1.0 s\r\nDPC + interrupts during the game: 0.46% of all CPU time (DPC 0.05%, interrupts 0.40%), busiest core 3 at 0.49%; compare\r\nsystem when the game started / ended: 148 / 150 processes, 1379 / 1312 threads, 2647 / 2584 MB committed\r\nsystem timer resolution while the game ran: 1.00 to 15.62 ms (finest possible 0.50 ms, Windows default 15.62 ms)\r\n== 12-15 10:00 g.exe\r\nsystem when the game started / ended: 140 / 140 processes, 1300 / 1400 threads, 2600 / 2600 MB committed\r\nsystem timer resolution while the game ran: 0.50 to 0.50 ms (finest possible 0.50 ms, Windows default 15.62 ms)\r\nlowest available RAM while the game ran: 4100 MB of 16000 MB (26%)\r\nhard page reads while the game ran: 12 pages/s on average, 30 at most (3 samples)\r\n";
        assert_eq!(
            super::summary(full),
            vec![
                "no background program was busy in half of the 2 game(s)",
                "DPC + interrupts in 1 game(s): 0.46% of all CPU time on average, 0.46% at most; one core up to 0.49%",
                "system timer in 2 game(s): 0.50 to 15.62 ms",
                "lowest available RAM in 1 game(s): 4100 MB",
                "hard page reads in 1 game(s): 12 pages/s on average, 12 in the worst game",
                "during a game, on average across 2 game(s): +1 processes, +16 threads",
            ]
        );
        let d = "== 12-15 10:00 g.exe\r\nDPC + interrupts during the game: 0.50% of all CPU time (DPC 0.40%, interrupts 0.10%), busiest core 0 at 3.00%; compare\r\n== 12-15 09:00 g.exe\r\nDPC + interrupts during the game: 1.50% of all CPU time (DPC 1.00%, interrupts 0.50%), busiest core 2 at 9.25%; compare\r\n";
        assert_eq!(
            super::summary(d),
            vec![
                "no background program was busy in half of the 2 game(s)",
                "DPC + interrupts in 2 game(s): 1.00% of all CPU time on average, 1.50% at most; one core up to 9.25%",
            ]
        );
        assert_eq!(super::history_list(h), vec!["chrome.exe"]);
        assert!(super::history_list("").is_empty());
    }

    #[test]
    fn eco_listed() {
        let a = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let (ok, refused) = super::eco_list(&a(&["run", "g.exe", "--eco-list", "steamwebhelper, chrome.exe,,vgc.exe,Discord"]));
        assert_eq!((ok, refused), (a(&["steamwebhelper.exe", "chrome.exe"]), a(&["vgc.exe", "Discord.exe"])));
        assert_eq!(super::eco_list(&a(&["auto"])), (vec![], vec![]));
    }

    #[test]
    fn power() {
        assert_eq!(power_line("Balanced", "Balanced"), "power plan while the game ran: Balanced");
        assert_eq!(power_line("Balanced", "Ultimate"), "power plan when the game started / ended: Balanced / Ultimate");
        let h = "power plan while the game ran: Balanced\npower plan when the game started / ended: High performance / Balanced\n\
                 power plan while the game ran: Balanced\n";
        assert!(
            summary(h).contains(&"power plan at the start of 3 game(s): Balanced 2, High performance 1".to_string()),
            "{:?}",
            summary(h)
        );
    }

    #[test]
    fn system() {
        assert_eq!(
            system_line((143, 1643, 2579), (140, 1600, 3100)),
            "system when the game started / ended: 143 / 140 processes, 1643 / 1600 threads, 2579 / 3100 MB committed"
        );
    }

    #[test]
    fn paging() {
        assert_eq!(super::paging_line(&[]), None);
        assert_eq!(
            super::paging_line(&[0.0, 30.0, 6.0]).unwrap(),
            "hard page reads while the game ran: 12 pages/s on average, 30 at most (3 samples)"
        );
    }

    #[test]
    fn memory() {
        assert_eq!(super::memory_line(4100, 16000), "lowest available RAM while the game ran: 4100 MB of 16000 MB (26%)");
    }

    #[test]
    fn timer() {
        assert_eq!(
            timer_line((5000, 10000), (5000, 156250)),
            "system timer resolution while the game ran: 0.50 to 1.00 ms (finest possible 0.50 ms, Windows default 15.62 ms)"
        );
    }

    #[test]
    fn interrupts_line() {
        assert_eq!(interrupts(&[], &[]), None);
        let before = [[0, 0, 0], [100, 0, 0]];
        let after = [[1000, 10, 10], [1100, 100, 0]]; // core 0: 2%, core 1: 10%; all 120 of 2000
        assert_eq!(
            interrupts(&before, &after).unwrap(),
            "DPC + interrupts during the game: 6.00% of all CPU time (DPC 5.50%, interrupts 0.50%), busiest core 1 at 10.00%; compare with dpc_pct + isr_pct from rs-bench idle"
        );
        let one = summary(&format!("== x g.exe\r\n{}", interrupts(&before, &after).unwrap()));
        assert_eq!(one[0], "no background program was busy in half of the 1 game(s)"); // not taken for a program
    }

    #[test]
    fn background_report() {
        let s = |pid, exe: &str, born, used| (pid, exe.to_string(), born, used);
        let before =
            vec![s(10, "Discord.exe", 1, 5_000_000), s(11, "Discord.exe", 1, 0), s(20, "game.exe", 100, 0), s(30, "old.exe", 1, 9)];
        // pid 30 reused by another program: its time counts from zero
        let after = vec![
            s(10, "Discord.exe", 1, 25_000_000),
            s(11, "Discord.exe", 1, 10_000_000),
            s(20, "game.exe", 100, 600_000_000),
            s(30, "updater.exe", 500, 40_000_000),
            s(40, "quiet.exe", 600, 0),
        ];
        let r = super::background(&before, &after, 200, 100.0, "Game.exe");
        assert_eq!(r[0], "background CPU over 100 s: 7.0 s in all (7.0% of one core); the game itself 60.0 s");
        assert!(r[1].starts_with("  updater.exe") && r[1].contains("4.0 s") && r[1].ends_with(", 1 started during the game"), "{r:?}");
        assert!(r[2].starts_with("  Discord.exe") && r[2].contains("3.0 s") && !r[2].contains("started"), "{r:?}");
        assert_eq!(r[3], "  also started during the game: quiet.exe");
        // Discord is on the keep list, so only the updater is offered
        assert_eq!(r[4], "  to quiet them next time: --eco-list updater.exe (only if nothing in the game needs them)");
        assert_eq!(r.len(), 5);
    }

    use super::*;

    #[test]
    fn display_option() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            display_for(&a(&["run", "v.exe", "--display", "1280x960"]), Some("v.exe")).unwrap(),
            [("v.exe".into(), "1280x960".into())]
        );
        let auto = display_for(&a(&["auto", "--display", "a.exe=1280x960", "--eco", "--display", "b.exe=1024x768"]), None).unwrap();
        assert_eq!(auto.len(), 2);
        assert_eq!(auto[1], ("b.exe".into(), "1024x768".into()));
        assert_eq!(display_for(&a(&["auto", "--display", "VALORANT.exe=game"]), None).unwrap()[0].1, "game");
        assert!(display_for(&a(&["auto", "--display", "1280x960"]), None).is_err());
        assert!(display_for(&a(&["run", "v.exe", "--display", "big"]), Some("v.exe")).is_err());
        assert!(display_for(&a(&["run", "v.exe", "--display"]), Some("v.exe")).is_err());
        let st = State { display: true, ..Default::default() };
        assert_eq!(State::parse(&st.text()), st);
        assert!(!st.is_empty());
    }

    #[test]
    fn auto_mode() {
        assert!(auto_game(QUNS_RUNNING_D3D_FULL_SCREEN, false, "VALORANT-Win64-Shipping.exe"));
        assert!(!auto_game(QUNS_BUSY, false, "game.exe"));
        assert!(auto_game(QUNS_BUSY, true, "game.exe"));
        assert!(!auto_game(QUNS_RUNNING_D3D_FULL_SCREEN, false, "explorer.exe"));
        assert!(!auto_game(QUNS_RUNNING_D3D_FULL_SCREEN, false, "obs64.exe"));
        assert!(!auto_game(5, true, "game.exe"));
    }

    #[test]
    fn state_round_trip() {
        let s = State { runtime: true, eco: vec![(1234, 133_000_000_000, 32), (88, 5, 128)], display: false };
        assert_eq!(State::parse(&s.text()), s);
        assert!(State::parse("").is_empty());
        assert_eq!(State::parse("eco x 1 2\nruntime\n"), State { runtime: true, eco: vec![], display: false });
    }

    #[test]
    fn rules() {
        assert!(keep("VGC.exe") && keep("audiodg.exe") && !keep("chrome.exe"));
        assert!(hog(30_000_000, 5000) && !hog(20_000_000, 5000));
    }
}
