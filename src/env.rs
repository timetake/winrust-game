//! rs-env's plan: which steps one `install` makes, how they are written down, and the order `restore` undoes them.
//! The steps themselves are rs-tune and WinRust's own installer; rs-env only sequences them and remembers what it did.
use crate::tune::Tier;
use std::path::PathBuf;

fn program_files() -> PathBuf {
    PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into()))
}

/// Where rs-tune and rs-env keep their journals: their own folder in Program Files (only an admin can edit it).
/// Not WinRust's folder: WinRust deletes `Program Files\WinRust` when its last plugin is uninstalled.
pub fn journal_dir() -> PathBuf {
    program_files().join(r"WinRust Game\journal")
}

/// Where v0.7 to v0.14.0 kept them, inside WinRust's folder.
pub fn old_journal_dir() -> PathBuf {
    program_files().join(r"WinRust\journal")
}

/// WinRust plugins in the order of WinRust's own plugin table. Its installer installs in this order and its rollback
/// uninstalls in reverse (rust-explorer before topbar, else the session is left with no panel and no shell).
pub const TABLE: [&str; 5] = ["rust-search", "rtaskmgr-win32", "topbar", "rust-explorer", "rust-settings"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Tune(Tier),
    Plugin(&'static str),
    /// alpha.156: a sign-in task that runs `rs-session auto` (measure only), so frame times, the display watch and the
    /// idle ranking build up from normal play; undone first by restore
    Measure,
    /// alpha.263: with rust-search, Windows' own "Fully disable Search UI" policy (Search.admx, Windows 11 22H2+), in place
    /// of WinRust's way of ending SearchHost whenever it starts; undone by deleting the value (only set when absent)
    SearchUi,
}

/// alpha.263: where Group Policy keeps "Fully disable Search UI" (Policy CSP Search/DisableSearch)
pub const SEARCH_UI_KEY: &str = r"HKLM\SOFTWARE\Policies\Microsoft\Windows\Windows Search";
pub const SEARCH_UI_VALUE: &str = "DisableSearch";
/// alpha.263: `sc config <svc> start= <mode>` for a service's Start value and DelayedAutostart flag (2 auto, 3 demand,
/// 4 disabled), to put WSearch back as it was
pub fn sc_start_mode(start: u32, delayed: bool) -> Option<&'static str> {
    match (start, delayed) {
        (2, true) => Some("delayed-auto"),
        (2, false) => Some("auto"),
        (3, _) => Some("demand"),
        (4, _) => Some("disabled"),
        _ => None,
    }
}

/// The value of a DWORD in `reg query` output (`    Start    REG_DWORD    0x2`)
pub fn reg_dword(out: &str, name: &str) -> Option<u32> {
    out.lines().find_map(|l| {
        let mut w = l.split_whitespace();
        (w.next()? == name && w.next()? == "REG_DWORD").then_some(())?;
        u32::from_str_radix(w.next()?.trim_start_matches("0x"), 16).ok()
    })
}

/// WinRust's own switch (rust-search settings, "keep Windows Search"): set, its installer leaves SearchHost alone
pub const KEEP_SEARCH_KEY: &str = r"HKLM\SOFTWARE\plugin-launcher";
pub const KEEP_SEARCH_VALUE: &str = "KeepWindowsSearch";

/// alpha.156: the scheduled task of `Step::Measure`.
pub const MEASURE_TASK: &str = r"\WinRust Game\session auto";

impl Step {
    pub fn line(self) -> String {
        match self {
            Step::Tune(t) => format!("tune {}", t.name()),
            Step::Plugin(p) => format!("plugin {p}"),
            Step::Measure => "measure".into(),
            Step::SearchUi => "search-ui".into(),
        }
    }
    fn parse(l: &str) -> Option<Step> {
        match l.trim() {
            "measure" => return Some(Step::Measure),
            "search-ui" => return Some(Step::SearchUi),
            _ => {}
        }
        match l.trim().split_once(' ')? {
            ("tune", t) => Tier::parse(t).map(Step::Tune),
            ("plugin", p) => TABLE.iter().find(|&&x| x == p).map(|&x| Step::Plugin(x)),
            _ => None,
        }
    }
}

/// What `install` does: rs-tune first (unless it already has changes of its own, which stay its own), then each plugin
/// that is not installed yet. A plugin that was already there is left to whoever installed it.
pub fn plan(tier: Option<Tier>, search: bool, installed: &[String], tune_in_use: bool, measure: bool) -> Vec<Step> {
    let mut v = vec![];
    if let Some(t) = tier.filter(|_| !tune_in_use) {
        v.push(Step::Tune(t));
    }
    for p in TABLE {
        if (p != "rust-search" || search) && !installed.iter().any(|x| x == p) {
            v.push(Step::Plugin(p));
        }
    }
    if search {
        v.push(Step::SearchUi);
    }
    if measure {
        v.push(Step::Measure);
    }
    v
}

/// The steps a state file records; an unknown line is an error, so restore never guesses.
pub fn parse_state(text: &str) -> Result<Vec<Step>, usize> {
    text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()).map(|(i, l)| Step::parse(l).ok_or(i + 1)).collect()
}

/// Reverse of install: plugins in reverse table order, then rs-tune (both may set PcaSvc and the like, and each journal
/// holds the value from before its own change).
pub fn undo_order(done: &[Step]) -> Vec<Step> {
    let mut v: Vec<Step> = [Step::Measure, Step::SearchUi].into_iter().filter(|s| done.contains(s)).collect();
    v.extend::<Vec<Step>>(TABLE.iter().rev().filter(|&&p| done.contains(&Step::Plugin(p))).map(|&p| Step::Plugin(p)).collect());
    v.extend(done.iter().filter(|s| matches!(s, Step::Tune(_))).copied());
    v
}

/// The word `plugin-launcher list` prints for an installed plugin, in each of its languages. `--lang` is not passed
/// because it also changes the user's WinRust language.
const INSTALLED: [&str; 5] = ["installed", "установлен", "インストール済み", "instalado", "已安装"];

/// Which of our plugins `plugin-launcher list` shows as installed. Each line is the name padded to 16 columns, then the
/// state; a longer name (rust-explorer-app) runs straight into it, so lines are matched by our names, not split.
pub fn parse_list(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| {
            let l = l.trim();
            TABLE.iter().find(|&&n| l.strip_prefix(n).is_some_and(|r| INSTALLED.contains(&r.trim()))).map(|&n| n.to_owned())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wsearch_back_as_it_was() {
        assert_eq!(sc_start_mode(2, true), Some("delayed-auto"));
        assert_eq!(sc_start_mode(3, false), Some("demand"));
        assert_eq!(sc_start_mode(9, false), None);
        let out = "\r\nHKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Services\\WSearch\r\n    Start    REG_DWORD    0x2\r\n    DelayedAutostart    REG_DWORD    0x1\r\n";
        assert_eq!(reg_dword(out, "Start"), Some(2));
        assert_eq!(reg_dword(out, "DelayedAutostart"), Some(1));
        assert_eq!(reg_dword(out, "Type"), None);
    }

    #[test]
    fn plan_skips_what_is_there() {
        let all = plan(Some(Tier::Recommended), false, &[], false, false);
        assert_eq!(
            all,
            [
                Step::Tune(Tier::Recommended),
                Step::Plugin("rtaskmgr-win32"),
                Step::Plugin("topbar"),
                Step::Plugin("rust-explorer"),
                Step::Plugin("rust-settings")
            ]
        );
        let some = plan(Some(Tier::Safe), true, &["topbar".into()], true, false);
        assert_eq!(
            some,
            [
                Step::Plugin("rust-search"),
                Step::Plugin("rtaskmgr-win32"),
                Step::Plugin("rust-explorer"),
                Step::Plugin("rust-settings"),
                Step::SearchUi
            ]
        );
        assert_eq!(plan(None, false, &[], false, false).len(), 4);
        assert_eq!(plan(None, false, &[], false, true).last(), Some(&Step::Measure));
    }

    #[test]
    fn state_round_trip_and_undo() {
        let p = plan(Some(Tier::Aggressive), true, &[], false, true);
        let text: String = p.iter().map(|s| s.line() + "\n").collect();
        assert_eq!(parse_state(&text).unwrap(), p);
        assert_eq!(undo_order(&p)[0], Step::Measure);
        assert_eq!(parse_state("tune recommended\nplugin notepad\n"), Err(2));
        let u = undo_order(&p);
        assert_eq!(u.get(1), Some(&Step::SearchUi));
        assert_eq!(u.get(2), Some(&Step::Plugin("rust-settings")));
        assert_eq!(u.last(), Some(&Step::Tune(Tier::Aggressive)));
        let i = |s: &str| u.iter().position(|x| *x == Step::Plugin(TABLE.iter().find(|&&t| t == s).unwrap()));
        assert!(i("rust-explorer") < i("topbar"));
    }

    #[test]
    fn list_output() {
        let out = "rust-search     not installed\nrtaskmgr-win32  installed\ntopbar          stub\nrust-settings   installed\n";
        assert_eq!(parse_list(out), ["rtaskmgr-win32", "rust-settings"]);
        assert_eq!(parse_list("rust-search     未安装\ntopbar          已安装\n"), ["topbar"]);
        assert!(parse_list("rust-explorer   not installed\nrust-explorer-appnot installed\nrust-explorer-appinstalled\n").is_empty());
    }
}
