//! Master volume of the default playback device (Core Audio), through bare COM vtables: three interfaces, a few calls.
use std::ffi::c_void;
use windows_sys::{
    Win32::{
        Media::Audio::{MMDeviceEnumerator, eConsole, eRender},
        System::Com::{CLSCTX_ALL, CoCreateInstance},
    },
    core::{BOOL, GUID, HRESULT},
};

type P = *mut c_void;
const IID_ENUMERATOR: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);
const IID_VOLUME: GUID = GUID::from_u128(0x5cdf2c82_841e_4546_9722_0cf74078229a);

#[repr(C)]
struct Unknown {
    _query: usize,
    _add_ref: usize,
    release: unsafe extern "system" fn(P) -> u32,
}

#[repr(C)]
struct EnumeratorVtbl {
    u: Unknown,
    _enum_endpoints: usize,
    default_endpoint: unsafe extern "system" fn(P, i32, i32, *mut P) -> HRESULT,
}

#[repr(C)]
struct DeviceVtbl {
    u: Unknown,
    activate: unsafe extern "system" fn(P, *const GUID, u32, P, *mut P) -> HRESULT,
}

/// IAudioEndpointVolume up to GetMute (slots 3-6 and 8, 10-13 unused).
#[repr(C)]
struct VolumeVtbl {
    u: Unknown,
    _a: [usize; 4],
    set_level: unsafe extern "system" fn(P, f32, *const GUID) -> HRESULT,
    _b: usize,
    level: unsafe extern "system" fn(P, *mut f32) -> HRESULT,
    _c: [usize; 4],
    set_mute: unsafe extern "system" fn(P, BOOL, *const GUID) -> HRESULT,
    mute: unsafe extern "system" fn(P, *mut BOOL) -> HRESULT,
}

unsafe fn vt<T>(p: P) -> &'static T {
    unsafe { &**(p as *const *const T) }
}

/// Runs `f` on the default playback device's volume control; None without a playback device. COM is initialised by the UI.
fn with<R>(f: impl FnOnce(P, &VolumeVtbl) -> R) -> Option<R> {
    unsafe {
        let mut e: P = std::ptr::null_mut();
        if CoCreateInstance(&MMDeviceEnumerator, std::ptr::null_mut(), CLSCTX_ALL, &IID_ENUMERATOR, &mut e) < 0 {
            return None;
        }
        let mut d: P = std::ptr::null_mut();
        let ok = (vt::<EnumeratorVtbl>(e).default_endpoint)(e, eRender, eConsole, &mut d) >= 0;
        (vt::<EnumeratorVtbl>(e).u.release)(e);
        if !ok {
            return None;
        }
        let mut v: P = std::ptr::null_mut();
        let ok = (vt::<DeviceVtbl>(d).activate)(d, &IID_VOLUME, CLSCTX_ALL, std::ptr::null_mut(), &mut v) >= 0;
        (vt::<DeviceVtbl>(d).u.release)(d);
        if !ok {
            return None;
        }
        let r = f(v, vt::<VolumeVtbl>(v));
        (vt::<VolumeVtbl>(v).u.release)(v);
        Some(r)
    }
}

/// (level 0..1, muted)
pub fn get() -> Option<(f32, bool)> {
    with(|v, t| unsafe {
        let (mut l, mut m) = (0f32, 0 as BOOL);
        (t.level)(v, &mut l);
        (t.mute)(v, &mut m);
        (l, m != 0)
    })
}

pub fn set(level: f32) {
    with(|v, t| unsafe {
        (t.set_level)(v, level, std::ptr::null());
        (t.set_mute)(v, 0, std::ptr::null());
    });
}

pub fn set_mute(on: bool) {
    with(|v, t| unsafe { (t.set_mute)(v, on as BOOL, std::ptr::null()) });
}
