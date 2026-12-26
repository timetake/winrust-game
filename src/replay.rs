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

/// `--res`: "native", or the output height ("720", "720p", 360 to 2160). None = the captured size.
pub fn parse_res(s: &str) -> Result<Option<u32>, String> {
    let t = s.trim().to_ascii_lowercase();
    if t == "native" {
        return Ok(None);
    }
    t.trim_end_matches('p')
        .parse::<u32>()
        .ok()
        .filter(|h| (360..=2160).contains(h))
        .map(Some)
        .ok_or_else(|| format!("--res {s}: native, or a height from 360 to 2160 (720, 1080, 1440)"))
}

/// The recorded size for a captured size and `--res`: the same shape at that height, never larger than captured
/// (a 4:3 stretched 1280x960 desktop at 720 gives 960x720), both sides even (H.264 needs that).
pub fn out_size(cap: (u32, u32), height: Option<u32>) -> (u32, u32) {
    match height {
        Some(h) if h < cap.1 && cap.1 > 0 => {
            let w = (u64::from(cap.0) * u64::from(h) + u64::from(cap.1) / 2) / u64::from(cap.1);
            ((w as u32) & !1, h & !1)
        }
        _ => cap,
    }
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
/// Time per frame in 50 µs steps up to 20 ms, one count each: fixed size, so hours of recording use no more memory.
pub struct Hist {
    b: [u32; 401],
    n: u64,
    sum: u64,
    max: u64,
}

impl Default for Hist {
    fn default() -> Self {
        Hist { b: [0; 401], n: 0, sum: 0, max: 0 }
    }
}

/// METRICS.md section 4's save-time target for a replay of `video` seconds: 2 s for 30 s, 10 s for 5 min, in a straight
/// line between, as text for the save line.
pub fn save_target(video: f64, ms: u128) -> String {
    let goal = 2.0 + (video.clamp(30.0, 300.0) - 30.0) / 270.0 * 8.0;
    format!("{video:.1} s of video, target <= {goal:.1} s: {}", if ms as f64 <= goal * 1000.0 { "met" } else { "not met" })
}

/// v1.5: what the recorder itself cost over its whole run: CPU time (100 ns units, all threads) and memory (bytes).
/// Ends with METRICS.md section 4's two recorder targets (<= 5% of one core, <= 150 MB at most), met or not.
pub fn own_line(cpu: u64, secs: f64, peak_ws: usize, ws: usize) -> String {
    let pct = cpu as f64 / 1e7 / secs.max(1.0) * 100.0;
    let met = |ok: bool| if ok { "met" } else { "not met" };
    format!(
        "rs-replay itself: {:.1} s CPU over {secs:.0} s ({pct:.1}% of one core), memory {} MB at stop, {} MB at most; targets: CPU <= 5% {}, memory <= 150 MB {}",
        cpu as f64 / 1e7,
        ws >> 20,
        peak_ws >> 20,
        met(pct <= 5.0),
        met(peak_ws >> 20 <= 150)
    )
}

/// v1.5 (alpha.90): the most GPU dedicated memory the recorder used, read halfway through every segment. METRICS has no
/// target for it yet: it is the "显存" the roadmap compares with recording off, on the real PC.
pub fn gpu_line(peak: Option<u64>) -> String {
    match peak {
        Some(mb) => format!("rs-replay GPU memory: {mb} MB at most (dedicated memory, this program only)"),
        None => "rs-replay GPU memory: not reported by the adapter".into(),
    }
}

/// v1.5: the recorder's memory (private MB) taken halfway through every segment, `every` seconds apart: the first minute
/// against the last, to tell steady use from growth over a long run.
pub fn mem_trend(mb: &[usize], every: u64) -> String {
    let Some(&top) = mb.iter().max() else { return "memory while recording: no samples".into() };
    let k = ((60 / every.max(1)) as usize).clamp(1, (mb.len() / 2).max(1));
    let avg = |s: &[usize]| s.iter().sum::<usize>() / s.len();
    let (a, b) = (avg(&mb[..k]), avg(&mb[mb.len() - k..]));
    let step = (1..mb.len()).max_by_key(|&i| mb[i].saturating_sub(mb[i - 1])).filter(|&i| mb[i] > mb[i - 1]);
    format!(
        "memory while recording (private, every {every} s, {} samples): {a} MB in the first minute, {b} MB in the last, {}{} MB; highest {top} MB{}",
        mb.len(),
        if b >= a { "+" } else { "-" },
        b.abs_diff(a),
        step.map_or(String::new(), |i| format!("; largest rise +{} MB at about {} s", mb[i] - mb[i - 1], i as u64 * every + every / 2))
    )
}

impl Hist {
    pub fn add(&mut self, us: u64) {
        self.b[(us / 50).min(400) as usize] += 1;
        self.n += 1;
        self.sum += us;
        self.max = self.max.max(us);
    }
    /// The p-th percentile in µs (the top of its 50 µs step; 20000+ means over 20 ms).
    pub fn pct(&self, p: f64) -> u64 {
        let want = ((self.n as f64 * p / 100.0).ceil() as u64).max(1);
        let mut seen = 0u64;
        for (i, &c) in self.b.iter().enumerate() {
            seen += c as u64;
            if seen >= want {
                return (i as u64 + 1) * 50;
            }
        }
        0
    }
    /// v1.5: what recording costs this program per frame (copy on the GPU + handing it to the encoder), measured on the PC
    /// itself; its effect on the game's frame time is still measured with PresentMon.
    pub fn line(&self, what: &str) -> String {
        if self.n == 0 {
            return format!("{what}: no frames");
        }
        let p99 = self.pct(99.0);
        format!(
            "{what}: {} frames, average {:.2} ms, p99 {} ms, max {:.2} ms",
            self.n,
            self.sum as f64 / self.n as f64 / 1000.0,
            if p99 > 20_000 { "over 20".to_owned() } else { format!("{:.2}", p99 as f64 / 1000.0) },
            self.max as f64 / 1000.0
        )
    }
}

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

/// Sample rate of the replay's sound (AAC takes 44.1 or 48 kHz; Windows mixes at 48 kHz by default).
pub const AUDIO_RATE: u32 = 48_000;

/// Interleaved samples of `channels` channels -> interleaved stereo: front left and right; mono is doubled.
pub fn to_stereo(samples: &[f32], channels: usize) -> Vec<f32> {
    if channels == 2 {
        return samples.to_vec();
    }
    let mut out = Vec::with_capacity(samples.len() / channels.max(1) * 2);
    for f in samples.chunks_exact(channels.max(1)) {
        out.extend([f[0], if channels == 1 { f[0] } else { f[1] }]);
    }
    out
}

/// Stereo float at any rate -> 16-bit stereo at `AUDIO_RATE`, by linear interpolation that carries over between calls.
pub struct Resampler {
    step: f64,
    pos: f64,
    prev: [f32; 2],
}

impl Resampler {
    pub fn new(rate: u32) -> Self {
        Resampler { step: f64::from(rate) / f64::from(AUDIO_RATE), pos: 0.0, prev: [0.0; 2] }
    }

    pub fn run(&mut self, stereo: &[f32]) -> Vec<i16> {
        let pcm = |x: f32| (x.clamp(-1.0, 1.0) * 32767.0) as i16;
        if self.step == 1.0 {
            return stereo.iter().map(|&x| pcm(x)).collect();
        }
        let n = stereo.len() / 2;
        let at = |i: isize, c: usize| if i < 0 { self.prev[c] } else { stereo[i as usize * 2 + c] };
        let mut out = Vec::with_capacity((n as f64 / self.step) as usize * 2 + 2);
        // position -1 is the last frame of the previous call
        while self.pos < n as f64 - 1.0 {
            let i = self.pos.floor() as isize;
            let f = (self.pos - i as f64) as f32;
            for c in 0..2 {
                out.push(pcm(at(i, c) + (at(i + 1, c) - at(i, c)) * f));
            }
            self.pos += self.step;
        }
        if n > 0 {
            self.prev = [stereo[n * 2 - 2], stereo[n * 2 - 1]];
            self.pos -= n as f64;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn hist() {
        let mut h = super::Hist::default();
        assert_eq!(h.line("x"), "x: no frames");
        for _ in 0..98 {
            h.add(1_000);
        }
        h.add(5_020);
        h.add(90_000);
        assert_eq!(h.pct(50.0), 1_050);
        assert_eq!(h.pct(99.0), 5_050);
        assert_eq!(h.pct(100.0), 20_050);
        assert_eq!(h.line("frame cost"), "frame cost: 100 frames, average 1.93 ms, p99 5.05 ms, max 90.00 ms");
    }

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

    #[test]
    fn stereo() {
        assert_eq!(to_stereo(&[0.1, 0.2], 1), vec![0.1, 0.1, 0.2, 0.2]);
        assert_eq!(to_stereo(&[1., 2., 3., 4., 5., 6., 7., 8., 9., 10., 11., 12.], 6), vec![1., 2., 7., 8.]);
        assert_eq!(to_stereo(&[1., 2.], 2), vec![1., 2.]);
    }

    #[test]
    fn memory_trend() {
        assert_eq!(mem_trend(&[], 10), "memory while recording: no samples");
        let m = [100, 102, 101, 100, 99, 101, 150, 151, 152, 150, 151, 150];
        assert_eq!(
            mem_trend(&m, 10),
            "memory while recording (private, every 10 s, 12 samples): 100 MB in the first minute, 150 MB in the last, +50 MB; highest 152 MB; largest rise +49 MB at about 65 s"
        );
        assert!(mem_trend(&[90, 80], 10).ends_with("90 MB in the first minute, 80 MB in the last, -10 MB; highest 90 MB"));
    }

    #[test]
    fn save_targets() {
        assert_eq!(save_target(30.1, 1500), "30.1 s of video, target <= 2.0 s: met");
        assert_eq!(save_target(301.0, 10_500), "301.0 s of video, target <= 10.0 s: not met");
        assert_eq!(save_target(165.0, 6000), "165.0 s of video, target <= 6.0 s: met");
    }

    #[test]
    fn own_cost() {
        assert_eq!(
            own_line(30_000_000, 600.0, 120 << 20, 95 << 20),
            "rs-replay itself: 3.0 s CPU over 600 s (0.5% of one core), memory 95 MB at stop, 120 MB at most; targets: CPU <= 5% met, memory <= 150 MB met"
        );
        assert!(own_line(400_000_000, 60.0, 210 << 20, 55 << 20).ends_with("targets: CPU <= 5% not met, memory <= 150 MB not met"));
    }

    #[test]
    fn gpu_memory() {
        assert_eq!(super::gpu_line(Some(42)), "rs-replay GPU memory: 42 MB at most (dedicated memory, this program only)");
        assert_eq!(super::gpu_line(None), "rs-replay GPU memory: not reported by the adapter");
    }

    #[test]
    fn resampling() {
        let tone = |rate: u32, frames: usize| -> Vec<f32> {
            (0..frames)
                .flat_map(|i| {
                    let x = (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5;
                    [x, x]
                })
                .collect()
        };
        // 48 kHz passes through
        let mut r = Resampler::new(48_000);
        assert_eq!(r.run(&[0.5, -0.5]), vec![16383, -16383]);
        // one second in 10 ms pieces gives one second at 48 kHz, for each common device rate
        for rate in [44_100u32, 96_000, 192_000, 32_000] {
            let mut r = Resampler::new(rate);
            let all = tone(rate, rate as usize);
            let piece = rate as usize / 100 * 2;
            let out: Vec<i16> = all.chunks(piece).flat_map(|c| r.run(c)).collect();
            let frames = out.len() / 2;
            assert!((47_990..=48_000).contains(&frames), "{rate}: {frames}");
            // still a 440 Hz tone at the same level: peak about half scale, no jumps between pieces
            let peak = out.iter().map(|x| x.unsigned_abs()).max().unwrap();
            assert!((16_000..=16_400).contains(&peak), "{rate}: peak {peak}");
            let jump = out.chunks(2).collect::<Vec<_>>().windows(2).map(|w| (w[1][0] as i32 - w[0][0] as i32).abs()).max().unwrap();
            assert!(jump < 1_000, "{rate}: jump {jump}");
        }
    }
}

/// alpha.230: `--keep 20g` / `500m`: a size in bytes.
pub fn parse_keep(v: &str) -> Option<u64> {
    let v = v.trim().to_ascii_lowercase();
    let (n, mul) = match v.strip_suffix('g') {
        Some(n) => (n, 1u64 << 30),
        None => (v.strip_suffix('m')?, 1u64 << 20),
    };
    n.parse::<u64>().ok().filter(|n| *n > 0).map(|n| n * mul)
}

/// alpha.230: which replays and screenshots to delete so the rest fit in `keep` bytes, oldest first; files are
/// (name, bytes, modified as any increasing number). Only WinRust's own replay-*.mp4 and shot-*.png are considered.
pub fn tidy_plan(files: &[(String, u64, u64)], keep: u64) -> Vec<String> {
    let mut f: Vec<&(String, u64, u64)> = files
        .iter()
        .filter(|x| (x.0.starts_with("replay-") && x.0.ends_with(".mp4")) || (x.0.starts_with("shot-") && x.0.ends_with(".png")))
        .collect();
    f.sort_by_key(|x| x.2);
    let mut total: u64 = f.iter().map(|x| x.1).sum();
    let mut out = vec![];
    for x in f {
        if total <= keep {
            break;
        }
        total -= x.1;
        out.push(x.0.clone());
    }
    out
}

/// alpha.229: the program part of a replay's file name, from the foreground program's exe: "-VALORANT" for
/// VALORANT-Win64-Shipping.exe; empty for the desktop, WinRust's own programs or no program.
pub fn name_part(exe: Option<&str>) -> String {
    let Some(e) = exe else { return String::new() };
    let stem = e.strip_suffix(".exe").or_else(|| e.strip_suffix(".EXE")).unwrap_or(e);
    let stem = stem.split("-Win64-").next().unwrap_or(stem);
    let low = stem.to_ascii_lowercase();
    if ["explorer", "topbar", "rs-shell", "rust-explorer", "searchhost", "shellexperiencehost"].contains(&low.as_str())
        || low.starts_with("rs-")
    {
        return String::new();
    }
    let clean: String = stem.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(40).collect();
    if clean.is_empty() { String::new() } else { format!("-{clean}") }
}

/// alpha.228: a warning when a drive has room for fewer than three saves of `len_s` seconds at `mbps` (with sound),
/// so a save does not fail in the middle of a game for want of space. None when there is room.
pub fn space_note(free_bytes: u64, mbps: u32, len_s: u32) -> Option<String> {
    let one = (mbps as u64 * 1_000_000 / 8 + 24_000) * len_s as u64;
    (free_bytes < one * 3).then(|| {
        format!(
            "only {} MB free, room for {} save(s) of about {} MB each; free some space or use --dir on another drive",
            free_bytes / 1_000_000,
            free_bytes / one.max(1),
            one / 1_000_000
        )
    })
}

#[cfg(test)]
mod space_tests {
    #[test]
    fn tidy() {
        assert_eq!(super::parse_keep("20g"), Some(20 << 30));
        assert_eq!(super::parse_keep("500M"), Some(500 << 20));
        assert_eq!(super::parse_keep("0g"), None);
        let f = |n: &str, b: u64, t: u64| (n.to_string(), b, t);
        let files = [f("replay-3.mp4", 300, 3), f("replay-1.mp4", 300, 1), f("shot-2.png", 10, 2), f("notes.txt", 999, 0)];
        assert_eq!(super::tidy_plan(&files, 300), ["replay-1.mp4", "shot-2.png"]);
        assert_eq!(super::tidy_plan(&files, 400), ["replay-1.mp4"]);
        assert!(super::tidy_plan(&files, 1000).is_empty());
    }

    #[test]
    fn name_part() {
        assert_eq!(super::name_part(Some("VALORANT-Win64-Shipping.exe")), "-VALORANT");
        assert_eq!(super::name_part(Some("cs2.exe")), "-cs2");
        assert_eq!(super::name_part(Some("explorer.exe")), "");
        assert_eq!(super::name_part(Some("rs-session.exe")), "");
        assert_eq!(super::name_part(None), "");
    }

    #[test]
    fn space_note() {
        // 20 Mbit/s for 120 s: about 302 MB a save
        assert!(super::space_note(500_000_000, 20, 120).unwrap().starts_with("only 500 MB free, room for 1 save(s) of about 302 MB each"));
        assert_eq!(super::space_note(10_000_000_000, 20, 120), None);
    }
}

#[cfg(test)]
mod res_tests {
    use super::{out_size, parse_res};
    #[test]
    fn res() {
        assert_eq!(parse_res("native"), Ok(None));
        assert_eq!(parse_res("720p"), Ok(Some(720)));
        assert_eq!(parse_res("1080"), Ok(Some(1080)));
        assert!(parse_res("100").is_err() && parse_res("x").is_err());
        assert_eq!(out_size((1280, 960), Some(720)), (960, 720));
        assert_eq!(out_size((2560, 1440), Some(1080)), (1920, 1080));
        assert_eq!(out_size((1920, 1080), Some(1080)), (1920, 1080));
        assert_eq!(out_size((1920, 1080), Some(1440)), (1920, 1080));
        assert_eq!(out_size((1024, 768), Some(600)), (800, 600));
        assert_eq!(out_size((1366, 768), Some(720)), (1280, 720));
        assert_eq!(out_size((1920, 1080), None), (1920, 1080));
    }
}
