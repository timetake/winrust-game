//! rs-display: play 4:3 games stretched to fill a 16:9 screen in exclusive fullscreen, with fast Alt+Tab.
//!
//! The primary display's desktop is set to the game's resolution and the GPU stretches it to the panel (Windows' display
//! configuration API, CCD). The signal to the monitor stays at its native resolution and refresh rate, and every other
//! display keeps its signal; their desktops are only moved so they still touch the primary one. When the game then takes
//! exclusive fullscreen at the same resolution and refresh rate, there is no mode change, so Alt+Tab has none either.
//!
//! `rs-display status`             every active display: desktop size, signal, scaling, and HDR on or off (alpha.83)
//! `rs-display modes`              desktop sizes the primary display offers
//! `rs-display set 1280x960`       primary desktop to that size, stretched (the original is saved first)
//! `rs-display set 1280x960 --keep-aspect`   the same, but 4:3 kept with bars at the sides instead of stretched (alpha.107)
//! `rs-display restore`            back to the saved configuration
//! `rs-display game [file.ini] [1280x960]`  (alpha.159, read-only) the game's own GameUserSettings.ini (Valorant's newest
//!                                  by default) against the stretched desktop: resolution, fullscreen mode, letterbox
//! `rs-display watch [--secs N]`   (v1.4) until Ctrl+C or N seconds: every display configuration change, with the time
//!     and, per display, what changed. A SIGNAL change is a monitor going black (the flicker); a desktop, place or
//!     scaling change alone is not. Run it, then Alt+Tab in and out of the game: it shows which screen changed mode.
//!     The same lines go to %LOCALAPPDATA%\WinRust\display-watch.txt (each run starts it afresh).
//!
//! Nothing is written to Windows' display database: after a restart or a monitor replug the original comes back anyway.

#[cfg(windows)]
fn main() {
    winrust_game::quiet_closed_pipe();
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
    use winrust_game::display::{
        Disp, View, alt_tabs, aspect, changes, hdr_changes, main_refresh, parse_size, pictures, resize, second_screens, verdict,
    };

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

    /// The configuration with the primary desktop at w x h (the others moved to stay next to it) and the GPU scaling it
    /// to the monitor's own mode: stretched, or 4:3 kept with bars. Returns which other displays moved.
    fn sized(before: &Config, p: usize, w: u32, h: u32, keep: bool) -> (Config, Vec<usize>) {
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
        c.0[p].targetInfo.scaling = if keep { DISPLAYCONFIG_SCALING_ASPECTRATIOCENTEREDMAX } else { DISPLAYCONFIG_SCALING_STRETCHED };
        (c, moved)
    }

    /// As `apply`, and Windows keeps it in its display database (SDC_SAVE_TO_DATABASE) for this set of monitors.
    fn apply_saved((p, m): &Config) -> Result<(), String> {
        let flags = SDC_APPLY | SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES | SDC_SAVE_TO_DATABASE;
        match unsafe { SetDisplayConfig(p.len() as u32, p.as_ptr(), m.len() as u32, m.as_ptr(), flags) } {
            0 => Ok(()),
            r => Err(format!("SetDisplayConfig (save): error {r}")),
        }
    }

    /// ROADMAP 9 (alpha.256): switches the main display to w x h the way most games do (ChangeDisplaySettingsEx with
    /// CDS_FULLSCREEN, no scaling asked for, the same refresh rate), reads the scaling and the signal Windows chose,
    /// then lets Windows put the desktop back. Microsoft's "Scaling the desktop image" page: with no scaling asked for
    /// (DM_DISPLAYFIXEDOUTPUT not set, as DirectX 9 and DXGI_MODE_SCALING_UNSPECIFIED games do), the scaling comes from
    /// Windows' database for the connected monitors when it has an entry, else the adapter's default.
    fn try_switch(w: u32, h: u32) -> Result<(String, (u32, u32, u64)), String> {
        use windows_sys::Win32::Graphics::Gdi::{
            CDS_FULLSCREEN, ChangeDisplaySettingsExW, DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY, DM_PELSHEIGHT, DM_PELSWIDTH,
        };
        let c = query()?;
        let p = primary(&c).ok_or("no primary display")?;
        let name: Vec<u16> = gdi_name(&c.0[p]).encode_utf16().chain([0]).collect();
        let (_, _, hz) = signal(&c, p);
        let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
        dm.dmSize = size_of::<DEVMODEW>() as u16;
        dm.dmPelsWidth = w;
        dm.dmPelsHeight = h;
        dm.dmDisplayFrequency = ((hz + 500) / 1000) as u32;
        dm.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
        let r = unsafe { ChangeDisplaySettingsExW(name.as_ptr(), &dm, std::ptr::null_mut(), CDS_FULLSCREEN, std::ptr::null()) };
        if r != DISP_CHANGE_SUCCESSFUL {
            return Err(format!("{w}x{h} at {} Hz: the display does not take it (ChangeDisplaySettingsEx {r})", dm.dmDisplayFrequency));
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
        let now = query()?;
        let q = primary(&now).ok_or("no primary display")?;
        let got = (scaling(now.0[q].targetInfo.scaling).to_owned(), signal(&now, q));
        unsafe { ChangeDisplaySettingsExW(name.as_ptr(), std::ptr::null(), std::ptr::null_mut(), 0, std::ptr::null()) };
        std::thread::sleep(std::time::Duration::from_secs(1));
        Ok(got)
    }

    fn prepared() -> PathBuf {
        saved().with_file_name("display-prepared.txt")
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

    /// GDI names (\\.\DISPLAY1 ...) of the displays where HDR is on: the output's color space is the HDR one (ST.2084,
    /// BT.2020), as Microsoft's "Use DirectX with Advanced Color" page says to check with IDXGIOutput6::GetDesc1. An SDR
    /// game in exclusive fullscreen on such a display may switch it out of HDR, which blanks it; worth knowing when a
    /// screen flickers on Alt+Tab. None when DXGI is not there.
    /// GDI names (\\.\DISPLAYn) of the outputs that pass `test`, or None without DXGI.
    fn outputs(test: impl Fn(&windows::Win32::Graphics::Dxgi::IDXGIOutput) -> bool) -> Option<Vec<String>> {
        use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
        let mut on = vec![];
        unsafe {
            let f: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            let mut a = 0;
            while let Ok(adapter) = f.EnumAdapters1(a) {
                a += 1;
                let mut o = 0;
                while let Ok(out) = adapter.EnumOutputs(o) {
                    o += 1;
                    let Ok(d) = out.GetDesc() else { continue };
                    if test(&out) {
                        let n = d.DeviceName.iter().position(|&c| c == 0).unwrap_or(32);
                        on.push(String::from_utf16_lossy(&d.DeviceName[..n]));
                    }
                }
            }
        }
        Some(on)
    }

    /// Outputs showing HDR now: colour space ST.2084 with BT.2020 (IDXGIOutput6::GetDesc1).
    fn hdr_displays() -> Option<Vec<String>> {
        use windows::Win32::Graphics::Dxgi::Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
        use windows::Win32::Graphics::Dxgi::IDXGIOutput6;
        use windows::core::Interface;
        outputs(|o| {
            unsafe { o.cast::<IDXGIOutput6>().and_then(|x| x.GetDesc1()) }
                .is_ok_and(|d| d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020)
        })
    }

    /// Outputs whose driver supports multiplane overlays (IDXGIOutput2::SupportsOverlays); read only.
    fn overlay_displays() -> Option<Vec<String>> {
        use windows::Win32::Graphics::Dxgi::IDXGIOutput2;
        use windows::core::Interface;
        outputs(|o| o.cast::<IDXGIOutput2>().is_ok_and(|x| unsafe { x.SupportsOverlays() }.as_bool()))
    }

    /// alpha.220: the highest refresh rate the display offers at this size (its own mode list), read only.
    fn max_refresh(gdi: &str, w: u32, h: u32) -> Option<u32> {
        let name: Vec<u16> = gdi.encode_utf16().chain([0]).collect();
        let mut dm = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        let (mut i, mut best) = (0, None);
        while i != ENUM_CURRENT_SETTINGS && unsafe { EnumDisplaySettingsW(name.as_ptr(), i, &mut dm) } != 0 {
            if (dm.dmPelsWidth, dm.dmPelsHeight) == (w, h) {
                best = best.max(Some(dm.dmDisplayFrequency));
            }
            i += 1;
        }
        best
    }

    fn status(c: &Config) {
        let p = primary(c);
        let (hdr, mpo) = (hdr_displays(), overlay_displays());
        let has = |l: &Option<Vec<String>>, i: usize, y: &'static str, n: &'static str| match l {
            Some(l) if l.iter().any(|x| *x == gdi_name(&c.0[i])) => y,
            Some(_) => n,
            None => "unknown",
        };
        for i in 0..c.0.len() {
            let (s, (sw, sh, hz)) = (src(c, i), signal(c, i));
            println!(
                "{}{:<14} desktop {}x{} ({}) at {},{}  signal {sw}x{sh} @ {}.{:03} Hz  scaling {}  HDR {}  MPO {}",
                if Some(i) == p { "* " } else { "  " },
                gdi_name(&c.0[i]),
                s.width,
                s.height,
                aspect(s.width, s.height),
                s.position.x,
                s.position.y,
                hz / 1000,
                hz % 1000,
                scaling(c.0[i].targetInfo.scaling),
                has(&hdr, i, "on", "off"),
                has(&mpo, i, "yes", "no"),
            );
            if let Some(n) = winrust_game::display::refresh_note(&gdi_name(&c.0[i]), hz, max_refresh(&gdi_name(&c.0[i]), sw, sh), sw, sh) {
                println!("  {n}");
            }
        }
        // alpha.103: whether the system allows tearing (DXGI_FEATURE_PRESENT_ALLOW_TEARING): Microsoft's condition for
        // variable refresh in windowed and borderless games; read only
        println!(
            "tearing allowed (variable refresh in windowed games): {}",
            match tearing() {
                Some(true) => "yes",
                Some(false) => "no",
                None => "unknown",
            }
        );
        // alpha.163: hardware-accelerated GPU scheduling per GPU, from the graphics kernel; read only
        let g = winrust_game::gpu::scheduling();
        println!(
            "hardware-accelerated GPU scheduling: {} ({})",
            winrust_game::gpu_word(&g),
            g.iter()
                .enumerate()
                .map(|(i, (sup, on))| format!(
                    "GPU {i}: {}",
                    if *on {
                        "on"
                    } else if *sup {
                        "off"
                    } else {
                        "not supported"
                    }
                ))
                .collect::<Vec<_>>()
                .join(", ")
        );
        // alpha.232: the two Windows switches each session records, read only, so one status shows all that bears on
        // the game's presentation
        println!(
            "optimizations for windowed games: {}; Game Mode: {}",
            winrust_game::gpu::windowed_optimizations(
                winrust_common::reg::get_text(r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences", "DirectXUserGlobalSettings")
                    .as_deref()
            ),
            match winrust_common::reg::get_dword(r"HKCU\Software\Microsoft\GameBar", "AutoGameModeEnabled") {
                Some(0) => "off",
                Some(_) => "on",
                None => "default",
            }
        );
    }

    fn tearing() -> Option<bool> {
        use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_FEATURE_PRESENT_ALLOW_TEARING, IDXGIFactory5};
        let mut allow = 0i32;
        unsafe {
            let f: IDXGIFactory5 = CreateDXGIFactory1().ok()?;
            f.CheckFeatureSupport(DXGI_FEATURE_PRESENT_ALLOW_TEARING, (&mut allow as *mut i32).cast(), 4).ok()?;
        }
        Some(allow != 0)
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

    fn displays(c: &Config) -> Vec<Disp> {
        (0..c.0.len())
            .map(|i| {
                let s = src(c, i);
                Disp {
                    name: gdi_name(&c.0[i]),
                    desk: View { x: s.position.x, y: s.position.y, w: s.width, h: s.height },
                    signal: signal(c, i),
                    scaling: scaling(c.0[i].targetInfo.scaling),
                }
            })
            .collect()
    }

    const WM_LOOK: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 1;

    unsafe extern "system" fn wndproc(h: windows_sys::Win32::Foundation::HWND, m: u32, w: usize, l: isize) -> isize {
        use windows_sys::Win32::UI::WindowsAndMessaging::{DefWindowProcW, PostMessageW, WM_DISPLAYCHANGE};
        if m == WM_DISPLAYCHANGE {
            // sent, not posted: look from the message loop
            unsafe { PostMessageW(h, WM_LOOK, 0, 0) };
        }
        unsafe { DefWindowProcW(h, m, w, l) }
    }

    /// A hidden top-level window (message-only windows get no broadcasts) and its loop: one look per WM_DISPLAYCHANGE.
    /// Uses no CPU while nothing changes.
    static T0: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    static SWITCHES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    /// The timeline for the verdict: `None` = a program came to the front.
    static LOG: std::sync::Mutex<Vec<(u128, Option<String>)>> = std::sync::Mutex::new(Vec::new());
    // ROADMAP 10 (alpha.254): when the main screen showed a new picture, ms since T0 (`watch --picture`)
    static PICS: std::sync::Mutex<Vec<u128>> = std::sync::Mutex::new(Vec::new());
    static PICS_STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// Watches the main screen with Desktop Duplication and notes the time of every new picture (LastPresentTime, on the
    /// QPC clock that Instant also uses). It takes no frame data (releases each frame at once) and touches no program;
    /// whether duplication itself changes how a fullscreen game presents needs a physical-machine check. A mode change
    /// ends the duplication: it is started again every 20 ms until it works, and those gaps count as no picture.
    fn picture_thread() -> std::thread::JoinHandle<String> {
        std::thread::spawn(|| {
            use windows::Win32::Foundation::HMODULE;
            use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
            use windows::Win32::Graphics::Direct3D11::*;
            use windows::Win32::Graphics::Dxgi::*;
            use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
            use windows::core::Interface;
            let t0 = *T0.get_or_init(Instant::now);
            let (mut q0, mut f) = (0i64, 0i64);
            unsafe {
                let _ = QueryPerformanceCounter(&mut q0);
                let _ = QueryPerformanceFrequency(&mut f);
            }
            // QPC of T0: now minus the time since T0
            let q0 = q0 - (t0.elapsed().as_nanos() as i64).saturating_mul(f) / 1_000_000_000;
            let open = || -> windows::core::Result<(IDXGIOutput1, ID3D11Device)> {
                unsafe {
                    let fac: IDXGIFactory1 = CreateDXGIFactory1()?;
                    let mut a = 0;
                    while let Ok(adapter) = fac.EnumAdapters1(a) {
                        a += 1;
                        let mut o = 0;
                        while let Ok(output) = adapter.EnumOutputs(o) {
                            o += 1;
                            let d = output.GetDesc()?;
                            if d.DesktopCoordinates.left != 0 || d.DesktopCoordinates.top != 0 || !d.AttachedToDesktop.as_bool() {
                                continue;
                            }
                            let mut dev = None;
                            D3D11CreateDevice(
                                &adapter,
                                D3D_DRIVER_TYPE_UNKNOWN,
                                HMODULE::default(),
                                D3D11_CREATE_DEVICE_FLAG(0),
                                None,
                                D3D11_SDK_VERSION,
                                Some(&mut dev),
                                None,
                                None,
                            )?;
                            return Ok((output.cast()?, dev.ok_or_else(|| windows::core::Error::from_hresult(DXGI_ERROR_NOT_FOUND))?));
                        }
                    }
                    Err(DXGI_ERROR_NOT_FOUND.into())
                }
            };
            let Ok((out, dev)) = open() else { return "picture: no main screen to watch (Desktop Duplication unavailable)".into() };
            let (mut dup, mut lost) = (None::<IDXGIOutputDuplication>, 0u32);
            while !PICS_STOP.load(std::sync::atomic::Ordering::Relaxed) {
                let Some(d) = &dup else {
                    match unsafe { out.DuplicateOutput(&dev) } {
                        Ok(d) => dup = Some(d),
                        Err(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
                    }
                    continue;
                };
                let (mut info, mut res) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
                match unsafe { d.AcquireNextFrame(100, &mut info, &mut res) } {
                    Ok(()) => {
                        if info.LastPresentTime != 0 && f > 0 {
                            PICS.lock().unwrap().push(((info.LastPresentTime - q0).max(0) as u128) * 1000 / f as u128);
                        }
                        let _ = unsafe { d.ReleaseFrame() };
                    }
                    Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => {}
                    Err(_) => {
                        lost += 1;
                        dup = None;
                    }
                }
            }
            format!("picture: {} new pictures on the main screen, duplication restarted {lost} time(s)", PICS.lock().unwrap().len())
        })
    }

    /// alpha.70: one keyboard report from raw input (read only, the same way a key overlay does; nothing is sent or
    /// blocked). Only Alt and Tab are looked at and nothing about other keys is kept. Returns true when Alt was let go
    /// after a Tab, the moment Windows switches. `state`: (Alt held, Tab pressed while it was).
    fn alt_tab(l: isize, state: &mut (bool, bool)) -> bool {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_MENU, VK_TAB};
        use windows_sys::Win32::UI::Input::{GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTHEADER, RID_INPUT, RIM_TYPEKEYBOARD};
        let mut raw: RAWINPUT = unsafe { std::mem::zeroed() };
        let mut size = size_of::<RAWINPUT>() as u32;
        let got = unsafe {
            GetRawInputData(l as HRAWINPUT, RID_INPUT, (&mut raw as *mut RAWINPUT).cast(), &mut size, size_of::<RAWINPUTHEADER>() as u32)
        };
        if got == u32::MAX || raw.header.dwType != RIM_TYPEKEYBOARD {
            return false;
        }
        let k = unsafe { raw.data.keyboard };
        let up = k.Flags & 1 != 0; // RI_KEY_BREAK
        match k.VKey {
            v if v == VK_MENU => {
                let switched = up && state.0 && state.1;
                *state = if up { (false, false) } else { (true, state.1 && state.0) };
                switched
            }
            v if v == VK_TAB && !up && state.0 => {
                state.1 = true;
                false
            }
            _ => false,
        }
    }

    /// Which program came to the front, and whether its window covers a whole screen (a fullscreen game), so the display
    /// changes line up with each Alt+Tab.
    /// The watch log: every line also goes to %LOCALAPPDATA%\WinRust\display-watch.txt (written as it comes, so Ctrl+C
    /// keeps it), for baseline.cmd to pack.
    fn watch_log() -> PathBuf {
        PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join(r"WinRust\display-watch.txt")
    }

    fn say(l: &str) {
        use std::io::Write;
        println!("{l}");
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(watch_log()) {
            let _ = writeln!(f, "{l}");
        }
    }

    unsafe extern "system" fn on_foreground(
        _: windows_sys::Win32::UI::Accessibility::HWINEVENTHOOK,
        _: u32,
        hwnd: windows_sys::Win32::Foundation::HWND,
        _: i32,
        _: i32,
        _: u32,
        _: u32,
    ) {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFOEXW, MonitorFromWindow};
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, GetWindowThreadProcessId};
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        let exe = winrust_common::proc::list().into_iter().find(|p| p.0 == pid).map_or_else(|| format!("pid {pid}"), |p| p.1);
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let mut mi: MONITORINFOEXW = unsafe { std::mem::zeroed() };
        mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let covers = unsafe {
            GetWindowRect(hwnd, &mut r) != 0
                && GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), (&mut mi as *mut MONITORINFOEXW).cast()) != 0
        } && {
            let m = mi.monitorInfo.rcMonitor;
            (r.left, r.top, r.right, r.bottom) == (m.left, m.top, m.right, m.bottom)
        };
        let screen = if covers {
            let n = mi.szDevice.iter().position(|&c| c == 0).unwrap_or(32);
            format!(", covers {}", String::from_utf16_lossy(&mi.szDevice[..n]))
        } else {
            String::new()
        };
        SWITCHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let t = T0.get().map_or(0, |t| t.elapsed().as_millis());
        say(&format!("+{}.{:03} s  front: {exe}{screen}", t / 1000, t % 1000));
        LOG.lock().unwrap().push((t, None));
    }

    fn watch(secs: Option<u32>, until: Option<PathBuf>, picture: bool) -> Result<i32, String> {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let mut last = displays(&query()?);
        let t0 = *T0.get_or_init(Instant::now);
        let _ = std::fs::create_dir_all(watch_log().parent().unwrap_or(std::path::Path::new(".")));
        let _ = std::fs::write(watch_log(), "");
        say(&format!(
            "watching {} display(s); Alt+Tab in and out of the game now{}",
            last.len(),
            secs.map_or(" (Ctrl+C ends)".into(), |s| format!(" ({s} s)"))
        ));
        let pic = picture.then(picture_thread);
        let mut hdr = hdr_displays().unwrap_or_default();
        let mpo = overlay_displays().unwrap_or_default();
        for d in &last {
            let (w, h, hz) = d.signal;
            say(&format!(
                "  {}: desktop {}x{} at {},{}  signal {w}x{h} @ {}.{:03} Hz  scaling {}  HDR {}  MPO {}",
                d.name,
                d.desk.w,
                d.desk.h,
                d.desk.x,
                d.desk.y,
                hz / 1000,
                hz % 1000,
                d.scaling,
                if hdr.contains(&d.name) { "on" } else { "off" },
                if mpo.contains(&d.name) { "yes" } else { "no" }
            ));
        }
        let class: Vec<u16> = "rs-display-watch\0".encode_utf16().collect();
        let (mut looks, mut signals) = (0u32, 0u32);
        let keys;
        let mut presses = vec![];
        unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&wc);
            let h = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                inst,
                std::ptr::null(),
            );
            if h.is_null() {
                return Err("cannot create the watch window".into());
            }
            if let Some(s) = secs {
                SetTimer(h, 1, s.saturating_mul(1000), None);
            }
            if until.is_some() {
                SetTimer(h, 2, 1000, None);
            }
            // called on this thread while it waits for messages: no polling
            let hook = windows_sys::Win32::UI::Accessibility::SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                std::ptr::null_mut(),
                Some(on_foreground),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            // alpha.70: keyboard reports even while another program is at the front (RIDEV_INPUTSINK), to time each Alt+Tab
            let kb = windows_sys::Win32::UI::Input::RAWINPUTDEVICE {
                usUsagePage: 1,
                usUsage: 6,
                dwFlags: windows_sys::Win32::UI::Input::RIDEV_INPUTSINK,
                hwndTarget: h,
            };
            keys = windows_sys::Win32::UI::Input::RegisterRawInputDevices(&kb, 1, size_of_val(&kb) as u32) != 0;
            let mut state = (false, false);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                match msg.message {
                    WM_TIMER if msg.wParam == 2 => {
                        if until.as_ref().is_some_and(|f| f.exists()) {
                            break;
                        }
                    }
                    WM_TIMER => break,
                    WM_INPUT => {
                        if alt_tab(msg.lParam, &mut state) {
                            let t = t0.elapsed().as_millis();
                            say(&format!("+{}.{:03} s  Alt+Tab", t / 1000, t % 1000));
                            presses.push(t);
                        }
                        DispatchMessageW(&msg);
                    }
                    WM_LOOK => {
                        let now = displays(&query()?);
                        let c = changes(&last, &now);
                        if !c.is_empty() {
                            looks += 1;
                            signals += c.iter().filter(|l| l.contains("SIGNAL")).count() as u32;
                            let t = t0.elapsed().as_millis();
                            c.iter().for_each(|l| say(&format!("+{}.{:03} s  {l}", t / 1000, t % 1000)));
                            LOG.lock().unwrap().extend(c.into_iter().map(|l| (t, Some(l))));
                        }
                        // alpha.84: an HDR display switched to SDR or back (a game in exclusive fullscreen can do it)
                        let h = hdr_displays().unwrap_or_default();
                        let names: Vec<String> = now.iter().map(|d| d.name.clone()).collect();
                        let t = t0.elapsed().as_millis();
                        hdr_changes(&names, &hdr, &h).iter().for_each(|l| say(&format!("+{}.{:03} s  {l}", t / 1000, t % 1000)));
                        hdr = h;
                        last = now;
                    }
                    _ => {
                        DispatchMessageW(&msg);
                    }
                }
            }
            if !hook.is_null() {
                windows_sys::Win32::UI::Accessibility::UnhookWinEvent(hook);
            }
            DestroyWindow(h);
        }
        say(&format!(
            "{looks} change(s), {signals} signal change(s) (a signal change is a screen going black), {} program switch(es)",
            SWITCHES.load(std::sync::atomic::Ordering::Relaxed)
        ));
        let names: Vec<String> = last.iter().map(|d| d.name.clone()).collect();
        verdict(&names, &LOG.lock().unwrap()).iter().for_each(|l| say(l));
        if !keys {
            say("Alt+Tab: keyboard reports unavailable, presses not timed");
        }
        alt_tabs(&presses, &LOG.lock().unwrap()).iter().for_each(|l| say(l));
        if let Some(p) = pic {
            PICS_STOP.store(true, std::sync::atomic::Ordering::Relaxed);
            say(&p.join().unwrap_or_default());
            pictures(&presses, &LOG.lock().unwrap(), &PICS.lock().unwrap()).iter().for_each(|l| say(l));
        }
        say(&second_screens(&last, &LOG.lock().unwrap()));
        // alpha.224: whether the main screen was switched to a lower refresh rate (a game set to 60 Hz on a fast monitor)
        if let Some(l) = main_refresh(&last, &LOG.lock().unwrap()) {
            say(&l);
        }
        Ok(0)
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
            Some("--version") => println!("rs-display {}", winrust_game::BUILD),
            Some("status") => status(&query()?),
            // alpha.159: does the game's own setting match the stretched desktop? (read-only)
            Some("game") => {
                let file = match args.get(1).filter(|a| a.to_ascii_lowercase().ends_with(".ini")) {
                    Some(f) => PathBuf::from(f),
                    None => winrust_game::display::valorant_settings("valorant")
                        .ok_or(r"no GameUserSettings.ini under %LOCALAPPDATA%\VALORANT\Saved\Config")?,
                };
                let (w, h) = match args.iter().skip(1).find_map(|a| parse_size(a)) {
                    Some(s) => s,
                    None => {
                        let c = query()?;
                        let p = primary(&c).ok_or("no primary display")?;
                        let m = unsafe { c.1[src_idx(&c.0[p])].Anonymous.sourceMode };
                        (m.width, m.height)
                    }
                };
                let ini = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
                println!("{} against the desktop {w}x{h}:", file.display());
                let lines = winrust_game::display::game_settings(&ini, w, h);
                lines.iter().for_each(|l| println!("  {l}"));
                // alpha.237: Properties > Compatibility settings for the game, as Windows keeps them (not counted as a
                // mismatch: shown so a ticked box that changes how the game goes fullscreen is not missed)
                println!("{}", winrust_game::display::compat_line("VALORANT-Win64-Shipping.exe", &winrust_game::display::layers()));
                return Ok(i32::from(!lines.iter().all(|l| l.ends_with("ok"))));
            }
            Some("watch") => {
                let secs = match args.iter().position(|a| a == "--secs") {
                    Some(i) => Some(args.get(i + 1).and_then(|s| s.parse().ok()).ok_or("--secs takes whole seconds")?),
                    None => None,
                };
                // alpha.152: --until-file f ends the watch once f exists (rs-session's stop signal for a child watch)
                let until = args.iter().position(|a| a == "--until-file").and_then(|i| args.get(i + 1)).map(PathBuf::from);
                // ROADMAP 10: --picture also times the first new picture on the main screen after each Alt+Tab
                return watch(secs, until, args.iter().any(|a| a == "--picture"));
            }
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
                // --keep-aspect (alpha.107): the GPU keeps 4:3 and puts bars at the sides instead of stretching; the signal
                // stays native either way, so Alt+Tab has no mode change in both
                let keep = args.iter().any(|a| a == "--keep-aspect");
                let (c, moved) = sized(&before, p, w, h, keep);
                let ms = apply(&c)?;
                let after = query()?;
                println!(
                    "primary desktop {w}x{h} ({}), {}; applied in {ms} ms",
                    aspect(w, h),
                    if keep { "aspect kept (bars at the sides)" } else { "stretched" }
                );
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
                // alpha.86: what to try first if the screen still goes black on Alt+Tab
                let main = gdi_name(&after.0[p]);
                if hdr_displays().is_some_and(|h| h.contains(&main)) {
                    println!(
                        "{main} has HDR on: an SDR game in exclusive fullscreen may switch it to SDR and back on Alt+Tab, which blanks it; if it still goes black, try once with HDR off (Settings > System > Display)"
                    );
                }
                return Ok(i32::from(!same));
            }
            // ROADMAP 9 (alpha.256): what a game switching to w x h gets now: the scaling, and whether the signal to the
            // monitor changes (a change is the screen going black, on Alt+Tab too). Changes the mode for about a second.
            Some("try") => {
                let (w, h) = args.get(1).and_then(|s| parse_size(s)).ok_or("usage: rs-display try 1280x960")?;
                let before = query()?;
                let p = primary(&before).ok_or("no primary display")?;
                let (sw, sh, shz) = signal(&before, p);
                let (sc, (gw, gh, ghz)) = try_switch(w, h)?;
                let same = (sw, sh, shz) == (gw, gh, ghz);
                println!(
                    "a game at {w}x{h} gets: scaling {sc}, signal {gw}x{gh} @ {}.{:03} Hz ({}); desktop back: {}",
                    ghz / 1000,
                    ghz % 1000,
                    if same {
                        "unchanged: Alt+Tab need not blank the screen".to_owned()
                    } else {
                        format!("changed from {sw}x{sh} @ {}.{:03} Hz: the screen blanks", shz / 1000, shz % 1000)
                    },
                    if compare(&before, &query()?) { "yes" } else { "no" }
                );
                return Ok(i32::from(!same));
            }
            // ROADMAP 9 (alpha.256): the desktop stays at its own size, and a game that switches to w x h is stretched by
            // the GPU with the signal unchanged, so Alt+Tab goes back to the full-size desktop. Windows keeps the scaling
            // per configuration in its database: this stores w x h stretched (or --keep-aspect) there, then the desktop
            // as it was. Three mode changes now; `rs-display unprepare` puts the old scaling back. Whether the GPU driver
            // follows it for a game needs a physical-machine check: `rs-display try` shows it.
            Some("prepare") => {
                let (w, h) = args.get(1).and_then(|s| parse_size(s)).ok_or("usage: rs-display prepare 1280x960 [--keep-aspect]")?;
                let keep = args.iter().any(|a| a == "--keep-aspect");
                let before = query()?;
                let p = primary(&before).ok_or("no primary display")?;
                let (old, _) = try_switch(w, h)?;
                let (c, _) = sized(&before, p, w, h, keep);
                apply_saved(&c)?;
                apply_saved(&before)?;
                if !prepared().exists() {
                    let _ = std::fs::create_dir_all(saved().parent().unwrap());
                    std::fs::write(prepared(), format!("{w}x{h} {old}")).map_err(|e| e.to_string())?;
                }
                let (sc, (gw, gh, ghz)) = try_switch(w, h)?;
                let (sw, sh, shz) = signal(&query()?, p);
                println!(
                    "prepared {w}x{h} ({}): a game there now gets scaling {sc} (was {old}), signal {}; desktop {}",
                    if keep { "aspect kept" } else { "stretched" },
                    if (gw, gh, ghz) == (sw, sh, shz) {
                        "unchanged".to_owned()
                    } else {
                        format!("{gw}x{gh} @ {}.{:03} Hz (changes)", ghz / 1000, ghz % 1000)
                    },
                    if compare(&before, &query()?) { "as before" } else { "changed" }
                );
                return Ok(0);
            }
            Some("unprepare") => {
                let t = std::fs::read_to_string(prepared()).map_err(|_| "nothing prepared".to_owned())?;
                let (size, old) = t.split_once(' ').ok_or("display-prepared.txt: unreadable")?;
                let (w, h) = parse_size(size).ok_or("display-prepared.txt: unreadable")?;
                let before = query()?;
                let p = primary(&before).ok_or("no primary display")?;
                let (mut c, _) = sized(&before, p, w, h, false);
                c.0[p].targetInfo.scaling = match old {
                    "stretched" => DISPLAYCONFIG_SCALING_STRETCHED,
                    "centered" => DISPLAYCONFIG_SCALING_CENTERED,
                    "keep aspect" => DISPLAYCONFIG_SCALING_ASPECTRATIOCENTEREDMAX,
                    "identity" => DISPLAYCONFIG_SCALING_IDENTITY,
                    _ => DISPLAYCONFIG_SCALING_PREFERRED,
                };
                apply_saved(&c)?;
                apply_saved(&before)?;
                let _ = std::fs::remove_file(prepared());
                println!(
                    "unprepared {w}x{h}: scaling back to {old}; desktop {}",
                    if compare(&before, &query()?) { "as before" } else { "changed" }
                );
                return Ok(0);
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
                eprintln!(
                    "usage: rs-display status | modes | set <width>x<height> [--keep-aspect] | restore | try <WxH> | prepare <WxH> [--keep-aspect] | unprepare | watch [--secs N]"
                );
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
