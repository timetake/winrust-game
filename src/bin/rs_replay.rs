//! rs-replay: keeps the last 30 s to 5 min of the primary screen and saves it to an MP4 on a hotkey.
//!
//! `rs-replay run [--len 2m] [--fps 60] [--mbps 20] [--res 720|1080|1440|native] [--dir <folder>] [--hotkey ctrl+alt+f10] [--sound off]`
//!   (`--sound tone` records a 440 Hz test tone instead of the output: checks the sound path on a PC without sound)
//! `rs-replay save [30s]`   save now (same as the hotkey); prints the file. With a length, only that much of the end
//!   (at most the --len it runs with): keep 5 min, save 30 s when that is enough
//! `rs-replay stop`   end a running rs-replay
//! `rs-replay probe <file.mp4>`  frames, key frames, length and size of an MP4
//! `rs-replay tidy --keep 20g [--dir D] [--yes]`  (alpha.230) the oldest replays and screenshots that go beyond the size;
//!                         lists them, deletes them only with --yes
//!
//! Capture is DXGI Desktop Duplication: the image Windows already composed, nothing is injected into the game.
//! Frames go to the GPU's H.264 encoder through Media Foundation (a software encoder where there is none) and to disk
//! in 10 s segments under %LOCALAPPDATA%\WinRust\replay; only the segments the length needs are kept, so memory does not
//! grow with the length. A save joins the newest segments without re-encoding. The sound you hear is recorded too
//! (WASAPI loopback of the default output, AAC); the mouse pointer is not drawn.

#[cfg(windows)]
fn main() {
    winrust_game::quiet_closed_pipe();
    std::process::exit(win::main(std::env::args().skip(1).collect()));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("rs-replay runs on Windows only");
}

#[cfg(windows)]
mod win {
    use std::collections::VecDeque;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{E_FAIL, HMODULE};
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
    use windows::Win32::Graphics::Dxgi::*;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
    use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
    use windows::Win32::System::Variant::{VARIANT, VT_UI4};
    use windows::core::{Error, GUID, HSTRING, Interface, PWSTR, Result};
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, SYSTEMTIME};
    use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    use windows_sys::Win32::System::Threading::{CreateEventW, OpenEventW, SetEvent, WaitForSingleObject};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::RegisterHotKey;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW, WM_HOTKEY};
    use winrust_game::replay::{
        AUDIO_RATE, Hist, Resampler, SEGMENT, Seg, gpu_line, keep, mem_trend, next_slot, own_line, parse_hotkey, parse_len, pick,
        save_start, save_target, to_stereo,
    };

    const SAVE_EV: &str = r"Local\rs-replay-save";
    const STOP_EV: &str = r"Local\rs-replay-stop";
    const SAVED_EV: &str = r"Local\rs-replay-saved";
    const SHOT_EV: &str = r"Local\rs-replay-shot";
    const POOL: usize = 6; // frame copies the encoder may still be reading
    const SEC: i64 = 10_000_000;
    /// A key frame at least this often, so a save starts at most this much before the chosen length.
    const KEY_EVERY: i64 = 2 * SEC;
    const KEEPALIVE: i64 = SEC; // a still screen still gets a frame a second
    const MOD_NOREPEAT: u32 = 0x4000;

    static STOP: AtomicBool = AtomicBool::new(false);
    // alpha.241: where the recording loop is (a STAGES index) and when it last went round (seconds since 1970), for a save
    // that gets no answer; CI saw one where the worker never got the save (12-25, alpha.239)
    static STAGE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    static BEAT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    const STAGES: &[&str] = &[
        "starting",
        "checking for a save",
        "opening capture",
        "waiting for a frame",
        "starting a segment",
        "handing a frame to the encoder",
        "adding sound",
        "handing a finished segment to the worker",
    ];

    fn stage(i: usize) {
        STAGE.store(i, Ordering::Relaxed);
    }

    fn unix_now() -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
    }

    unsafe extern "system" fn on_ctrl(_: u32) -> i32 {
        STOP.store(true, Ordering::SeqCst);
        1
    }

    /// This program's own CPU time (all threads) and memory since `began`.
    fn own_cost(began: Instant) -> String {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
        let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut a, mut b, mut k, mut u) = (z, z, z, z);
        let mut m = PROCESS_MEMORY_COUNTERS { cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
        let ft = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
        unsafe {
            GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u);
            K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, m.cb);
        }
        own_line(ft(k) + ft(u), began.elapsed().as_secs_f64(), m.PeakWorkingSetSize, m.WorkingSetSize)
    }

    /// This program's own use of the GPU's dedicated memory in MB (IDXGIAdapter3::QueryVideoMemoryInfo, local segment
    /// group: the calling process's CurrentUsage), or None where the adapter cannot say.
    fn gpu_mb(ctx: &ID3D11DeviceContext) -> Option<u64> {
        unsafe {
            let a: IDXGIAdapter3 = ctx.GetDevice().ok()?.cast::<IDXGIDevice>().ok()?.GetAdapter().ok()?.cast().ok()?;
            let mut i = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            a.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut i).ok()?;
            Some(i.CurrentUsage >> 20)
        }
    }

    /// This program's private memory in MB.
    fn private_mb() -> usize {
        use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        let mut m = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>(), m.cb) };
        m.PrivateUsage >> 20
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
            Some("--version") => {
                println!("rs-replay {}", winrust_game::BUILD);
                0
            }
            Some("run") => run(&args[1..]),
            // alpha.230: keep the replay folder under a size; without --yes it only lists what would go
            Some("tidy") => tidy(&args[1..]),
            Some("save") => save_cmd(&args[1..]),
            Some("stop") => signal(STOP_EV).map_or(1, |_| 0),
            // alpha.173: a screenshot of the main screen from the frames rs-replay already has (no Game Bar)
            Some("shot") => match signal(SHOT_EV) {
                Some(()) => {
                    println!("screenshot asked for; it goes to the replay folder as shot-<time>.png");
                    0
                }
                // alpha.174: not recording: one frame of its own, then out (the full-screen shot of the Snipping Tool)
                None => one_shot(&args[1..]),
            },
            Some("probe") if args.len() == 2 => match probe(Path::new(&args[1])) {
                Ok(p) => {
                    println!(
                        "frames={} keyframes={} seconds={:.2} size={}x{} audio_seconds={:.2} audio_peak={:.3}",
                        p.frames, p.keys, p.seconds, p.size.0, p.size.1, p.audio_seconds, p.audio_peak
                    );
                    0
                }
                Err(e) => {
                    eprintln!("rs-replay: {}: {e}", args[1]);
                    1
                }
            },
            _ => {
                eprintln!(
                    "usage: rs-replay run [--len 30s..5m] [--fps N] [--mbps N] [--res 720|1080|native] [--dir D] [--hotkey K] [--shot-hotkey K] [--sound off] | save | shot | stop | probe <file> | tidy --keep 20g [--dir D] [--yes]"
                );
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

    fn save_cmd(args: &[String]) -> i32 {
        // `rs-replay save 30s`: only the last 30 s of a longer buffer; the recorder reads it from the ring folder
        if let Some(a) = args.first() {
            match parse_len(a) {
                Ok(n) => {
                    if let Err(e) = std::fs::write(ring_dir().join("save-len.txt"), n.to_string()) {
                        eprintln!("rs-replay: {e} (is rs-replay running?)");
                        return 1;
                    }
                }
                Err(e) => {
                    eprintln!("rs-replay: {e}");
                    return 2;
                }
            }
        }
        let (saved, _) = event(SAVED_EV);
        if signal(SAVE_EV).is_none() {
            return 1;
        }
        let t = Instant::now();
        if unsafe { WaitForSingleObject(saved, 120_000) } != 0 {
            eprintln!("rs-replay: no answer to the save");
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            if let Some((at, what)) = std::fs::read_to_string(ring_dir().join("worker.txt")).ok().as_deref().and_then(|t| t.split_once(' '))
            {
                eprintln!("rs-replay: the recorder's worker: {what} (for {} s)", now.saturating_sub(at.parse().unwrap_or(now)));
            }
            // alpha.241: and where the recording loop itself is
            if let Some((at, what)) =
                std::fs::read_to_string(ring_dir().join("recorder.txt")).ok().as_deref().and_then(|t| t.split_once(' '))
            {
                eprintln!(
                    "rs-replay: the recording loop: {what} (last went round {} s ago)",
                    now.saturating_sub(at.parse().unwrap_or(now))
                );
            }
            return 1;
        }
        match std::fs::read_to_string(ring_dir().join("last.txt")) {
            Ok(s) if !s.starts_with("error") => {
                // last.txt: the file, the seconds of video in it, the ms spent joining the segments, the ms closing the newest
                // segment (the encoder flushing what it still held). Since alpha.64 the two run side by side, so the
                // wait is about the longer of them, not their sum
                let ms = t.elapsed().as_millis();
                let mut l = s.lines();
                let file = l.next().unwrap_or_default();
                let video = l.next().and_then(|v| v.trim().parse::<f64>().ok());
                let join = l.next().and_then(|v| v.trim().parse::<u128>().ok());
                let close = l.next().and_then(|v| v.trim().parse::<u128>().ok());
                match (video, join) {
                    (Some(v), Some(j)) => {
                        // joining copies the segments as they are, so its speed is the disk's (MB/s, MB = 2^20 bytes)
                        let mb = std::fs::metadata(file).map_or(0, |m| m.len()) as f64 / 1048576.0;
                        println!(
                            "{file} ({ms} ms; {}; {} ms closing the newest segment, {j} ms joining at {:.0} MB/s)",
                            save_target(v, ms),
                            close.unwrap_or(ms.saturating_sub(j)),
                            mb * 1000.0 / j.max(1) as f64
                        )
                    }
                    _ => println!("{file} ({ms} ms)"),
                }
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
        res: Option<u32>, // --res: output height; None = as captured
        dir: PathBuf,
        hotkey: (u32, u32),
        shot_key: (u32, u32),
        sound: bool,
        tone: bool, // a 440 Hz test tone in place of the loopback (checks the sound path where there is no device)
    }

    fn opts(args: &[String]) -> std::result::Result<Opts, String> {
        let videos = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(r"Videos\Replays");
        let mut o = Opts {
            len: 120,
            fps: 60,
            mbps: 20,
            res: None,
            dir: videos,
            hotkey: parse_hotkey("ctrl+alt+f10")?,
            shot_key: parse_hotkey("ctrl+alt+f11")?,
            sound: true,
            tone: false,
        };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            let v = it.next().ok_or_else(|| format!("{a} needs a value"))?;
            match a.as_str() {
                "--len" => o.len = parse_len(v)?,
                "--fps" => o.fps = v.parse().ok().filter(|f| (10..=240).contains(f)).ok_or("--fps: 10 to 240")?,
                "--mbps" => o.mbps = v.parse().ok().filter(|m| (2..=200).contains(m)).ok_or("--mbps: 2 to 200")?,
                "--res" => o.res = winrust_game::replay::parse_res(v)?,
                "--dir" => o.dir = PathBuf::from(v),
                "--hotkey" => o.hotkey = parse_hotkey(v)?,
                "--shot-hotkey" => o.shot_key = parse_hotkey(v)?,
                "--sound" => (o.sound, o.tone) = (v != "off", v == "tone"),
                _ => return Err(format!("unknown option {a}")),
            }
        }
        Ok(o)
    }

    // ---- clock: QPC in 100 ns units, the same clock WASAPI stamps sound packets with ----

    fn qpc() -> i64 {
        let (mut c, mut f) = (0i64, 0i64);
        unsafe {
            let _ = QueryPerformanceCounter(&mut c);
            let _ = QueryPerformanceFrequency(&mut f);
        }
        (i128::from(c) * i128::from(SEC) / i128::from(f.max(1))) as i64
    }

    // ---- sound: loopback of the default output, as 48 kHz 16-bit stereo packets on the recording clock ----

    struct Packet {
        t: i64,
        pcm: Vec<i16>,
    }

    fn sound(tx: mpsc::Sender<Packet>, t0: i64, tone: bool) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        if tone {
            println!("sound: 440 Hz test tone");
            let (start, mut n) = (qpc() - t0, 0i64);
            while !STOP.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(10));
                // as many frames as real time asks for, however long the sleep was
                let due = (qpc() - t0 - start) * i64::from(AUDIO_RATE) / SEC;
                let pcm: Vec<i16> = (n..due)
                    .flat_map(|i| {
                        let x = ((i % i64::from(AUDIO_RATE)) as f32 * 440.0 * std::f32::consts::TAU / AUDIO_RATE as f32).sin() * 16_000.0;
                        [x as i16, x as i16]
                    })
                    .collect();
                let t = start + n * SEC / i64::from(AUDIO_RATE);
                n = due;
                if tx.send(Packet { t, pcm }).is_err() {
                    return;
                }
            }
            return;
        }
        // one enumerator for the whole run: without a device the loopback is retried every 2 s for hours
        let devices: IMMDeviceEnumerator = match unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } {
            Ok(d) => d,
            Err(e) => {
                eprintln!("rs-replay: sound: {e} (recording silence)");
                return;
            }
        };
        let mut said = false;
        while !STOP.load(Ordering::SeqCst) {
            if let Err(e) = loopback(&devices, &tx, t0) {
                if !said {
                    eprintln!("rs-replay: sound: {e} (recording silence; retrying every 2 s)");
                    said = true;
                }
                std::thread::sleep(Duration::from_secs(2));
            } else {
                said = false;
            }
        }
    }

    /// Runs until the device goes away (headset unplugged) or the program stops.
    fn loopback(devices: &IMMDeviceEnumerator, tx: &mpsc::Sender<Packet>, t0: i64) -> Result<()> {
        unsafe {
            let client: IAudioClient = devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            let fmt = client.GetMixFormat()?;
            let (rate, channels, bits) = ((*fmt).nSamplesPerSec, usize::from((*fmt).nChannels), (*fmt).wBitsPerSample);
            let started = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 1_000_000, 0, fmt, None);
            CoTaskMemFree(Some(fmt as _));
            started?;
            // shared-mode mix formats are 32-bit float, or 16-bit integer on some old drivers
            if bits != 32 && bits != 16 {
                return Err(fail("unsupported mix format"));
            }
            let capture: IAudioCaptureClient = client.GetService()?;
            client.Start()?;
            println!("sound: {rate} Hz, {channels} channels -> {AUDIO_RATE} Hz stereo");
            let mut rs = Resampler::new(rate);
            while !STOP.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(10));
                while capture.GetNextPacketSize()? > 0 {
                    let (mut data, mut frames, mut flags, mut at) = (std::ptr::null_mut(), 0u32, 0u32, 0u64);
                    capture.GetBuffer(&mut data, &mut frames, &mut flags, None, Some(&mut at))?;
                    let n = frames as usize * channels;
                    let samples: Vec<f32> = if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                        vec![0.0; n]
                    } else if bits == 32 {
                        std::slice::from_raw_parts(data as *const f32, n).to_vec()
                    } else {
                        std::slice::from_raw_parts(data as *const i16, n).iter().map(|&x| f32::from(x) / 32768.0).collect()
                    };
                    capture.ReleaseBuffer(frames)?;
                    let pcm = rs.run(&to_stereo(&samples, channels));
                    if !pcm.is_empty() && tx.send(Packet { t: at as i64 - t0, pcm }).is_err() {
                        return Ok(());
                    }
                }
            }
            let _ = client.Stop();
            Ok(())
        }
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
        audio: Option<u32>,      // the sound stream
        audio_frames: i64,       // sound written so far, in 48 kHz frames from the segment start
        keys: Option<ICodecAPI>, // the encoder, when it takes "key frame now"
        last_key: i64,
        sampled: bool, // memory taken for this segment (halfway, when the previous segment is already closed)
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

    fn audio_type(sub: &GUID, avg_bytes: u32) -> Result<IMFMediaType> {
        unsafe {
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, sub)?;
            t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, AUDIO_RATE)?;
            t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
            t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, avg_bytes)?;
            if *sub == MFAudioFormat_PCM {
                t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
            }
            Ok(t)
        }
    }

    fn new_writer(path: &Path, cap: &Capture, o: &Opts) -> Result<(IMFSinkWriter, Option<u32>)> {
        unsafe {
            let mut attrs = None;
            MFCreateAttributes(&mut attrs, 2)?;
            let attrs = attrs.ok_or_else(|| fail("no attributes"))?;
            attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
            // keep the writer's rate limiting: alpha.57 turned it off and a slow encoder then queued frames without bound
            // (150 frames, 800 MB, 40 s to close a segment on the CI VM)
            if let Some(m) = &cap.manager {
                attrs.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, m)?;
            }
            let w = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, &attrs)?;
            // a smaller --res: the encoder's own colour converter scales on the GPU (the Video Processor MFT on the
            // D3D manager above), no copy through system memory
            let out = winrust_game::replay::out_size(cap.size, o.res);
            let s = w.AddStream(&video_type(&MFVideoFormat_H264, out, o.fps, Some(o.mbps * 1_000_000))?)?;
            w.SetInputMediaType(s, &video_type(&MFVideoFormat_RGB32, cap.size, o.fps, None)?, None)?;
            let mut audio = None;
            if o.sound {
                let a = w.AddStream(&audio_type(&MFAudioFormat_AAC, 20_000)?)?; // 160 kbit/s
                w.SetInputMediaType(a, &audio_type(&MFAudioFormat_PCM, AUDIO_RATE * 4)?, None)?;
                audio = Some(a);
            }
            w.BeginWriting()?;
            Ok((w, audio))
        }
    }

    /// The transforms Media Foundation put between the frames and the file; shows whether the GPU encodes.
    fn transforms(w: &IMFSinkWriter) -> String {
        let mut names = vec![];
        unsafe {
            let Ok(ex) = w.cast::<IMFSinkWriterEx>() else { return String::new() };
            for i in 0..8 {
                let (mut cat, mut t) = (GUID::zeroed(), None);
                if ex.GetTransformForStream(0, i, Some(&mut cat), &mut t).is_err() {
                    break;
                }
                let Some(a) = t.and_then(|t| t.GetAttributes().ok()) else { continue };
                let (mut p, mut n) = (PWSTR::null(), 0);
                // Microsoft's own software transforms carry no friendly name; say what kind they are
                let mut name = String::from(match cat {
                    c if c == MFT_CATEGORY_VIDEO_ENCODER => "video encoder",
                    c if c == MFT_CATEGORY_VIDEO_PROCESSOR => "colour converter",
                    _ => "?",
                });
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

    /// The video encoder's settings interface, when it can be told to make the next frame a key frame (Microsoft's H.264
    /// encoder and the GPU vendors' encoders can). Frames only come when the screen changes, so the encoder's own
    /// key-frame interval, counted in frames, would mean anything from 2 s in a game to minutes on a still desktop.
    fn key_api(w: &IMFSinkWriter) -> Option<ICodecAPI> {
        unsafe {
            let ex = w.cast::<IMFSinkWriterEx>().ok()?;
            for i in 0..8 {
                let (mut cat, mut t) = (GUID::zeroed(), None);
                ex.GetTransformForStream(0, i, Some(&mut cat), &mut t).ok()?;
                if cat == MFT_CATEGORY_VIDEO_ENCODER {
                    let api = t?.cast::<ICodecAPI>().ok()?;
                    return api.IsSupported(&CODECAPI_AVEncVideoForceKeyFrame).ok().map(|_| api);
                }
            }
            None
        }
    }

    fn write(enc: &mut Enc, tex: &ID3D11Texture2D, t: i64, dur: i64) -> Result<()> {
        unsafe {
            if let Some(k) = &enc.keys
                && t - enc.last_key >= KEY_EVERY
            {
                let mut v = VARIANT::default();
                let inner = &mut *v.Anonymous.Anonymous;
                inner.vt = VT_UI4;
                inner.Anonymous.ulVal = 1;
                if k.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &v).is_ok() {
                    enc.last_key = t;
                }
            }
            let buf = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, tex, 0, false)?;
            buf.SetCurrentLength(buf.cast::<IMF2DBuffer>()?.GetContiguousLength()?)?;
            let s = MFCreateSample()?;
            s.AddBuffer(&buf)?;
            s.SetSampleTime(t - enc.seg.start)?;
            s.SetSampleDuration(dur)?;
            enc.w.WriteSample(0, &s)
        }
    }

    fn write_audio(e: &mut Enc, s: u32, pcm: &[i16]) -> Result<()> {
        let frames = (pcm.len() / 2) as i64;
        if frames == 0 {
            return Ok(());
        }
        unsafe {
            let bytes = (pcm.len() * 2) as u32;
            let buf = MFCreateMemoryBuffer(bytes)?;
            let mut p = std::ptr::null_mut();
            buf.Lock(&mut p, None, None)?;
            std::ptr::copy_nonoverlapping(pcm.as_ptr() as *const u8, p, bytes as usize);
            buf.Unlock()?;
            buf.SetCurrentLength(bytes)?;
            let smp = MFCreateSample()?;
            smp.AddBuffer(&buf)?;
            smp.SetSampleTime(e.audio_frames * SEC / i64::from(AUDIO_RATE))?;
            smp.SetSampleDuration(frames * SEC / i64::from(AUDIO_RATE))?;
            e.w.WriteSample(s, &smp)?;
        }
        e.audio_frames += frames;
        Ok(())
    }

    /// Writes the sound packets stamped before `until` into the segment, on its own sample count: a packet a little early
    /// or late (the device's latency) goes right after the previous one, a gap (nothing playing; WASAPI sends nothing
    /// then) is filled with silence, so sound and picture stay together in every segment.
    fn feed_audio(e: &mut Enc, pending: &mut VecDeque<Packet>, until: i64) -> Result<()> {
        let Some(s) = e.audio else {
            pending.clear();
            return Ok(());
        };
        let rate = i64::from(AUDIO_RATE);
        let pos = |e: &Enc| e.seg.start + e.audio_frames * SEC / rate;
        let silence = |e: &mut Enc, upto: i64| -> Result<()> {
            let frames = ((upto - pos(e)) * rate / SEC).max(0) as usize;
            write_audio(e, s, &vec![0; frames * 2])
        };
        while let Some(p) = pending.front() {
            if p.t >= until {
                break;
            }
            let p = pending.pop_front().unwrap_or(Packet { t: 0, pcm: vec![] });
            if p.t < pos(e) - SEC / 5 {
                continue; // from before this segment (capture was rebuilt)
            }
            if p.t > pos(e) + SEC / 20 {
                silence(e, p.t)?;
            }
            write_audio(e, s, &p.pcm)?;
        }
        // nothing playing: keep the sound track up to 100 ms ago (newer packets may still be on their way)
        silence(e, until - SEC / 10)
    }

    // ---- closing segments and saving, on their own thread so capture never waits ----

    enum Job {
        Done(Enc),
        Save(Option<Enc>), // with the segment being recorded, which the save closes
    }

    /// A segment closed by Finalize, with what the writer still held just before.
    struct Closed {
        seg: Seg,
        path: PathBuf,
        ok: bool,
        ms: u128,
        lag: Option<i64>,         // video encoder behind at the segment end (ms)
        rate: Option<(u32, u32)>, // the writer's average frames/s taken and encoded
        desc: String,             // for the save lines at stop
    }

    fn close(enc: Enc) -> Closed {
        // what the writer still held when the segment ended: frames/packets taken but not yet encoded
        let stats = |s: u32| unsafe {
            let mut st = MF_SINK_WRITER_STATISTICS { cb: size_of::<MF_SINK_WRITER_STATISTICS>() as u32, ..Default::default() };
            enc.w.GetStatistics(s, &mut st).ok().map(|_| st)
        };
        let held = |s: u32| {
            stats(s).map(|st| {
                (
                    st.qwNumSamplesReceived.saturating_sub(st.qwNumSamplesEncoded),
                    (st.llLastTimestampReceived - st.llLastTimestampEncoded) / 10_000,
                )
            })
        };
        let video = held(0);
        let rate = stats(0).map(|st| (st.dwAverageSampleRateReceived, st.dwAverageSampleRateEncoded));
        let sound = enc.audio.and_then(held);
        let t = Instant::now();
        let r = unsafe { enc.w.Finalize() };
        let ms = t.elapsed().as_millis();
        let part = |name: &str, h: Option<(u64, i64)>| h.map_or(String::new(), |(n, lag)| format!(", {name} {n} not encoded ({lag} ms)"));
        let desc = format!("{ms} ms{}{}", part("video", video), part("sound", sound));
        if let Err(e) = &r {
            eprintln!("rs-replay: segment {}: {e}", enc.seg.index);
            let _ = std::fs::remove_file(&enc.path);
        }
        Closed { seg: enc.seg, path: enc.path.clone(), ok: r.is_ok(), ms, lag: video.map(|v| v.1.max(0)), rate, desc }
    }

    /// alpha.126: what the worker is doing, with the time it started (seconds since 1970), so a save that gets no answer
    /// can say where the recorder is stuck (CI saw a save wait 120 s about once in seven runs).
    /// alpha.147: the longest a save waits for the newest segment to close. A hardware encoder closes in well under a
    /// second and the CI VM's software encoder in about 4 s; past this the save goes without it.
    const NEWEST_WAIT: Duration = Duration::from_secs(15);

    fn doing(what: &str) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let _ = std::fs::write(ring_dir().join("worker.txt"), format!("{now} {what}"));
    }

    fn worker(rx: mpsc::Receiver<Job>, len: u64, dir: PathBuf, saved: usize) {
        doing("waiting for a segment");
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut ring: Vec<(Seg, PathBuf)> = vec![];
        // how long closing each segment took, and the ones closed for a save (to tell the encoder's flush from the rest)
        let (mut fin, mut fin_save) = (vec![], vec![]);
        let (mut backlog, mut rates) = (vec![], vec![]);
        let mut keep_closed = |c: Closed, ring: &mut Vec<(Seg, PathBuf)>| {
            fin.push(c.ms);
            backlog.extend(c.lag);
            rates.extend(c.rate);
            if c.ok {
                ring.push((c.seg, c.path));
                // a segment that closed late (alpha.147) goes back in its place, so the oldest is still first
                ring.sort_by_key(|r| r.0.index);
                while ring.len() > keep(len) {
                    let _ = std::fs::remove_file(ring.remove(0).1);
                }
            }
        };
        // alpha.147: newest segments a save stopped waiting for; kept here until they close, then put in the ring
        let mut late: Vec<std::thread::JoinHandle<Closed>> = vec![];
        for job in rx {
            for h in late.extract_if(.., |h| h.is_finished()) {
                if let Ok(c) = h.join() {
                    keep_closed(c, &mut ring);
                }
            }
            match job {
                Job::Done(enc) => {
                    doing(&format!("closing segment {}", enc.seg.index));
                    let c = close(enc);
                    keep_closed(c, &mut ring);
                    doing("waiting for a segment");
                }
                Job::Save(newest) => {
                    let t = Instant::now();
                    doing(&format!(
                        "saving ({} closed segments, newest {})",
                        ring.len(),
                        if newest.is_some() { "still open" } else { "none" }
                    ));
                    // alpha.64: the newest segment is closed on its own thread while the older ones are already being joined;
                    // the join waits for it only when it gets there
                    let last = newest.as_ref().map(|e| (e.seg, e.path.clone()));
                    let mut closing = newest.map(|e| {
                        std::thread::spawn(move || {
                            unsafe {
                                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                            }
                            close(e)
                        })
                    });
                    let mut all = ring.clone();
                    all.extend(last.clone());
                    let segs: Vec<Seg> = all.iter().map(|r| r.0).collect();
                    let asked = ring_dir().join("save-len.txt");
                    let len = std::fs::read_to_string(&asked).ok().and_then(|n| n.trim().parse::<u64>().ok()).map_or(len, |n| n.min(len));
                    let _ = std::fs::remove_file(&asked);
                    let picked = pick(&segs, len);
                    let files: Vec<(Seg, PathBuf)> = all.iter().filter(|r| picked.contains(&r.0)).cloned().collect();
                    let out = dir.join(file_name());
                    let (mut waited, mut closed) = (Duration::ZERO, None::<Closed>);
                    let mut ready = |s: &Seg| {
                        if last.as_ref().is_none_or(|l| l.0 != *s) {
                            return true;
                        }
                        if let Some(h) = closing.take() {
                            doing("saving: older segments joined, waiting for the newest to close");
                            let w = Instant::now();
                            // alpha.147: a writer that does not finish (CI saw one hang for minutes) no longer holds the
                            // save; after NEWEST_WAIT the save goes without the newest segment, which joins the ring later
                            while !h.is_finished() && w.elapsed() < NEWEST_WAIT {
                                std::thread::sleep(Duration::from_millis(20));
                            }
                            if h.is_finished() {
                                closed = h.join().ok();
                            } else {
                                eprintln!(
                                    "rs-replay: save: the newest segment did not close within {} s; saved without its last seconds",
                                    NEWEST_WAIT.as_secs()
                                );
                                late.push(h);
                            }
                            waited += w.elapsed();
                        }
                        closed.as_ref().is_some_and(|c| c.ok)
                    };
                    let done = std::fs::create_dir_all(&dir)
                        .map_err(|e| e.to_string())
                        .and_then(|_| remux(&files, save_start(&picked, len), &out, &mut ready).map_err(|e| e.to_string()));
                    if let Some(h) = closing.take() {
                        closed = h.join().ok();
                    }
                    // without the newest segment (alpha.147) the time spent waiting for it stands in for its closing time
                    let close_ms = closed.as_ref().map_or(waited.as_millis(), |c| c.ms);
                    if let Some(c) = closed {
                        fin_save.push(c.desc.clone());
                        keep_closed(c, &mut ring);
                    }
                    let join_ms = t.elapsed().saturating_sub(waited).as_millis();
                    let msg = match done {
                        Ok(secs) => {
                            println!("saved {} ({secs:.1} s of video, {} ms)", out.display(), t.elapsed().as_millis());
                            format!("{}\n{secs:.1}\n{join_ms}\n{close_ms}", out.display())
                        }
                        Err(e) => {
                            eprintln!("rs-replay: save: {e}");
                            format!("error: {e}")
                        }
                    };
                    let _ = std::fs::write(ring_dir().join("last.txt"), msg);
                    unsafe { SetEvent(saved as HANDLE) };
                    doing("waiting for a segment");
                }
            }
        }
        for h in late {
            if let Ok(c) = h.join() {
                keep_closed(c, &mut ring);
            }
        }
        for (_, p) in ring {
            let _ = std::fs::remove_file(p);
        }
        if !fin.is_empty() {
            fin.sort_unstable();
            backlog.sort_unstable();
            println!(
                "closing a segment: {} ms typical, {} ms at most over {}; video encoder behind when a segment ended: {} ms typical, {} ms at most (near 0 when it keeps up)",
                fin[fin.len() / 2],
                fin[fin.len() - 1],
                fin.len(),
                backlog.get(backlog.len() / 2).unwrap_or(&0),
                backlog.last().unwrap_or(&0)
            );
            if !rates.is_empty() {
                // the writer's own averages (frames per second): encoded below taken means the encoder cannot keep up
                let n = rates.len() as u32;
                let (r, e) = rates.iter().fold((0, 0), |(a, b), (x, y)| (a + x, b + y));
                println!("video frames per second: {} taken, {} encoded (average over {n} segments)", r / n, e / n);
            }
            for f in &fin_save {
                println!("closed for a save: {f}");
            }
        }
    }

    /// alpha.174: `rs-replay shot` with no recorder running: capture the main screen once, write the PNG, exit.
    fn one_shot(args: &[String]) -> i32 {
        let dir = match opts(args) {
            Ok(o) => o.dir,
            Err(e) => {
                eprintln!("rs-replay: {e}");
                return 2;
            }
        };
        let run = || -> Result<PathBuf> {
            let c = open()?;
            // the first frame can be empty until something is drawn: wait up to 2 s for one with content
            let t = Instant::now();
            loop {
                let (mut info, mut res) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
                match unsafe { c.dup.AcquireNextFrame(200, &mut info, &mut res) } {
                    Ok(()) => {
                        let r = res.as_ref().and_then(|r| r.cast::<ID3D11Texture2D>().ok());
                        if let Some(r) = r.filter(|_| info.LastPresentTime != 0 || t.elapsed() > Duration::from_secs(2)) {
                            unsafe { c.ctx.CopyResource(&c.pool[0], &r) };
                            let _ = unsafe { c.dup.ReleaseFrame() };
                            break;
                        }
                        let _ = unsafe { c.dup.ReleaseFrame() };
                    }
                    Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT && t.elapsed() < Duration::from_secs(3) => {}
                    Err(e) => return Err(e),
                }
            }
            let px = shot_pixels(&c, &c.pool[0])?;
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join(file_name().replace("replay-", "shot-").replace(".mp4", ".png"));
            write_png(&path, c.size, &px)?;
            Ok(path)
        };
        match run() {
            Ok(p) => {
                println!("screenshot: {}", p.display());
                0
            }
            Err(e) => {
                eprintln!("rs-replay: screenshot: {e}");
                1
            }
        }
    }

    /// alpha.173: the frame's pixels (BGRA, rows packed, alpha set opaque) through one staging texture, read once.
    fn shot_pixels(c: &Capture, tex: &ID3D11Texture2D) -> Result<Vec<u8>> {
        unsafe {
            let dev = c.ctx.GetDevice()?;
            let desc = D3D11_TEXTURE2D_DESC {
                Width: c.size.0,
                Height: c.size.1,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
            };
            let mut st = None;
            dev.CreateTexture2D(&desc, None, Some(&mut st))?;
            let st = st.ok_or_else(|| fail("no staging texture"))?;
            c.ctx.CopyResource(&st, tex);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            c.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let (w, h) = (c.size.0 as usize, c.size.1 as usize);
            let mut px = vec![0u8; w * h * 4];
            for y in 0..h {
                let row = std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w * 4);
                px[y * w * 4..(y + 1) * w * 4].copy_from_slice(row);
            }
            c.ctx.Unmap(&st, 0);
            px.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
            Ok(px)
        }
    }

    /// PNG through Windows' own encoder (WIC), on its own thread so capture does not wait for it.
    fn write_png(path: &Path, (w, h): (u32, u32), px: &[u8]) -> Result<()> {
        use windows::Win32::Foundation::GENERIC_WRITE;
        use windows::Win32::Graphics::Imaging::*;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_ALL)?;
            let stream = f.CreateStream()?;
            stream.InitializeFromFilename(&HSTRING::from(path.as_os_str()), GENERIC_WRITE.0)?;
            let enc = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            enc.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.ok_or_else(|| fail("no PNG frame"))?;
            frame.Initialize(None)?;
            frame.SetSize(w, h)?;
            let mut fmt = GUID_WICPixelFormat32bppBGRA;
            frame.SetPixelFormat(&mut fmt)?;
            if fmt != GUID_WICPixelFormat32bppBGRA {
                return Err(fail("the PNG encoder does not take BGRA"));
            }
            frame.WritePixels(h, w * 4, px)?;
            frame.Commit()?;
            enc.Commit()
        }
    }

    fn tidy(args: &[String]) -> i32 {
        let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1));
        let Some(keep) = get("--keep").and_then(|v| winrust_game::replay::parse_keep(v)) else {
            eprintln!("usage: rs-replay tidy --keep 20g [--dir D] [--yes]");
            return 2;
        };
        let dir = get("--dir")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(r"Videos\Replays"));
        let files: Vec<(String, u64, u64)> = std::fs::read_dir(&dir)
            .map(|r| {
                r.flatten()
                    .filter_map(|e| {
                        let m = e.metadata().ok()?;
                        let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
                        Some((e.file_name().to_string_lossy().into_owned(), m.len(), t))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let plan = winrust_game::replay::tidy_plan(&files, keep);
        let yes = args.iter().any(|a| a == "--yes");
        for n in &plan {
            if yes {
                match std::fs::remove_file(dir.join(n)) {
                    Ok(()) => println!("deleted {n}"),
                    Err(e) => eprintln!("rs-replay: {n}: {e}"),
                }
            } else {
                println!("would delete {n}");
            }
        }
        println!(
            "{} file(s) {} to keep {} within {} MB{}",
            plan.len(),
            if yes { "deleted" } else { "to delete" },
            dir.display(),
            keep >> 20,
            if yes || plan.is_empty() { "" } else { "; add --yes to delete them" }
        );
        0
    }

    fn file_name() -> String {
        let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut t) };
        // alpha.229: the foreground program's name (from the process list by its window's id; no handle to it)
        let mut pid = 0u32;
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
                windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow(),
                &mut pid,
            )
        };
        let fg = winrust_common::proc::list().into_iter().find(|p| p.0 == pid).map(|p| p.1);
        format!(
            "replay-{:04}{:02}{:02}-{:02}{:02}{:02}{}.mp4",
            t.wYear,
            t.wMonth,
            t.wDay,
            t.wHour,
            t.wMinute,
            t.wSecond,
            winrust_game::replay::name_part(fg.as_deref())
        )
    }

    struct Probe {
        frames: u64,
        keys: u64,
        seconds: f64,
        size: (u32, u32),
        audio_seconds: f64,
        audio_peak: f32,
    }

    fn major(t: &IMFMediaType) -> GUID {
        unsafe { t.GetGUID(&MF_MT_MAJOR_TYPE).unwrap_or_default() }
    }

    /// Every compressed sample of every stream in time order, with its stream index and time.
    fn read_all(path: &Path, mut each: impl FnMut(usize, IMFSample, i64) -> Result<()>) -> Result<()> {
        unsafe {
            let r = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), None)?;
            let mut streams = 0;
            while r.GetCurrentMediaType(streams).is_ok() {
                streams += 1;
            }
            r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, true)?;
            let mut ended = 0;
            while ended < streams {
                let (mut idx, mut flags, mut ts, mut s) = (0u32, 0u32, 0i64, None);
                r.ReadSample(MF_SOURCE_READER_ANY_STREAM.0 as u32, 0, Some(&mut idx), Some(&mut flags), Some(&mut ts), Some(&mut s))?;
                if let Some(s) = s {
                    each(idx as usize, s, ts)?;
                }
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    r.SetStreamSelection(idx, false)?;
                    ended += 1;
                }
            }
            Ok(())
        }
    }

    fn is_key(s: &IMFSample) -> bool {
        unsafe { s.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) != 0 }
    }

    fn probe(path: &Path) -> Result<Probe> {
        let mut types = vec![];
        read_types(path, &mut types)?;
        let video = types.iter().position(|t| major(t) == MFMediaType_Video).ok_or_else(|| fail("no video stream"))?;
        let (mut frames, mut keys, mut end, mut audio_end) = (0, 0, 0i64, 0i64);
        read_all(path, |i, s, ts| {
            let e = ts + unsafe { s.GetSampleDuration() }.unwrap_or(0);
            if i == video {
                frames += 1;
                keys += u64::from(is_key(&s));
                end = end.max(e);
            } else {
                audio_end = audio_end.max(e);
            }
            Ok(())
        })?;
        let sz = unsafe { types[video].GetUINT64(&MF_MT_FRAME_SIZE)? };
        let audio_peak = if types.iter().any(|t| major(t) == MFMediaType_Audio) { peak(path)? } else { 0.0 };
        Ok(Probe {
            frames,
            keys,
            seconds: end as f64 / SEC as f64,
            size: ((sz >> 32) as u32, sz as u32),
            audio_seconds: audio_end as f64 / SEC as f64,
            audio_peak,
        })
    }

    /// The loudest sample of the sound track, 0 to 1 (decodes it).
    fn peak(path: &Path) -> Result<f32> {
        unsafe {
            let r = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), None)?;
            let stream = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
            r.SetCurrentMediaType(stream, None, &t)?;
            let mut peak = 0f32;
            loop {
                let (mut flags, mut s) = (0u32, None);
                r.ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut s))?;
                if let Some(s) = s {
                    let b = s.ConvertToContiguousBuffer()?;
                    let (mut p, mut n) = (std::ptr::null_mut(), 0u32);
                    b.Lock(&mut p, None, Some(&mut n))?;
                    for &x in std::slice::from_raw_parts(p as *const f32, n as usize / 4) {
                        peak = peak.max(x.abs());
                    }
                    b.Unlock()?;
                }
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    return Ok(peak);
                }
            }
        }
    }

    /// Joins the segments into one MP4 without re-encoding, from the last key frame at or before `from`;
    /// returns the seconds of video.
    /// `ready` is asked before each file is read: false leaves that file out.
    fn remux(files: &[(Seg, PathBuf)], from: i64, out: &Path, ready: &mut dyn FnMut(&Seg) -> bool) -> Result<f64> {
        // asked one file at a time, just before it is read, so the older segments are joined while the newest is still closing
        // (alpha.64 asked for all of them up front and so waited first)
        let mut rest = files.iter();
        let Some(first) = rest.by_ref().find(|f| ready(&f.0)) else { return Err(fail("nothing recorded yet")) };
        unsafe {
            // the output's streams: those of the newest-size segments, by kind (video, sound)
            let mut kinds = vec![];
            doing("saving: reading the first segment's streams");
            read_types(&first.1, &mut kinds)?;
            doing("saving: creating the output file");
            let w = MFCreateSinkWriterFromURL(&HSTRING::from(out.as_os_str()), None, None)?;
            let mut outs = vec![];
            for t in &kinds {
                let s = w.AddStream(t)?;
                w.SetInputMediaType(s, t, None)?;
                outs.push((major(t), s));
            }
            w.BeginWriting()?;
            let mut base: Option<i64> = None;
            let mut held: Vec<(u32, i64, IMFSample)> = vec![]; // from the last key frame up to `from`
            let mut end = 0i64;
            // a lazy filter: the newest segment's turn comes only after the older ones are written
            let n = files.len();
            for (k, (seg, path)) in std::iter::once(first).chain(rest.filter(|f| ready(&f.0))).enumerate() {
                // alpha.234: which file a save is on, so a save that gets no answer says whether it hangs opening a
                // segment, reading it or finishing the output (CI saw two hangs in a row on 12-25, both before the newest)
                doing(&format!("saving: opening segment {} of {n} ({})", k + 1, seg.index));
                let mut types = vec![];
                read_types(path, &mut types)?;
                doing(&format!("saving: reading segment {} of {n} ({})", k + 1, seg.index));
                let map: Vec<Option<(u32, bool)>> =
                    types.iter().map(|t| outs.iter().find(|o| o.0 == major(t)).map(|o| (o.1, o.0 == MFMediaType_Video))).collect();
                read_all(path, |i, smp, ts| {
                    let Some(&Some((s, video))) = map.get(i) else { return Ok(()) };
                    let abs = seg.start + ts;
                    let b = match base {
                        Some(b) => b,
                        None if !video => {
                            if !held.is_empty() {
                                held.push((s, abs, smp));
                            }
                            return Ok(());
                        }
                        None if abs <= from => {
                            if is_key(&smp) {
                                held.clear();
                            }
                            if is_key(&smp) || !held.is_empty() {
                                held.push((s, abs, smp));
                            }
                            return Ok(());
                        }
                        None => {
                            if held.is_empty() && !is_key(&smp) {
                                return Ok(());
                            }
                            let b = held.first().map_or(abs, |h| h.1);
                            base = Some(b);
                            for (hs, a, h) in held.drain(..) {
                                if a >= b {
                                    h.SetSampleTime(a - b)?;
                                    w.WriteSample(hs, &h)?;
                                }
                            }
                            b
                        }
                    };
                    if abs < b {
                        return Ok(());
                    }
                    if video {
                        end = end.max(abs - b + smp.GetSampleDuration().unwrap_or(0));
                    }
                    smp.SetSampleTime(abs - b)?;
                    w.WriteSample(s, &smp)
                })?;
            }
            doing("saving: finishing the output file");
            w.Finalize()?;
            Ok(end as f64 / SEC as f64)
        }
    }

    fn read_types(path: &Path, types: &mut Vec<IMFMediaType>) -> Result<()> {
        unsafe {
            let r = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), None)?;
            while let Ok(t) = r.GetCurrentMediaType(types.len() as u32) {
                types.push(t);
            }
        }
        Ok(())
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
        let (shot_ev, _) = event(SHOT_EV);
        unsafe { SetConsoleCtrlHandler(Some(on_ctrl), 1) };
        let ring = ring_dir();
        let _ = std::fs::remove_dir_all(&ring);
        if let Err(e) = std::fs::create_dir_all(&ring) {
            eprintln!("rs-replay: {}: {e}", ring.display());
            return 1;
        }
        // alpha.228: room for the saves (the replay folder's drive) and for the ring (the temporary folder's drive)
        for (what, at) in [("the replay folder", o.dir.clone()), ("the recording buffer", ring.clone())] {
            let probe = if at.exists() { at.clone() } else { at.ancestors().find(|p| p.exists()).map_or(at.clone(), Path::to_path_buf) };
            let w: Vec<u16> = std::os::windows::ffi::OsStrExt::encode_wide(probe.as_os_str()).chain([0]).collect();
            let mut free = 0u64;
            if unsafe {
                windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
                    w.as_ptr(),
                    &mut free,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            } != 0
                && let Some(n) = winrust_game::replay::space_note(free, o.mbps, o.len as u32)
            {
                eprintln!("rs-replay: {what} ({}): {n}", at.display());
            }
        }
        let hotkey = unsafe { RegisterHotKey(std::ptr::null_mut(), 1, o.hotkey.0 | MOD_NOREPEAT, o.hotkey.1) } != 0;
        let shot_key = unsafe { RegisterHotKey(std::ptr::null_mut(), 2, o.shot_key.0 | MOD_NOREPEAT, o.shot_key.1) } != 0;
        if !hotkey {
            eprintln!("rs-replay: the hotkey is taken by another program; `rs-replay save` still works");
        }

        let (tx, rx) = mpsc::channel();
        let (len, dir, saved) = (o.len, o.dir.clone(), saved_ev as usize);
        let worker = std::thread::spawn(move || worker(rx, len, dir, saved));
        // alpha.241: every 5 s, where the recording loop is (one small file write; read only by a save that gets no answer)
        std::thread::spawn(|| {
            while !STOP.load(Ordering::SeqCst) {
                let _ = std::fs::write(
                    ring_dir().join("recorder.txt"),
                    format!("{} {}", BEAT.load(Ordering::Relaxed), STAGES.get(STAGE.load(Ordering::Relaxed)).unwrap_or(&"?")),
                );
                std::thread::sleep(std::time::Duration::from_secs(5));
            }
        });
        let t0 = qpc();
        let now = || qpc() - t0;
        let (atx, arx) = mpsc::channel();
        let sound_thread = o.sound.then(|| {
            let tone = o.tone;
            std::thread::spawn(move || sound(atx, t0, tone))
        });
        let mut pending: VecDeque<Packet> = VecDeque::new();
        // a finished segment gets its sound up to `until`, then goes to the worker to be closed
        let finish = |enc: &mut Option<Enc>, pending: &mut VecDeque<Packet>, until: i64| {
            if let Some(mut e) = enc.take() {
                if let Err(err) = feed_audio(&mut e, pending, until) {
                    eprintln!("rs-replay: sound: {err}");
                }
                let _ = tx.send(Job::Done(e));
            }
        };

        let period = SEC / i64::from(o.fps);
        let mut cap: Option<Capture> = None;
        let mut enc: Option<Enc> = None;
        let (mut slot, mut last_write, mut last_tex, mut next_tex) = (0i64, 0i64, None::<usize>, 0usize);
        let (mut index, mut announced) = (0u64, false);
        let mut want_shot = false;
        let (mut cost, mut restarts, began, mut mem, mut gpu) = (Hist::default(), 0u32, Instant::now(), vec![], None::<u64>);
        println!(
            "rs-replay: keeping the last {} s at up to {} fps, {} Mbit/s, {}; save with `rs-replay save`{}",
            o.len,
            o.fps,
            o.mbps,
            o.res.map_or("at the screen's size".to_owned(), |h| format!("{h} lines high (smaller screens as they are)")),
            if hotkey { " or the hotkey" } else { "" }
        );
        println!(
            "rs-replay: screenshots with `rs-replay shot`{}",
            if shot_key { " or the screenshot hotkey" } else { " (the screenshot hotkey is taken by another program)" }
        );

        while !STOP.load(Ordering::SeqCst) && !fired(stop_ev) {
            BEAT.store(unix_now(), Ordering::Relaxed);
            stage(1);
            let mut save = fired(save_ev);
            want_shot |= fired(shot_ev);
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, std::ptr::null_mut(), WM_HOTKEY, WM_HOTKEY, PM_REMOVE) != 0 {
                    if msg.wParam == 2 {
                        want_shot = true;
                    } else {
                        save = true;
                    }
                }
            }
            pending.extend(arx.try_iter());
            if enc.is_none() {
                let old = now() - SEC;
                pending.retain(|p| p.t > old);
            }
            if save {
                let newest = enc.take().map(|mut e| {
                    if let Err(err) = feed_audio(&mut e, &mut pending, now()) {
                        eprintln!("rs-replay: sound: {err}");
                    }
                    e
                });
                let _ = tx.send(Job::Save(newest));
            }

            let Some(c) = cap.as_ref() else {
                stage(2);
                match open() {
                    Ok(c) => {
                        restarts += 1;
                        let rec = winrust_game::replay::out_size(c.size, o.res);
                        println!(
                            "capture: {}x{}, recorded at {}x{}, frames stay on the GPU: {}",
                            c.size.0,
                            c.size.1,
                            rec.0,
                            rec.1,
                            c.manager.is_some()
                        );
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
            stage(3);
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
                    finish(&mut enc, &mut pending, now());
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
            // alpha.173: a screenshot from the newest frame (copied before the next frame can overwrite it)
            if want_shot && let Some(l) = frame.map(|_| next_tex).or(last_tex) {
                want_shot = false;
                match shot_pixels(c, &c.pool[l]) {
                    Ok(px) => {
                        let path = o.dir.join(file_name().replace("replay-", "shot-").replace(".mp4", ".png"));
                        let size = c.size;
                        std::thread::spawn(move || match write_png(&path, size, &px) {
                            Ok(()) => println!("screenshot: {}", path.display()),
                            Err(e) => eprintln!("rs-replay: screenshot: {e}"),
                        });
                    }
                    Err(e) => eprintln!("rs-replay: screenshot: {e}"),
                }
            }
            let Some(t) = frame else { continue };

            if enc.as_ref().is_some_and(|e| t - e.seg.start >= SEGMENT as i64 * SEC) {
                stage(7);
                finish(&mut enc, &mut pending, t);
            }
            if enc.is_none() {
                stage(4);
                let path = ring.join(format!("seg-{index:06}.mp4"));
                match new_writer(&path, c, &o) {
                    Ok((w, audio)) => {
                        let keys = key_api(&w);
                        if !announced {
                            println!("encoder: {}", transforms(&w));
                            println!(
                                "key frames: {}",
                                if keys.is_some() { "every 2 s" } else { "encoder default (it takes no key-frame request)" }
                            );
                            announced = true;
                        }
                        let seg = Seg { index, start: t, end: t, size: winrust_game::replay::out_size(c.size, o.res) };
                        enc = Some(Enc { w, seg, path, audio, audio_frames: 0, keys, last_key: t, sampled: false });
                        index += 1;
                    }
                    Err(e) => {
                        eprintln!("rs-replay: encoder: {e}");
                        break;
                    }
                }
            }
            let Some(e) = enc.as_mut() else { break };
            let spent = Instant::now();
            stage(5);
            let wrote = write(e, &c.pool[next_tex], t, period);
            cost.add(spent.elapsed().as_micros() as u64);
            match wrote {
                Ok(()) => {
                    e.seg.end = t + period;
                    last_write = t;
                    last_tex = Some(next_tex);
                    next_tex = (next_tex + 1) % POOL;
                    if !e.sampled && t - e.seg.start >= SEGMENT as i64 * SEC / 2 {
                        mem.push(private_mb());
                        if let Some(g) = gpu_mb(&c.ctx) {
                            gpu = Some(gpu.map_or(g, |p| p.max(g)));
                        }
                        e.sampled = true;
                    }
                    stage(6);
                    if let Err(err) = feed_audio(e, &mut pending, now()) {
                        eprintln!("rs-replay: sound: {err}");
                    }
                }
                Err(err) => {
                    // the device is gone (driver reset, GPU switch): start capture and the segment again
                    eprintln!("rs-replay: frame: {err}");
                    finish(&mut enc, &mut pending, now());
                    cap = None;
                }
            }
        }

        finish(&mut enc, &mut pending, now());
        drop(tx);
        STOP.store(true, Ordering::SeqCst);
        if let Some(h) = sound_thread {
            let _ = h.join();
        }
        let _ = worker.join();
        let _ = std::fs::remove_dir_all(&ring);
        println!("{}", cost.line("frame cost (hand-off to the encoder)"));
        println!("capture started {restarts} time(s) (more than 1: display mode changes, fullscreen switches, lock screen)");
        println!("{}", own_cost(began));
        println!("{}", mem_trend(&mem, SEGMENT));
        println!("{}", gpu_line(gpu));
        println!("rs-replay: stopped");
        0
    }
}
