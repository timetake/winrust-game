//! Desktop layout arithmetic for `rs-display`: changing the primary display's desktop size without touching any other
//! display's signal means only moving the other desktops so they still touch the primary one.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// `1280x960` → (1280, 960).
pub fn parse_size(s: &str) -> Option<(u32, u32)> {
    let (w, h) = s.to_ascii_lowercase().split_once('x').map(|(w, h)| (w.trim().parse().ok(), h.trim().parse().ok()))?;
    Some((w?, h?)).filter(|&(w, h): &(u32, u32)| (320..=16384).contains(&w) && (200..=16384).contains(&h))
}

/// "4:3", "16:9" … for a size, from the reduced ratio (16:10 is reported as 16:10, not 8:5).
pub fn aspect(w: u32, h: u32) -> String {
    let g = gcd(w, h);
    let (a, b) = (w / g, h / g);
    if (a, b) == (8, 5) { "16:10".into() } else { format!("{a}:{b}") }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Resize view `p` (the primary display, at 0,0) to `w`×`h`, moving the other views that sat right of or below it by the
/// size change so the desktops stay adjacent. Returns the indices of the views that moved (their signal is unchanged).
pub fn resize(views: &mut [View], p: usize, w: u32, h: u32) -> Vec<usize> {
    let old = views[p];
    let (dw, dh) = (old.w as i32 - w as i32, old.h as i32 - h as i32);
    views[p].w = w;
    views[p].h = h;
    let mut moved = vec![];
    for (i, v) in views.iter_mut().enumerate().filter(|(i, _)| *i != p) {
        let before = *v;
        if v.x >= old.x + old.w as i32 {
            v.x -= dw;
        }
        if v.y >= old.y + old.h as i32 {
            v.y -= dh;
        }
        if *v != before {
            moved.push(i);
        }
    }
    moved
}

/// One display as `rs-display watch` sees it: GDI name, desktop (size and place), the signal to the monitor
/// (size, refresh in mHz) and the scaling.
#[derive(Clone, Debug, PartialEq)]
pub struct Disp {
    pub name: String,
    pub desk: View,
    pub signal: (u32, u32, u64),
    pub scaling: &'static str,
}

/// What changed between two looks, one line per display. A changed signal means that monitor goes black for a moment
/// (the flicker); a changed desktop or scaling alone does not change the signal.
pub fn changes(a: &[Disp], b: &[Disp]) -> Vec<String> {
    let mut out = vec![];
    for d in b {
        let Some(o) = a.iter().find(|o| o.name == d.name) else {
            out.push(format!("{} added", d.name));
            continue;
        };
        let mut what = vec![];
        if o.signal != d.signal {
            what.push(format!("SIGNAL {} -> {}", hz(o.signal), hz(d.signal)));
        }
        if (o.desk.w, o.desk.h) != (d.desk.w, d.desk.h) {
            what.push(format!("desktop {}x{} -> {}x{}", o.desk.w, o.desk.h, d.desk.w, d.desk.h));
        }
        if (o.desk.x, o.desk.y) != (d.desk.x, d.desk.y) {
            what.push(format!("moved {},{} -> {},{}", o.desk.x, o.desk.y, d.desk.x, d.desk.y));
        }
        if o.scaling != d.scaling {
            what.push(format!("scaling {} -> {}", o.scaling, d.scaling));
        }
        if !what.is_empty() {
            out.push(format!("{}: {}", d.name, what.join(", ")));
        }
    }
    out.extend(a.iter().filter(|o| !b.iter().any(|d| d.name == o.name)).map(|o| format!("{} removed", o.name)));
    out
}

/// The verdict at the end of `rs-display watch`. `log` is the timeline in ms: `None` for a program coming to the front,
/// `Some(line)` for a line from [`changes`]. Says per display whether it ever went black (its signal changed), and how
/// long after each program switch the displays kept changing (a switch counts the changes up to the next switch, at most
/// 3 s later).
pub fn verdict(names: &[String], log: &[(u128, Option<String>)]) -> Vec<String> {
    let mut out: Vec<String> = names
        .iter()
        .map(|n| {
            let k =
                log.iter().filter(|(_, l)| l.as_deref().is_some_and(|l| l.starts_with(&format!("{n}:")) && l.contains("SIGNAL"))).count();
            if k == 0 { format!("{n}: never went black") } else { format!("{n}: went black {k} time(s) (signal changed)") }
        })
        .collect();
    let switches: Vec<u128> = log.iter().filter(|(_, l)| l.is_none()).map(|(t, _)| *t).collect();
    let settle: Vec<u128> = switches
        .iter()
        .enumerate()
        .filter_map(|(i, &s)| {
            let end = switches.get(i + 1).copied().unwrap_or(u128::MAX).min(s + 3000);
            log.iter().filter(|(t, l)| l.is_some() && *t >= s && *t < end).map(|(t, _)| t - s).max()
        })
        .collect();
    if !switches.is_empty() {
        out.push(match settle.iter().max() {
            Some(m) => format!(
                "{} of {} program switch(es) changed a display; the slowest settled {m} ms after the switch; target none (desktop already the game size): not met",
                settle.len(),
                switches.len()
            ),
            None => format!("none of {} program switch(es) changed a display; target none: met", switches.len()),
        });
    }
    out
}

/// ROADMAP 10 (alpha.254): each Alt+Tab against the moments the main screen showed a new picture (Desktop Duplication's
/// LastPresentTime, `rs-display watch --picture`): from letting go of Alt to the first new picture after another program
/// came to the front. METRICS section 0: at most 100 ms.
pub fn pictures(presses: &[u128], log: &[(u128, Option<String>)], pics: &[u128]) -> Vec<String> {
    if presses.is_empty() {
        return vec![];
    }
    let (mut got, mut out) = (vec![], vec![]);
    for (i, &p) in presses.iter().enumerate() {
        let end = presses.get(i + 1).copied().unwrap_or(u128::MAX).min(p + 3000);
        let front = log.iter().find(|(t, l)| l.is_none() && *t >= p && *t < end).map(|(t, _)| *t);
        let pic = front.and_then(|f| pics.iter().find(|&&t| t >= f && t < end)).map(|t| t - p);
        got.extend(pic);
        out.push(format!(
            "Alt+Tab {}: {}",
            i + 1,
            match (front, pic) {
                (None, _) => "no program came to the front, no picture timed".into(),
                (Some(_), None) => "no new picture on the main screen within 3 s".into(),
                (Some(_), Some(t)) => format!("picture back after {t} ms"),
            }
        ));
    }
    got.sort_unstable();
    out.push(match got.last() {
        None => "picture after Alt+Tab: none timed".into(),
        Some(&max) => format!(
            "picture after Alt+Tab: {} ms typical, {max} ms at most ({} of {}); target <= 100 ms: {}",
            got[got.len() / 2],
            got.len(),
            presses.len(),
            if max <= 100 && got.len() == presses.len() { "met" } else { "not met" }
        ),
    });
    out
}

/// alpha.70: each Alt+Tab (the moment Alt was let go after Tab, when Windows switches) against the timeline of
/// [`verdict`]: how long until another program came to the front, and until the displays stopped changing. Only switches
/// up to the next Alt+Tab and at most 3 s later count. METRICS section 3 has no target for these yet (needs his baseline).
pub fn alt_tabs(presses: &[u128], log: &[(u128, Option<String>)]) -> Vec<String> {
    if presses.is_empty() {
        return vec![];
    }
    let (mut fronts, mut settles, mut out) = (vec![], vec![], vec![]);
    for (i, &p) in presses.iter().enumerate() {
        let end = presses.get(i + 1).copied().unwrap_or(u128::MAX).min(p + 3000);
        let within = |t: u128| t >= p && t < end;
        let front = log.iter().find(|(t, l)| l.is_none() && within(*t)).map(|(t, _)| t - p);
        let settle = log.iter().filter(|(t, l)| l.is_some() && within(*t)).map(|(t, _)| t - p).max();
        fronts.extend(front);
        settles.extend(settle);
        out.push(format!(
            "Alt+Tab {}: {}; {}",
            i + 1,
            front.map_or("no program came to the front within 3 s".into(), |f| format!("program at the front after {f} ms")),
            settle.map_or("no display change".into(), |s| format!("displays settled after {s} ms"))
        ));
    }
    fronts.sort_unstable();
    let typical = |v: &[u128]| v[v.len() / 2];
    out.push(format!(
        "Alt+Tab: {} seen; {}; {} changed a display{}",
        presses.len(),
        if fronts.is_empty() {
            "none brought a program to the front".into()
        } else {
            format!("program at the front after {} ms typical, {} ms at most", typical(&fronts), fronts[fronts.len() - 1])
        },
        settles.len(),
        settles.iter().max().map_or(String::new(), |m| format!(", the slowest settled after {m} ms"))
    ));
    out
}

/// alpha.84: displays whose HDR state differs between two looks (`on` lists the names with HDR on), as "<name>: HDR on ->
/// off". `names` are the displays to report, in their order.
pub fn hdr_changes(names: &[String], was: &[String], now: &[String]) -> Vec<String> {
    let on = |l: &[String], n: &String| if l.contains(n) { "on" } else { "off" };
    names.iter().filter(|n| was.contains(n) != now.contains(n)).map(|n| format!("{n}: HDR {} -> {}", on(was, n), on(now, n))).collect()
}

/// alpha.159: the most recently written GameUserSettings.ini under `root` (four folders deep at most), as Valorant
/// keeps one per account under %LOCALAPPDATA%\VALORANT\Saved\Config\<account>\Windows.
pub fn newest_settings(root: &std::path::Path) -> Option<std::path::PathBuf> {
    fn walk(d: &std::path::Path, depth: u32, best: &mut Option<(std::time::SystemTime, std::path::PathBuf)>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && depth > 0 {
                walk(&p, depth - 1, best);
            } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("GameUserSettings.ini"))
                && let Ok(t) = e.metadata().and_then(|m| m.modified())
                && best.as_ref().is_none_or(|b| t > b.0)
            {
                *best = Some((t, p));
            }
        }
    }
    let mut best = None;
    walk(root, 4, &mut best);
    best.map(|b| b.1)
}

/// alpha.162: the resolution the game is set to (ResolutionSizeX/Y), for `--display game`. alpha.172: none in windowed
/// fullscreen (FullscreenMode=1), where the game takes the desktop's size and that setting says nothing.
pub fn game_size(ini: &str) -> Option<(u32, u32)> {
    let num = |k: &str| {
        ini.lines().find_map(|l| {
            let (a, b) = l.trim().split_once('=')?;
            (a.trim() == k).then(|| b.trim().parse::<u32>().ok())?
        })
    };
    if num("FullscreenMode") == Some(1) {
        return None;
    }
    Some((num("ResolutionSizeX")?, num("ResolutionSizeY")?)).filter(|&(w, h)| w > 0 && h > 0)
}

/// alpha.184: the game's display mode from its settings file, as one word for the options line.
pub fn game_mode(ini: &str) -> Option<&'static str> {
    let v = ini.lines().find_map(|l| {
        let (a, b) = l.trim().split_once('=')?;
        (a.trim() == "FullscreenMode").then(|| b.trim().parse::<u32>().ok())?
    })?;
    Some(match v {
        0 => "exclusive",
        1 => "windowed-fullscreen",
        2 => "windowed",
        _ => "unknown",
    })
}

/// Where Valorant keeps its settings, when the game is Valorant (its launcher or the game itself).
pub fn valorant_settings(game: &str) -> Option<std::path::PathBuf> {
    let g = game.to_ascii_lowercase();
    if !g.starts_with("valorant") {
        return None;
    }
    newest_settings(&std::path::PathBuf::from(std::env::var("LOCALAPPDATA").ok()?).join(r"VALORANT\Saved\Config"))
}

/// alpha.159: an Unreal Engine GameUserSettings.ini (Valorant keeps one per account under
/// %LOCALAPPDATA%\VALORANT\Saved\Config) read against the stretched desktop `w`x`h`. The game stays out of a mode change
/// on Alt+Tab when it asks for the desktop's own size in exclusive fullscreen (FullscreenMode=0), or runs in windowed
/// fullscreen (FullscreenMode=1, which always takes the desktop's size: stretched here, alpha.168); letterboxing
/// (bShouldLetterbox=True) gives black bars instead of the stretch. Read-only: what to set in the game's own menu.
pub fn game_settings(ini: &str, w: u32, h: u32) -> Vec<String> {
    let get = |k: &str| {
        ini.lines().find_map(|l| {
            let (a, b) = l.trim().split_once('=')?;
            (a.trim() == k).then(|| b.trim().to_owned())
        })
    };
    let num = |k: &str| get(k).and_then(|v| v.parse::<u32>().ok());
    let mut out = vec![];
    // alpha.168: windowed fullscreen (FullscreenMode=1) always takes the desktop's size, so on the stretched desktop it is
    // stretched too, and Alt+Tab changes no mode at all; its own resolution setting is not used
    let windowed_full = num("FullscreenMode") == Some(1);
    match (num("ResolutionSizeX"), num("ResolutionSizeY")) {
        // alpha.194: ok only when that desktop is 4:3 (stretched), the point of the check; a 16:9 desktop gives 16:9
        _ if windowed_full && w * 3 == h * 4 => out.push(format!("resolution: windowed fullscreen uses the desktop's {w}x{h}, ok")),
        _ if windowed_full => out.push(format!(
            "resolution: windowed fullscreen uses the desktop's {w}x{h}, which is not 4:3; stretch the desktop first (rs-display set 1280x960, or --display <game>=1280x960)"
        )),
        (Some(x), Some(y)) if (x, y) == (w, h) => out.push(format!("resolution {x}x{y}: same as the desktop, ok")),
        (Some(x), Some(y)) => {
            out.push(format!("resolution {x}x{y}: not the desktop's {w}x{h}; set {w}x{h} in the game, or Alt+Tab changes the mode"))
        }
        _ => out.push("resolution: not in the file (the game sets it on first start)".into()),
    }
    // alpha.167: Unreal keeps the size the player last confirmed apart (LastUserConfirmedResolutionSizeX/Y) and goes back
    // to it when a change is not confirmed, so the two should agree
    if let (Some(x), Some(y), Some(cx), Some(cy)) =
        (num("ResolutionSizeX"), num("ResolutionSizeY"), num("LastUserConfirmedResolutionSizeX"), num("LastUserConfirmedResolutionSizeY"))
        && (x, y) != (cx, cy)
        && !windowed_full
    {
        out.push(format!("confirmed resolution {cx}x{cy}: not {x}x{y}; confirm the resolution in the game's menu, or it may go back"));
    }
    // alpha.208: the same for the mode (UGameUserSettings keeps LastConfirmedFullscreenMode apart and goes back to it
    // when a change of mode is not confirmed)
    if let (Some(m), Some(c)) = (num("FullscreenMode"), num("LastConfirmedFullscreenMode"))
        && m != c
    {
        out.push(format!("confirmed display mode {c}: not {m}; confirm the display mode in the game's menu, or it may go back"));
    }
    out.push(match num("FullscreenMode") {
        Some(0) => "display mode: fullscreen (exclusive), ok".into(),
        Some(1) => "display mode: windowed fullscreen: the game takes the stretched desktop as it is, Alt+Tab changes no mode, ok".into(),
        Some(2) => "display mode: windowed; set Fullscreen in the game".into(),
        Some(m) => format!("display mode: FullscreenMode={m}, unknown"),
        None => "display mode: not in the file".into(),
    });
    // alpha.227: Unreal's own frame cap (FrameRateLimit, 0 = none), shown when the file sets one, so a cap below the
    // monitor's refresh rate is not taken for a slow system
    if let Some(f) = get("FrameRateLimit").and_then(|v| v.parse::<f64>().ok()).filter(|f| *f > 0.0) {
        out.push(format!("frame rate limit: {f:.0} fps in the game's settings file; below the monitor's refresh rate it caps the game (not part of the stretch check), ok"));
    }
    if let Some(l) = get("bShouldLetterbox") {
        out.push(if l.eq_ignore_ascii_case("false") {
            "letterbox: off, the picture fills the screen (stretched), ok".into()
        } else {
            "letterbox: on, black bars at the sides; turn Letterbox off in the game for the stretch".into()
        });
    }
    out
}

/// alpha.220: a display running below the highest refresh rate it offers at the same size (a 240 Hz monitor left at
/// 60 Hz is a common reason a game feels slow); `hz_milli` is the signal's rate in Hz x 1000. Read only: the fix is in
/// Settings, System, Display, Advanced display.
pub fn refresh_note(name: &str, hz_milli: u64, max: Option<u32>, w: u32, h: u32) -> Option<String> {
    let max = max?;
    let now = (hz_milli as f64 / 1000.0).round() as u32;
    // alpha.246: 0 or 1 Hz is no rate the screen runs at (DEVMODE's dmDisplayFrequency uses them for "the hardware's
    // default"; the CI VM reports 1 Hz), so no advice then
    (now > 1 && max > now + 1).then(|| {
        format!("{name}: runs at {now} Hz, but offers {max} Hz at {w}x{h}; pick {max} Hz in Settings, System, Display, Advanced display")
    })
}

/// His acceptance for v1.4 in one line: the displays other than the main one (the one at 0,0) never go black on Alt+Tab.
/// The signal log can only show the black-out kind of flicker; a stutter without a signal change needs his recording.
pub fn second_screens(d: &[Disp], log: &[(u128, Option<String>)]) -> String {
    let others: Vec<&Disp> = d.iter().filter(|x| (x.desk.x, x.desk.y) != (0, 0)).collect();
    if others.is_empty() {
        return "second screen: only one display is on, so this run cannot check it".into();
    }
    let black: Vec<String> = others
        .iter()
        .filter_map(|o| {
            let k = log
                .iter()
                .filter(|(_, l)| l.as_deref().is_some_and(|l| l.starts_with(&format!("{}:", o.name)) && l.contains("SIGNAL")))
                .count();
            (k > 0).then(|| format!("{} {k} time(s)", o.name))
        })
        .collect();
    if black.is_empty() {
        format!(
            "second screen: {} never went black: target met as far as the signal shows (a stutter without black needs the recording)",
            others.iter().map(|o| o.name.as_str()).collect::<Vec<_>>().join(", ")
        )
    } else {
        format!("second screen: went black ({}): target not met", black.join(", "))
    }
}

/// alpha.224: whether the main display (at 0,0) was switched to a lower refresh rate during the run, from its SIGNAL
/// changes in the watch log: an exclusive-fullscreen game set to 60 Hz on a 240 Hz monitor runs slower than the
/// monitor allows, and every switch is a black screen. None when the main display's signal never changed.
pub fn main_refresh(d: &[Disp], log: &[(u128, Option<String>)]) -> Option<String> {
    let main = d.iter().find(|x| (x.desk.x, x.desk.y) == (0, 0))?;
    // alpha.246: a rate of 0 or 1 Hz (a mode being set, or a display that gives none) is no rate
    let rate = |s: &str| s.trim().rsplit_once('@').and_then(|(_, r)| r.parse::<f64>().ok()).filter(|r| *r >= 2.0);
    let mut from = None;
    let mut lowest: Option<f64> = None;
    for l in log.iter().filter_map(|(_, l)| l.as_deref()) {
        let Some(rest) = l.strip_prefix(&format!("{}: ", main.name)) else { continue };
        let Some(sig) = rest.split(", ").find_map(|p| p.strip_prefix("SIGNAL ")) else { continue };
        let Some((a, b)) = sig.split_once(" -> ") else { continue };
        from = from.or(rate(a));
        if let Some(r) = rate(b) {
            lowest = Some(lowest.map_or(r, |x: f64| x.min(r)));
        }
    }
    let (f, low) = (from?, lowest?);
    Some(if low + 1.0 < f {
        format!(
            "main screen: went down to {low:.0} Hz during the run (from {f:.0} Hz); set the game to {f:.0} Hz, or it plays slower than the monitor allows"
        )
    } else {
        format!("main screen: refresh rate stayed at {f:.0} Hz")
    })
}

fn hz((w, h, mhz): (u32, u32, u64)) -> String {
    format!("{w}x{h}@{}.{:03}", mhz / 1000, mhz % 1000)
}

/// alpha.237: every AppCompatFlags\Layers value (program path, settings) for this user and for the machine, read only.
#[cfg(windows)]
pub fn layers() -> Vec<(String, String, String)> {
    use windows_sys::Win32::System::Registry::*;
    let mut out = vec![];
    let key: Vec<u16> = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers".encode_utf16().chain([0]).collect();
    for (root, rn) in [(HKEY_CURRENT_USER, "HKCU"), (HKEY_LOCAL_MACHINE, "HKLM")] {
        let mut hk: HKEY = std::ptr::null_mut();
        if unsafe { RegOpenKeyExW(root, key.as_ptr(), 0, KEY_READ, &mut hk) } != 0 {
            continue;
        }
        for i in 0.. {
            let (mut name, mut data) = ([0u16; 1024], [0u16; 1024]);
            let (mut nl, mut dl, mut ty) = (name.len() as u32, size_of_val(&data) as u32, 0u32);
            let r =
                unsafe { RegEnumValueW(hk, i, name.as_mut_ptr(), &mut nl, std::ptr::null(), &mut ty, data.as_mut_ptr().cast(), &mut dl) };
            if r != 0 {
                break;
            }
            if ty != REG_SZ {
                continue;
            }
            let d = &data[..(dl as usize / 2).min(data.len())];
            let v = String::from_utf16_lossy(&d[..d.iter().position(|&c| c == 0).unwrap_or(d.len())]);
            out.push((rn.to_string(), String::from_utf16_lossy(&name[..nl as usize]), v));
        }
        unsafe { RegCloseKey(hk) };
    }
    out
}

/// alpha.239: whether Windows keeps any compatibility settings for the game (a word for the session's options line).
pub fn compat_word(exe: &str, entries: &[(String, String, String)]) -> &'static str {
    if compat_line(exe, entries).ends_with(": none") { "none" } else { "set" }
}

/// alpha.237: the game's compatibility settings as Windows keeps them (AppCompatFlags\Layers values: the program's full
/// path and the settings set for it, such as the ones ticked under Properties > Compatibility), copied as they are and
/// not interpreted; `entries` are (where, path, value).
pub fn compat_line(exe: &str, entries: &[(String, String, String)]) -> String {
    let low = exe.to_ascii_lowercase();
    let hits: Vec<String> = entries
        .iter()
        .filter(|e| e.1.to_ascii_lowercase().ends_with(&format!("\\{low}")))
        .map(|e| format!("{}: {} = {}", e.0, e.1, e.2.trim()))
        .collect();
    if hits.is_empty() {
        format!("compatibility settings for {exe}: none")
    } else {
        format!("compatibility settings for {exe}: {}", hits.join("; "))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn compat_line_picks_the_game() {
        let e = vec![
            (
                "HKCU".to_string(),
                r"C:\Riot Games\VALORANT\live\ShooterGame\Binaries\Win64\VALORANT-Win64-Shipping.exe".to_string(),
                "~ DISABLEDXMAXIMIZEDWINDOWEDMODE ".to_string(),
            ),
            ("HKCU".to_string(), r"C:\Tools\other.exe".to_string(), "~ RUNASADMIN".to_string()),
        ];
        let l = compat_line("VALORANT-Win64-Shipping.exe", &e);
        assert!(l.ends_with(r"VALORANT-Win64-Shipping.exe = ~ DISABLEDXMAXIMIZEDWINDOWEDMODE") && !l.contains("other.exe"));
        assert_eq!(compat_line("x.exe", &e), "compatibility settings for x.exe: none");
        assert_eq!((compat_word("VALORANT-Win64-Shipping.exe", &e), compat_word("x.exe", &e)), ("set", "none"));
    }

    #[test]
    fn unreal_settings_against_desktop() {
        use super::*;
        let ini = "[/Script/ShooterGame.ShooterGameUserSettings]\r\nResolutionSizeX=1280\r\nResolutionSizeY=960\r\nFullscreenMode=0\r\nbShouldLetterbox=False\r\n";
        let g = game_settings(ini, 1280, 960);
        assert!(g.iter().all(|l| l.ends_with("ok")), "{g:?}");
        let bad = game_settings(&ini.replace("960", "1080").replace("Mode=0", "Mode=2").replace("=False", "=True"), 1280, 960);
        assert!(bad[0].contains("not the desktop's 1280x960"));
        assert!(bad[1].starts_with("display mode: windowed; set Fullscreen"));
        assert!(bad[2].starts_with("letterbox: on"));
        // windowed fullscreen: the desktop's size, whatever the file says
        assert!(
            game_settings(&format!("{ini}FrameRateLimit=144.000000\r\n"), 1280, 960)
                .iter()
                .any(|l| l.starts_with("frame rate limit: 144 fps"))
        );
        assert!(!game_settings(&format!("{ini}FrameRateLimit=0.000000\r\n"), 1280, 960).iter().any(|l| l.starts_with("frame rate limit")));
        let m = game_settings(&format!("{ini}LastConfirmedFullscreenMode=1\r\n"), 1280, 960);
        assert!(m.iter().any(|l| l.starts_with("confirmed display mode 1: not 0")), "{m:?}");
        assert!(
            !game_settings(&format!("{ini}LastConfirmedFullscreenMode=0\r\n"), 1280, 960)
                .iter()
                .any(|l| l.starts_with("confirmed display mode"))
        );
        let wf = game_settings(&ini.replace("960", "1080").replace("Mode=0", "Mode=1"), 1280, 960);
        assert!(wf.iter().all(|l| l.ends_with("ok")), "{wf:?}");
        assert!(game_settings(&ini.replace("Mode=0", "Mode=1"), 2560, 1440)[0].contains("which is not 4:3"));
        assert_eq!(game_settings("", 1280, 960)[0], "resolution: not in the file (the game sets it on first start)");
        let unconfirmed = format!("{ini}LastUserConfirmedResolutionSizeX=1920\r\nLastUserConfirmedResolutionSizeY=1080\r\n");
        assert!(game_settings(&unconfirmed, 1280, 960)[1].starts_with("confirmed resolution 1920x1080: not 1280x960"));
        let d = std::env::temp_dir().join(format!("wrg-ini-{}", std::process::id()));
        let w = d.join("acct").join("Windows");
        std::fs::create_dir_all(&w).unwrap();
        std::fs::write(w.join("GameUserSettings.ini"), ini).unwrap();
        assert_eq!(newest_settings(&d), Some(w.join("GameUserSettings.ini")));
        assert_eq!(game_size(ini), Some((1280, 960)));
        assert_eq!(game_size("ResolutionSizeX=0\nResolutionSizeY=0"), None);
        assert_eq!(game_size(&ini.replace("Mode=0", "Mode=1")), None);
        assert_eq!(game_mode(ini), Some("exclusive"));
        assert_eq!(game_mode(&ini.replace("Mode=0", "Mode=1")), Some("windowed-fullscreen"));
        let _ = std::fs::remove_dir_all(&d);
    }

    use super::*;

    #[test]
    fn hdr_switch() {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let names = v(&[r"\\.\DISPLAY1", r"\\.\DISPLAY2"]);
        assert_eq!(hdr_changes(&names, &v(&[r"\\.\DISPLAY2"]), &v(&[r"\\.\DISPLAY2"])), Vec::<String>::new());
        assert_eq!(
            hdr_changes(&names, &v(&[r"\\.\DISPLAY1"]), &v(&[r"\\.\DISPLAY2"])),
            v(&[r"\\.\DISPLAY1: HDR on -> off", r"\\.\DISPLAY2: HDR off -> on"])
        );
    }

    #[test]
    fn picture_times() {
        let log = vec![(1040, None), (5020, None)];
        let out = pictures(&[1000, 5000, 9000], &log, &[900, 1030, 1075, 1200, 5090]);
        assert_eq!(out[0], "Alt+Tab 1: picture back after 75 ms");
        assert_eq!(out[1], "Alt+Tab 2: picture back after 90 ms");
        assert_eq!(out[2], "Alt+Tab 3: no program came to the front, no picture timed");
        assert_eq!(out[3], "picture after Alt+Tab: 90 ms typical, 90 ms at most (2 of 3); target <= 100 ms: not met");
        let out = pictures(&[1000], &log, &[1050]);
        assert_eq!(out[1], "picture after Alt+Tab: 50 ms typical, 50 ms at most (1 of 1); target <= 100 ms: met");
        assert!(pictures(&[], &log, &[1]).is_empty());
    }

    #[test]
    fn alt_tab_times() {
        let log = vec![(1040, None), (1100, Some("\\.\\DISPLAY1: desktop 1280x960 -> 1920x1080".to_owned())), (5020, None)];
        let out = alt_tabs(&[1000, 5000, 9000], &log);
        assert_eq!(out[0], "Alt+Tab 1: program at the front after 40 ms; displays settled after 100 ms");
        assert_eq!(out[1], "Alt+Tab 2: program at the front after 20 ms; no display change");
        assert_eq!(out[2], "Alt+Tab 3: no program came to the front within 3 s; no display change");
        assert_eq!(
            out[3],
            "Alt+Tab: 3 seen; program at the front after 40 ms typical, 40 ms at most; 1 changed a display, the slowest settled after 100 ms"
        );
        assert!(alt_tabs(&[], &log).is_empty());
    }

    #[test]
    fn watch_changes() {
        let d = |n: &str, w, sig: (u32, u32, u64), x| Disp {
            name: n.into(),
            desk: View { x, y: 0, w, h: 1080 },
            signal: sig,
            scaling: "identity",
        };
        let a = vec![d("DISPLAY1", 1920, (1920, 1080, 240000), 0), d("DISPLAY2", 1920, (1920, 1080, 60000), 1920)];
        assert!(changes(&a, &a).is_empty());
        // 4:3 on the primary, stretched: its desktop and scaling change, the second only moves; no signal changes
        let mut b = vec![d("DISPLAY1", 1440, (1920, 1080, 240000), 0), d("DISPLAY2", 1920, (1920, 1080, 60000), 1440)];
        b[0].desk.h = 1080;
        b[0].scaling = "stretched";
        assert_eq!(
            changes(&a, &b),
            ["DISPLAY1: desktop 1920x1080 -> 1440x1080, scaling identity -> stretched", "DISPLAY2: moved 1920,0 -> 1440,0"]
        );
        // the second monitor's signal changes: that is the flicker
        let c = vec![a[0].clone(), d("DISPLAY2", 1920, (1920, 1080, 59940), 1920)];
        assert_eq!(changes(&a, &c), ["DISPLAY2: SIGNAL 1920x1080@60.000 -> 1920x1080@59.940"]);
        assert_eq!(changes(&a, &a[..1]), ["DISPLAY2 removed"]);
    }

    #[test]
    fn watch_verdict() {
        let names = ["DISPLAY1".to_string(), "DISPLAY2".to_string()];
        let l = |t, s: &str| (t, Some(s.to_string()));
        let log = [
            (1000, None),
            l(1040, "DISPLAY1: desktop 1440x1080 -> 1920x1080"),
            l(1180, "DISPLAY2: SIGNAL 1920x1080@60.000 -> 1920x1080@59.940"),
            (5000, None),
            (9000, None),
            l(9300, "DISPLAY1: desktop 1920x1080 -> 1440x1080"),
            l(13000, "DISPLAY1: scaling identity -> stretched"), // over 3 s after the switch: not counted
        ];
        assert_eq!(
            verdict(&names, &log),
            [
                "DISPLAY1: never went black",
                "DISPLAY2: went black 1 time(s) (signal changed)",
                "2 of 3 program switch(es) changed a display; the slowest settled 300 ms after the switch; target none (desktop already the game size): not met",
            ]
        );
        assert_eq!(verdict(&names[..1], &[(5, None)])[1], "none of 1 program switch(es) changed a display; target none: met");
        assert_eq!(verdict(&names[..1], &[]), ["DISPLAY1: never went black"]);
    }

    #[test]
    fn second_screen_target() {
        let at = |name: &str, x: i32| Disp {
            name: name.into(),
            desk: View { x, y: 0, w: 1920, h: 1080 },
            signal: (1920, 1080, 60000),
            scaling: "identity",
        };
        let d = [at("DISPLAY1", 0), at("DISPLAY2", 1920)];
        let black = [(10, Some("DISPLAY2: SIGNAL 1920x1080@60.000 -> 1920x1080@59.940".to_string()))];
        assert_eq!(second_screens(&d, &black), "second screen: went black (DISPLAY2 1 time(s)): target not met");
        assert!(
            second_screens(&d, &[(10, Some("DISPLAY1: SIGNAL x".into()))])
                .starts_with("second screen: DISPLAY2 never went black: target met")
        );
        assert!(second_screens(&d[..1], &[]).contains("only one display"));
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size("1280x960"), Some((1280, 960)));
        assert_eq!(parse_size("1440X1080"), Some((1440, 1080)));
        assert_eq!(parse_size("1280"), None);
        assert_eq!(parse_size("0x0"), None);
        assert_eq!(aspect(1280, 960), "4:3");
        assert_eq!(aspect(1920, 1080), "16:9");
        assert_eq!(aspect(1920, 1200), "16:10");
        assert_eq!(aspect(1280, 1024), "5:4");
    }

    #[test]
    fn second_display_stays_adjacent() {
        // 1920×1080 primary, 2560×1440 to its right, 1920×1080 to its left, one below
        let mut v = [
            View { x: 0, y: 0, w: 1920, h: 1080 },
            View { x: 1920, y: -200, w: 2560, h: 1440 },
            View { x: -1920, y: 0, w: 1920, h: 1080 },
            View { x: 0, y: 1080, w: 1920, h: 1080 },
        ];
        let moved = resize(&mut v, 0, 1280, 960);
        assert_eq!(v[0], View { x: 0, y: 0, w: 1280, h: 960 });
        assert_eq!((v[1].x, v[1].y), (1280, -200));
        assert_eq!((v[2].x, v[2].y), (-1920, 0), "left of the primary: untouched");
        assert_eq!((v[3].x, v[3].y), (0, 960));
        assert_eq!(moved, [1, 3]);
        // and back
        resize(&mut v, 0, 1920, 1080);
        assert_eq!((v[1].x, v[3].y), (1920, 1080));
    }

    #[test]
    fn main_refresh_drop() {
        let d = |name: &str, x: i32| Disp {
            name: name.into(),
            desk: View { x, y: 0, w: 2560, h: 1440 },
            signal: (2560, 1440, 240_000),
            scaling: "x",
        };
        let ds = [d("DISPLAY1", 0), d("DISPLAY2", 2560)];
        let log = [
            (1, Some("DISPLAY1: SIGNAL 2560x1440@240.000 -> 1280x960@60.000".to_string())),
            (2, Some("DISPLAY1: SIGNAL 1280x960@60.000 -> 2560x1440@240.000".to_string())),
        ];
        assert!(main_refresh(&ds, &log).unwrap().starts_with("main screen: went down to 60 Hz during the run (from 240 Hz)"));
        let same = [(1, Some("DISPLAY1: SIGNAL 2560x1440@240.000 -> 1280x960@239.970".to_string()))];
        assert_eq!(main_refresh(&ds, &same).as_deref(), Some("main screen: refresh rate stayed at 240 Hz"));
        assert_eq!(main_refresh(&ds, &[]), None);
        // alpha.246: a 0 Hz moment while a mode is set is not a drop
        let blip = [(1, Some("DISPLAY1: SIGNAL 2560x1440@240.000 -> 2560x1440@0.000".to_string()))];
        assert_eq!(main_refresh(&ds, &blip), None);
    }

    #[test]
    fn refresh_notes() {
        assert!(refresh_note("D1", 59_940, Some(240), 2560, 1440).unwrap().contains("runs at 60 Hz, but offers 240 Hz at 2560x1440"));
        assert_eq!(refresh_note("D1", 239_970, Some(240), 2560, 1440), None);
        assert_eq!(refresh_note("D1", 60_000, Some(61), 1920, 1080), None);
        assert_eq!(refresh_note("D1", 60_000, None, 1920, 1080), None);
        assert_eq!(refresh_note("D1", 1_000, Some(64), 1024, 768), None);
    }
}
