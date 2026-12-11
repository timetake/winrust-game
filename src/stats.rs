//! Play history: Steam's own (localconfig.vdf) and rs-game's for everything else (a small text file).
use crate::{library::Game, vdf};
use std::collections::HashMap;

/// When and how long: unix seconds of the last start, minutes played.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Play {
    pub last: u64,
    pub minutes: u32,
}

/// Steam's per-user localconfig.vdf: app id -> play history.
pub fn steam_localconfig(text: &str) -> HashMap<u32, Play> {
    let n = vdf::parse(text);
    let apps = ["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"].iter().try_fold(&n, |n, k| n.get(k));
    let Some(apps) = apps else { return HashMap::new() };
    apps.children()
        .iter()
        .filter_map(|(id, a)| {
            let p = Play { last: a.str("LastPlayed")?.parse().ok()?, minutes: a.str("Playtime").and_then(|m| m.parse().ok()).unwrap_or(0) };
            Some((id.parse().ok()?, p))
        })
        .collect()
}

/// rs-game's own file: `last<TAB>minutes<TAB>launch target` per line.
pub fn parse(text: &str) -> HashMap<String, Play> {
    text.lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\t');
            let p = Play { last: f.next()?.parse().ok()?, minutes: f.next()?.parse().ok()? };
            Some((f.next()?.to_lowercase(), p))
        })
        .collect()
}

pub fn write(stats: &HashMap<String, Play>) -> String {
    let mut v: Vec<_> = stats.iter().collect();
    v.sort_by(|a, b| a.0.cmp(b.0));
    v.iter().map(|(k, p)| format!("{}\t{}\t{}\n", p.last, p.minutes, k)).collect()
}

/// Fills in play history: rs-game's own wins where it is newer than Steam's.
pub fn apply(games: &mut [Game], steam: &HashMap<u32, Play>, own: &HashMap<String, Play>) {
    for g in games {
        let s = g.steam_id.and_then(|id| steam.get(&id)).copied().unwrap_or_default();
        let o = own.get(&g.launch.to_lowercase()).copied().unwrap_or_default();
        let best = if o.last > s.last { o } else { s };
        g.last_played = best.last;
        g.minutes = best.minutes.max(s.minutes);
    }
}

/// Records a session that started at `start` and ended at `now` (unix seconds).
pub fn record(own: &mut HashMap<String, Play>, g: &mut Game, start: u64, now: u64) {
    let mins = (now.saturating_sub(start) / 60) as u32;
    g.last_played = start;
    g.minutes += mins;
    own.insert(g.launch.to_lowercase(), Play { last: start, minutes: g.minutes });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Source;

    #[test]
    fn steam_history() {
        let t = r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" {
            "570" { "LastPlayed" "1700000000" "Playtime" "125" }
            "10" { "cloud" { "last_sync_state" "synchronized" } }
        } } } } }"#;
        let m = steam_localconfig(t);
        assert_eq!(m.get(&570), Some(&Play { last: 1700000000, minutes: 125 }));
        assert!(!m.contains_key(&10));
    }

    #[test]
    fn own_file_roundtrip_and_record() {
        let mut own = parse("100\t5\tc:\\games\\a.exe\nbad line\n");
        assert_eq!(own.get(r"c:\games\a.exe"), Some(&Play { last: 100, minutes: 5 }));
        let mut g = Game::new("A".into(), Source::Manual, r"C:\Games\A.exe".into());
        apply(std::slice::from_mut(&mut g), &HashMap::new(), &own);
        assert_eq!((g.last_played, g.minutes), (100, 5));
        record(&mut own, &mut g, 1000, 1000 + 30 * 60 + 59);
        assert_eq!((g.last_played, g.minutes), (1000, 35));
        assert_eq!(parse(&write(&own)), own);
    }

    #[test]
    fn newer_own_beats_steam() {
        let mut g = Game { steam_id: Some(7), ..Game::new("S".into(), Source::Steam, "steam://rungameid/7".into()) };
        let steam = HashMap::from([(7, Play { last: 50, minutes: 600 })]);
        let own = HashMap::from([("steam://rungameid/7".to_owned(), Play { last: 90, minutes: 20 })]);
        apply(std::slice::from_mut(&mut g), &steam, &own);
        assert_eq!((g.last_played, g.minutes), (90, 600));
    }
}
