//! Game mode while a game runs: WinRust's "Game" profile (background CPU hogs get efficiency mode, see
//! winrust_common::eco) and the High performance power plan. Both go back to what they were afterwards.
use std::{fs, path::PathBuf, sync::Once};
use windows_sys::{
    Win32::{
        Foundation::{ERROR_SUCCESS, LocalFree},
        System::Power::{PowerGetActiveScheme, PowerSetActiveScheme},
    },
    core::GUID,
};

const HIGH_PERFORMANCE: GUID = GUID::from_u128(0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c);

static ECO: Once = Once::new();

#[derive(Default)]
pub struct GameMode {
    /// Some while on: what profile.txt held before (None: it did not exist).
    profile: Option<Option<String>>,
    scheme: Option<GUID>,
}

fn profile_file() -> PathBuf {
    crate::scan::program_data().join(r"WinRust\profile.txt")
}

impl GameMode {
    pub fn is_on(&self) -> bool {
        self.profile.is_some()
    }

    pub fn on(&mut self) {
        if self.is_on() {
            return;
        }
        let f = profile_file();
        self.profile = Some(fs::read_to_string(&f).ok());
        if let Some(dir) = f.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(&f, "game\n");
        // topbar already runs the EcoQoS loop; without it (rs-game alone, or as the shell) run it here.
        if winrust_common::proc::pids("topbar.exe").is_empty() {
            ECO.call_once(|| {
                std::thread::spawn(winrust_common::eco::auto_loop);
            });
        }
        unsafe {
            let mut cur: *mut GUID = std::ptr::null_mut();
            if PowerGetActiveScheme(std::ptr::null_mut(), &mut cur) == ERROR_SUCCESS && !cur.is_null() {
                let prev = *cur;
                LocalFree(cur.cast());
                if !same(&prev, &HIGH_PERFORMANCE) && PowerSetActiveScheme(std::ptr::null_mut(), &HIGH_PERFORMANCE) == ERROR_SUCCESS {
                    self.scheme = Some(prev);
                }
            }
        }
    }

    pub fn off(&mut self) {
        let Some(prev) = self.profile.take() else {
            return;
        };
        let f = profile_file();
        let _ = match prev {
            Some(t) => fs::write(&f, t),
            None => fs::remove_file(&f),
        };
        if let Some(s) = self.scheme.take() {
            unsafe { PowerSetActiveScheme(std::ptr::null_mut(), &s) };
        }
    }
}

fn same(a: &GUID, b: &GUID) -> bool {
    (a.data1, a.data2, a.data3, a.data4) == (b.data1, b.data2, b.data3, b.data4)
}
