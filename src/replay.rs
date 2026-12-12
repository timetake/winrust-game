//! rs-replay's pure parts: the replay length, the segment ring on disk, which segments a save takes.
//! The video goes to disk in short segments (each starts with a key frame); memory stays flat whatever the length.

/// Seconds per segment on disk.
pub const SEGMENT: u64 = 10;
pub const MIN_LEN: u64 = 30;
pub const MAX_LEN: u64 = 300;

/// "30s", "90", "2m", "5m", "1m30s" -> seconds, within 30 s ..= 5 min.
pub fn parse_len(s: &str) -> Result<u64, String> {
    let t = s.trim().to_ascii_lowercase();
    let mut total = 0u64;
    let mut num = String::new();
    for c in t.chars() {
        match c {
            '0'..='9' => num.push(c),
            'm' | 's' => {
                let n: u64 = num.parse().map_err(|_| format!("bad length: {s}"))?;
                total += if c == 'm' { n * 60 } else { n };
                num.clear();
            }
            _ => return Err(format!("bad length: {s}")),
        }
    }
    if !num.is_empty() {
        total += num.parse::<u64>().map_err(|_| format!("bad length: {s}"))?;
    }
    if (MIN_LEN..=MAX_LEN).contains(&total) { Ok(total) } else { Err(format!("length {total} s: must be 30 s to 5 min")) }
}

/// Finished segments kept on disk for a replay of `len` seconds: enough to cover it from any point in the segment
/// being written, plus one.
pub fn keep(len: u64) -> usize {
    len.div_ceil(SEGMENT) as usize + 1
}

/// A finished segment: index, start and end in 100 ns units of the recording clock, frame size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seg {
    pub index: u64,
    pub start: i64,
    pub end: i64,
    pub size: (u32, u32),
}

/// The segments a save of the last `len` seconds takes, oldest first: back from the newest until `len` is covered,
/// stopping at a change of frame size (those cannot go into one file).
pub fn pick(segs: &[Seg], len: u64) -> Vec<Seg> {
    let Some(last) = segs.last() else { return vec![] };
    let from = last.end - len as i64 * 10_000_000;
    let mut out: Vec<Seg> = segs.iter().rev().take_while(|s| s.size == last.size).take_while(|s| s.end > from).copied().collect();
    out.reverse();
    out
}

/// Where a save starts: `len` seconds before the end, but never before the first segment.
pub fn save_start(picked: &[Seg], len: u64) -> i64 {
    match (picked.first(), picked.last()) {
        (Some(f), Some(l)) => (l.end - len as i64 * 10_000_000).max(f.start),
        _ => 0,
    }
}

/// Where the next frame may go with a frame-rate cap: one period after the last slot, or one period after `t` when
/// the source fell behind (a still screen), so a fast source is thinned to the cap and a slow one is not bunched.
pub fn next_slot(slot: i64, t: i64, period: i64) -> i64 {
    if slot + period > t { slot + period } else { t + period }
}

/// "ctrl+alt+f10", "alt+f9", "shift+x" -> (RegisterHotKey modifiers, virtual-key code).
pub fn parse_hotkey(s: &str) -> Result<(u32, u32), String> {
    let (mut mods, mut vk) = (0u32, None);
    for part in s.to_ascii_lowercase().split('+') {
        match part.trim() {
            "alt" => mods |= 1,
            "ctrl" | "control" => mods |= 2,
            "shift" => mods |= 4,
            "win" => mods |= 8,
            k if vk.is_none() => vk = Some(key(k).ok_or_else(|| format!("bad key: {k}"))?),
            _ => return Err(format!("bad hotkey: {s}")),
        }
    }
    vk.map(|v| (mods, v)).ok_or_else(|| format!("bad hotkey: {s}"))
}

fn key(k: &str) -> Option<u32> {
    if let Some(n) = k.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=24).contains(&n).then_some(0x6F + n);
    }
    match k.as_bytes() {
        [c @ (b'a'..=b'z')] => Some(u32::from(c.to_ascii_uppercase())),
        [c @ (b'0'..=b'9')] => Some(u32::from(*c)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(i: u64, w: u32) -> Seg {
        Seg { index: i, start: i as i64 * 100_000_000, end: (i as i64 + 1) * 100_000_000, size: (w, 1080) }
    }

    #[test]
    fn lengths() {
        assert_eq!(parse_len("30s"), Ok(30));
        assert_eq!(parse_len("2m"), Ok(120));
        assert_eq!(parse_len("1m30s"), Ok(90));
        assert_eq!(parse_len("300"), Ok(300));
        assert_eq!(parse_len("5M"), Ok(300));
        assert!(parse_len("29s").is_err());
        assert!(parse_len("6m").is_err());
        assert!(parse_len("abc").is_err());
    }

    #[test]
    fn ring() {
        assert_eq!(keep(30), 4);
        assert_eq!(keep(300), 31);
        assert_eq!(keep(95), 11);
    }

    #[test]
    fn picking() {
        let segs: Vec<Seg> = (0..10).map(|i| seg(i, 1920)).collect();
        let p = pick(&segs, 30);
        assert_eq!(p.iter().map(|s| s.index).collect::<Vec<_>>(), vec![7, 8, 9]);
        assert_eq!(save_start(&p, 30), 700_000_000);
        let p = pick(&segs, 25);
        assert_eq!(p.iter().map(|s| s.index).collect::<Vec<_>>(), vec![7, 8, 9]);
        assert_eq!(save_start(&p, 25), 750_000_000);
        // a size change: only the newest size
        let mut mixed: Vec<Seg> = (0..5).map(|i| seg(i, 1280)).collect();
        mixed.extend((5..7).map(|i| seg(i, 1920)));
        let p = pick(&mixed, 60);
        assert_eq!(p.iter().map(|s| s.index).collect::<Vec<_>>(), vec![5, 6]);
        assert_eq!(save_start(&p, 60), 500_000_000);
        assert!(pick(&[], 30).is_empty());
    }

    #[test]
    fn slots() {
        let p = 166_667; // 60 fps
        // a 144 Hz source is thinned to about 60
        let mut slot = 0;
        let mut n = 0;
        for i in 0..1440 {
            let t = i * 69_444;
            if t >= slot {
                n += 1;
                slot = next_slot(slot, t, p);
            }
        }
        assert!((58..=62).contains(&(n / 10)), "{n}");
        // after a still screen the next slot is one period after the late frame
        assert_eq!(next_slot(0, 10_000_000, p), 10_000_000 + p);
    }

    #[test]
    fn hotkeys() {
        assert_eq!(parse_hotkey("ctrl+alt+f10"), Ok((3, 0x79)));
        assert_eq!(parse_hotkey("Alt+F9"), Ok((1, 0x78)));
        assert_eq!(parse_hotkey("shift+x"), Ok((4, 0x58)));
        assert_eq!(parse_hotkey("win+5"), Ok((8, 0x35)));
        assert!(parse_hotkey("alt").is_err());
        assert!(parse_hotkey("alt+f25").is_err());
        assert!(parse_hotkey("f1+f2").is_err());
    }
}
