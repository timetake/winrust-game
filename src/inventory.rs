//! M1 (minimal system): what a Windows image is made of, read from DISM and the registry, and how its services and
//! drivers depend on each other. Read-only; `rs-vhd inventory` gathers the text, this module only reads it.

use crate::bench::js;

/// One entry of a DISM list (`/Get-Packages`, `/Get-Features`, `/Get-Capabilities`): its name and state.
pub fn dism_items(dism: &str, key: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut name: Option<String> = None;
    for l in dism.lines() {
        match l.split_once(':').map(|(k, v)| (k.trim(), v.trim())) {
            Some((k, v)) if k == key => name = Some(v.to_owned()),
            Some(("State", v)) => {
                if let Some(n) = name.take() {
                    out.push((n, v.to_owned()));
                }
            }
            _ => {}
        }
    }
    out
}

/// The DisplayNames from `/Get-ProvisionedAppxPackages`.
pub fn appx_names(dism: &str) -> Vec<String> {
    dism.lines().filter_map(|l| l.split_once(':')).filter(|(k, _)| k.trim() == "DisplayName").map(|(_, v)| v.trim().to_owned()).collect()
}

/// A service or driver from the registry's Services key.
#[derive(Debug, Clone, PartialEq)]
pub struct Svc {
    pub name: String,
    /// the Type value: 1 kernel driver, 2 file system driver, 0x10 / 0x20 own or shared process, 0x50 / 0x60 per user
    pub kind: u32,
    /// the Start value: 0 boot, 1 system, 2 automatic, 3 on demand, 4 off
    pub start: u32,
    pub image: String,
    /// DependOnService, and DependOnGroup as `group:<name>`
    pub depends: Vec<String>,
    pub group: String,
}

impl Svc {
    pub fn driver(&self) -> bool {
        self.kind & 0xf != 0
    }
}

/// From `reg query <...>\Services /s`: every direct subkey with a Type value (others are not services).
pub fn parse_services(reg: &str) -> Vec<Svc> {
    let mut out: Vec<Svc> = vec![];
    let mut cur: Option<Svc> = None;
    let push = |c: Option<Svc>, out: &mut Vec<Svc>| {
        if let Some(s) = c.filter(|s| s.kind != u32::MAX) {
            out.push(s)
        }
    };
    for l in reg.lines() {
        if l.starts_with("HKEY_") {
            push(cur.take(), &mut out);
            // only Services\<name>, not deeper keys like Services\<name>\Parameters
            let lower = l.to_ascii_lowercase();
            if let Some(i) = lower.rfind("\\services\\") {
                let rest = &l[i + 10..];
                if !rest.is_empty() && !rest.contains('\\') && !lower[..i].contains("\\services") {
                    cur = Some(Svc {
                        name: rest.to_owned(),
                        kind: u32::MAX,
                        start: 3,
                        image: String::new(),
                        depends: vec![],
                        group: String::new(),
                    });
                }
            }
            continue;
        }
        let (Some(s), Some((name, rest))) = (cur.as_mut(), l.trim_start().split_once("    REG_")) else { continue };
        let (ty, data) = rest.split_once("    ").unwrap_or((rest, ""));
        let dword = || u32::from_str_radix(data.trim().trim_start_matches("0x"), 16).ok();
        let multi = || data.split("\\0").filter(|v| !v.is_empty()).map(str::to_owned).collect::<Vec<_>>();
        match (name, ty) {
            ("Type", "DWORD") => s.kind = dword().unwrap_or(0),
            ("Start", "DWORD") => s.start = dword().unwrap_or(3),
            ("ImagePath", _) => s.image = data.to_owned(),
            ("Group", _) => s.group = data.to_owned(),
            ("DependOnService", "MULTI_SZ") => s.depends.extend(multi()),
            ("DependOnGroup", "MULTI_SZ") => s.depends.extend(multi().into_iter().map(|g| format!("group:{g}"))),
            _ => {}
        }
    }
    push(cur, &mut out);
    out
}

/// Dependencies that point at nothing in the image: a service named that does not exist, or a group no service is in.
pub fn missing(svcs: &[Svc]) -> Vec<(String, String)> {
    let has = |d: &str| match d.strip_prefix("group:") {
        Some(g) => svcs.iter().any(|s| s.group.eq_ignore_ascii_case(g)),
        None => svcs.iter().any(|s| s.name.eq_ignore_ascii_case(d)),
    };
    svcs.iter().flat_map(|s| s.depends.iter().filter(|d| !has(d)).map(|d| (s.name.clone(), d.clone()))).collect()
}

/// Everything `keep` needs, directly or through others (names as in the image, `keep` included, sorted).
pub fn closure(svcs: &[Svc], keep: &[&str]) -> Vec<String> {
    let mut seen: Vec<String> = vec![];
    let mut todo: Vec<String> = keep.iter().map(|k| k.to_string()).collect();
    while let Some(n) = todo.pop() {
        let found: Vec<&Svc> = match n.strip_prefix("group:") {
            Some(g) => svcs.iter().filter(|s| s.group.eq_ignore_ascii_case(g)).collect(),
            None => svcs.iter().filter(|s| s.name.eq_ignore_ascii_case(&n)).collect(),
        };
        for s in found {
            if !seen.iter().any(|x| x.eq_ignore_ascii_case(&s.name)) {
                seen.push(s.name.clone());
                todo.extend(s.depends.iter().cloned());
            }
        }
    }
    seen.sort_by_key(|s| s.to_ascii_lowercase());
    seen
}

/// M2: the starting minimum set. Seeds: every boot or system-start driver (Start 0 or 1: loaded by the boot loader or
/// the kernel, Microsoft's Services registry documentation) and `keep` (rs-tune's KEEP list: anti-cheat, audio, input,
/// network, security, update, core system). Then everything they need. Each kept name comes with why; every other
/// service or driver is a candidate to test one group at a time, not something to remove.
pub fn min_set(svcs: &[Svc], keep: &[(&str, &str)]) -> (Vec<(String, String)>, Vec<String>) {
    let mut kept: Vec<(String, String)> = vec![];
    // seeds first, then what they need, so each name carries the first reason found
    let mut todo: std::collections::VecDeque<(String, String)> = svcs
        .iter()
        .filter(|s| s.driver() && s.start <= 1)
        .map(|s| (s.name.clone(), "boot or system-start driver".to_string()))
        .chain(keep.iter().map(|(n, why)| (n.to_string(), why.to_string())))
        .collect();
    while let Some((n, why)) = todo.pop_front() {
        let found: Vec<&Svc> = match n.strip_prefix("group:") {
            Some(g) => svcs.iter().filter(|s| s.group.eq_ignore_ascii_case(g)).collect(),
            None => svcs.iter().filter(|s| s.name.eq_ignore_ascii_case(&n)).collect(),
        };
        for s in found {
            if !kept.iter().any(|k| k.0.eq_ignore_ascii_case(&s.name)) {
                kept.push((s.name.clone(), why.clone()));
                todo.extend(s.depends.iter().map(|d| (d.clone(), format!("needed by {}", s.name))));
            }
        }
    }
    let rest = svcs.iter().filter(|s| !kept.iter().any(|k| k.0.eq_ignore_ascii_case(&s.name))).map(|s| s.name.clone()).collect();
    (kept, rest)
}

/// What the image holds, as JSON: counts first (flat, for `rs-bench diff`), then every package, feature, capability,
/// app and service or driver with its dependencies and what needs it.
#[allow(clippy::too_many_arguments)]
pub fn inventory_json(
    source: &str,
    packages: &[(String, String)],
    features: &[(String, String)],
    caps: &[(String, String)],
    appx: &[String],
    svcs: &[Svc],
    keep: &[(&str, &str)],
    version: &str,
) -> String {
    let (kept, rest) = min_set(svcs, keep);
    let on = |v: &[(String, String)], st: &str| v.iter().filter(|(_, s)| s == st).count();
    let (drv, srv): (Vec<&Svc>, Vec<&Svc>) = svcs.iter().partition(|s| s.driver());
    let started = |v: &[&Svc], f: fn(u32) -> bool| v.iter().filter(|s| f(s.start)).count();
    let miss = missing(svcs);
    let pairs = |v: &[(String, String)]| v.iter().map(|(n, s)| format!("\n    [{}, {}]", js(n), js(s))).collect::<Vec<_>>().join(",");
    let list = |v: Vec<String>| if v.is_empty() { String::new() } else { v.join(",") + "\n  " };
    let svc_line = |s: &Svc| {
        let needed: Vec<String> = svcs
            .iter()
            .filter(|o| {
                o.depends.iter().any(|d| {
                    d.eq_ignore_ascii_case(&s.name)
                        || d.strip_prefix("group:").is_some_and(|g| !s.group.is_empty() && g.eq_ignore_ascii_case(&s.group))
                })
            })
            .map(|o| js(&o.name))
            .collect();
        format!(
            "\n    {{\"name\": {}, \"driver\": {}, \"type\": {}, \"start\": {}, \"group\": {}, \"image\": {}, \"depends\": [{}], \"needed_by\": [{}]}}",
            js(&s.name),
            s.driver(),
            s.kind,
            s.start,
            js(&s.group),
            js(&s.image),
            s.depends.iter().map(|d| js(d)).collect::<Vec<_>>().join(", "),
            needed.join(", ")
        )
    };
    format!(
        "{{\n  \"tool\": \"rs-vhd {version}\",\n  \"kind\": \"inventory\",\n  \"source\": {},\n  \"packages\": {},\n  \"packages_installed\": {},\n  \"features\": {},\n  \"features_enabled\": {},\n  \"capabilities\": {},\n  \"capabilities_installed\": {},\n  \"provisioned_apps\": {},\n  \"services\": {},\n  \"services_automatic\": {},\n  \"drivers\": {},\n  \"drivers_boot_or_system\": {},\n  \"drivers_automatic\": {},\n  \"missing_dependencies\": {},\n  \"must_keep\": {},\n  \"candidates\": {},\n  \"missing\": [{}],\n  \"must_keep_list\": [{}],\n  \"candidate_list\": [{}],\n  \"package_list\": [{}],\n  \"feature_list\": [{}],\n  \"capability_list\": [{}],\n  \"app_list\": [{}],\n  \"service_list\": [{}]\n}}",
        js(source),
        packages.len(),
        on(packages, "Installed"),
        features.len(),
        on(features, "Enabled"),
        caps.len(),
        on(caps, "Installed"),
        appx.len(),
        srv.len(),
        started(&srv, |s| s == 2),
        drv.len(),
        started(&drv, |s| s <= 1),
        started(&drv, |s| s == 2),
        miss.len(),
        kept.len(),
        rest.len(),
        list(miss.iter().map(|(a, b)| format!("\n    [{}, {}]", js(a), js(b))).collect()),
        list(kept.iter().map(|(n, w)| format!("\n    [{}, {}]", js(n), js(w))).collect()),
        list(rest.iter().map(|n| format!("\n    {}", js(n))).collect()),
        list(vec![pairs(packages)].into_iter().filter(|s| !s.is_empty()).collect()),
        list(vec![pairs(features)].into_iter().filter(|s| !s.is_empty()).collect()),
        list(vec![pairs(caps)].into_iter().filter(|s| !s.is_empty()).collect()),
        list(appx.iter().map(|a| format!("\n    {}", js(a))).collect()),
        list(svcs.iter().map(svc_line).collect()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const REG: &str = r"
HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\AFD
    Type    REG_DWORD    0x1
    Start    REG_DWORD    0x1
    ImagePath    REG_EXPAND_SZ    \SystemRoot\system32\drivers\afd.sys
    Group    REG_SZ    PNP_TDI
    DependOnService    REG_MULTI_SZ    NetBT\0Tdx

HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\AFD\Parameters
    Type    REG_DWORD    0x7

HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\Tdx
    Type    REG_DWORD    0x1
    Start    REG_DWORD    0x1
    Group    REG_SZ    PNP_TDI

HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\Dnscache
    Type    REG_DWORD    0x20
    Start    REG_DWORD    0x2
    ImagePath    REG_EXPAND_SZ    %SystemRoot%\system32\svchost.exe -k NetworkService -p
    DependOnService    REG_MULTI_SZ    nsi
    DependOnGroup    REG_MULTI_SZ    PNP_TDI

HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\.NET CLR Data
    Start    REG_DWORD    0x3
";

    #[test]
    fn services_and_graph() {
        let s = parse_services(REG);
        assert_eq!(s.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["AFD", "Tdx", "Dnscache"]);
        assert_eq!(s[0].depends, ["NetBT", "Tdx"]);
        assert!(s[0].driver() && !s[2].driver());
        assert_eq!((s[2].kind, s[2].start), (0x20, 2));
        assert_eq!(s[2].depends, ["nsi", "group:PNP_TDI"]);
        assert_eq!(missing(&s), [("AFD".to_string(), "NetBT".to_string()), ("Dnscache".to_string(), "nsi".to_string())]);
        assert_eq!(closure(&s, &["dnscache"]), ["AFD", "Dnscache", "Tdx"]);
        let (k, r) = min_set(&s, &[("Dnscache", "network")]);
        assert_eq!(
            k,
            [
                ("AFD".to_string(), "boot or system-start driver".to_string()),
                ("Tdx".into(), "boot or system-start driver".into()),
                ("Dnscache".into(), "network".into())
            ]
        );
        assert!(r.is_empty());
        let (k, r) = min_set(&s[2..], &[]);
        assert!(k.is_empty() && r == ["Dnscache"]);
        let j = inventory_json(
            "test",
            &[("P~1".into(), "Installed".into())],
            &[],
            &[],
            &["Microsoft.Paint".into()],
            &s,
            &[("Dnscache", "network")],
            "t",
        );
        let n: std::collections::HashMap<String, f64> = crate::bench::json_numbers(&j).into_iter().collect();
        assert_eq!((n["services"], n["drivers"], n["drivers_boot_or_system"], n["missing_dependencies"]), (1.0, 2.0, 2.0, 2.0));
        assert!(j.contains("\"name\": \"Tdx\", \"driver\": true, \"type\": 1, \"start\": 1, \"group\": \"PNP_TDI\", \"image\": \"\", \"depends\": [], \"needed_by\": [\"AFD\", \"Dnscache\"]"), "{j}");
        assert!(j.contains("\"feature_list\": [],"));
        assert_eq!((n["must_keep"], n["candidates"]), (3.0, 0.0));
        assert!(j.contains("\"must_keep_list\": [\n    [\"AFD\", \"boot or system-start driver\"],"), "{j}");
    }

    #[test]
    fn dism_lists() {
        let d = "Package Identity : A~31bf~amd64~~1.0\nState : Installed\n\nPackage Identity : B~x\nState : Staged\n";
        assert_eq!(dism_items(d, "Package Identity"), [("A~31bf~amd64~~1.0".into(), "Installed".into()), ("B~x".into(), "Staged".into())]);
        assert_eq!(appx_names("DisplayName : Clipchamp.Clipchamp\nPackageName : Clipchamp_1\n"), ["Clipchamp.Clipchamp"]);
    }
}
