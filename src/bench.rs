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

/// Frame times (ms) from a PresentMon CSV: `MsBetweenPresents` (1.x) or `FrameTime` (2.x), optionally for one
/// application (exe name, case-insensitive).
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
pub const SHELL: [&str; 14] = [
    "explorer.exe",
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

#[cfg(test)]
mod tests {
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
    }

    #[test]
    fn snapshot_diff() {
        let a = "{\n  \"processes\": 200,\n  \"label\": \"x\",\n  \"top\": [\n    {\"name\": \"a\", \"ws_mb\": 5}\n  ]\n}";
        let b = "{\n  \"processes\": 150,\n  \"threads\": 3\n}";
        assert_eq!(diff(a, b), [("processes".to_owned(), 200.0, 150.0, -25.0)]);
        assert_eq!(js("a\"b\\c"), r#""a\"b\\c""#);
    }

    #[test]
    fn shell_names() {
        assert!(is_shell("Explorer.EXE"));
        assert!(is_shell("topbar.exe"));
        assert!(!is_shell("sihost.exe"));
    }
}
