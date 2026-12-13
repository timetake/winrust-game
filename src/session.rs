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
        crate::display::parse_size(size).ok_or(format!("--display {v}: not a size like 1280x960"))?;
        out.push((exe, size.to_owned()));
    }
    Ok(out)
}

/// Used more than half a core over the tick (CPU time in 100 ns units, tick in milliseconds).
pub fn hog(cpu_delta: u64, tick_ms: u64) -> bool {
    cpu_delta > tick_ms * 10_000 / 2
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

#[cfg(test)]
mod tests {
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
