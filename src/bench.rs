//! Numbers for rs-bench: frame-time statistics from a PresentMon CSV, and comparing two snapshot files.

#[derive(Debug, PartialEq)]
pub struct FrameStats {
    pub frames: usize,
    pub avg_fps: f64,
    /// Average FPS over the slowest 1 % / 0.1 % of frames.
    pub low1_fps: f64,
    pub low01_fps: f64,
    pub p50_ms: f64,
    pub p99_ms: f64,
    pub stdev_ms: f64,
    /// Frames longer than twice the median.
    pub stutters: usize,
}

/// Statistics over frame times in milliseconds; None for fewer than 10 frames.
pub fn frame_stats(ms: &[f64]) -> Option<FrameStats> {
    if ms.len() < 10 {
        return None;
    }
    let mut s = ms.to_vec();
    s.sort_by(f64::total_cmp);
    let n = s.len();
    let avg = s.iter().sum::<f64>() / n as f64;
    let pct = |p: f64| s[((n as f64 * p).ceil() as usize).clamp(1, n) - 1];
    // the slowest k frames, at least one
    let low = |share: f64| {
        let k = ((n as f64 * share).ceil() as usize).max(1);
        1000.0 / (s[n - k..].iter().sum::<f64>() / k as f64)
    };
    let p50 = pct(0.5);
    Some(FrameStats {
        frames: n,
        avg_fps: 1000.0 / avg,
        low1_fps: low(0.01),
        low01_fps: low(0.001),
        p50_ms: p50,
        p99_ms: pct(0.99),
        stdev_ms: (s.iter().map(|t| (t - avg).powi(2)).sum::<f64>() / n as f64).sqrt(),
        stutters: s.iter().filter(|&&t| t > 2.0 * p50).count(),
    })
}

/// What [`presentmon_modes`] reads: present modes with their share (%), the composed share, average display and input
/// latency (ms).
#[derive(Debug, PartialEq)]
pub struct Present {
    pub modes: Vec<(String, f64)>,
    pub composed: Option<f64>,
    pub display: Option<f64>,
    pub input: Option<f64>,
}

/// v1.4: how the game's frames reached the screen, from the same PresentMon CSV: each `PresentMode` with its share of
/// frames (%, most first), the share that went through the desktop compositor (modes starting "Composed": the game is
/// not in exclusive fullscreen or independent flip, which adds a frame of latency), and the average present-to-display
/// time (`MsUntilDisplayed` 1.x, `DisplayLatency` 2.x; "NA" rows skipped). Empty / None when the columns are missing.
/// The fourth value is the average input-to-photon time (`AllInputToPhotonLatency` or `ClickToPhotonLatency`, PresentMon
/// 2.x, only on frames that carried an input).
pub fn presentmon_modes(csv: &str, app: Option<&str>) -> Present {
    let mut lines = csv.lines();
    let head: Vec<&str> = lines.next().unwrap_or("").split(',').map(str::trim).collect();
    let col = |name: &str| head.iter().position(|h| h.eq_ignore_ascii_case(name));
    let (a, m, d) = (col("Application"), col("PresentMode"), col("MsUntilDisplayed").or_else(|| col("DisplayLatency")));
    let rows: Vec<Vec<&str>> = lines
        .map(|l| l.split(',').map(str::trim).collect::<Vec<_>>())
        .filter(|f| app.is_none_or(|want| a.and_then(|i| f.get(i)).is_some_and(|x| x.eq_ignore_ascii_case(want))))
        .collect();
    let mut modes: Vec<(String, f64)> = vec![];
    if let Some(m) = m {
        for f in &rows {
            let Some(name) = f.get(m).filter(|s| !s.is_empty()) else { continue };
            match modes.iter_mut().find(|x| x.0 == *name) {
                Some(x) => x.1 += 1.0,
                None => modes.push((name.to_string(), 1.0)),
            }
        }
    }
    let n: f64 = modes.iter().map(|x| x.1).sum();
    modes.iter_mut().for_each(|x| x.1 = x.1 / n * 100.0);
    modes.sort_by(|x, y| y.1.total_cmp(&x.1));
    let composed = (n > 0.0).then(|| modes.iter().filter(|x| x.0.starts_with("Composed")).map(|x| x.1).sum());
    let avg = |c: Option<usize>| {
        let v: Vec<f64> = c.map_or(vec![], |c| rows.iter().filter_map(|f| f.get(c)?.parse::<f64>().ok()).filter(|v| *v > 0.0).collect());
        (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
    };
    let input = col("AllInputToPhotonLatency").or_else(|| col("ClickToPhotonLatency"));
    Present { modes, composed, display: avg(d), input: avg(input) }
}

/// Frame times (ms) from a PresentMon CSV: `MsBetweenPresents` (1.x) or `FrameTime` (2.x), optionally for one
/// application (exe name, case-insensitive).
/// alpha.149: frame intervals without PresentMon, from DXGI's own Present events (rs-bench present): `presents` holds
/// (process id, time stamp in QPC ticks) for every Present call, `freq` the QPC frequency, `want` the processes to keep
/// (empty: the one that presented most). Returns that process and the milliseconds between its presents, the same
/// quantity as PresentMon's MsBetweenPresents.
pub fn present_intervals(presents: &[(u32, i64)], freq: i64, want: &[u32]) -> Option<(u32, Vec<f64>)> {
    let mut counts: Vec<(u32, usize)> = vec![];
    for (pid, _) in presents.iter().filter(|p| want.is_empty() || want.contains(&p.0)) {
        match counts.iter_mut().find(|c| c.0 == *pid) {
            Some(c) => c.1 += 1,
            None => counts.push((*pid, 1)),
        }
    }
    let pid = counts.iter().max_by_key(|c| c.1)?.0;
    let mut t: Vec<i64> = presents.iter().filter(|p| p.0 == pid).map(|p| p.1).collect();
    t.sort_unstable();
    let ms = t.windows(2).map(|w| (w[1] - w[0]) as f64 * 1000.0 / freq.max(1) as f64).collect();
    Some((pid, ms))
}

pub fn presentmon_frames(csv: &str, app: Option<&str>) -> Result<Vec<f64>, String> {
    let mut lines = csv.lines();
    let head: Vec<&str> = lines.next().ok_or("empty file")?.split(',').map(str::trim).collect();
    let col = |name: &str| head.iter().position(|h| h.eq_ignore_ascii_case(name));
    let t = col("MsBetweenPresents").or_else(|| col("FrameTime")).ok_or("no MsBetweenPresents or FrameTime column")?;
    let a = col("Application");
    Ok(lines
        .map(|l| l.split(',').map(str::trim).collect::<Vec<_>>())
        .filter(|f| app.is_none_or(|want| a.and_then(|i| f.get(i)).is_some_and(|x| x.eq_ignore_ascii_case(want))))
        .filter_map(|f| f.get(t)?.parse::<f64>().ok())
        .filter(|v| *v > 0.0)
        .collect())
}

/// Top-level `"key": number` pairs of a snapshot file, in order.
pub fn json_numbers(text: &str) -> Vec<(String, f64)> {
    let mut out = vec![];
    // top level = indented by exactly two spaces
    for line in text.lines().filter_map(|l| l.strip_prefix("  ")).filter(|l| l.starts_with('"')) {
        let Some((k, v)) = line.trim_end_matches(',').split_once(':') else { continue };
        if let (Some(k), Ok(n)) = (k.strip_prefix('"').and_then(|k| k.strip_suffix('"')), v.trim().parse::<f64>()) {
            out.push((k.to_owned(), n));
        }
    }
    out
}

/// Rows `(key, before, after, change %)` for the keys both snapshots have.
pub fn diff(a: &str, b: &str) -> Vec<(String, f64, f64, f64)> {
    let bn = json_numbers(b);
    json_numbers(a)
        .into_iter()
        .filter_map(|(k, x)| {
            let y = bn.iter().find(|(kb, _)| *kb == k)?.1;
            Some((k, x, y, if x == 0.0 { 0.0 } else { (y - x) / x * 100.0 }))
        })
        .collect()
}

/// METRICS.md section 1 for two snapshots of the same PC (stock Windows first): each idle target met or not, then a count.
/// `boot` is the pair of boot.json texts when both folders have one. Targets are relative to the first snapshot; one pair
/// of snapshots is a hint, the claim needs repeated runs (`rs-bench ab`).
pub fn targets(base: &str, new: &str, boot: Option<(&str, &str)>) -> Vec<String> {
    let (a, b) = (json_numbers(base), json_numbers(new));
    let get = |v: &[(String, f64)], k: &str| v.iter().find(|(n, _)| n == k).map(|x| x.1);
    let mut out = vec![];
    let (mut met, mut all) = (0, 0);
    let mut row = |name: &str, x: f64, y: f64, ok: bool, rule: String| {
        all += 1;
        met += ok as usize;
        let pct = if x == 0.0 { String::new() } else { format!("  ({:.0}%)", y / x * 100.0) };
        out.push(format!("{name:<18}{x:>10.1} -> {y:<10.1}{pct:<8} target {rule}: {}", if ok { "met" } else { "not met" }));
    };
    for (k, share) in
        [("processes", 60.0), ("threads", 70.0), ("handles", 70.0), ("commit_mb", 70.0), ("ram_used_mb", 70.0), ("services_running", 70.0)]
    {
        if let (Some(x), Some(y)) = (get(&a, k), get(&b, k)) {
            row(k, x, y, y <= x * share / 100.0, format!("<= {share:.0}%"));
        }
    }
    if let (Some(x), Some(y)) = (get(&a, "cpu_busy_pct"), get(&b, "cpu_busy_pct")) {
        row("cpu_busy_pct", x, y, y <= 0.5 && y <= x, "<= 0.5 and not higher".into());
    }
    if let (Some(x1), Some(x2), Some(y1), Some(y2)) = (get(&a, "dpc_pct"), get(&a, "isr_pct"), get(&b, "dpc_pct"), get(&b, "isr_pct")) {
        row("dpc+isr_pct", x1 + x2, y1 + y2, y1 + y2 <= x1 + x2, "not higher".into());
    }
    if let Some((ba, bb)) = boot {
        let ms = |t: &str| json_numbers(t).into_iter().find(|(k, _)| k == "boot_ms").map(|x| x.1).filter(|v| *v > 0.0);
        if let (Some(x), Some(y)) = (ms(ba), ms(bb)) {
            row("boot_ms", x, y, y <= x, "not slower".into());
        }
    }
    out.push(format!(
        "{met} of {all} idle targets met (METRICS.md section 1); one pair of snapshots is a hint, repeat 3 times before calling it a result"
    ));
    if let Some(d) = sched_diff(base, new) {
        out.insert(0, d);
    }
    // alpha.102: a different power plan alone moves CPU and idle numbers, so say so before anyone reads the rows
    if let Some(p) = power_diff(base, new).filter(|p| p.contains(" -> ")) {
        out.insert(
            0,
            format!("{p}: the two snapshots ran on different power plans, so they are not comparable; set the same plan and measure again"),
        );
    }
    out
}

/// A/B over repeated runs (e.g. three PresentMon runs without and three with a change): per key all files have, the mean
/// of each side, the change, and whether the change is bigger than the spread (max - min) inside either side. A change
/// inside the spread is not a result.
pub fn ab(a: &[String], b: &[String]) -> Vec<String> {
    let (av, bv): (Vec<_>, Vec<_>) = (a.iter().map(|t| json_numbers(t)).collect(), b.iter().map(|t| json_numbers(t)).collect());
    let Some(first) = av.first() else { return vec![] };
    let mut out = vec![];
    // alpha.104: runs recorded on different power plans (frames.cmd writes the plan) are not comparable
    let plan = |j: &String| -> Option<String> {
        let rest = j.split_once("\"power_plan\": \"")?.1;
        Some(rest[..rest.find('"')?].to_string())
    };
    let plans = |v: &[String]| -> Vec<String> {
        let mut p: Vec<String> = v.iter().filter_map(plan).collect();
        p.sort();
        p.dedup();
        p
    };
    let (pa, pb) = (plans(a), plans(b));
    let mut all: Vec<&String> = pa.iter().chain(&pb).collect();
    all.sort();
    all.dedup();
    if all.len() > 1 {
        out.push(format!(
            "power plans differ across the runs (A: {}; B: {}): not comparable, record all runs on the same plan",
            pa.join(", "),
            pb.join(", ")
        ));
    }
    out.push(format!(
        "{:<22}{:>11}{:>11}{:>9}{:>9}{:>9}  ({} vs {} runs)",
        "metric",
        "A mean",
        "B mean",
        "change",
        "A range",
        "B range",
        a.len(),
        b.len()
    ));
    for (k, _) in first {
        let pick = |v: &[Vec<(String, f64)>]| -> Option<Vec<f64>> { v.iter().map(|f| f.iter().find(|x| x.0 == *k).map(|x| x.1)).collect() };
        let (Some(x), Some(y)) = (pick(&av), pick(&bv)) else { continue };
        if y.is_empty() {
            continue;
        }
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let range = |v: &[f64]| v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min);
        let (ma, mb, ra, rb) = (mean(&x), mean(&y), range(&x), range(&y));
        let pct = if ma == 0.0 { 0.0 } else { (mb - ma) / ma * 100.0 };
        let real = (mb - ma).abs() > ra.max(rb);
        out.push(format!(
            "{k:<22}{ma:>11.2}{mb:>11.2}{pct:>+8.1}%{ra:>9.2}{rb:>9.2}  {}",
            if real { "bigger than the spread" } else { "within the spread" }
        ));
    }
    out
}

/// METRICS.md section 4 (alpha.71): the drop from A (not recording) to B (rs-replay recording) in average FPS
/// (target <= 3%) and 1% Low (target <= 5%), from the same runs [`ab`] compares.
pub fn replay_targets(a: &[String], b: &[String]) -> Vec<String> {
    let mean = |v: &[String], k: &str| -> Option<f64> {
        let x: Vec<f64> = v.iter().filter_map(|t| json_numbers(t).into_iter().find(|(n, _)| n == k).map(|x| x.1)).collect();
        (!x.is_empty() && x.len() == v.len()).then(|| x.iter().sum::<f64>() / x.len() as f64)
    };
    [("avg_fps", "average FPS", 3.0), ("low1_fps", "1% Low", 5.0)]
        .iter()
        .filter_map(|&(k, name, limit)| {
            let (x, y) = (mean(a, k)?, mean(b, k)?);
            let drop = if x == 0.0 { 0.0 } else { (x - y) / x * 100.0 };
            Some(format!(
                "recording costs {drop:.1}% of the {name} ({x:.1} -> {y:.1}); target <= {limit:.0}%: {}",
                if drop <= limit { "met" } else { "not met" }
            ))
        })
        .collect()
}

/// JSON string literal.
pub fn js(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Processes that make up the desktop shell and search: the stock Windows 11 ones and WinRust's replacements.
/// sihost, dwm and ctfmon are left out: they run with either shell.
pub const SHELL: [&str; 15] = [
    "explorer.exe",
    // alpha.179: Windows 11 24H2's host of the quick settings panel ("Control Center Window"), started by Explorer's
    // taskbar (Microsoft names it beside StartMenuExperienceHost in KB5072911)
    "ShellHost.exe",
    "StartMenuExperienceHost.exe",
    "SearchHost.exe",
    "SearchIndexer.exe",
    "ShellExperienceHost.exe",
    "TextInputHost.exe",
    "Widgets.exe",
    "WidgetService.exe",
    "topbar.exe",
    "rs-shell.exe",
    "rust-explorer.exe",
    "reshell.exe",
    "rs.exe",
    "rs-launcher.exe",
];

/// alpha.200: WinRust's own measuring and recording programs that stay running in the background.
pub const TOOLS: [&str; 2] = ["rs-session.exe", "rs-replay.exe"];

pub fn is_tool(exe: &str) -> bool {
    TOOLS.iter().any(|s| s.eq_ignore_ascii_case(exe))
}

pub fn is_shell(exe: &str) -> bool {
    SHELL.iter().any(|s| s.eq_ignore_ascii_case(exe))
}

/// One event from `wevtutil qe ... /f:xml`: its id and its named data values.
pub struct Event {
    pub id: u32,
    pub data: Vec<(String, String)>,
}

impl Event {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.data.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    pub fn num(&self, name: &str) -> u64 {
        self.get(name).and_then(|v| v.parse().ok()).unwrap_or(0)
    }
}

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let i = s.find(a)? + a.len();
    Some(&s[i..i + s[i..].find(b)?])
}

/// Events from wevtutil's XML (newest first, as /rd:true gives them). Only what the boot report reads: the EventID and
/// every `<Data Name='x'>value</Data>`.
pub fn parse_events(xml: &str) -> Vec<Event> {
    xml.split("<Event ")
        .skip(1)
        .filter_map(|e| {
            let id = between(e, "<EventID", "</EventID>")?.rsplit('>').next()?.trim().parse().ok()?;
            let data = e
                .split("<Data Name=")
                .skip(1)
                .filter_map(|d| {
                    let q = d.chars().next()?;
                    let name = d[1..].split(q).next()?;
                    let val = between(d, ">", "</Data>").unwrap_or("");
                    Some((name.to_owned(), val.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">")))
                })
                .collect();
            Some(Event { id, data })
        })
        .collect()
}

/// A driver's file from its service ImagePath (already expanded), the way the kernel reads it: none means
/// System32\drivers\<name>.sys; \SystemRoot\ and a bare System32\ are under the Windows folder; \??\ is dropped.
pub fn driver_file(image: Option<&str>, name: &str, sysroot: &str) -> String {
    let i = image.unwrap_or("").trim().trim_start_matches(r"\??\");
    let low = i.to_ascii_lowercase();
    if i.is_empty() {
        format!(r"{sysroot}\System32\drivers\{name}.sys")
    } else if low.starts_with(r"\systemroot\") {
        format!(r"{sysroot}\{}", &i[12..])
    } else if low.starts_with(r"system32\") {
        format!(r"{sysroot}\{i}")
    } else {
        i.to_owned()
    }
}

/// A service's program file: its ServiceDll when it runs inside svchost.exe (that DLL is the service), otherwise the
/// program in its ImagePath command line (quoted, or up to ".exe").
pub fn service_file(image: Option<&str>, dll: Option<&str>) -> String {
    if let Some(d) = dll.map(str::trim).filter(|d| !d.is_empty()) {
        return d.to_owned();
    }
    let i = image.unwrap_or("").trim();
    if let Some(q) = i.strip_prefix('"') {
        return q.split('"').next().unwrap_or("").to_owned();
    }
    match i.to_ascii_lowercase().find(".exe") {
        Some(k) => i[..k + 4].to_owned(),
        None => i.split_whitespace().next().unwrap_or("").to_owned(),
    }
}

/// %NAME% in a startup command replaced from `var` (unknown names stay as they are).
pub fn expand(cmd: &str, var: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = cmd;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('%').map(|j| (&after[..j], j)) {
            Some((name, j))
                if !name.is_empty()
                    && let Some(v) = var(name) =>
            {
                out.push_str(&v);
                rest = &after[j + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out + rest
}

/// v1.2 (alpha.93): a program that starts when the user signs in, from the places Microsoft documents for it: the Run and
/// RunOnce registry keys (HKLM and HKCU, and the HKLM copy 32-bit programs write under WOW6432Node) and the Startup folders.
pub struct Startup {
    pub place: String,
    pub name: String,
    pub file: String,
    pub company: String,
    /// Task Manager's on/off (Startup apps), the same reading as `rs-tune startup`; RunOnce entries are always on.
    pub on: bool,
}

/// startup.json: every sign-in program with its maker, those not from Microsoft first. Read-only.
pub fn startup_report(items: &[Startup], version: &str) -> String {
    let ms = |d: &Startup| d.company.to_ascii_lowercase().contains("microsoft");
    let mut v: Vec<&Startup> = items.iter().collect();
    v.sort_by_key(|d| (!d.on, ms(d), d.place.clone(), d.name.to_ascii_lowercase()));
    let rows: Vec<String> = v
        .iter()
        .map(|d| {
            format!(
                "\n    {{\"name\": {}, \"place\": {}, \"on\": {}, \"company\": {}, \"file\": {}}}",
                js(&d.name),
                js(&d.place),
                d.on,
                js(&d.company),
                js(&d.file)
            )
        })
        .collect();
    format!(
        "{{\n  \"tool\": \"rs-bench {version}\",\n  \"kind\": \"startup\",\n  \"listed\": {},\n  \"on\": {},\n  \"on_not_microsoft\": {},\n  \"startup\": [{}{}]\n}}",
        v.len(),
        v.iter().filter(|d| d.on).count(),
        v.iter().filter(|d| d.on && !ms(d)).count(),
        rows.join(","),
        if rows.is_empty() { "" } else { "\n  " }
    )
}

/// One kernel driver service: name, Start (0 boot, 1 system, 2 automatic, 3 on demand, 4 off), running, file, the
/// file's CompanyName.
pub struct Driver {
    pub name: String,
    pub start: u32,
    pub running: bool,
    pub file: String,
    pub company: String,
}

/// v1.2 drivers, measured before anything is changed: every driver that starts with Windows or is running now, with its
/// maker; those not from Microsoft first, since they are the ones a game PC adds (graphics, anti-cheat, RGB, VPN…).
pub fn driver_report(drivers: &[Driver], version: &str) -> String {
    report("drivers", drivers, version)
}

/// v1.2 services, the same way: every service that starts with Windows or is running now, with the maker of its program
/// (or of its DLL for the ones inside svchost.exe), those not from Microsoft first.
pub fn service_report(services: &[Driver], version: &str) -> String {
    report("services", services, version)
}

fn report(kind: &str, drivers: &[Driver], version: &str) -> String {
    let ms = |d: &Driver| d.company.to_ascii_lowercase().contains("microsoft");
    let mut v: Vec<&Driver> = drivers.iter().filter(|d| d.start <= 2 || d.running).collect();
    v.sort_by_key(|d| (ms(d), !d.running, d.start, d.name.to_ascii_lowercase()));
    let count = |f: &dyn Fn(&Driver) -> bool| v.iter().filter(|d| f(d)).count();
    let start = |s: u32| ["boot", "system", "automatic", "demand", "disabled"].get(s as usize).copied().unwrap_or("?");
    let rows: String = v
        .iter()
        .map(|d| {
            format!(
                "\n    {{\"name\": {}, \"start\": \"{}\", \"running\": {}, \"company\": {}, \"file\": {}}}",
                js(&d.name),
                start(d.start),
                d.running,
                js(&d.company),
                js(&d.file)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\n  \"tool\": \"rs-bench {version}\",\n  \"kind\": \"{kind}\",\n  \"listed\": {},\n  \"running\": {},\n  \"start_with_windows\": {},\n  \"running_not_microsoft\": {},\n  \"{kind}\": [{rows}{}]\n}}",
        v.len(),
        count(&|d| d.running),
        count(&|d| d.start <= 2),
        count(&|d| d.running && !ms(d)),
        if rows.is_empty() { "" } else { "\n  " }
    )
}

/// The names of the running entries in a drivers.json or services.json.
fn running_names(json: &str) -> Vec<String> {
    json.lines()
        .filter(|l| l.contains("\"running\": true"))
        .filter_map(|l| {
            let rest = l.split_once("{\"name\": \"")?.1;
            Some(rest[..rest.find("\", \"start\"")?].replace("\\\"", "\"").replace("\\\\", "\\"))
        })
        .collect()
}

/// The running drivers or services of a drivers.json or services.json (or the switched-on programs of a startup.json)
/// that are not from Microsoft, one line each with
/// maker and file: the short list to look at first when the idle machine is busier than it should be. Read-only advice,
/// nothing is changed; a heading line counts them.
pub fn not_microsoft(kind: &str, json: &str) -> Vec<String> {
    let field = |l: &str, k: &str| -> String {
        let Some(rest) = l.split_once(&format!("\"{k}\": \"")) else { return String::new() };
        let mut out = String::new();
        let mut esc = false;
        for c in rest.1.chars() {
            match (esc, c) {
                (true, c) => {
                    out.push(c);
                    esc = false
                }
                (false, '\\') => esc = true,
                (false, '"') => break,
                (false, c) => out.push(c),
            }
        }
        out
    };
    // startup.json says "on" (Task Manager's switch) where the other two say "running"
    let (flag, state) = if kind == "startup" { ("\"on\": true", "on") } else { ("\"running\": true", "running") };
    let mut rows: Vec<String> = json
        .lines()
        .filter(|l| l.contains(flag))
        .filter(|l| !field(l, "company").to_ascii_lowercase().contains("microsoft"))
        .map(|l| {
            let c = field(l, "company");
            format!("  {}  ({})  {}", field(l, "name"), if c.is_empty() { "no maker given" } else { &c }, field(l, "file"))
        })
        .collect();
    rows.sort_by_key(|r| r.to_ascii_lowercase());
    let mut v = vec![format!("{kind} {state}, not from Microsoft: {}", rows.len())];
    v.extend(rows);
    v
}

/// For two drivers.json or services.json: which ones run only in the first and which only in the second (the image
/// against stock Windows, or before and after rs-tune), by name.
pub fn list_diff(a: &str, b: &str) -> Vec<String> {
    names_diff(&running_names(a), &running_names(b), "running")
}

/// alpha.205: for two idle.json, the programs whose memory changed most, from each side's 15 largest (same program
/// added up). A program outside one side's 15 largest counts as 0 there, which the line says.
pub fn mem_diff(a: &str, b: &str) -> Vec<String> {
    let sum = |j: &str| {
        let mut m: Vec<(String, f64)> = vec![];
        for (n, v) in entries(j, "top_working_set") {
            let ws = v.iter().find(|x| x.0 == "ws_mb").map_or(0.0, |x| x.1);
            match m.iter_mut().find(|x| x.0.eq_ignore_ascii_case(&n)) {
                Some(x) => x.1 += ws,
                None => m.push((n, ws)),
            }
        }
        m
    };
    let (x, y) = (sum(a), sum(b));
    if x.is_empty() || y.is_empty() {
        return vec![];
    }
    let mut names: Vec<&String> = x.iter().map(|p| &p.0).collect();
    names.extend(y.iter().map(|p| &p.0).filter(|n| !x.iter().any(|p| p.0.eq_ignore_ascii_case(n))));
    let get = |v: &[(String, f64)], n: &str| v.iter().find(|p| p.0.eq_ignore_ascii_case(n)).map(|p| p.1);
    let mut rows: Vec<(String, Option<f64>, Option<f64>)> = names.iter().map(|n| (n.to_string(), get(&x, n), get(&y, n))).collect();
    rows.sort_by(|p, q| {
        let d = |r: &(String, Option<f64>, Option<f64>)| (r.2.unwrap_or(0.0) - r.1.unwrap_or(0.0)).abs();
        d(q).total_cmp(&d(p))
    });
    let mut out = vec!["programs whose memory changed most (from each side's 15 largest):".to_string()];
    let mb = |v: Option<f64>| v.map_or("not in the 15 largest".to_string(), |v| format!("{v:.1} MB"));
    for (n, p, q) in rows.into_iter().take(8) {
        let d = q.unwrap_or(0.0) - p.unwrap_or(0.0);
        if d.abs() >= 1.0 {
            out.push(format!("  {n}: {} -> {} ({d:+.1} MB)", mb(p), mb(q)));
        }
    }
    if out.len() == 1 {
        out.push("  none by 1 MB or more".into());
    }
    out
}

/// For two idle.json (alpha.101): the active power plan on each side, when both name one.
pub fn power_diff(a: &str, b: &str) -> Option<String> {
    let plan = |j: &str| -> Option<String> {
        let rest = j.split_once("\"power_plan\": \"")?.1;
        Some(rest[..rest.find('"')?].to_string())
    };
    let (x, y) = (plan(a)?, plan(b)?);
    Some(if x == y { format!("power plan: {x} on both") } else { format!("power plan: {x} -> {y}") })
}

/// alpha.119: Microsoft's names for the heterogeneous thread scheduling policy values (SCHEDPOLICY, SHORTSCHEDPOLICY).
pub fn sched_name(v: f64) -> &'static str {
    match v as i64 {
        0 => "all processors",
        1 => "performant processors",
        2 => "prefer performant processors",
        3 => "efficient processors",
        4 => "prefer efficient processors",
        5 => "automatic",
        _ => "not set",
    }
}

/// For two idle.json: the power plan's thread scheduling policies on P- and E-cores, when they differ between the
/// sides (they decide where Windows puts a game's threads on a 13900K, so frame numbers are not comparable then).
pub fn sched_diff(a: &str, b: &str) -> Option<String> {
    let get = |j: &str, k: &str| json_numbers(j).into_iter().find(|(n, _)| n == k).map(|x| x.1);
    let mut d = vec![];
    for (k, what) in [("sched_policy", "long-running threads"), ("short_sched_policy", "short threads")] {
        let (x, y) = (get(a, k)?, get(b, k)?);
        if x != y {
            d.push(format!("{what} {} -> {}", sched_name(x), sched_name(y)));
        }
    }
    (!d.is_empty())
        .then(|| format!("thread scheduling on P- and E-cores differs: {}; the two sides are not comparable for frame times", d.join(", ")))
}

/// For two startup.json (alpha.94): the sign-in programs found only in the first and only in the second, by name; and
/// (alpha.98) those in both whose Task Manager switch differs, so a program turned off on one side shows up too.
pub fn startup_diff(a: &str, b: &str) -> Vec<String> {
    let rows = |j: &str| -> Vec<(String, bool)> {
        j.lines()
            .filter_map(|l| {
                let rest = l.split_once("{\"name\": \"")?.1;
                let name = rest[..rest.find("\", \"place\"")?].replace("\\\"", "\"").replace("\\\\", "\\");
                Some((name, l.contains("\"on\": true")))
            })
            .collect()
    };
    let (x, y) = (rows(a), rows(b));
    let names = |v: &[(String, bool)]| v.iter().map(|r| r.0.clone()).collect::<Vec<_>>();
    let mut out = names_diff(&names(&x), &names(&y), "starting at sign-in");
    let mut changed: Vec<String> = x
        .iter()
        .filter_map(|(n, on)| {
            let other = y.iter().find(|r| r.0.eq_ignore_ascii_case(n))?.1;
            (other != *on).then(|| format!("{n} ({})", if *on { "on before, off after" } else { "off before, on after" }))
        })
        .collect();
    changed.sort_by_key(|n| n.to_ascii_lowercase());
    changed.dedup();
    out.push(format!(
        "switched on or off differently ({}): {}",
        changed.len(),
        if changed.is_empty() { "none".into() } else { changed.join(", ") }
    ));
    out
}

fn names_diff(x: &[String], y: &[String], what: &str) -> Vec<String> {
    let only = |p: &[String], q: &[String]| -> Vec<String> {
        let mut v: Vec<String> = p.iter().filter(|n| !q.iter().any(|m| m.eq_ignore_ascii_case(n))).cloned().collect();
        v.sort_by_key(|n| n.to_ascii_lowercase());
        v.dedup_by(|m, n| m.eq_ignore_ascii_case(n));
        v
    };
    let line = |side: &str, v: Vec<String>| {
        let more = if v.len() > 40 { format!(" and {} more", v.len() - 40) } else { String::new() };
        format!("{what} only {side} ({}): {}{more}", v.len(), if v.is_empty() { "none".into() } else { v[..v.len().min(40)].join(", ") })
    };
    vec![line("before", only(x, y)), line("after", only(y, x))]
}

/// The boot report from Diagnostics-Performance events (newest first): the last boot's times and, from the newest events,
/// the apps (101), drivers (102) and services (103) that Windows itself marked as slowing boot, by delay. Empty boot
/// fields mean the log holds no boot event (normal on a fresh VM); `log` says where the events came from, or "absent" when
/// this Windows edition has no such log (Windows Server).
pub fn boot_report(xml: &str, log: &str, version: &str) -> String {
    let ev = parse_events(xml);
    let boots: Vec<&Event> = ev.iter().filter(|e| e.id == 100).collect();
    let last = boots.first();
    let n = |k: &str| last.map_or(0, |e| e.num(k));
    let mut slow = Vec::new();
    for e in ev.iter().filter(|e| (101..=103).contains(&e.id)).take(30) {
        let kind = ["app", "driver", "service"][(e.id - 101) as usize];
        let name = e.get("FriendlyName").filter(|v| !v.is_empty()).or(e.get("Name")).unwrap_or("?");
        slow.push((
            e.num("DegradationTime"),
            format!(
                "{{\"kind\": \"{kind}\", \"name\": {}, \"total_ms\": {}, \"delay_ms\": {}}}",
                js(name),
                e.num("TotalTime"),
                e.num("DegradationTime")
            ),
        ));
    }
    slow.sort_by_key(|s| std::cmp::Reverse(s.0));
    let recent: Vec<String> = boots.iter().take(5).map(|e| e.num("BootTime").to_string()).collect();
    format!(
        "{{\n  \"tool\": \"rs-bench {version}\",\n  \"kind\": \"boot\",\n  \"log\": {},\n  \"boot_events\": {},\n  \"boot_ms\": {},\n  \"main_path_ms\": {},\n  \"post_boot_ms\": {},\n  \"recent_boot_ms\": [{}],\n  \"slow\": [{}]\n}}",
        js(log),
        boots.len(),
        n("BootTime"),
        n("MainPathBootTime"),
        n("BootPostBootTime"),
        recent.join(", "),
        slow.iter().map(|s| format!("\n    {}", s.1)).collect::<String>() + if slow.is_empty() { "" } else { "\n  " }
    )
}

/// One DPC or ISR seen by `rs-bench dpc`: how long it ran and the driver its routine belongs to.
pub struct Latency {
    pub isr: bool,
    pub us: f64,
    pub driver: String,
}

/// Microsoft's limits: a DPC should run no more than 100 µs, an ISR no more than 25 µs
/// ("Guidelines for Writing DPC Routines"; "Example 15: Measuring DPC/ISR Time").
pub const DPC_LIMIT_US: f64 = 100.0;
pub const ISR_LIMIT_US: f64 = 25.0;

/// `rs-bench dpc` JSON: count, rate, max, 99th and 99.9th percentile and how many ran past Microsoft's limit,
/// for DPCs and ISRs, then the drivers with the longest single run. Flat numbers at the top so `diff` compares them.
pub fn dpc_report(secs: f64, all: &[Latency], lost: u32, version: &str) -> String {
    let part = |isr: bool, limit: f64| {
        let mut us: Vec<f64> = all.iter().filter(|l| l.isr == isr).map(|l| l.us).collect();
        us.sort_by(f64::total_cmp);
        let at = |q: f64| if us.is_empty() { 0.0 } else { us[((us.len() - 1) as f64 * q).round() as usize] };
        let k = if isr { "isr" } else { "dpc" };
        format!(
            "  \"{k}_count\": {},\n  \"{k}_per_s\": {:.0},\n  \"{k}_max_us\": {:.1},\n  \"{k}_p99_us\": {:.1},\n  \"{k}_p999_us\": {:.1},\n  \"{k}_over_{limit}us\": {},\n",
            us.len(),
            us.len() as f64 / secs.max(0.001),
            us.last().copied().unwrap_or(0.0),
            at(0.99),
            at(0.999),
            us.iter().filter(|&&u| u > limit).count()
        )
    };
    // per driver and kind: runs, longest run, runs past the limit; worst first
    let mut by: Vec<(String, bool, usize, f64, usize)> = Vec::new();
    for l in all {
        let over = (l.us > if l.isr { ISR_LIMIT_US } else { DPC_LIMIT_US }) as usize;
        match by.iter_mut().find(|b| b.0 == l.driver && b.1 == l.isr) {
            Some(b) => (b.2, b.3, b.4) = (b.2 + 1, b.3.max(l.us), b.4 + over),
            None => by.push((l.driver.clone(), l.isr, 1, l.us, over)),
        }
    }
    by.sort_by(|a, b| b.3.total_cmp(&a.3));
    let worst: Vec<String> = by
        .iter()
        .take(10)
        .map(|b| {
            format!(
                "\n    {{\"driver\": {}, \"kind\": \"{}\", \"count\": {}, \"max_us\": {:.1}, \"over_limit\": {}}}",
                js(&b.0),
                if b.1 { "isr" } else { "dpc" },
                b.2,
                b.3,
                b.4
            )
        })
        .collect();
    format!(
        "{{\n  \"tool\": \"rs-bench {version}\",\n  \"kind\": \"dpc\",\n  \"seconds\": {secs:.0},\n{}{}  \"events_lost\": {lost},\n  \"worst\": [{}]\n}}",
        part(false, DPC_LIMIT_US),
        part(true, ISR_LIMIT_US),
        worst.join(",") + if worst.is_empty() { "" } else { "\n  " }
    )
}

/// The lines to read first in a dpc.json: the longest DPC and ISR against Microsoft's limits and the worst driver.
pub fn dpc_summary(json: &str) -> Vec<String> {
    let n: std::collections::HashMap<String, f64> = json_numbers(json).into_iter().collect();
    let g = |k: &str| n.get(k).copied().unwrap_or(0.0);
    let mut out = vec![];
    for (k, limit) in [("dpc", DPC_LIMIT_US), ("isr", ISR_LIMIT_US)] {
        let over = g(&format!("{k}_over_{limit}us"));
        out.push(format!(
            "{}: {} in {} s, longest {:.1} us, 99.9% under {:.1} us, {} over Microsoft's {limit} us limit{}",
            k.to_uppercase(),
            g(&format!("{k}_count")),
            g("seconds"),
            g(&format!("{k}_max_us")),
            g(&format!("{k}_p999_us")),
            over,
            if over > 0.0 { "" } else { " (within the limit)" }
        ));
    }
    if let Some(first) = json.split("\"worst\": [").nth(1).and_then(|w| w.lines().nth(1)) {
        out.push(format!("longest single run: {}", first.trim().trim_end_matches(',')));
        // alpha.202: what that driver is, so the next step is clear (WinRust never removes or changes a driver)
        let name = first.split("\"driver\": \"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("");
        if let Some(what) = dpc_driver(name) {
            out.push(format!("  {name}: {what}"));
        }
    }
    if g("events_lost") > 0.0 {
        out.push(format!("{} events were lost: the counts are low, measure again", g("events_lost")));
    }
    out
}

/// alpha.202: what the drivers that most often head a DPC/ISR list are, and where to look. Facts about the file only;
/// nothing here is changed by WinRust.
pub fn dpc_driver(name: &str) -> Option<&'static str> {
    const D: &[(&str, &str)] = &[
        ("nvlddmkm.sys", "NVIDIA graphics driver; keep it, try the newest or a clean-installed driver"),
        ("amdkmdag.sys", "AMD graphics driver; keep it, try the newest or a clean-installed driver"),
        ("igdkmd64.sys", "Intel graphics driver; keep it, try the newest driver"),
        ("igdkmdn64.sys", "Intel graphics driver; keep it, try the newest driver"),
        ("dxgkrnl.sys", "Windows' DirectX graphics kernel; the graphics driver under it is the usual cause"),
        ("ndis.sys", "Windows' network driver interface; the network adapter's driver is the usual cause (Wi-Fi more often than wired)"),
        ("tcpip.sys", "Windows' TCP/IP stack; network traffic or the adapter's driver"),
        ("storport.sys", "Windows' storage port driver; the disk controller or its driver"),
        ("stornvme.sys", "Windows' NVMe driver; the SSD or its firmware"),
        ("USBXHCI.SYS", "Windows' USB 3 host controller driver; a USB device on it (try the mouse or headset on another port)"),
        ("UCX01000.SYS", "Windows' USB host controller extension; a USB device behind it"),
        ("HDAudBus.sys", "Windows' HD Audio bus driver; the sound card's driver"),
        ("portcls.sys", "Windows' audio port class driver; the sound device's driver"),
        ("ACPI.sys", "Windows' ACPI driver; power management in the firmware (BIOS updates sometimes help)"),
        ("Wdf01000.sys", "Windows' driver framework; the driver that uses it is the cause, look at the next entries"),
        ("ntoskrnl.exe", "the Windows kernel itself"),
    ];
    D.iter().find(|d| d.0.eq_ignore_ascii_case(name)).map(|d| d.1)
}

/// One second of the system's memory counters (PDH, Memory object; Microsoft's descriptions in docs/physical-tests.md).
#[derive(Clone, Copy, Debug, Default)]
pub struct MemSample {
    /// Page Reads/sec: disk reads to resolve hard page faults, "a primary indicator of the kinds of faults that cause
    /// system-wide delays"
    pub page_reads: f64,
    /// Pages Input/sec: pages those reads brought in
    pub pages_input: f64,
    /// Pages Output/sec: pages written to disk to free memory
    pub pages_output: f64,
    pub available: f64,
    pub standby: f64,
    pub modified: f64,
    pub committed: f64,
}

/// Memory and paging over a run, as flat JSON: how often and how much the disk was read for hard faults, and how much
/// memory was free and on standby. Hard faults during a game are what can stall a frame; standby is the cache Windows
/// gives back first.
pub fn memory_report(all: &[MemSample], version: &str) -> String {
    let n = all.len().max(1) as f64;
    let mb = 1024.0 * 1024.0;
    let sum = |f: fn(&MemSample) -> f64| all.iter().map(f).sum::<f64>();
    let max = |f: fn(&MemSample) -> f64| all.iter().map(f).fold(0.0, f64::max);
    let min = |f: fn(&MemSample) -> f64| all.iter().map(f).fold(f64::INFINITY, f64::min);
    let min = |f| if all.is_empty() { 0.0 } else { min(f) };
    format!(
        "{{\n  \"tool\": \"rs-bench {version}\",\n  \"kind\": \"memory\",\n  \"seconds\": {},\n  \"page_reads_per_s\": {:.1},\n  \"page_reads_max_per_s\": {:.1},\n  \"seconds_with_hard_faults\": {},\n  \"pages_input_per_s\": {:.1},\n  \"pages_input_mb\": {:.1},\n  \"pages_output_mb\": {:.1},\n  \"available_min_mb\": {:.0},\n  \"standby_min_mb\": {:.0},\n  \"modified_max_mb\": {:.0},\n  \"committed_max_mb\": {:.0}\n}}",
        all.len(),
        sum(|m| m.page_reads) / n,
        max(|m| m.page_reads),
        all.iter().filter(|m| m.page_reads > 0.0).count(),
        sum(|m| m.pages_input) / n,
        sum(|m| m.pages_input) * 4096.0 / mb,
        sum(|m| m.pages_output) * 4096.0 / mb,
        min(|m| m.available) / mb,
        min(|m| m.standby) / mb,
        max(|m| m.modified) / mb,
        max(|m| m.committed) / mb
    )
}

/// Plain lines for a memory JSON.
pub fn memory_summary(json: &str) -> Vec<String> {
    let n: std::collections::HashMap<String, f64> = json_numbers(json).into_iter().collect();
    let g = |k: &str| n.get(k).copied().unwrap_or(0.0);
    vec![
        format!(
            "hard faults: disk read {:.1} times a second on average ({} at most), in {} of {} s; {:.1} MB read in, {:.1} MB written out",
            g("page_reads_per_s"),
            g("page_reads_max_per_s"),
            g("seconds_with_hard_faults"),
            g("seconds"),
            g("pages_input_mb"),
            g("pages_output_mb")
        ),
        format!(
            "memory: at least {} MB available ({} MB of it standby cache), committed at most {} MB",
            g("available_min_mb"),
            g("standby_min_mb"),
            g("committed_max_mb")
        ),
    ]
}

/// One second of the desktop compositor, dwm.exe (all its sessions): the CPU it used, in percent of one logical
/// processor, and its GPU 3D engine utilization (PDH GPU Engine counters; None where the adapter reports none).
#[derive(Clone, Copy, Debug, Default)]
pub struct DwmSample {
    pub cpu_pct: f64,
    pub gpu_3d_pct: Option<f64>,
}

/// What composing the desktop cost over a run, as flat JSON. While a game runs in exclusive fullscreen or independent
/// flip, DWM does not compose its frames (`composed_pct` in the frames JSON says which), so this is mostly the cost of
/// what else is on screen: the second monitor, overlays, windows on top.
pub fn dwm_report(all: &[DwmSample], version: &str) -> String {
    let n = all.len().max(1) as f64;
    let gpu: Vec<f64> = all.iter().filter_map(|s| s.gpu_3d_pct).collect();
    format!(
        "{{\n  \"tool\": \"rs-bench {version}\",\n  \"kind\": \"dwm\",\n  \"seconds\": {},\n  \"cpu_pct_of_one_core\": {:.1},\n  \"cpu_max_pct_of_one_core\": {:.1},\n  \"gpu_seconds\": {},\n  \"gpu_3d_pct\": {:.1},\n  \"gpu_3d_max_pct\": {:.1}\n}}",
        all.len(),
        all.iter().map(|s| s.cpu_pct).sum::<f64>() / n,
        all.iter().map(|s| s.cpu_pct).fold(0.0, f64::max),
        gpu.len(),
        gpu.iter().sum::<f64>() / gpu.len().max(1) as f64,
        gpu.iter().copied().fold(0.0, f64::max)
    )
}

/// Plain lines for a dwm JSON.
pub fn dwm_summary(json: &str) -> Vec<String> {
    let n: std::collections::HashMap<String, f64> = json_numbers(json).into_iter().collect();
    let g = |k: &str| n.get(k).copied().unwrap_or(0.0);
    vec![
        format!(
            "DWM CPU: {:.1}% of one core on average ({:.1}% at most) over {} s",
            g("cpu_pct_of_one_core"),
            g("cpu_max_pct_of_one_core"),
            g("seconds")
        ),
        if g("gpu_seconds") > 0.0 {
            format!("DWM GPU 3D engine: {:.1}% on average ({:.1}% at most)", g("gpu_3d_pct"), g("gpu_3d_max_pct"))
        } else {
            "DWM GPU: this graphics adapter reports no GPU engine counters".to_string()
        },
    ]
}

/// The in-game targets of METRICS.md section 2 that two sides of an A/B can be held to, from the memory and dwm JSONs
/// of the DPC run: WinRust's side may not read the disk for hard faults more often or more, and DWM may not use more.
pub fn game_targets(mem: Option<(&str, &str)>, dwm: Option<(&str, &str)>) -> Vec<String> {
    let mut out = vec![];
    let (mut met, mut all) = (0, 0);
    let mut row = |name: &str, x: f64, y: f64| {
        let ok = y <= x;
        all += 1;
        met += ok as usize;
        out.push(format!("{name:<26}{x:>10.1} -> {y:<10.1} target not higher: {}", if ok { "met" } else { "not met" }));
    };
    let pick = |pair: Option<(&str, &str)>, k: &str| {
        let get = |t: &str| json_numbers(t).into_iter().find(|(n, _)| n == k).map(|x| x.1);
        pair.and_then(|(a, b)| Some((get(a)?, get(b)?)))
    };
    for k in ["seconds_with_hard_faults", "pages_input_mb"] {
        if let Some((x, y)) = pick(mem, k) {
            row(k, x, y);
        }
    }
    if let Some((x, y)) = pick(dwm, "cpu_pct_of_one_core") {
        row("dwm_cpu_pct_of_one_core", x, y);
    }
    // only where both graphics adapters report GPU engine counters
    if pick(dwm, "gpu_seconds").is_some_and(|(x, y)| x > 0.0 && y > 0.0)
        && let Some((x, y)) = pick(dwm, "gpu_3d_pct")
    {
        row("dwm_gpu_3d_pct", x, y);
    }
    out.push(if all == 0 {
        "no in-game memory or dwm files on both sides: nothing to hold to the targets".to_string()
    } else {
        format!(
            "{met} of {all} in-game targets met (METRICS.md section 2); one run per side is a hint, repeat it before calling it a result"
        )
    });
    out
}

/// M5: programs that are part of Windows itself and stay, with why. Replacing them would mean leaving NT, its
/// security or the anti-cheat prerequisites behind.
pub const STAYS: &[(&str, &str)] = &[
    ("System", "kernel"),
    ("Registry", "kernel"),
    ("Memory Compression", "kernel"),
    ("Secure System", "VBS, needed by Vanguard"),
    ("LsaIso.exe", "VBS"),
    ("smss.exe", "boot"),
    ("csrss.exe", "Win32 subsystem"),
    ("wininit.exe", "boot"),
    ("winlogon.exe", "sign-in"),
    ("services.exe", "service control manager"),
    ("lsass.exe", "security"),
    ("MsMpEng.exe", "security"),
    ("dwm.exe", "desktop composition and DirectX presentation"),
    ("audiodg.exe", "audio"),
    ("fontdrvhost.exe", "fonts"),
    ("vgc.exe", "Vanguard"),
    ("sihost.exe", "shell infrastructure, runs with any shell"),
    ("ctfmon.exe", "text input and IME"),
    ("RuntimeBroker.exe", "permissions for Store apps"),
    ("taskhostw.exe", "hosts scheduled tasks; trimmed by task (rs-tune)"),
    ("WmiPrvSE.exe", "WMI, which drivers, games and anti-cheat query"),
    ("SecurityHealthService.exe", "Windows Security"),
    ("SecurityHealthSystray.exe", "Windows Security's notification icon"),
    ("smartscreen.exe", "Microsoft Defender SmartScreen"),
    ("MoUsoCoreWorker.exe", "Windows Update, which brings security fixes"),
    ("NVDisplay.Container.exe", "installed with the NVIDIA display driver"),
    // alpha.138: the rest of what a Windows 11 desktop runs at idle that is security, anti-cheat or the driver model
    ("WUDFHost.exe", "user-mode drivers (touch, sensors, some USB devices)"),
    ("MpDefenderCoreService.exe", "Microsoft Defender core service (MDCoreSvc, kept on purpose)"),
    ("NisSrv.exe", "Microsoft Defender network inspection"),
    ("SgrmBroker.exe", "System Guard runtime monitor (Microsoft: Don't disable)"),
    ("vgtray.exe", "Vanguard's notification icon"),
    ("unsecapp.exe", "WMI callbacks to programs that asked for them"),
    ("LockApp.exe", "lock screen; suspended after sign-in"),
    // alpha.179: seen on the CI VM's idle list
    ("WMIADAP.exe", "WMI's performance-counter adapter: runs for a moment after counters change, then exits"),
];

/// alpha.130: programs that only host something else; what runs inside decides, so the class is that of their parent
/// or command line, not of the host.
pub const HOSTS: &[(&str, &str)] = &[
    ("dllhost.exe", "COM surrogate"),
    ("conhost.exe", "console window of a command-line program"),
    ("backgroundTaskHost.exe", "a Store app's background task"),
    ("msedgewebview2.exe", "web view inside another app (Widgets, Teams, launchers); goes when that app goes"),
    ("ApplicationFrameHost.exe", "window frames of open Store apps (Settings, Calculator); goes when they close"),
];

/// alpha.120: programs that are not part of NT but already have a way to go that WinRust offers, so they need no
/// replacement: the documented policy rs-tune sets, the service group, or the startup switch.
pub const M5_HANDLED: &[(&str, &str)] = &[
    ("msedge.exe", "policy: rs-tune recommended stops Edge preloading and running after it is closed"),
    ("spoolsv.exe", "service group: printing (rs-vhd group off printing)"),
    ("OneDrive.exe", "sign-in program: its switch in Task Manager's startup apps (rs-bench startup lists it)"),
    ("Teams.exe", "sign-in program: its switch in Task Manager's startup apps; --trim removes the preinstalled Teams"),
    ("ms-teams.exe", "sign-in program: its switch in Task Manager's startup apps; --trim removes the preinstalled Teams"),
    (
        "PhoneExperienceHost.exe",
        "Store app in the background (Phone Link): Settings, Apps, Installed apps, its Advanced options, Background app permissions: Never",
    ),
    ("GameBar.exe", "Xbox Game Bar: runs when opened with Win+G; rs-replay records and takes screenshots without it"),
    // alpha.204
    ("GameBarFTServer.exe", "part of Xbox Game Bar, runs while it is open; rs-replay records and takes screenshots without it"),
    ("SystemSettings.exe", "Windows Settings: runs while it is open; WinRust installs rust-settings (rs-env install)"),
    ("SearchProtocolHost.exe", "Windows Search indexer worker: rs-tune turns the WSearch service off"),
    ("SearchFilterHost.exe", "Windows Search indexer worker: rs-tune turns the WSearch service off"),
];

/// alpha.129: programs that are not Windows and not on a game PC unless something else put them there; on the CI VM
/// they are the job itself. They are left out of "candidates left" so that list is only about Windows.
pub const NOT_WINDOWS: &[(&str, &str)] = &[
    ("Runner.Worker.exe", "GitHub Actions runner (CI only)"),
    ("Runner.Listener.exe", "GitHub Actions runner (CI only)"),
    ("WaAppAgent.exe", "Azure VM agent (cloud VMs only)"),
    ("WindowsAzureGuestAgent.exe", "Azure VM agent (cloud VMs only)"),
    ("vctip.exe", "Visual Studio telemetry, installed with Visual Studio"),
    ("pwsh.exe", "PowerShell 7, started by the user (on CI: the job)"),
    ("WindowsTerminal.exe", "a terminal the user opened (on CI: the job)"),
    ("dockerd.exe", "Docker, installed on the CI image"),
    ("provjobd.exe", "GitHub's runner provisioning (CI only)"),
    ("rs-session.exe", "WinRust Game's own session watcher (rs-session auto)"),
    ("rs-replay.exe", "WinRust Game's own replay recorder"),
    ("rs-bench.exe", "WinRust Game's own measuring tool, the one taking this snapshot"),
    // alpha.204: what graphics and audio vendors install beside their drivers on a game PC. Not Windows, so not
    // WinRust's to replace; the vendors' own recorders run beside rs-replay, which is the user's choice to keep or not
    (
        "nvcontainer.exe",
        "NVIDIA app or GeForce Experience; its overlay and instant replay record like rs-replay (turn instant replay off there if rs-replay records)",
    ),
    ("NVIDIA Overlay.exe", "NVIDIA app's in-game overlay; its instant replay records like rs-replay"),
    ("AMDRSServ.exe", "AMD Software; its instant replay (ReLive) records like rs-replay (turn it off there if rs-replay records)"),
    ("RadeonSoftware.exe", "AMD Software's window and tray icon"),
    ("AMDRSSrcExt.exe", "AMD Software's recording helper"),
    ("RtkAudUService64.exe", "Realtek audio driver's helper (installed with the driver)"),
];

/// The objects of a one-object-per-line array in our own JSON (`"key": [` ... `  ]`): each object's name and numbers.
fn entries(json: &str, key: &str) -> Vec<(String, Vec<(String, f64)>)> {
    let Some(rest) = json.split_once(&format!("\"{key}\": [")).map(|r| r.1) else { return vec![] };
    let body = rest.split("\n  ]").next().unwrap_or("");
    body.lines()
        .filter_map(|l| {
            let name = l.split_once("\"name\": \"")?.1;
            let name = name[..name.find('"')?].to_string();
            let nums = l
                .split(", \"")
                .skip(1)
                .filter_map(|kv| {
                    let (k, v) = kv.split_once("\": ")?;
                    Some((k.to_string(), v.trim_end_matches(['}', ',', ' ']).parse().ok()?))
                })
                .collect();
            Some((name, nums))
        })
        .collect()
}

/// What a program is for M5: stays (with why), shell (WinRust's shell takes its place), a service host (trimmed by
/// service, M3), or a candidate to measure and maybe replace.
pub fn m5_class(name: &str) -> String {
    match STAYS.iter().find(|s| s.0.eq_ignore_ascii_case(name)) {
        Some((_, why)) => format!("stays: {why}"),
        None if is_shell(name) => "shell: WinRust's shell takes its place".into(),
        None if name.eq_ignore_ascii_case("svchost.exe") => "service host: trimmed by service (rs-vhd group)".into(),
        None if HOSTS.iter().any(|h| h.0.eq_ignore_ascii_case(name)) => {
            format!("host: {}; look at what runs inside", HOSTS.iter().find(|h| h.0.eq_ignore_ascii_case(name)).unwrap().1)
        }
        None => match M5_HANDLED.iter().find(|h| h.0.eq_ignore_ascii_case(name)) {
            Some((_, how)) => (*how).into(),
            // alpha.181: the runner's provisioning program is named with a number after ".exe" (provjobd.exe1442077152)
            None => match NOT_WINDOWS.iter().find(|h| {
                h.0.eq_ignore_ascii_case(name)
                    || name.get(..h.0.len()).is_some_and(|p| p.eq_ignore_ascii_case(h.0))
                        && name[h.0.len()..].bytes().all(|b| b.is_ascii_digit())
            }) {
                Some((_, what)) => format!("not Windows: {what}"),
                None => "candidate".into(),
            },
        },
    }
}

/// M5's first step from an idle.json: programs by memory (all instances together) and by CPU while idle, each with
/// its class, so only what is big, busy and not part of NT is looked at for a Rust replacement.
pub fn rank(idle: &str) -> Vec<String> {
    let mut mem: Vec<(String, f64, usize)> = vec![];
    for (n, v) in entries(idle, "top_working_set") {
        let ws = v.iter().find(|x| x.0 == "ws_mb").map_or(0.0, |x| x.1);
        match mem.iter_mut().find(|m| m.0.eq_ignore_ascii_case(&n)) {
            Some(m) => (m.1, m.2) = (m.1 + ws, m.2 + 1),
            None => mem.push((n, ws, 1)),
        }
    }
    mem.sort_by(|a, b| b.1.total_cmp(&a.1));
    let secs = json_numbers(idle).into_iter().find(|n| n.0 == "seconds").map_or(0.0, |n| n.1);
    let mut out = vec!["by memory (working set of the 15 largest processes, same program added up):".to_string()];
    out.extend(
        mem.iter()
            .map(|(n, ws, c)| format!("  {n:<28} {ws:>7.1} MB{}  {}", if *c > 1 { format!(" ({c})") } else { String::new() }, m5_class(n))),
    );
    out.push(format!("by CPU while idle ({secs} s):"));
    let cpu = entries(idle, "top_cpu");
    if cpu.is_empty() {
        out.push("  (no top_cpu in this file: made before alpha.114)".into());
    }
    for (n, v) in cpu {
        let g = |k: &str| v.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
        out.push(format!("  {n:<28} {:>7.0} ms ({} running)  {}", g("cpu_ms"), g("instances"), m5_class(&n)));
    }
    let mut left: Vec<String> = vec![];
    for n in mem.iter().map(|m| m.0.clone()).chain(entries(idle, "top_cpu").into_iter().map(|e| e.0)) {
        if m5_class(&n) == "candidate" && !left.iter().any(|l| l.eq_ignore_ascii_case(&n)) {
            left.push(n);
        }
    }
    out.push(if left.is_empty() {
        "candidates left: none".into()
    } else {
        format!("candidates left ({}): {}", left.len(), left.join(", "))
    });
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn present_events() {
        use super::*;
        // pid 7 every 10 ms (one 40 ms hitch), pid 9 twice; QPC at 10 MHz
        let mut p: Vec<(u32, i64)> = (0..20).map(|i| (7, i * 100_000)).collect();
        p.push((7, 19 * 100_000 + 400_000));
        p.extend([(9, 5), (9, 10)]);
        let (pid, ms) = present_intervals(&p, 10_000_000, &[]).unwrap();
        assert_eq!((pid, ms.len()), (7, 20));
        assert!((ms[0] - 10.0).abs() < 1e-9 && (ms[19] - 40.0).abs() < 1e-9);
        assert_eq!(present_intervals(&p, 10_000_000, &[9]).unwrap().1, [0.0005]);
        assert!(present_intervals(&p, 10_000_000, &[3]).is_none());
    }

    #[test]
    fn services() {
        assert_eq!(
            service_file(Some(r"C:\Windows\system32\svchost.exe -k netsvcs -p"), Some(r"C:\Windows\System32\wuaueng.dll")),
            r"C:\Windows\System32\wuaueng.dll"
        );
        assert_eq!(service_file(Some(r#""C:\Program Files\Riot Vanguard\vgc.exe""#), None), r"C:\Program Files\Riot Vanguard\vgc.exe");
        assert_eq!(service_file(Some(r"C:\Windows\System32\spoolsv.exe"), Some("")), r"C:\Windows\System32\spoolsv.exe");
        assert_eq!(service_file(Some(r"C:\Windows\system32\lsass.exe /x"), None), r"C:\Windows\system32\lsass.exe");
        assert_eq!(service_file(None, None), "");
        let s = |name: &str, start, running, company: &str| Driver {
            name: name.into(),
            start,
            running,
            file: String::new(),
            company: company.into(),
        };
        let r = service_report(
            &[
                s("Spooler", 2, true, "Microsoft Corporation"),
                s("vgc", 3, true, "Riot Games, Inc."),
                s("Fax", 3, false, "Microsoft Corporation"),
            ],
            "t",
        );
        assert!(r.contains("\"kind\": \"services\"") && r.contains("\"services\": [") && r.contains("\"running_not_microsoft\": 1"), "{r}");
        assert!(r.find("vgc").unwrap() < r.find("Spooler").unwrap() && !r.contains("Fax"), "{r}");
    }

    #[test]
    fn drivers() {
        use super::{Driver, driver_file, driver_report, json_numbers};
        let r = r"C:\Windows";
        assert_eq!(driver_file(None, "acpi", r), r"C:\Windows\System32\drivers\acpi.sys");
        assert_eq!(driver_file(Some(r"\SystemRoot\System32\drivers\nvlddmkm.sys"), "x", r), r"C:\Windows\System32\drivers\nvlddmkm.sys");
        assert_eq!(driver_file(Some(r"System32\drivers\vgk.sys"), "x", r), r"C:\Windows\System32\drivers\vgk.sys");
        assert_eq!(driver_file(Some(r"\??\C:\Program Files\x\y.sys"), "x", r), r"C:\Program Files\x\y.sys");
        let d = |name: &str, start, running, company: &str| Driver {
            name: name.into(),
            start,
            running,
            file: String::new(),
            company: company.into(),
        };
        let all = [
            d("acpi", 0, true, "Microsoft Corporation"),
            d("vgk", 1, true, "Riot Games, Inc."),
            d("nvlddmkm", 3, true, "NVIDIA Corporation"),
            d("idle", 3, false, "Microsoft Corporation"),
            d("oldrgb", 2, false, "Some RGB Co"),
        ];
        let j = driver_report(&all, "t");
        let n: std::collections::HashMap<String, f64> = json_numbers(&j).into_iter().collect();
        assert_eq!((n["listed"], n["running"], n["start_with_windows"], n["running_not_microsoft"]), (4.0, 3.0, 3.0, 2.0));
        let order: Vec<usize> = ["\"vgk\"", "\"nvlddmkm\"", "\"oldrgb\"", "\"acpi\""].iter().map(|k| j.find(k).unwrap()).collect();
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{j}");
        assert!(!j.contains("\"idle\""));
    }

    use super::*;

    #[test]
    fn boot_events() {
        let xml = "<Event xmlns='x'><System><EventID>100</EventID></System><EventData><Data Name='BootTime'>41234</Data><Data Name='MainPathBootTime'>12000</Data></EventData></Event><Event xmlns='x'><System><EventID Qualifiers='0'>102</EventID></System><EventData><Data Name=\"FriendlyName\">Acme &amp; Co driver</Data><Data Name='TotalTime'>900</Data><Data Name='DegradationTime'>650</Data></EventData></Event>";
        let ev = parse_events(xml);
        assert_eq!(ev.len(), 2);
        assert_eq!((ev[0].id, ev[0].num("BootTime"), ev[0].num("MainPathBootTime")), (100, 41234, 12000));
        assert_eq!((ev[1].id, ev[1].get("FriendlyName"), ev[1].num("DegradationTime")), (102, Some("Acme & Co driver"), 650));
        assert!(parse_events("no events").is_empty());
        let r = boot_report(xml, "ok", "t");
        assert!(r.contains("\"boot_ms\": 41234") && r.contains("\"main_path_ms\": 12000") && r.contains("\"delay_ms\": 650"));
        assert!(boot_report("", "absent", "t").contains("\"log\": \"absent\",\n  \"boot_events\": 0"));
    }

    #[test]
    fn stats_on_known_frames() {
        // 990 frames of 10 ms, 10 of 40 ms
        let mut f = vec![10.0; 990];
        f.extend([40.0; 10]);
        let s = frame_stats(&f).unwrap();
        assert_eq!(s.frames, 1000);
        assert!((s.avg_fps - 1000.0 / 10.3).abs() < 1e-9);
        assert!((s.low1_fps - 25.0).abs() < 1e-9);
        assert!((s.low01_fps - 25.0).abs() < 1e-9);
        assert_eq!((s.p50_ms, s.p99_ms), (10.0, 10.0));
        assert_eq!(s.stutters, 10);
        assert!(frame_stats(&[16.0; 5]).is_none());
    }

    #[test]
    fn presentmon_columns() {
        let v1 = "Application,ProcessID,MsBetweenPresents\nVALORANT-Win64-Shipping.exe,1,4.5\ndwm.exe,2,16.6\nvalorant-win64-shipping.exe,1,5.5\n";
        assert_eq!(presentmon_frames(v1, Some("VALORANT-Win64-Shipping.exe")).unwrap(), [4.5, 5.5]);
        assert_eq!(presentmon_frames(v1, None).unwrap().len(), 3);
        let v2 = "Application,ProcessID,PresentMode,FrameTime,DisplayLatency\ncs2.exe,7,Hardware: Independent Flip,3.9,NA\n";
        assert_eq!(presentmon_frames(v2, None).unwrap(), [3.9]);
        assert!(presentmon_frames("a,b\n1,2\n", None).is_err());
        assert_eq!(presentmon_modes(v1, None), Present { modes: vec![], composed: None, display: None, input: None });
        let v3 = "Application,PresentMode,MsBetweenPresents,MsUntilDisplayed\ng.exe,Hardware: Independent Flip,4,6\ng.exe,Hardware: Independent Flip,4,8\ng.exe,Composed: Flip,4,NA\ng.exe,Hardware: Independent Flip,4,7\nx.exe,Composed: Flip,4,30\n";
        let Present { modes, composed, display: lat, input } = presentmon_modes(v3, Some("g.exe"));
        assert_eq!(modes, [("Hardware: Independent Flip".to_string(), 75.0), ("Composed: Flip".to_string(), 25.0)]);
        assert_eq!((composed, lat, input), (Some(25.0), Some(7.0), None));
        let v4 = "Application,FrameTime,AllInputToPhotonLatency\ng.exe,4,NA\ng.exe,4,20\ng.exe,4,30\n";
        assert_eq!(presentmon_modes(v4, None).input, Some(25.0));
    }

    #[test]
    fn snapshot_diff() {
        let a = "{\n  \"processes\": 200,\n  \"label\": \"x\",\n  \"top\": [\n    {\"name\": \"a\", \"ws_mb\": 5}\n  ]\n}";
        let b = "{\n  \"processes\": 150,\n  \"threads\": 3\n}";
        assert_eq!(diff(a, b), [("processes".to_owned(), 200.0, 150.0, -25.0)]);
        assert_eq!(js("a\"b\\c"), r#""a\"b\\c""#);
    }

    #[test]
    fn replay_target_lines() {
        let j = |fps: f64, low: f64| format!("{{\n  \"avg_fps\": {fps},\n  \"low1_fps\": {low}\n}}");
        let r = replay_targets(&[j(200.0, 100.0), j(200.0, 100.0)], &[j(196.0, 90.0), j(196.0, 94.0)]);
        assert_eq!(r[0], "recording costs 2.0% of the average FPS (200.0 -> 196.0); target <= 3%: met");
        assert_eq!(r[1], "recording costs 8.0% of the 1% Low (100.0 -> 92.0); target <= 5%: not met");
        assert!(replay_targets(&[j(1.0, 1.0)], &["{}".into()]).is_empty());
    }

    #[test]
    fn ab_runs() {
        let j = |fps: f64, low: f64| format!("{{\n  \"fps_avg\": {fps},\n  \"low_1pct_fps\": {low}\n}}");
        let a = vec![j(200.0, 120.0), j(204.0, 110.0), j(202.0, 130.0)];
        let b = vec![j(210.0, 125.0), j(212.0, 118.0), j(211.0, 122.0)];
        let r = super::ab(&a, &b);
        assert_eq!(r.len(), 3);
        assert!(r[0].ends_with("(3 vs 3 runs)"));
        assert!(
            r[1].starts_with("fps_avg") && r[1].contains("202.00") && r[1].contains("211.00") && r[1].ends_with("bigger than the spread"),
            "{}",
            r[1]
        );
        assert!(r[2].starts_with("low_1pct_fps") && r[2].ends_with("within the spread"), "{}", r[2]);
    }

    #[test]
    fn not_from_microsoft() {
        let ds = [
            Driver {
                name: "nvlddmkm".into(),
                start: 3,
                running: true,
                company: "NVIDIA Corporation".into(),
                file: "C:\\x\\nvlddmkm.sys".into(),
            },
            Driver { name: "disk".into(), start: 0, running: true, company: "Microsoft Corporation".into(), file: "disk.sys".into() },
            Driver { name: "vgk".into(), start: 1, running: false, company: "Riot Games, Inc.".into(), file: "vgk.sys".into() },
            Driver { name: "odd\"one".into(), start: 2, running: true, company: String::new(), file: "odd.sys".into() },
        ];
        let v = not_microsoft("drivers", &driver_report(&ds, "t"));
        assert_eq!(v[0], "drivers running, not from Microsoft: 2");
        assert_eq!(v[1], "  nvlddmkm  (NVIDIA Corporation)  C:\\x\\nvlddmkm.sys");
        assert_eq!(v[2], "  odd\"one  (no maker given)  odd.sys");
        assert_eq!(not_microsoft("services", "{}"), vec!["services running, not from Microsoft: 0"]);
        let st = [
            Startup { place: "HKCU Run".into(), name: "Steam".into(), file: "s.exe".into(), company: "Valve".into(), on: true },
            Startup { place: "HKCU Run".into(), name: "Off".into(), file: "o.exe".into(), company: "X".into(), on: false },
            Startup {
                place: "HKLM Run".into(),
                name: "Sec".into(),
                file: "m.exe".into(),
                company: "Microsoft Corporation".into(),
                on: true,
            },
        ];
        assert_eq!(
            not_microsoft("startup", &startup_report(&st, "t")),
            vec!["startup on, not from Microsoft: 1", "  Steam  (Valve)  s.exe"]
        );
    }

    #[test]
    fn ab_power_plans() {
        let f = |p: &str| format!("{{\n  \"kind\": \"frames\",\n  \"power_plan\": \"{p}\",\n  \"avg_fps\": 100.0\n}}");
        let x = ab(&[f("Balanced")], &[f("High performance")]);
        assert_eq!(
            x[0],
            "power plans differ across the runs (A: Balanced; B: High performance): not comparable, record all runs on the same plan"
        );
        assert!(ab(&[f("Balanced")], &[f("Balanced")])[0].starts_with("metric"));
        assert!(ab(&["{\"avg_fps\": 1.0}".to_string()], &[f("Balanced")])[0].starts_with("metric"));
    }

    #[test]
    fn power_plans() {
        let j = |p: &str| format!("{{\n  \"timer_ms\": 15.625,\n  \"power_plan\": \"{p}\",\n  \"uptime_s\": 9\n}}");
        assert_eq!(power_diff(&j("Balanced"), &j("Balanced")).unwrap(), "power plan: Balanced on both");
        assert_eq!(power_diff(&j("Balanced"), &j("High performance")).unwrap(), "power plan: Balanced -> High performance");
        assert_eq!(power_diff("{}", &j("Balanced")), None);
        let t = targets(&j("Balanced"), &j("High performance"), None);
        assert!(t[0].starts_with("power plan: Balanced -> High performance: the two snapshots ran on different power plans"), "{t:?}");
        assert!(!targets(&j("Balanced"), &j("Balanced"), None)[0].starts_with("power plan"));
    }

    #[test]
    fn idle_targets() {
        let a = "{\n  \"processes\": 200,\n  \"threads\": 3000,\n  \"handles\": 90000,\n  \"cpu_busy_pct\": 1.2,\n  \"dpc_pct\": 0.1,\n  \"isr_pct\": 0.1\n}";
        let b = "{\n  \"processes\": 110,\n  \"threads\": 2500,\n  \"handles\": 60000,\n  \"cpu_busy_pct\": 0.4,\n  \"dpc_pct\": 0.3,\n  \"isr_pct\": 0\n}";
        let v = targets(a, b, Some(("{\n  \"boot_ms\": 30000\n}", "{\n  \"boot_ms\": 0\n}")));
        assert!(v[0].starts_with("processes") && v[0].contains("(55%)") && v[0].ends_with("target <= 60%: met"), "{}", v[0]);
        assert!(v[1].starts_with("threads") && v[1].ends_with("not met"));
        assert!(v[3].starts_with("cpu_busy_pct") && v[3].ends_with(": met"));
        assert!(v[4].starts_with("dpc+isr_pct") && v[4].ends_with("not met"));
        assert!(v[5].starts_with("3 of 5 idle targets met"), "{}", v[5]);
    }

    #[test]
    fn running_lists() {
        let d = |v: &[(&str, bool)]| -> Vec<Driver> {
            v.iter().map(|(n, r)| Driver { name: n.to_string(), start: 3, running: *r, company: "x".into(), file: "f".into() }).collect()
        };
        let a = service_report(&d(&[("Spooler", true), ("WSearch", true), ("Fax", false), ("Ab\"c", true)]), "t");
        let b = service_report(&d(&[("spooler", true), ("WSearch", false), ("Vgc", true)]), "t");
        assert_eq!(super::running_names(&a), ["Ab\"c", "Spooler", "WSearch"]);
        assert_eq!(super::list_diff(&a, &b), ["running only before (2): Ab\"c, WSearch", "running only after (1): Vgc"]);
        assert_eq!(super::list_diff(&b, &b), ["running only before (0): none", "running only after (0): none"]);
    }

    #[test]
    fn startup() {
        let var = |n: &str| (n == "ProgramFiles").then(|| r"C:\Program Files".to_owned());
        assert_eq!(super::expand(r"%ProgramFiles%\a.exe -x 50%", var), r"C:\Program Files\a.exe -x 50%");
        assert_eq!(super::expand("%NOPE%\\b.exe", var), "%NOPE%\\b.exe");
        let s = |place: &str, name: &str, company: &str| super::Startup {
            place: place.into(),
            name: name.into(),
            file: format!(r"C:\{name}.exe"),
            company: company.into(),
            on: true,
        };
        let j = super::startup_report(&[s("HKCU Run", "OneDrive", "Microsoft Corporation"), s("HKLM Run", "RGB", "Maker Inc.")], "1");
        assert!(j.contains("\"listed\": 2,\n  \"on\": 2,\n  \"on_not_microsoft\": 1,"), "{j}");
        assert!(j.find("RGB").unwrap() < j.find("OneDrive").unwrap(), "{j}");
        assert!(super::startup_report(&[], "1").ends_with("\"startup\": []\n}"));
        let k = super::startup_report(&[s("HKLM Run", "RGB", "Maker Inc."), s("HKCU Run", "Steam", "Valve")], "1");
        assert_eq!(
            super::startup_diff(&j, &k),
            [
                "starting at sign-in only before (1): OneDrive",
                "starting at sign-in only after (1): Steam",
                "switched on or off differently (0): none"
            ]
        );
        let mut off = s("HKLM Run", "RGB", "Maker Inc.");
        off.on = false;
        let m = super::startup_report(&[off, s("HKCU Run", "Steam", "Valve")], "1");
        assert_eq!(super::startup_diff(&k, &m)[2], "switched on or off differently (1): RGB (on before, off after)");
    }

    #[test]
    fn shell_names() {
        assert!(is_shell("Explorer.EXE"));
        assert!(is_shell("topbar.exe"));
        assert!(!is_shell("sihost.exe"));
    }
    #[test]
    fn sched_policies() {
        let j = |l: i32, s: i32| {
            format!("{{\n  \"power_plan\": \"Balanced\",\n  \"sched_policy\": {l},\n  \"short_sched_policy\": {s},\n  \"uptime_s\": 9\n}}")
        };
        assert_eq!(sched_diff(&j(5, 5), &j(5, 5)), None);
        assert_eq!(
            sched_diff(&j(5, 5), &j(2, 5)).unwrap(),
            "thread scheduling on P- and E-cores differs: long-running threads automatic -> prefer performant processors; the two sides are not comparable for frame times"
        );
        assert_eq!(sched_name(-1.0), "not set");
        assert!(targets(&j(5, 5), &j(5, 4), None)[0].contains("short threads automatic -> prefer efficient processors"));
        // files from before alpha.119 have no such numbers: nothing said
        assert_eq!(sched_diff("{\n  \"cpus\": 4\n}", &j(1, 1)), None);
    }

    #[test]
    fn in_game_targets() {
        let m =
            |s: usize, mb: f64| memory_report(&vec![MemSample { page_reads: 1.0, pages_input: mb * 256.0, ..Default::default() }; s], "t");
        let d = |c: f64, g: Option<f64>| dwm_report(&[DwmSample { cpu_pct: c, gpu_3d_pct: g }], "t");
        let (ma, mb, da, db) = (m(4, 1.0), m(2, 1.0), d(2.0, Some(3.0)), d(2.5, Some(1.0)));
        let l = game_targets(Some((&ma, &mb)), Some((&da, &db)));
        assert!(l[0].starts_with("seconds_with_hard_faults") && l[0].ends_with(": met"), "{l:?}");
        assert!(l[1].starts_with("pages_input_mb") && l[1].ends_with(": met"));
        assert!(l[2].starts_with("dwm_cpu_pct_of_one_core") && l[2].ends_with("not met"));
        assert!(l[3].starts_with("dwm_gpu_3d_pct") && l[3].ends_with(": met"));
        assert_eq!(
            l[4],
            "3 of 4 in-game targets met (METRICS.md section 2); one run per side is a hint, repeat it before calling it a result"
        );
        // a side whose adapter reports no GPU counters: that row is left out
        let l = game_targets(None, Some((&da, &d(1.0, None))));
        assert_eq!(l.len(), 2);
        assert!(game_targets(None, None)[0].starts_with("no in-game"));
    }

    #[test]
    fn dwm_numbers() {
        let s = [
            DwmSample { cpu_pct: 2.0, gpu_3d_pct: Some(1.0) },
            DwmSample { cpu_pct: 4.0, gpu_3d_pct: Some(5.0) },
            DwmSample { cpu_pct: 0.0, gpu_3d_pct: None },
        ];
        let j = dwm_report(&s, "t");
        assert!(j.contains("\"cpu_pct_of_one_core\": 2.0") && j.contains("\"cpu_max_pct_of_one_core\": 4.0"));
        assert!(j.contains("\"gpu_seconds\": 2") && j.contains("\"gpu_3d_pct\": 3.0") && j.contains("\"gpu_3d_max_pct\": 5.0"));
        let l = dwm_summary(&j);
        assert_eq!(l[0], "DWM CPU: 2.0% of one core on average (4.0% at most) over 3 s");
        assert_eq!(l[1], "DWM GPU 3D engine: 3.0% on average (5.0% at most)");
        let none = dwm_report(&[DwmSample { cpu_pct: 1.0, gpu_3d_pct: None }], "t");
        assert!(dwm_summary(&none)[1].contains("no GPU engine counters"));
    }

    #[test]
    fn m5_rank() {
        use super::*;
        let j = "{\n  \"kind\": \"idle\",\n  \"seconds\": 60,\n  \"top_working_set\": [\n    {\"name\": \"explorer.exe\", \"ws_mb\": 120.5},\n    {\"name\": \"svchost.exe\", \"ws_mb\": 30.0},\n    {\"name\": \"svchost.exe\", \"ws_mb\": 20.0},\n    {\"name\": \"VendorTool.exe\", \"ws_mb\": 80.0}\n  ],\n  \"top_cpu\": [\n    {\"name\": \"MsMpEng.exe\", \"cpu_ms\": 310, \"instances\": 1}\n  ],\n  \"services\": []\n}";
        let r = rank(j);
        assert!(r[1].starts_with("  explorer.exe") && r[1].ends_with("shell: WinRust's shell takes its place"), "{}", r[1]);
        assert!(r[2].contains("VendorTool.exe") && r[2].ends_with("candidate"));
        assert_eq!(m5_class("MSEDGE.exe"), "policy: rs-tune recommended stops Edge preloading and running after it is closed");
        assert!(m5_class("spoolsv.exe").starts_with("service group: printing"));
        assert!(m5_class("ctfmon.exe").starts_with("stays: text input"));
        assert!(r[3].contains("50.0 MB (2)") && r[3].contains("service host"), "{}", r[3]);
        assert_eq!(r[4], "by CPU while idle (60 s):");
        assert!(r[5].contains("310 ms (1 running)") && r[5].ends_with("stays: security"), "{}", r[5]);
        assert!(rank("{\n  \"seconds\": 5\n}")[2].contains("made before alpha.114"));
        assert_eq!(r[6], "candidates left (1): VendorTool.exe");
        assert_eq!(m5_class("runner.worker.exe"), "not Windows: GitHub Actions runner (CI only)");
        assert!(m5_class("smartscreen.exe").starts_with("stays: "));
        assert!(m5_class("WMIADAP.exe").starts_with("stays: "));
        assert!(m5_class("provjobd.exe1442077152").starts_with("not Windows: "));
        assert_eq!(m5_class("pwsh.exeX"), "candidate");
        assert!(is_shell("ShellHost.exe"));
        assert!(m5_class("rs-bench.exe").starts_with("not Windows: "));
        assert!(m5_class("msedgewebview2.exe").starts_with("host: web view"));
        assert!(m5_class("PhoneExperienceHost.exe").starts_with("Store app in the background"));
        assert!(m5_class("nvcontainer.exe").starts_with("not Windows: NVIDIA app"));
        let a = "{\n  \"top_working_set\": [\n    {\"name\": \"explorer.exe\", \"ws_mb\": 150.0},\n    {\"name\": \"svchost.exe\", \"ws_mb\": 30.0},\n    {\"name\": \"svchost.exe\", \"ws_mb\": 20.0}\n  ]\n}";
        let b = "{\n  \"top_working_set\": [\n    {\"name\": \"topbar.exe\", \"ws_mb\": 20.0},\n    {\"name\": \"svchost.exe\", \"ws_mb\": 49.5}\n  ]\n}";
        let d = mem_diff(a, b);
        assert_eq!(d[1], "  explorer.exe: 150.0 MB -> not in the 15 largest (-150.0 MB)", "{d:?}");
        assert_eq!(d[2], "  topbar.exe: not in the 15 largest -> 20.0 MB (+20.0 MB)", "{d:?}");
        assert_eq!(d.len(), 3, "{d:?}");
        assert!(m5_class("rtkaudUService64.exe").starts_with("not Windows: Realtek"));
        assert!(m5_class("vgtray.exe").starts_with("stays: Vanguard"));
        assert!(m5_class("ApplicationFrameHost.exe").starts_with("host: "));
        assert!(m5_class("SearchProtocolHost.exe").contains("WSearch"));
        assert_eq!(rank("{\n  \"seconds\": 5\n}").last().unwrap(), "candidates left: none");
    }

    #[test]
    fn memory_report_numbers() {
        use super::*;
        let mb = 1024.0 * 1024.0;
        let m = |r: f64, avail: f64| MemSample {
            page_reads: r,
            pages_input: r * 4.0,
            pages_output: 0.0,
            available: avail * mb,
            standby: avail * mb / 2.0,
            modified: 10.0 * mb,
            committed: 8000.0 * mb,
        };
        let j = memory_report(&[m(0.0, 9000.0), m(2.0, 8000.0), m(10.0, 8500.0), m(0.5, 9000.0)], "t");
        let n: std::collections::HashMap<String, f64> = json_numbers(&j).into_iter().collect();
        assert_eq!(n["seconds"], 4.0);
        assert_eq!(n["seconds_with_hard_faults"], 3.0);
        assert_eq!(n["page_reads_max_per_s"], 10.0);
        assert_eq!(n["available_min_mb"], 8000.0);
        assert_eq!(n["standby_min_mb"], 4000.0);
        assert!((n["pages_input_mb"] - 50.0 * 4096.0 / mb).abs() < 0.06);
        let s = memory_summary(&j);
        assert!(s[0].starts_with("hard faults: disk read 3.1 times a second on average (10 at most), in 3 of 4 s"), "{}", s[0]);
        assert_eq!(s[1], "memory: at least 8000 MB available (4000 MB of it standby cache), committed at most 8000 MB");
        assert!(memory_report(&[], "t").contains("\"seconds\": 0"));
    }

    #[test]
    fn dpc_report_numbers() {
        let l = |isr, us, d: &str| Latency { isr, us, driver: d.into() };
        let mut v: Vec<Latency> = (0..1000).map(|i| l(false, 5.0 + (i % 10) as f64, "ndis.sys")).collect();
        v.push(l(false, 240.0, "nvlddmkm.sys"));
        v.push(l(true, 3.0, "storport.sys"));
        v.push(l(true, 30.0, "storport.sys"));
        let j = dpc_report(10.0, &v, 0, "t");
        let n: std::collections::HashMap<String, f64> = json_numbers(&j).into_iter().collect();
        assert_eq!(n["dpc_count"], 1001.0);
        assert_eq!(n["dpc_per_s"], 100.0);
        assert_eq!(n["dpc_max_us"], 240.0);
        assert_eq!(n["dpc_over_100us"], 1.0);
        assert_eq!(n["isr_count"], 2.0);
        assert_eq!(n["isr_over_25us"], 1.0);
        assert!(n["dpc_p99_us"] <= 14.0);
        assert!(j.contains("{\"driver\": \"nvlddmkm.sys\", \"kind\": \"dpc\", \"count\": 1, \"max_us\": 240.0, \"over_limit\": 1}"));
        assert!(j.contains("},\n    {"), "entries of worst need commas: {j}");
        let s = dpc_summary(&j);
        assert!(s[0].starts_with("DPC: 1001 in 10 s, longest 240.0 us"), "{s:?}");
        assert!(s[0].ends_with("1 over Microsoft's 100 us limit"), "{s:?}");
        assert!(s[2].contains("nvlddmkm.sys"), "{s:?}");
        assert!(s[3].starts_with("  nvlddmkm.sys: NVIDIA graphics driver"), "{s:?}");
        let e = dpc_report(5.0, &[], 3, "t");
        assert!(e.contains("\"worst\": []"));
        assert!(dpc_summary(&e).iter().any(|x| x.starts_with("3 events were lost")));
    }
}
