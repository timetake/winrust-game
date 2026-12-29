//! ROADMAP 7 (alpha.255): every change WinRust Game can make, sorted by what it does to the item, with how to undo it.
//! Disabled (the item is still there, only its start mode or state changed), uninstalled (taken out of the image, the
//! Store puts it back), turned off (an optional feature switched off, its files kept) and removed (a Feature on Demand's
//! files deleted, Windows downloads them again). `rs-env changes` prints it; docs/what-changes.md is the same table.

use crate::{inventory, tune, vhd};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Disabled,
    Uninstalled,
    TurnedOff,
    Removed,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Disabled => "禁用（东西还在，只改启动方式或状态）",
            Kind::Uninstalled => "卸载（从镜像里拿掉，商店能装回）",
            Kind::TurnedOff => "关闭（可选功能关掉，文件留着）",
            Kind::Removed => "彻底移除（按需功能的文件删掉，加回要重新下载）",
        }
    }
}

pub struct Change {
    pub kind: Kind,
    pub what: String,
    pub by: &'static str,
    pub undo: &'static str,
}

fn c(kind: Kind, what: String, by: &'static str, undo: &'static str) -> Change {
    Change { kind, what, by, undo }
}

pub fn all() -> Vec<Change> {
    let mut v = vec![];
    for s in tune::SERVICES {
        let to = if s.to == "disabled" { "禁用" } else { "改成手动" };
        v.push(c(Kind::Disabled, format!("服务 {}（{to}）", s.name), "rs-tune apply", "rs-tune restore"));
    }
    for t in tune::TASKS {
        v.push(c(Kind::Disabled, format!("计划任务 {}", t.path), "rs-tune apply", "rs-tune restore"));
    }
    for p in tune::POLICIES {
        v.push(c(Kind::Disabled, format!("策略 {}\\{} = {}", p.key, p.name, p.value), "rs-tune apply", "rs-tune restore"));
    }
    // alpha.263: rs-env install --search, Windows' own "Fully disable Search UI" policy
    v.push(c(
        Kind::Disabled,
        format!("策略 {}\\{} = 1（搜索界面；只在 --search 时）", crate::env::SEARCH_UI_KEY, crate::env::SEARCH_UI_VALUE),
        "rs-env install --search",
        "rs-env restore",
    ));
    v.push(c(
        Kind::Disabled,
        "服务 WSearch（禁用；只在 --search 时，rust-search 代替它）".into(),
        "rs-env install --search",
        "rs-env restore",
    ));
    for g in inventory::GROUPS {
        for s in g.services {
            v.push(c(Kind::Disabled, format!("服务 {s}（{} 组）", g.name), "rs-vhd group", "rs-vhd group <镜像> on <组> --yes"));
        }
    }
    for (a, n) in vhd::TRIM_APPS {
        v.push(c(Kind::Uninstalled, format!("应用 {n}（{a}）"), "rs-vhd --trim", "从 Microsoft Store 装回"));
    }
    for (f, _) in vhd::TRIM_FEATURES {
        v.push(c(Kind::TurnedOff, format!("可选功能 {f}"), "rs-vhd --trim", "“启用或关闭 Windows 功能”里勾回"));
    }
    for (f, _) in vhd::TRIM_CAPS {
        v.push(c(Kind::Removed, format!("按需功能 {f}"), "rs-vhd --trim", "设置 > 系统 > 可选功能里加回（要联网下载）"));
    }
    v
}

/// The table in Markdown, grouped by kind; docs/what-changes.md holds exactly this.
pub fn table_md() -> String {
    let all = all();
    let mut out = String::from(
        "# WinRust Game 改了什么：禁用、卸载、关闭、彻底移除\n\n\
         由 `rs-env changes` 生成（src/changes.rs），和程序里的清单一致；CI 检查两者相同。\n\
         rs-tune 只改启动方式、任务状态和策略，全部能用 `rs-tune restore` 恢复；rs-vhd 只改你另建的 VHDX 镜像，不碰正在用的 Windows；`rs-vhd --trim` 在镜像里还会做 rs-tune 推荐档的禁用。\n",
    );
    for k in [Kind::Disabled, Kind::Uninstalled, Kind::TurnedOff, Kind::Removed] {
        let rows: Vec<&Change> = all.iter().filter(|c| c.kind == k).collect();
        out += &format!("\n## {}：{} 项\n\n| 项 | 由谁改 | 怎么恢复 |\n|---|---|---|\n", k.word(), rows.len());
        for r in rows {
            out += &format!("| {} | {} | {} |\n", r.what.replace('|', "\\|"), r.by, r.undo);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn doc_matches() {
        let want = super::table_md();
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/what-changes.md");
        if std::env::var_os("WRITE_DOCS").is_some() {
            std::fs::write(path, &want).unwrap();
        }
        // a Windows checkout may have turned the line ends into CRLF
        assert_eq!(std::fs::read_to_string(path).unwrap_or_default().replace("\r\n", "\n"), want, "run WRITE_DOCS=1 cargo test changes");
        assert!(super::all().iter().any(|c| c.kind == super::Kind::Removed));
    }
}
