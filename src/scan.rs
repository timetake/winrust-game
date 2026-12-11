//! Where each launcher keeps its list of installed games, read straight from its files and registry keys.
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};
use windows_sys::Win32::{
    Foundation::ERROR_SUCCESS,
    System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
    },
};
use winrust_game::{
    library::{self, Game, Source},
    stats::{self, Play},
};

pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Every installed game with its play history and cover, in library order.
pub fn all() -> Vec<Game> {
    let mut v = steam();
    v.extend(epic());
    v.extend(gog());
    v.extend(manual());
    let root = steam_root();
    stats::apply(&mut v, &root.as_deref().map(steam_history).unwrap_or_default(), &own_stats());
    for g in &mut v {
        g.cover = cover(g, root.as_deref()).map(|p| p.to_string_lossy().into_owned());
    }
    library::merge(v)
}

/// rs-game's own play history (per user).
pub fn stats_file() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map_or_else(program_data, PathBuf::from).join(r"WinRust\game-stats.txt")
}

pub fn own_stats() -> HashMap<String, Play> {
    fs::read_to_string(stats_file()).map(|t| stats::parse(&t)).unwrap_or_default()
}

pub fn save_stats(s: &HashMap<String, Play>) {
    let f = stats_file();
    if let Some(d) = f.parent() {
        let _ = fs::create_dir_all(d);
    }
    let _ = fs::write(f, stats::write(s));
}

/// Steam's history from the most recently used account's localconfig.vdf.
fn steam_history(root: &Path) -> HashMap<u32, Play> {
    let Ok(users) = fs::read_dir(root.join("userdata")) else { return HashMap::new() };
    let newest = users
        .flatten()
        .map(|u| u.path().join(r"config\localconfig.vdf"))
        .filter_map(|p| Some((fs::metadata(&p).ok()?.modified().ok()?, p)))
        .max_by_key(|(t, _)| *t);
    newest.and_then(|(_, p)| fs::read_to_string(p).ok()).map(|t| stats::steam_localconfig(&t)).unwrap_or_default()
}

/// The user's own picture in %ProgramData%\WinRust\covers (`<game name>.jpg` or `.png`), else Steam's library art.
pub fn cover(g: &Game, steam: Option<&Path>) -> Option<PathBuf> {
    let dir = program_data().join(r"WinRust\covers");
    let stem = library::cover_stem(&g.name);
    if let Some(p) = ["jpg", "png"].iter().map(|e| dir.join(format!("{stem}.{e}"))).find(|p| p.is_file()) {
        return Some(p);
    }
    let (id, root) = (g.steam_id?, steam?);
    let cache = root.join(r"appcache\librarycache");
    let flat = cache.join(format!("{id}_library_600x900.jpg"));
    if flat.is_file() {
        return Some(flat);
    }
    // newer Steam: librarycache\<id>\library_600x900.jpg, sometimes one hashed folder deeper
    let folder = cache.join(id.to_string());
    let direct = folder.join("library_600x900.jpg");
    if direct.is_file() {
        return Some(direct);
    }
    fs::read_dir(folder).ok()?.flatten().map(|e| e.path().join("library_600x900.jpg")).find(|p| p.is_file())
}

pub fn program_data() -> PathBuf {
    std::env::var_os("ProgramData").map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from)
}

/// The user's own list (see `library::manual`).
pub fn manual_file() -> PathBuf {
    program_data().join(r"WinRust\games.txt")
}

fn reg_str(root: HKEY, key: &str, value: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = size_of_val(&buf) as u32;
    let r = unsafe {
        RegGetValueW(root, w(key).as_ptr(), w(value).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len)
    };
    if r != ERROR_SUCCESS {
        return None;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

fn reg_subkeys(root: HKEY, key: &str) -> Vec<String> {
    let mut out = vec![];
    let mut hk: HKEY = std::ptr::null_mut();
    if unsafe { RegOpenKeyExW(root, w(key).as_ptr(), 0, KEY_READ, &mut hk) } != ERROR_SUCCESS {
        return out;
    }
    let mut buf = [0u16; 256];
    for i in 0.. {
        let mut len = buf.len() as u32;
        let r = unsafe {
            RegEnumKeyExW(
                hk,
                i,
                buf.as_mut_ptr(),
                &mut len,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if r != ERROR_SUCCESS {
            break;
        }
        out.push(String::from_utf16_lossy(&buf[..len as usize]));
    }
    unsafe { RegCloseKey(hk) };
    out
}

pub fn steam_root() -> Option<PathBuf> {
    reg_str(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath").map(|s| PathBuf::from(s.replace('/', "\\")))
}

fn steam() -> Vec<Game> {
    let Some(root) = steam_root() else {
        return vec![];
    };
    let mut libs = vec![root.clone()];
    if let Ok(t) = fs::read_to_string(root.join(r"steamapps\libraryfolders.vdf")) {
        libs.extend(library::steam_libraries(&t).into_iter().map(PathBuf::from));
    }
    let mut seen = HashSet::new();
    libs.retain(|l| seen.insert(l.to_string_lossy().to_lowercase()));
    let mut games = vec![];
    for lib in libs {
        let Ok(dir) = fs::read_dir(lib.join("steamapps")) else {
            continue;
        };
        for e in dir.flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            if name.starts_with("appmanifest_") && name.ends_with(".acf") {
                games.extend(fs::read_to_string(e.path()).ok().and_then(|t| library::steam_app(&t, &lib.to_string_lossy())));
            }
        }
    }
    games
}

fn epic() -> Vec<Game> {
    let Ok(dir) = fs::read_dir(program_data().join(r"Epic\EpicGamesLauncher\Data\Manifests")) else {
        return vec![];
    };
    dir.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("item")))
        .filter_map(|e| fs::read_to_string(e.path()).ok().and_then(|t| library::epic_item(&t)))
        .collect()
}

fn gog() -> Vec<Game> {
    const KEY: &str = r"SOFTWARE\WOW6432Node\GOG.com\Games";
    reg_subkeys(HKEY_LOCAL_MACHINE, KEY)
        .into_iter()
        .filter_map(|id| {
            let k = format!(r"{KEY}\{id}");
            let name = reg_str(HKEY_LOCAL_MACHINE, &k, "gameName")?;
            let exe = reg_str(HKEY_LOCAL_MACHINE, &k, "exe").filter(|e| !e.is_empty())?;
            let dir = reg_str(HKEY_LOCAL_MACHINE, &k, "path").filter(|d| !d.is_empty());
            Some(Game { dir, ..Game::new(name, Source::Gog, exe) })
        })
        .collect()
}

fn manual() -> Vec<Game> {
    fs::read_to_string(manual_file()).map(|t| library::manual(&t)).unwrap_or_default()
}
