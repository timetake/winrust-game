//! Boot into the library: this user's Winlogon `Shell` value (HKCU; other users and the system are untouched).
//! Back to the desktop: the value is deleted. Recovery from a black screen: Ctrl+Alt+Del, Task Manager, run explorer.exe.
use crate::scan::w;
use windows_sys::Win32::{
    Foundation::ERROR_SUCCESS,
    System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW},
};
use winrust_game::menu;

const WINLOGON: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon";

fn exe() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn is_on() -> bool {
    let mut buf = [0u16; 1024];
    let mut len = size_of_val(&buf) as u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w(WINLOGON).as_ptr(),
            w("Shell").as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut len,
        )
    };
    let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
    r == ERROR_SUCCESS && menu::is_ours(&String::from_utf16_lossy(&buf[..n]), &exe())
}

pub fn set(on: bool) -> bool {
    unsafe {
        if on {
            let v = w(&menu::shell_value(&exe()));
            RegSetKeyValueW(HKEY_CURRENT_USER, w(WINLOGON).as_ptr(), w("Shell").as_ptr(), REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32)
                == ERROR_SUCCESS
        } else {
            // a value that is not there is fine too
            RegDeleteKeyValueW(HKEY_CURRENT_USER, w(WINLOGON).as_ptr(), w("Shell").as_ptr());
            true
        }
    }
}
