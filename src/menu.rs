//! The system menu (Start on the controller, Tab on the keyboard) and the "boot into the library" shell value.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// Volume in percent, and muted: left/right change it, A mutes.
    Volume(u8, bool),
    /// Shell mode: start Explorer as the shell and step aside.
    Desktop,
    /// Boot straight into the library; the flag is whether it is on now.
    Boot(bool),
    Restart,
    Shutdown,
    SignOut,
    /// Normal mode: quit the library.
    Close,
}

pub fn items(shell: bool, boot: bool, volume: Option<(u8, bool)>) -> Vec<Item> {
    let mut v: Vec<Item> = volume.map(|(p, m)| Item::Volume(p, m)).into_iter().collect();
    if shell {
        v.push(Item::Desktop);
    }
    v.extend([Item::Boot(boot), Item::Restart, Item::Shutdown, Item::SignOut]);
    if !shell {
        v.push(Item::Close);
    }
    v
}

/// The Winlogon `Shell` value that starts the library at sign-in.
pub fn shell_value(exe: &str) -> String {
    format!("\"{exe}\" --shell")
}

/// The `Shell` value starts this exe.
pub fn is_ours(value: &str, exe: &str) -> bool {
    let v = value.trim().trim_start_matches('"').to_lowercase();
    !exe.is_empty() && v.starts_with(&exe.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_per_mode() {
        assert_eq!(items(true, true, None), [Item::Desktop, Item::Boot(true), Item::Restart, Item::Shutdown, Item::SignOut]);
        assert_eq!(items(false, false, Some((40, false)))[0], Item::Volume(40, false));
        assert_eq!(items(false, false, None).last(), Some(&Item::Close));
        assert!(!items(false, false, None).contains(&Item::Desktop));
    }

    #[test]
    fn shell_value_roundtrip() {
        let exe = r"C:\Program Files\WinRust\rs-game.exe";
        let v = shell_value(exe);
        assert_eq!(v, r#""C:\Program Files\WinRust\rs-game.exe" --shell"#);
        assert!(is_ours(&v, &exe.to_uppercase()));
        assert!(!is_ours("explorer.exe", exe));
        assert!(!is_ours(r"C:\Program Files\WinRust\rs-shell.exe", exe));
    }
}
