//! alpha.150: DXGI's own Present events (Microsoft-Windows-DXGI, event 42 Present_Start) in a real-time ETW session, for
//! frame times without PresentMon: `rs-bench present` for a fixed time, `rs-session` for the whole game. Needs
//! administrator rights. Only the processes asked for are kept (all when none), as (process id, QPC time stamp).

use std::ptr::null;
use std::sync::Mutex;
use windows_sys::Win32::System::Diagnostics::Etw::*;

static PRESENTS: Mutex<Vec<(u32, i64)>> = Mutex::new(Vec::new());
static WANT: Mutex<Vec<u32>> = Mutex::new(Vec::new());
const DXGI: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9);

/// Presents seen, the QPC frequency, and events the trace lost.
pub type Presents = (Vec<(u32, i64)>, i64, u32);

unsafe extern "system" fn on_present(r: *mut EVENT_RECORD) {
    let h = unsafe { &(*r).EventHeader };
    let g = h.ProviderId;
    if (g.data1, g.data2, g.data3) != (0xca11c036, 0x0102, 0x4a2d) || h.EventDescriptor.Id != 42 {
        return;
    }
    let want = WANT.lock().unwrap();
    if want.is_empty() || want.contains(&h.ProcessId) {
        PRESENTS.lock().unwrap().push((h.ProcessId, h.TimeStamp));
    }
}

/// A running trace; `stop` ends it and hands back what it saw.
pub struct Trace {
    props: Vec<u64>,
    size: usize,
    h: CONTROLTRACE_HANDLE,
    t: PROCESSTRACE_HANDLE,
    reader: Option<std::thread::JoinHandle<u32>>,
    _name: Vec<u16>,
}

fn props(buf: &mut [u64], size: usize) -> *mut EVENT_TRACE_PROPERTIES {
    let p = buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
    unsafe {
        std::ptr::write_bytes(p as *mut u8, 0, size);
        (*p).Wnode.BufferSize = size as u32;
        (*p).LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
    }
    p
}

/// Starts the trace, keeping the presents of `pids` (all processes when empty). One at a time per machine: a trace
/// left behind by a run that was cut short is stopped first.
pub fn start(pids: &[u32]) -> Result<Trace, String> {
    let mut name: Vec<u16> = "WinRustPresent".encode_utf16().chain([0]).collect();
    let size = size_of::<EVENT_TRACE_PROPERTIES>() + name.len() * 2;
    let mut buf = vec![0u64; size.div_ceil(8)];
    unsafe {
        let p = props(&mut buf, size);
        ControlTraceW(CONTROLTRACE_HANDLE { Value: 0 }, name.as_ptr(), p, EVENT_TRACE_CONTROL_STOP);
        let p = props(&mut buf, size);
        (*p).Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        (*p).Wnode.ClientContext = 1; // QueryPerformanceCounter time stamps
        (*p).LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        (*p).BufferSize = 256;
        (*p).MinimumBuffers = 16;
        (*p).MaximumBuffers = 128;
        (*p).FlushTimer = 1;
        let mut h = CONTROLTRACE_HANDLE { Value: 0 };
        match StartTraceW(&mut h, name.as_ptr(), p) {
            0 => {}
            5 => return Err("starting the trace was refused: needs administrator rights".into()),
            e => return Err(format!("starting the trace failed (error {e})")),
        }
        let e = EnableTraceEx2(h, &DXGI, EVENT_CONTROL_CODE_ENABLE_PROVIDER, TRACE_LEVEL_VERBOSE as u8, 0, 0, 0, null());
        if e != 0 {
            ControlTraceW(h, null(), props(&mut buf, size), EVENT_TRACE_CONTROL_STOP);
            return Err(format!("enabling the DXGI provider failed (error {e})"));
        }
        PRESENTS.lock().unwrap().clear();
        *WANT.lock().unwrap() = pids.to_vec();
        let mut log: EVENT_TRACE_LOGFILEW = std::mem::zeroed();
        log.LoggerName = name.as_mut_ptr();
        log.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD | PROCESS_TRACE_MODE_RAW_TIMESTAMP;
        log.Anonymous2.EventRecordCallback = Some(on_present);
        let t = OpenTraceW(&mut log);
        let reader = std::thread::spawn(move || ProcessTrace(&t, 1, null(), null()));
        Ok(Trace { props: buf, size, h, t, reader: Some(reader), _name: name })
    }
}

impl Trace {
    pub fn stop(mut self) -> Presents {
        use windows_sys::Win32::System::Performance::QueryPerformanceFrequency;
        unsafe {
            let p = props(&mut self.props, self.size);
            ControlTraceW(self.h, null(), p, EVENT_TRACE_CONTROL_STOP);
            let lost = (*p).EventsLost + (*p).RealTimeBuffersLost;
            if let Some(r) = self.reader.take() {
                let _ = r.join();
            }
            CloseTrace(self.t);
            let mut f = 0i64;
            QueryPerformanceFrequency(&mut f);
            (std::mem::take(&mut *PRESENTS.lock().unwrap()), f, lost)
        }
    }
}
