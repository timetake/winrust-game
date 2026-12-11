//! Following a started game: it counts as running while any process runs from its install folder.

/// The install folder contains the program (both lowercase, backslashes): `c:\games\x` holds `c:\games\x\bin\x.exe`.
pub fn inside(dir: &str, exe: &str) -> bool {
    let dir = dir.trim_end_matches('\\');
    !dir.is_empty() && exe.len() > dir.len() && exe.starts_with(dir) && exe.as_bytes()[dir.len()] == b'\\'
}

#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    None,
    /// The game ran and is now gone: the session is over.
    Ended,
    /// Nothing ever ran from the folder in time (a launcher update, a store login): stop following.
    GaveUp,
}

pub struct Watch {
    started_ms: u64,
    seen: bool,
    gone: u8,
}

/// How long the launcher may take before a game process shows up.
pub const WAIT_MS: u64 = 180_000;
/// Polls in a row without a game process before the session counts as over (a game restarting itself is not an end).
const GONE_POLLS: u8 = 3;

impl Watch {
    pub fn new(now_ms: u64) -> Watch {
        Watch { started_ms: now_ms, seen: false, gone: 0 }
    }

    /// The game is running now (seen and not gone).
    pub fn running(&self) -> bool {
        self.seen && self.gone == 0
    }

    pub fn feed(&mut self, running: bool, now_ms: u64) -> Event {
        if running {
            self.seen = true;
            self.gone = 0;
            return Event::None;
        }
        if !self.seen {
            return if now_ms - self.started_ms >= WAIT_MS { Event::GaveUp } else { Event::None };
        }
        self.gone += 1;
        if self.gone >= GONE_POLLS { Event::Ended } else { Event::None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_match() {
        assert!(inside(r"c:\games\hades", r"c:\games\hades\x64\hades.exe"));
        assert!(inside(r"c:\games\hades\", r"c:\games\hades\hades.exe"));
        assert!(!inside(r"c:\games\hades", r"c:\games\hades ii\hades2.exe"));
        assert!(!inside("", r"c:\x.exe"));
    }

    #[test]
    fn session_end_and_give_up() {
        let mut w = Watch::new(0);
        assert_eq!(w.feed(false, 2000), Event::None);
        assert_eq!(w.feed(true, 4000), Event::None);
        assert!(w.running());
        assert_eq!(w.feed(false, 6000), Event::None);
        assert_eq!(w.feed(true, 8000), Event::None); // relaunched itself
        assert_eq!(w.feed(false, 10000), Event::None);
        assert_eq!(w.feed(false, 12000), Event::None);
        assert_eq!(w.feed(false, 14000), Event::Ended);

        let mut w = Watch::new(0);
        assert_eq!(w.feed(false, WAIT_MS - 1), Event::None);
        assert_eq!(w.feed(false, WAIT_MS), Event::GaveUp);
    }
}
