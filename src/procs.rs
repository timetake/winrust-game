//! Is a game running: any process whose program sits in its install folder.
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
};
use winrust_game::watch;

/// Full program path, lowercase (`c:\games\hades\hades.exe`). None for processes we may not open.
fn path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let (mut b, mut n) = ([0u16; 520], 520u32);
        let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n) != 0;
        CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&b[..n as usize]).to_lowercase())
    }
}

/// `dir` is lowercase.
pub fn any_in(dir: &str) -> bool {
    winrust_common::proc::list().into_iter().filter(|(pid, _)| *pid > 4).any(|(pid, _)| path(pid).is_some_and(|p| watch::inside(dir, &p)))
}
