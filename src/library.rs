//! The game list: what each launcher's own files say is installed, turned into one sorted list.
use crate::vdf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Steam,
    Epic,
    Gog,
    Manual,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Steam => "Steam",
            Source::Epic => "Epic",
            Source::Gog => "GOG",
            Source::Manual => "PC",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub name: String,
    pub source: Source,
    /// What to hand the shell: a launcher URI (steam://, com.epicgames.launcher://) or a program path.
    pub launch: String,
    /// Steam app id, for cover art in Steam's library cache.
    pub steam_id: Option<u32>,
}

/// Library folders listed in Steam's libraryfolders.vdf (each holds a `steamapps` folder).
pub fn steam_libraries(libraryfolders: &str) -> Vec<String> {
    let n = vdf::parse(libraryfolders);
    let Some(root) = n.get("libraryfolders") else {
        return vec![];
    };
    root.children()
        .iter()
        .filter_map(|(_, f)| match f {
            vdf::Node::Obj(_) => f.str("path").map(str::to_owned),
            vdf::Node::Str(s) => Some(s.clone()), // the old format: "1" "D:\\Games"
        })
        .collect()
}

/// Steam's redistributables and runtimes: installed like games, never something to play.
const STEAM_TOOLS: &[u32] = &[228980, 1070560, 1391110, 1628350, 1493710, 2180100, 1826330];

/// One appmanifest_*.acf. Only fully installed games (StateFlags has bit 4); updating games keep the bit.
pub fn steam_app(acf: &str) -> Option<Game> {
    let n = vdf::parse(acf);
    let a = n.get("AppState")?;
    let id: u32 = a.str("appid")?.parse().ok()?;
    let flags: u32 = a.str("StateFlags").and_then(|s| s.parse().ok()).unwrap_or(4);
    if flags & 4 == 0 || STEAM_TOOLS.contains(&id) {
        return None;
    }
    let name = a.str("name").filter(|s| !s.is_empty())?.to_owned();
    Some(Game { name, source: Source::Steam, launch: format!("steam://rungameid/{id}"), steam_id: Some(id) })
}

/// One Epic Games Launcher manifest (`Manifests\*.item`, JSON).
pub fn epic_item(json: &str) -> Option<Game> {
    if json_bool(json, "bIsIncompleteInstall") == Some(true) {
        return None;
    }
    let app = json_str(json, "AppName")?;
    let name = json_str(json, "DisplayName").unwrap_or_else(|| app.clone());
    // The launcher's own shortcut form: namespace:catalog item:app name, with the colons escaped.
    let id = match (json_str(json, "CatalogNamespace"), json_str(json, "CatalogItemId")) {
        (Some(ns), Some(item)) if !ns.is_empty() && !item.is_empty() => {
            format!("{ns}%3A{item}%3A{app}")
        }
        _ => app,
    };
    Some(Game {
        name,
        source: Source::Epic,
        launch: format!("com.epicgames.launcher://apps/{id}?action=launch&silent=true"),
        steam_id: None,
    })
}

/// The user's own list, %ProgramData%\WinRust\games.txt: one `Name | C:\path\game.exe` per line, `#` starts a comment.
pub fn manual(text: &str) -> Vec<Game> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            let (name, target) = match l.split_once('|') {
                Some((n, t)) => (n.trim().to_owned(), t.trim().trim_matches('"').to_owned()),
                None => {
                    let t = l.trim_matches('"');
                    let file = t.rsplit(['\\', '/']).next().unwrap_or(t);
                    (file.rsplit_once('.').map_or(file, |(s, _)| s).to_owned(), t.to_owned())
                }
            };
            (!name.is_empty() && !target.is_empty()).then_some(Game { name, source: Source::Manual, launch: target, steam_id: None })
        })
        .collect()
}

/// One list: by name (case-insensitive), the same launch target only once (the first source wins).
pub fn merge(mut games: Vec<Game>) -> Vec<Game> {
    let mut seen = std::collections::HashSet::new();
    games.retain(|g| seen.insert(g.launch.to_lowercase()));
    games.sort_by_cached_key(|g| g.name.to_lowercase());
    games
}

/// The string value of `"key": "..."` at any depth (the manifests are flat enough for this).
pub fn json_str(json: &str, key: &str) -> Option<String> {
    let rest = json_value(json, key)?.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    out.push(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).unwrap_or('\u{fffd}'));
                }
                e => out.push(e),
            },
            c => out.push(c),
        }
    }
    None
}

pub fn json_bool(json: &str, key: &str) -> Option<bool> {
    let v = json_value(json, key)?;
    if v.starts_with("true") {
        Some(true)
    } else if v.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn json_value<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\"");
    let mut from = 0;
    while let Some(i) = json[from..].find(&pat) {
        let after = json[from + i + pat.len()..].trim_start();
        if let Some(v) = after.strip_prefix(':') {
            return Some(v.trim_start());
        }
        from += i + pat.len();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_libraries_new_and_old_format() {
        let new = "\"libraryfolders\" { \"0\" { \"path\" \"C:\\\\Steam\" } \"1\" { \"path\" \"D:\\\\SteamLibrary\" } }";
        assert_eq!(steam_libraries(new), vec![r"C:\Steam", r"D:\SteamLibrary"]);
        let old = "\"LibraryFolders\" { \"1\" \"E:\\\\Games\" }";
        assert_eq!(steam_libraries(old), vec![r"E:\Games"]);
    }

    #[test]
    fn steam_app_installed_only() {
        let ok = "\"AppState\" { \"appid\" \"1245620\" \"name\" \"ELDEN RING\" \"StateFlags\" \"4\" }";
        let g = steam_app(ok).unwrap();
        assert_eq!((g.name.as_str(), g.launch.as_str(), g.steam_id), ("ELDEN RING", "steam://rungameid/1245620", Some(1245620)));
        assert!(steam_app("\"AppState\" { \"appid\" \"1\" \"name\" \"X\" \"StateFlags\" \"1026\" }").is_none());
        assert!(
            steam_app("\"AppState\" { \"appid\" \"228980\" \"name\" \"Steamworks Common Redistributables\" \"StateFlags\" \"4\" }")
                .is_none()
        );
    }

    #[test]
    fn epic_manifest() {
        let j = r#"{ "FormatVersion": 0, "bIsIncompleteInstall": false, "DisplayName": "Hades \u00e9", "AppName": "Min",
            "CatalogNamespace": "ns1", "CatalogItemId": "item2", "InstallLocation": "C:\\Games\\Hades" }"#;
        let g = epic_item(j).unwrap();
        assert_eq!(g.name, "Hades é");
        assert_eq!(g.launch, "com.epicgames.launcher://apps/ns1%3Aitem2%3AMin?action=launch&silent=true");
        assert!(epic_item(r#"{"bIsIncompleteInstall": true, "AppName": "A"}"#).is_none());
    }

    #[test]
    fn manual_lines() {
        let g = manual("# mine\nMinecraft | \"C:\\Games\\MC\\mc.exe\"\n\nD:\\Emu\\retroarch.exe\n | nothing\n");
        assert_eq!(g.len(), 2);
        assert_eq!((g[0].name.as_str(), g[0].launch.as_str()), ("Minecraft", r"C:\Games\MC\mc.exe"));
        assert_eq!((g[1].name.as_str(), g[1].launch.as_str()), ("retroarch", r"D:\Emu\retroarch.exe"));
    }

    #[test]
    fn merge_sorts_and_dedups() {
        let g = |n: &str, l: &str| Game { name: n.into(), source: Source::Manual, launch: l.into(), steam_id: None };
        let m = merge(vec![g("b", "x"), g("A", "y"), g("c", "X")]);
        assert_eq!(m.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["A", "b"]);
    }
}
