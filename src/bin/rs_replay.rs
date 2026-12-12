//! rs-replay: keeps the last 30 s to 5 min of the primary screen and saves it to an MP4 on a hotkey.
//!
//! `rs-replay run [--len 2m] [--fps 60] [--mbps 20] [--dir <folder>] [--hotkey ctrl+alt+f10]`
//! `rs-replay save`   save now (same as the hotkey); prints the file
//! `rs-replay stop`   end a running rs-replay
//! `rs-replay probe <file.mp4>`  frames, key frames, length and size of an MP4
//!
//! Capture is DXGI Desktop Duplication: the image Windows already composed, nothing is injected into the game.
//! Frames go to the GPU's H.264 encoder through Media Foundation (a software encoder where there is none) and to disk
//! in 10 s segments under %LOCALAPPDATA%\WinRust\replay; only the segments the length needs are kept, so memory does not
//! grow with the length. A save joins the newest segments without re-encoding. Video only (sound comes in v0.11.1);
//! the mouse pointer is not drawn.

#[cfg(windows)]
fn main() {
    std::process::exit(win::main(std::env::args().skip(1).collect()));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("rs-replay runs on Windows only");
}

#[cfg(windows)]
mod win {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::time::Instant;
    use windows::Win32::Foundation::{E_FAIL, HMODULE};
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
    use windows::Win32::Graphics::Dxgi::*;
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};
    use windows::core::{Error, GUID, HSTRING, Interface, PWSTR, Result};
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, SYSTEMTIME};
    use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    use windows_sys::Win32::System::Threading::{CreateEventW, OpenEventW, SetEvent, WaitForSingleObject};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::RegisterHotKey;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW, WM_HOTKEY};
    use winrust_game::replay::{SEGMENT, Seg, keep, next_slot, parse_hotkey, parse_len, pick, save_start};

    const SAVE_EV: &str = r"Local\rs-replay-save";
    const STOP_EV: &str = r"Local\rs-replay-stop";
    const SAVED_EV: &str = r"Local\rs-replay-saved";
    const POOL: usize = 6; // frame copies the encoder may still be reading
    const SEC: i64 = 10_000_000;
    const KEEPALIVE: i64 = SEC; // a still screen still gets a frame a second
    const MOD_NOREPEAT: u32 = 0x4000;

    static STOP: AtomicBool = AtomicBool::new(false);

    unsafe extern "system" fn on_ctrl(_: u32) -> i32 {
        STOP.store(true, Ordering::SeqCst);
        1
    }

    pub fn main(args: Vec<String>) -> i32 {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                eprintln!("rs-replay: Media Foundation: {e}");
                return 1;
            }
        }
        match args.first().map(String::as_str) {
            Some("run") => run(&args[1..]),
            Some("save") => save_cmd(),
            Some("stop") => signal(STOP_EV).map_or(1, |_| 0),
            Some("probe") if args.len() == 2 => match probe(Path::new(&args[1])) {
                Ok(p) => {
                    println!("frames={} keyframes={} seconds={:.2} size={}x{}", p.frames, p.keys, p.seconds, p.size.0, p.size.1);
                    0
                }
                Err(e) => {
                    eprintln!("rs-replay: {}: {e}", args[1]);
                    1
                }
            },
            _ => {
                eprintln!("usage: rs-replay run [--len 30s..5m] [--fps N] [--mbps N] [--dir D] [--hotkey K] | save | stop | probe <file>");
                2
            }
        }
    }

    fn fail(msg: &str) -> Error {
        Error::new(E_FAIL, msg)
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    fn event(name: &str) -> (HANDLE, bool) {
        let n = wide(name);
        unsafe {
            let h = CreateEventW(std::ptr::null(), 0, 0, n.as_ptr());
            (h, GetLastError() == ERROR_ALREADY_EXISTS)
        }
    }

    fn signal(name: &str) -> Option<()> {
        let n = wide(name);
        let h = unsafe { OpenEventW(0x0002 | 0x0010_0000, 0, n.as_ptr()) }; // EVENT_MODIFY_STATE | SYNCHRONIZE
        if h.is_null() {
            eprintln!("rs-replay is not running");
            return None;
        }
        unsafe { SetEvent(h) };
        Some(())
    }

    fn fired(h: HANDLE) -> bool {
        unsafe { WaitForSingleObject(h, 0) == 0 }
    }

    fn ring_dir() -> PathBuf {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"WinRust\replay")
    }

    fn save_cmd() -> i32 {
        let (saved, _) = event(SAVED_EV);
        if signal(SAVE_EV).is_none() {
            return 1;
        }
        let t = Instant::now();
        if unsafe { WaitForSingleObject(saved, 120_000) } != 0 {
            eprintln!("rs-replay: no answer to the save");
            return 1;
        }
        match std::fs::read_to_string(ring_dir().join("last.txt")) {
            Ok(s) if !s.starts_with("error") => {
                println!("{} ({} ms)", s.trim(), t.elapsed().as_millis());
                0
            }
            Ok(s) => {
                eprintln!("rs-replay: {}", s.trim());
                1
            }
            Err(e) => {
                eprintln!("rs-replay: {e}");
                1
            }
        }
    }

    struct Opts {
        len: u64,
        fps: u32,
        mbps: u32,
        dir: PathBuf,
        hotkey: (u32, u32),
    }

    fn opts(args: &[String]) -> std::result::Result<Opts, String> {
        let videos = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(r"Videos\Replays");
        let mut o = Opts { len: 120, fps: 60, mbps: 20, dir: videos, hotkey: parse_hotkey("ctrl+alt+f10")? };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            let v = it.next().ok_or_else(|| format!("{a} needs a value"))?;
            match a.as_str() {
                "--len" => o.len = parse_len(v)?,
                "--fps" => o.fps = v.parse().ok().filter(|f| (10..=240).contains(f)).ok_or("--fps: 10 to 240")?,
                "--mbps" => o.mbps = v.parse().ok().filter(|m| (2..=200).contains(m)).ok_or("--mbps: 2 to 200")?,
                "--dir" => o.dir = PathBuf::from(v),
                "--hotkey" => o.hotkey = parse_hotkey(v)?,
                _ => return Err(format!("unknown option {a}")),
            }
        }
        Ok(o)
    }

    // ---- capture ----

    struct Capture {
        ctx: ID3D11DeviceContext,
        dup: IDXGIOutputDuplication,
        manager: Option<IMFDXGIDeviceManager>,
        size: (u32, u32),
        pool: Vec<ID3D11Texture2D>,
    }

    /// The output whose desktop starts at (0, 0), the primary display, and a device on its adapter.
    fn open() -> Result<Capture> {
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
            let mut a = 0;
            while let Ok(adapter) = factory.EnumAdapters1(a) {
                a += 1;
                let mut o = 0;
                while let Ok(output) = adapter.EnumOutputs(o) {
                    o += 1;
                    let d = output.GetDesc()?;
                    if d.DesktopCoordinates.left != 0 || d.DesktopCoordinates.top != 0 || !d.AttachedToDesktop.as_bool() {
                        continue;
                    }
                    // video support lets the encoder take the frames on the GPU; without it they go through memory
                    let (mut device, mut ctx) = (None, None);
                    let video = D3D11CreateDevice(
                        &adapter,
                        D3D_DRIVER_TYPE_UNKNOWN,
                        HMODULE::default(),
                        D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                        None,
                        D3D11_SDK_VERSION,
                        Some(&mut device),
                        None,
                        Some(&mut ctx),
                    )
                    .is_ok();
                    if !video {
                        D3D11CreateDevice(
                            &adapter,
                            D3D_DRIVER_TYPE_UNKNOWN,
                            HMODULE::default(),
                            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                            None,
                            D3D11_SDK_VERSION,
                            Some(&mut device),
                            None,
                            Some(&mut ctx),
                        )?;
                    }
                    let (device, ctx) = (device.ok_or_else(|| fail("no device"))?, ctx.ok_or_else(|| fail("no context"))?);
                    let mut manager = None;
                    // the encoder reads the frames from its own threads
                    let _ = device.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
                    if video {
                        let mut token = 0;
                        MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
                        manager.as_ref().ok_or_else(|| fail("no device manager"))?.ResetDevice(&device, token)?;
                    }
                    let dup = output.cast::<IDXGIOutput1>()?.DuplicateOutput(&device)?;
                    let m = dup.GetDesc().ModeDesc;
                    let size = (m.Width, m.Height);
                    let desc = D3D11_TEXTURE2D_DESC {
                        Width: size.0,
                        Height: size.1,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                        CPUAccessFlags: 0,
                        MiscFlags: 0,
                    };
                    let mut pool = Vec::with_capacity(POOL);
                    for _ in 0..POOL {
                        let mut t = None;
                        device.CreateTexture2D(&desc, None, Some(&mut t))?;
                        pool.push(t.ok_or_else(|| fail("no texture"))?);
                    }
                    return Ok(Capture { ctx, dup, manager, size, pool });
                }
            }
            Err(fail("no primary display output"))
        }
    }

    // ---- encoding ----

    struct Enc {
        w: IMFSinkWriter,
        seg: Seg,
        path: PathBuf,
    }
    // Media Foundation objects are free-threaded; a finished segment is closed on the worker thread.
    unsafe impl Send for Enc {}

    fn video_type(sub: &GUID, size: (u32, u32), fps: u32, bitrate: Option<u32>) -> Result<IMFMediaType> {
        unsafe {
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            t.SetGUID(&MF_MT_SUBTYPE, sub)?;
            t.SetUINT64(&MF_MT_FRAME_SIZE, (u64::from(size.0) << 32) | u64::from(size.1))?;
            t.SetUINT64(&MF_MT_FRAME_RATE, (u64::from(fps) << 32) | 1)?;
            t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1 << 32) | 1)?;
            t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            if let Some(b) = bitrate {
                t.SetUINT32(&MF_MT_AVG_BITRATE, b)?;
            }
            Ok(t)
        }
    }

    fn new_writer(path: &Path, cap: &Capture, o: &Opts) -> Result<IMFSinkWriter> {
        unsafe {
            let mut attrs = None;
            MFCreateAttributes(&mut attrs, 2)?;
            let attrs = attrs.ok_or_else(|| fail("no attributes"))?;
            attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
            if let Some(m) = &cap.manager {
                attrs.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, m)?;
            }
            let w = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, &attrs)?;
            let s = w.AddStream(&video_type(&MFVideoFormat_H264, cap.size, o.fps, Some(o.mbps * 1_000_000))?)?;
            w.SetInputMediaType(s, &video_type(&MFVideoFormat_RGB32, cap.size, o.fps, None)?, None)?;
            w.BeginWriting()?;
            Ok(w)
        }
    }

    /// The transforms Media Foundation put between the frames and the file; shows whether the GPU encodes.
    fn transforms(w: &IMFSinkWriter) -> String {
        let mut names = vec![];
        unsafe {
            let Ok(ex) = w.cast::<IMFSinkWriterEx>() else { return String::new() };
            for i in 0..8 {
                let mut t = None;
                if ex.GetTransformForStream(0, i, None, &mut t).is_err() {
                    break;
                }
                let Some(a) = t.and_then(|t| t.GetAttributes().ok()) else { continue };
                let (mut p, mut n) = (PWSTR::null(), 0);
                let mut name = String::from("?");
                if a.GetAllocatedString(&MFT_FRIENDLY_NAME_Attribute, &mut p, &mut n).is_ok() {
                    name = p.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(p.0 as _));
                }
                let hw = a.GetStringLength(&MFT_ENUM_HARDWARE_URL_Attribute).is_ok();
                names.push(format!("{name} ({})", if hw { "hardware" } else { "software" }));
            }
        }
        names.join(" -> ")
    }

    fn write(enc: &Enc, tex: &ID3D11Texture2D, t: i64, dur: i64) -> Result<()> {
        unsafe {
            let buf = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, tex, 0, false)?;
            buf.SetCurrentLength(buf.cast::<IMF2DBuffer>()?.GetContiguousLength()?)?;
            let s = MFCreateSample()?;
            s.AddBuffer(&buf)?;
            s.SetSampleTime(t - enc.seg.start)?;
            s.SetSampleDuration(dur)?;
            enc.w.WriteSample(0, &s)
        }
    }

    // ---- closing segments and saving, on their own thread so capture never waits ----

    enum Job {
        Done(Enc),
        Save,
    }

    fn worker(rx: mpsc::Receiver<Job>, len: u64, dir: PathBuf, saved: usize) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut ring: Vec<(Seg, PathBuf)> = vec![];
        for job in rx {
            match job {
                Job::Done(enc) => {
                    if let Err(e) = unsafe { enc.w.Finalize() } {
                        eprintln!("rs-replay: segment {}: {e}", enc.seg.index);
                        let _ = std::fs::remove_file(&enc.path);
                        continue;
                    }
                    ring.push((enc.seg, enc.path));
                    while ring.len() > keep(len) {
                        let _ = std::fs::remove_file(ring.remove(0).1);
                    }
                }
                Job::Save => {
                    let t = Instant::now();
                    let segs: Vec<Seg> = ring.iter().map(|r| r.0).collect();
                    let picked = pick(&segs, len);
                    let files: Vec<(Seg, PathBuf)> = ring.iter().filter(|r| picked.contains(&r.0)).cloned().collect();
                    let out = dir.join(file_name());
                    let done = std::fs::create_dir_all(&dir)
                        .map_err(|e| e.to_string())
                        .and_then(|_| remux(&files, save_start(&picked, len), &out).map_err(|e| e.to_string()));
                    let msg = match done {
                        Ok(secs) => {
                            println!("saved {} ({secs:.1} s of video, {} ms)", out.display(), t.elapsed().as_millis());
                            out.display().to_string()
                        }
                        Err(e) => {
                            eprintln!("rs-replay: save: {e}");
                            format!("error: {e}")
                        }
                    };
                    let _ = std::fs::write(ring_dir().join("last.txt"), msg);
                    unsafe { SetEvent(saved as HANDLE) };
                }
            }
        }
        for (_, p) in ring {
            let _ = std::fs::remove_file(p);
        }
    }

    fn file_name() -> String {
        let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut t) };
        format!("replay-{:04}{:02}{:02}-{:02}{:02}{:02}.mp4", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
    }

    struct Probe {
        frames: u64,
        keys: u64,
        seconds: f64,
        size: (u32, u32),
    }

    /// Every compressed sample of the file's video stream, with its time; returns the stream's type.
    fn read_all(path: &Path, mut each: impl FnMut(IMFSample, i64) -> Result<()>) -> Result<IMFMediaType> {
        unsafe {
            let r = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), None)?;
            let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            let ty = r.GetCurrentMediaType(stream)?;
            loop {
                let (mut flags, mut ts, mut s) = (0u32, 0i64, None);
                r.ReadSample(stream, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut s))?;
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    return Ok(ty);
                }
                if let Some(s) = s {
                    each(s, ts)?;
                }
            }
        }
    }

    fn is_key(s: &IMFSample) -> bool {
        unsafe { s.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) != 0 }
    }

    fn probe(path: &Path) -> Result<Probe> {
        let (mut frames, mut keys, mut end) = (0, 0, 0i64);
        let ty = read_all(path, |s, ts| {
            frames += 1;
            keys += u64::from(is_key(&s));
            end = end.max(ts + unsafe { s.GetSampleDuration() }.unwrap_or(0));
            Ok(())
        })?;
        let sz = unsafe { ty.GetUINT64(&MF_MT_FRAME_SIZE)? };
        Ok(Probe { frames, keys, seconds: end as f64 / SEC as f64, size: ((sz >> 32) as u32, sz as u32) })
    }

    /// Joins the segments into one MP4 without re-encoding, from the last key frame at or before `from`.
    fn remux(files: &[(Seg, PathBuf)], from: i64, out: &Path) -> Result<f64> {
        let Some((_, first)) = files.first() else { return Err(fail("nothing recorded yet")) };
        unsafe {
            let ty = MFCreateSourceReaderFromURL(&HSTRING::from(first.as_os_str()), None)?
                .GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)?;
            let w = MFCreateSinkWriterFromURL(&HSTRING::from(out.as_os_str()), None, None)?;
            let s = w.AddStream(&ty)?;
            w.SetInputMediaType(s, &ty, None)?;
            w.BeginWriting()?;
            let mut base: Option<i64> = None;
            let mut gop: Vec<(i64, IMFSample)> = vec![]; // from the last key frame up to `from`
            let mut end = 0i64;
            for (seg, path) in files {
                read_all(path, |smp, ts| {
                    let abs = seg.start + ts;
                    let b = match base {
                        Some(b) => b,
                        None if abs <= from => {
                            if is_key(&smp) {
                                gop.clear();
                            }
                            if is_key(&smp) || !gop.is_empty() {
                                gop.push((abs, smp));
                            }
                            return Ok(());
                        }
                        None => {
                            if gop.is_empty() && !is_key(&smp) {
                                return Ok(());
                            }
                            let b = gop.first().map_or(abs, |g| g.0);
                            base = Some(b);
                            for (a, g) in gop.drain(..) {
                                g.SetSampleTime(a - b)?;
                                w.WriteSample(s, &g)?;
                            }
                            b
                        }
                    };
                    end = end.max(abs - b + smp.GetSampleDuration().unwrap_or(0));
                    smp.SetSampleTime(abs - b)?;
                    w.WriteSample(s, &smp)
                })?;
            }
            w.Finalize()?;
            Ok(end as f64 / SEC as f64)
        }
    }

    // ---- the loop ----

    fn run(args: &[String]) -> i32 {
        let o = match opts(args) {
            Ok(o) => o,
            Err(e) => {
                eprintln!("rs-replay: {e}");
                return 2;
            }
        };
        let (save_ev, running) = event(SAVE_EV);
        if running {
            eprintln!("rs-replay is already running");
            return 2;
        }
        let (stop_ev, _) = event(STOP_EV);
        let (saved_ev, _) = event(SAVED_EV);
        unsafe { SetConsoleCtrlHandler(Some(on_ctrl), 1) };
        let ring = ring_dir();
        let _ = std::fs::remove_dir_all(&ring);
        if let Err(e) = std::fs::create_dir_all(&ring) {
            eprintln!("rs-replay: {}: {e}", ring.display());
            return 1;
        }
        let hotkey = unsafe { RegisterHotKey(std::ptr::null_mut(), 1, o.hotkey.0 | MOD_NOREPEAT, o.hotkey.1) } != 0;
        if !hotkey {
            eprintln!("rs-replay: the hotkey is taken by another program; `rs-replay save` still works");
        }

        let (tx, rx) = mpsc::channel();
        let (len, dir, saved) = (o.len, o.dir.clone(), saved_ev as usize);
        let worker = std::thread::spawn(move || worker(rx, len, dir, saved));
        let finish = |enc: &mut Option<Enc>| {
            if let Some(e) = enc.take() {
                let _ = tx.send(Job::Done(e));
            }
        };

        let period = SEC / i64::from(o.fps);
        let clock = Instant::now();
        let now = || clock.elapsed().as_nanos() as i64 / 100;
        let mut cap: Option<Capture> = None;
        let mut enc: Option<Enc> = None;
        let (mut slot, mut last_write, mut last_tex, mut next_tex) = (0i64, 0i64, None::<usize>, 0usize);
        let (mut index, mut announced) = (0u64, false);
        println!(
            "rs-replay: keeping the last {} s at up to {} fps, {} Mbit/s; save with `rs-replay save`{}",
            o.len,
            o.fps,
            o.mbps,
            if hotkey { " or the hotkey" } else { "" }
        );

        while !STOP.load(Ordering::SeqCst) && !fired(stop_ev) {
            let mut save = fired(save_ev);
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, std::ptr::null_mut(), WM_HOTKEY, WM_HOTKEY, PM_REMOVE) != 0 {
                    save = true;
                }
            }
            if save {
                finish(&mut enc);
                let _ = tx.send(Job::Save);
            }

            let Some(c) = cap.as_ref() else {
                match open() {
                    Ok(c) => {
                        println!("capture: {}x{}, frames stay on the GPU: {}", c.size.0, c.size.1, c.manager.is_some());
                        cap = Some(c);
                        last_tex = None;
                        announced = false;
                    }
                    Err(e) => {
                        eprintln!("rs-replay: capture: {e} (retrying)");
                        std::thread::sleep(std::time::Duration::from_millis(500));
                    }
                }
                continue;
            };

            // a new frame, or none within 100 ms
            let (mut info, mut res) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            let mut frame = None;
            match unsafe { c.dup.AcquireNextFrame(100, &mut info, &mut res) } {
                Ok(()) => {
                    let t = now();
                    if info.LastPresentTime != 0
                        && t >= slot
                        && let Some(r) = res.as_ref().and_then(|r| r.cast::<ID3D11Texture2D>().ok())
                    {
                        unsafe { c.ctx.CopyResource(&c.pool[next_tex], &r) };
                        frame = Some(t);
                        slot = next_slot(slot, t, period);
                    }
                    let _ = unsafe { c.dup.ReleaseFrame() };
                }
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => {}
                Err(e) => {
                    // the display mode changed (a 4:3 switch, a game going fullscreen) or the desktop was locked
                    if e.code() != DXGI_ERROR_ACCESS_LOST {
                        eprintln!("rs-replay: capture: {e}");
                    }
                    finish(&mut enc);
                    cap = None;
                    continue;
                }
            }
            if frame.is_none()
                && let Some(l) = last_tex
                && now() - last_write >= KEEPALIVE
            {
                unsafe { c.ctx.CopyResource(&c.pool[next_tex], &c.pool[l]) };
                frame = Some(now());
            }
            let Some(t) = frame else { continue };

            if enc.as_ref().is_some_and(|e| t - e.seg.start >= SEGMENT as i64 * SEC) {
                finish(&mut enc);
            }
            if enc.is_none() {
                let path = ring.join(format!("seg-{index:06}.mp4"));
                match new_writer(&path, c, &o) {
                    Ok(w) => {
                        if !announced {
                            println!("encoder: {}", transforms(&w));
                            announced = true;
                        }
                        enc = Some(Enc { w, seg: Seg { index, start: t, end: t, size: c.size }, path });
                        index += 1;
                    }
                    Err(e) => {
                        eprintln!("rs-replay: encoder: {e}");
                        break;
                    }
                }
            }
            let Some(e) = enc.as_mut() else { break };
            match write(e, &c.pool[next_tex], t, period) {
                Ok(()) => {
                    e.seg.end = t + period;
                    last_write = t;
                    last_tex = Some(next_tex);
                    next_tex = (next_tex + 1) % POOL;
                }
                Err(err) => {
                    // the device is gone (driver reset, GPU switch): start capture and the segment again
                    eprintln!("rs-replay: frame: {err}");
                    finish(&mut enc);
                    cap = None;
                }
            }
        }

        finish(&mut enc);
        drop(tx);
        let _ = worker.join();
        let _ = std::fs::remove_dir_all(&ring);
        println!("rs-replay: stopped");
        0
    }
}
