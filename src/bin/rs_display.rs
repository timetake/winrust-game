//! rs-display: play 4:3 games stretched to fill a 16:9 screen in exclusive fullscreen, with fast Alt+Tab.
//!
//! The primary display's desktop is set to the game's resolution and the GPU stretches it to the panel (Windows' display
//! configuration API, CCD). The signal to the monitor stays at its native resolution and refresh rate, and every other
//! display keeps its signal; their desktops are only moved so they still touch the primary one. When the game then takes
//! exclusive fullscreen at the same resolution and refresh rate, there is no mode change, so Alt+Tab has none either.
//!
//! `rs-display status`             every active display: desktop size, signal, scaling
//! `rs-display modes`              desktop sizes the primary display offers
//! `rs-display set 1280x960`       primary desktop to that size, stretched (the original is saved first)
//! `rs-display restore`            back to the saved configuration
//!
//! Nothing is written to Windows' display database: after a restart or a monitor replug the original comes back anyway.

#[cfg(windows)]
fn main() {
    std::process::exit(win::main(std::env::args().skip(1).collect()));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("rs-display runs on Windows only");
}

#[cfg(windows)]
mod win {
    use std::path::PathBuf;
    use std::time::Instant;
    use windows_sys::Win32::Devices::Display::*;
    use windows_sys::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW};
    use winrust_game::display::{View, aspect, parse_size, resize};

    type Config = (Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>);

    fn query() -> Result<Config, String> {
        unsafe {
            let (mut np, mut nm) = (0u32, 0u32);
            let r = GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm);
            if r != 0 {
                return Err(format!("GetDisplayConfigBufferSizes: error {r}"));
            }
            let mut p = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
            let mut m = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
            let r = QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, p.as_mut_ptr(), &mut nm, m.as_mut_ptr(), std::ptr::null_mut());
            if r != 0 {
                return Err(format!("QueryDisplayConfig: error {r}"));
            }
            p.truncate(np as usize);
            m.truncate(nm as usize);
            Ok((p, m))
        }
    }

    fn apply((p, m): &Config) -> Result<u128, String> {
        let t = Instant::now();
        let flags = SDC_APPLY | SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES;
        let r = unsafe { SetDisplayConfig(p.len() as u32, p.as_ptr(), m.len() as u32, m.as_ptr(), flags) };
        if r != 0 {
            return Err(format!("SetDisplayConfig: error {r}"));
        }
        Ok(t.elapsed().as_millis())
    }

    fn src_idx(p: &DISPLAYCONFIG_PATH_INFO) -> usize {
        unsafe { p.sourceInfo.Anonymous.modeInfoIdx as usize }
    }
    fn src(c: &Config, i: usize) -> DISPLAYCONFIG_SOURCE_MODE {
        unsafe { c.1[src_idx(&c.0[i])].Anonymous.sourceMode }
    }
    /// The signal sent to the monitor: active size and refresh rate (Hz × 1000).
    fn signal(c: &Config, i: usize) -> (u32, u32, u64) {
        let s = unsafe { c.1[c.0[i].targetInfo.Anonymous.modeInfoIdx as usize].Anonymous.targetMode.targetVideoSignalInfo };
        let hz = s.vSyncFreq.Numerator as u64 * 1000 / s.vSyncFreq.Denominator.max(1) as u64;
        (s.activeSize.cx, s.activeSize.cy, hz)
    }
    fn gdi_name(p: &DISPLAYCONFIG_PATH_INFO) -> String {
        let mut n = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
        n.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
        n.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
        n.header.adapterId = p.sourceInfo.adapterId;
        n.header.id = p.sourceInfo.id;
        unsafe { DisplayConfigGetDeviceInfo(&mut n.header) };
        let len = n.viewGdiDeviceName.iter().position(|&c| c == 0).unwrap_or(32);
        String::from_utf16_lossy(&n.viewGdiDeviceName[..len])
    }
    fn primary(c: &Config) -> Option<usize> {
        (0..c.0.len()).find(|&i| {
            let s = src(c, i);
            s.position.x == 0 && s.position.y == 0
        })
    }
    fn scaling(s: DISPLAYCONFIG_SCALING) -> &'static str {
        match s {
            DISPLAYCONFIG_SCALING_IDENTITY => "identity",
            DISPLAYCONFIG_SCALING_CENTERED => "centered",
            DISPLAYCONFIG_SCALING_STRETCHED => "stretched",
            DISPLAYCONFIG_SCALING_ASPECTRATIOCENTEREDMAX => "keep aspect",
            DISPLAYCONFIG_SCALING_CUSTOM => "custom",
            _ => "preferred",
        }
    }

    fn status(c: &Config) {
        let p = primary(c);
        for i in 0..c.0.len() {
            let (s, (sw, sh, hz)) = (src(c, i), signal(c, i));
            println!(
                "{}{:<14} desktop {}x{} ({}) at {},{}  signal {sw}x{sh} @ {}.{:03} Hz  scaling {}",
                if Some(i) == p { "* " } else { "  " },
                gdi_name(&c.0[i]),
                s.width,
                s.height,
                aspect(s.width, s.height),
                s.position.x,
                s.position.y,
                hz / 1000,
                hz % 1000,
                scaling(c.0[i].targetInfo.scaling)
            );
        }
    }

    /// Prints which displays' signals changed between two configurations (a changed signal is what blanks a screen).
    fn compare(a: &Config, b: &Config) -> bool {
        let mut same = true;
        for i in 0..a.0.len().min(b.0.len()) {
            let (x, y) = (signal(a, i), signal(b, i));
            let name = gdi_name(&b.0[i]);
            if x == y {
                println!("{name}: signal unchanged");
            } else {
                same = false;
                println!("{name}: SIGNAL CHANGED {}x{}@{} -> {}x{}@{}", x.0, x.1, x.2, y.0, y.1, y.2);
            }
        }
        same && a.0.len() == b.0.len()
    }

    fn saved() -> PathBuf {
        PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join(r"WinRust\display-restore.bin")
    }

    fn save((p, m): &Config) -> Result<(), String> {
        let mut b = vec![];
        b.extend((p.len() as u32).to_le_bytes());
        b.extend((m.len() as u32).to_le_bytes());
        unsafe {
            b.extend_from_slice(std::slice::from_raw_parts(p.as_ptr().cast::<u8>(), size_of_val(p.as_slice())));
            b.extend_from_slice(std::slice::from_raw_parts(m.as_ptr().cast::<u8>(), size_of_val(m.as_slice())));
        }
        std::fs::create_dir_all(saved().parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(saved(), b).map_err(|e| format!("{}: {e}", saved().display()))
    }

    fn load() -> Result<Config, String> {
        let b = std::fs::read(saved()).map_err(|_| "nothing to restore".to_owned())?;
        let n = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize;
        let (np, nm) = (n(0), n(4));
        let (ps, ms) = (size_of::<DISPLAYCONFIG_PATH_INFO>(), size_of::<DISPLAYCONFIG_MODE_INFO>());
        if b.len() != 8 + np * ps + nm * ms {
            return Err(format!("{}: wrong size", saved().display()));
        }
        let mut p = vec![DISPLAYCONFIG_PATH_INFO::default(); np];
        let mut m = vec![DISPLAYCONFIG_MODE_INFO::default(); nm];
        unsafe {
            std::ptr::copy_nonoverlapping(b[8..].as_ptr(), p.as_mut_ptr().cast::<u8>(), np * ps);
            std::ptr::copy_nonoverlapping(b[8 + np * ps..].as_ptr(), m.as_mut_ptr().cast::<u8>(), nm * ms);
        }
        Ok((p, m))
    }

    fn run(args: &[String]) -> Result<i32, String> {
        match args.first().map(String::as_str) {
            Some("--version") => println!("rs-display {}", env!("CARGO_PKG_VERSION")),
            Some("status") => status(&query()?),
            Some("modes") => {
                let c = query()?;
                let p = primary(&c).ok_or("no primary display")?;
                let name: Vec<u16> = gdi_name(&c.0[p]).encode_utf16().chain([0]).collect();
                let mut sizes = vec![];
                let mut dm = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
                let mut i = 0;
                while i != ENUM_CURRENT_SETTINGS && unsafe { EnumDisplaySettingsW(name.as_ptr(), i, &mut dm) } != 0 {
                    sizes.push((dm.dmPelsWidth, dm.dmPelsHeight));
                    i += 1;
                }
                sizes.sort_by(|a, b| b.cmp(a));
                sizes.dedup();
                for (w, h) in sizes {
                    let a = aspect(w, h);
                    println!("{w}x{h}  {a}{}", if a == "4:3" { "  <- 4:3" } else { "" });
                }
            }
            Some("set") => {
                let (w, h) = args.get(1).and_then(|s| parse_size(s)).ok_or("usage: rs-display set 1280x960")?;
                let before = query()?;
                let p = primary(&before).ok_or("no primary display")?;
                if !saved().exists() {
                    save(&before)?; // keep the first original if set runs twice
                }
                let mut c = before.clone();
                let idx: Vec<usize> = c.0.iter().map(src_idx).collect();
                let mut views: Vec<View> = idx
                    .iter()
                    .map(|&j| {
                        let s = unsafe { c.1[j].Anonymous.sourceMode };
                        View { x: s.position.x, y: s.position.y, w: s.width, h: s.height }
                    })
                    .collect();
                let moved = resize(&mut views, p, w, h);
                for (k, &j) in idx.iter().enumerate() {
                    let s = unsafe { &mut c.1[j].Anonymous.sourceMode };
                    (s.position.x, s.position.y, s.width, s.height) = (views[k].x, views[k].y, views[k].w, views[k].h);
                }
                c.0[p].targetInfo.scaling = DISPLAYCONFIG_SCALING_STRETCHED;
                let ms = apply(&c)?;
                let after = query()?;
                println!("primary desktop {w}x{h} ({}), stretched; applied in {ms} ms", aspect(w, h));
                for k in moved {
                    println!("{}: desktop moved to stay next to the primary display", gdi_name(&c.0[k]));
                }
                let same = compare(&before, &after);
                let (_, _, hz) = signal(&after, p);
                println!(
                    "in the game: {w}x{h}, fullscreen, {}.{:03} Hz (the same refresh rate, or Windows changes mode again)",
                    hz / 1000,
                    hz % 1000
                );
                return Ok(i32::from(!same));
            }
            Some("restore") => {
                let before = query()?;
                let orig = load()?;
                let ms = match apply(&orig) {
                    Ok(ms) => ms,
                    // a display was plugged or unplugged since `set`: fall back to Windows' saved configuration
                    Err(e) => {
                        println!("{e}; using Windows' saved display configuration");
                        let t = Instant::now();
                        let r = unsafe { SetDisplayConfig(0, std::ptr::null(), 0, std::ptr::null(), SDC_APPLY | SDC_USE_DATABASE_CURRENT) };
                        if r != 0 {
                            return Err(format!("SetDisplayConfig (database): error {r}"));
                        }
                        t.elapsed().as_millis()
                    }
                };
                let _ = std::fs::remove_file(saved());
                println!("restored in {ms} ms");
                compare(&before, &query()?);
            }
            _ => {
                eprintln!("usage: rs-display status | modes | set <width>x<height> | restore");
                return Ok(2);
            }
        }
        Ok(0)
    }

    pub fn main(args: Vec<String>) -> i32 {
        run(&args).unwrap_or_else(|e| {
            eprintln!("rs-display: {e}");
            1
        })
    }
}
