//! rs-vhd (mode B): a second Windows 11 in a fixed-size VHDX that boots natively (not a VM), next to the current one.
//! What it creates is written down first, so `remove` takes away exactly that: one boot entry and one file.
//! See docs/mode-b.md for the limits (no BitLocker on the host volume, no hibernation, page file outside the VHDX).

/// One thing rs-vhd made: the VHDX file, or the boot entry pointing at it.
#[derive(Clone, Debug, PartialEq)]
pub enum Rec {
    File(String),
    Boot(String),
    /// 12-30: the boot menu's wait before `--menu` changed it (put back by remove)
    Timeout(u32),
    /// 12-31: an existing entry's bootmenupolicy before `--text-menu` changed it ("-" when it had none; put back by remove)
    Policy(String, String),
}

impl Rec {
    pub fn line(&self) -> String {
        match self {
            Rec::File(f) => format!("file {f}"),
            Rec::Boot(g) => format!("boot {g}"),
            Rec::Timeout(t) => format!("timeout {t}"),
            Rec::Policy(g, p) => format!("policy {g} {p}"),
        }
    }
}

/// The record, oldest first; an unknown line is returned as the error (nothing is removed then).
pub fn parse_record(text: &str) -> Result<Vec<Rec>, String> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| match l.trim().split_once(' ') {
            Some(("file", f)) => Ok(Rec::File(f.to_owned())),
            Some(("boot", g)) if guid(g).as_deref() == Some(g) => Ok(Rec::Boot(g.to_owned())),
            Some(("timeout", t)) if t.parse::<u32>().is_ok() => Ok(Rec::Timeout(t.parse().unwrap_or(30))),
            Some(("policy", rest)) => match rest.split_once(' ') {
                Some((g, p)) if guid(g).as_deref() == Some(g) && !p.trim().is_empty() && !p.contains(' ') => {
                    Ok(Rec::Policy(g.to_owned(), p.to_owned()))
                }
                _ => Err(l.to_owned()),
            },
            _ => Err(l.to_owned()),
        })
        .collect()
}

/// 12-30: the boot menu's wait in seconds, from `bcdedit /enum {bootmgr}` (its element names are not translated). With
/// a second system the menu shows at every start for this long; Windows' default is 30, which the test VM showed as 30 s
/// more on every start, for the first Windows too.
pub fn bootmgr_timeout(bcd: &str) -> Option<u32> {
    bcd.lines().find_map(|l| l.strip_prefix("timeout").and_then(|v| v.trim().parse().ok()))
}

/// 12-31: an entry's own id and bootmenupolicy (None when it has none), from `bcdedit /enum {current} /v`. With two
/// systems and the policy Standard (Windows 8 and later), Windows' graphical menu is shown by the Windows that starts
/// first, inside Wininit; in the test VM it held every start for about 31 s whatever the timeout, the text menu
/// (Legacy, the boot manager's own) for the timeout only.
pub fn entry_policy(bcd: &str) -> Option<(String, Option<String>)> {
    let id = bcd.lines().find_map(|l| l.strip_prefix("identifier").and_then(|v| guid(v.trim())))?;
    let p = bcd.lines().find_map(|l| l.strip_prefix("bootmenupolicy").map(|v| v.trim().to_owned()));
    Some((id, p))
}

/// The first {xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx} in bcdedit's output (its words depend on the language, the GUID does not).
pub fn guid(text: &str) -> Option<String> {
    let b = text.as_bytes();
    (0..b.len()).find_map(|i| {
        let s = b.get(i..i + 38)?;
        let ok = s[0] == b'{'
            && s[37] == b'}'
            && s[1..37].iter().enumerate().all(|(j, c)| if [8, 13, 18, 23].contains(&j) { *c == b'-' } else { c.is_ascii_hexdigit() });
        ok.then(|| String::from_utf8_lossy(s).into_owned())
    })
}

/// `D:\WinRustGame\game.vhdx` -> `vhd=[D:]\WinRustGame\game.vhdx`, the form bcdedit's device and osdevice take.
pub fn vhd_device(file: &str) -> Option<String> {
    let (drive, rest) = file.split_at_checked(2)?;
    (drive.ends_with(':') && rest.starts_with('\\')).then(|| format!("vhd=[{drive}]{rest}"))
}

/// Free space the host volume needs: the whole fixed VHDX, a page file the size of RAM (it is created outside the
/// VHDX), and 10 GB to spare.
pub fn needed_bytes(size_gb: u64, ram: u64) -> u64 {
    size_gb * (1 << 30) + ram + (10 << 30)
}

/// diskpart script: fixed VHDX, one NTFS partition, mounted at `letter`.
pub fn diskpart_create(file: &str, size_gb: u64, letter: char) -> String {
    format!(
        "create vdisk file=\"{file}\" maximum={} type=fixed\nselect vdisk file=\"{file}\"\nattach vdisk\ncreate partition primary\nformat quick fs=ntfs label=WinRustGame\nassign letter={letter}\nexit\n",
        size_gb * 1024
    )
}

pub fn diskpart_attach(file: &str, letter: char) -> String {
    format!("select vdisk file=\"{file}\"\nattach vdisk\nselect partition 1\nassign letter={letter}\nexit\n")
}

/// The same, read-only (verify): nothing in the image can change.
pub fn diskpart_attach_ro(file: &str, letter: char) -> String {
    diskpart_attach(file, letter).replace("attach vdisk\n", "attach vdisk readonly\n")
}

/// Folders in the image's \Users that mean someone has signed in to it: a captured image must be the one that has
/// never started, because a started Windows is tied to its first machine until it is generalized (sysprep).
pub fn profiles(names: &[String]) -> Vec<String> {
    const BUILT_IN: [&str; 5] = ["default", "public", "all users", "default user", "desktop.ini"];
    names.iter().filter(|n| !BUILT_IN.contains(&n.to_ascii_lowercase().as_str())).cloned().collect()
}

pub fn diskpart_detach(file: &str) -> String {
    format!("select vdisk file=\"{file}\"\ndetach vdisk\nexit\n")
}

/// v1.1: preinstalled Store apps removed from the image before its first start. Every one is on Microsoft's own list of
/// apps its removal policy may take out ("Policy-Based Removal of Pre-installed Microsoft Store Apps", Windows 11
/// 25H2), and none is needed to play: the Store, Xbox and Game Bar apps, Photos, Paint, Notepad, Calculator, Terminal,
/// the snipping tool, Camera and Media Player stay. Each can be put back from the Microsoft Store. The last four are
/// apps Microsoft lists as deprecated (learn.microsoft.com/windows/whats-new/deprecated-features); newer images may not
/// have them, which is fine.
pub const TRIM_APPS: [(&str, &str); 21] = [
    ("Microsoft.BingNews", "News"),
    ("Microsoft.BingWeather", "Weather"),
    ("Microsoft.MicrosoftSolitaireCollection", "Solitaire"),
    ("Microsoft.MicrosoftStickyNotes", "Sticky Notes"),
    ("Microsoft.WindowsFeedbackHub", "Feedback Hub"),
    ("Microsoft.MicrosoftOfficeHub", "Microsoft 365 (Office) hub"),
    ("Clipchamp.Clipchamp", "Clipchamp video editor"),
    ("Microsoft.Copilot", "Copilot"),
    ("MSTeams", "Teams"),
    ("Microsoft.Todos", "To Do"),
    ("Microsoft.OutlookForWindows", "new Outlook"),
    ("MicrosoftCorporationII.QuickAssist", "Quick Assist (remote help)"),
    ("Microsoft.WindowsSoundRecorder", "Sound Recorder"),
    ("Microsoft.WindowsMaps", "Maps (deprecated April 2025)"),
    ("Microsoft.Getstarted", "Tips (deprecated November 2023)"),
    ("Microsoft.549981C3F5F10", "Cortana (deprecated June 2023)"),
    ("Microsoft.Microsoft3DViewer", "3D Viewer (taken off the Store July 2026)"),
    // alpha.252: on Microsoft's removed-features list (no longer supported, off the Store; only older images have it)
    ("Microsoft.3DBuilder", "3D Builder (removed, July 2024; only older images have it)"),
    ("MicrosoftCorporationII.MicrosoftFamily", "Family Safety (planned for removal, November 2026)"),
    ("Microsoft.MixedReality.Portal", "Mixed Reality Portal (removed in Windows 11 24H2; only older images have it)"),
    ("Microsoft.MSPaint", "Paint 3D (deprecated August 2024, gone from the Store; the new Paint, Microsoft.Paint, stays)"),
];

/// v1.1 second step: optional features turned off in the image (DISM /Disable-Feature; payload kept, so each can be
/// turned back on in "Turn Windows features on or off"). Only what Microsoft lists as deprecated or removed, with
/// where it says so (learn.microsoft.com/windows/whats-new/deprecated-features and removed-features).
pub const TRIM_FEATURES: [(&str, &str); 5] = [
    (
        "MicrosoftWindowsPowerShellV2Root",
        "Windows PowerShell 2.0 engine: deprecated since Windows 10 1709, removed from Windows 11 24H2 in August 2025",
    ),
    ("TelnetClient", "Telnet Client: deprecated November 2026, to be removed (off by default; turned off if an image has it on)"),
    (
        "Windows-Defender-ApplicationGuard",
        "Microsoft Defender Application Guard: no longer available from Windows 11 24H2 (turned off if an older image has it on)",
    ),
    // alpha.252: Line Printer Daemon (LPR/LPD), on the deprecated list again in February 2025 (deprecated since Windows
    // Server 2012); off by default in Windows 11, so this only turns them off in an image that has them on
    ("Printing-Foundation-LPDPrintService", "LPD Print Service: Line Printer Daemon, deprecated (reminder February 2025)"),
    ("Printing-Foundation-LPRPortMonitor", "LPR Port Monitor: Line Printer Daemon, deprecated (reminder February 2025)"),
];

/// v1.1 second step: Features on Demand removed from the image (DISM /Remove-Capability; each can be added back in
/// Settings > Optional features). Same rule and sources as TRIM_FEATURES.
///
/// Not taken, though deprecated: VBScript (VBSCRIPT FoD). Older game installers still run VBScript custom actions in
/// their MSI packages, so removing it can break installing a game; Microsoft itself keeps it on by default for now.
pub const TRIM_CAPS: [(&str, &str); 3] = [
    ("App.StepsRecorder", "Steps Recorder: deprecated November 2023, to be removed"),
    ("WMIC", "WMIC: deprecated, no longer a Feature on Demand from Windows 11 24H2 (only older images still have it)"),
    ("Microsoft.Windows.WordPad", "WordPad: deprecated 2023, removed from Windows 11 24H2 (only older images still have it)"),
];

/// From `dism /English /Image:<dir> /Get-Features` (list format): the TRIM_FEATURES that are on, in the image's order.
pub fn features_to_disable(dism: &str) -> Vec<String> {
    listed(dism, "Feature Name", "Enabled", |n| TRIM_FEATURES.iter().any(|(f, _)| *f == n))
}

/// From `dism /English /Image:<dir> /Get-Capabilities`: the full identities (`App.StepsRecorder~~~~0.0.1.0`) of the
/// TRIM_CAPS that are installed.
pub fn caps_to_remove(dism: &str) -> Vec<String> {
    listed(dism, "Capability Identity", "Installed", |n| TRIM_CAPS.iter().any(|(c, _)| n.split('~').next() == Some(*c)))
}

fn listed(dism: &str, key: &str, on: &str, keep: impl Fn(&str) -> bool) -> Vec<String> {
    let mut out = vec![];
    let mut name: Option<&str> = None;
    for l in dism.lines() {
        match l.split_once(':').map(|(k, v)| (k.trim(), v.trim())) {
            Some((k, v)) if k == key => name = Some(v),
            Some(("State", v)) => {
                if let Some(n) = name.take().filter(|n| v == on && keep(n)) {
                    out.push(n.to_owned());
                }
            }
            _ => {}
        }
    }
    out
}

/// From `dism /English /Image:<dir> /Get-ProvisionedAppxPackages`: the full package names whose DisplayName is in
/// TRIM_APPS, in the image's order.
pub fn appx_to_remove(dism: &str) -> Vec<String> {
    let mut out = vec![];
    let mut name: Option<&str> = None;
    for l in dism.lines() {
        match l.split_once(':').map(|(k, v)| (k.trim(), v.trim())) {
            Some(("DisplayName", v)) => name = Some(v),
            Some(("PackageName", v)) if name.is_some_and(|n| TRIM_APPS.iter().any(|(a, _)| *a == n)) => out.push(v.to_owned()),
            _ => {}
        }
    }
    out
}

/// v1.2: a service's start mode from its offline registry values (Start, DelayedAutostart), in rs-tune's words.
pub fn offline_mode(start: u32, delayed: bool) -> &'static str {
    match start {
        0..=2 if delayed && start == 2 => "delayed-auto",
        0..=2 => "auto",
        3 => "demand",
        _ => "disabled",
    }
}

/// The Start value for rs-tune's target mode.
pub fn start_value(mode: &str) -> u32 {
    if mode == "demand" { 3 } else { 4 }
}

/// A REG_DWORD from `reg query <key> /v <name>` output (`    Start    REG_DWORD    0x2`; the words do not change with
/// the language).
pub fn reg_query_dword(out: &str, name: &str) -> Option<u32> {
    out.lines().find_map(|l| {
        let mut w = l.split_whitespace();
        (w.next()? == name && w.next()? == "REG_DWORD").then_some(())?;
        u32::from_str_radix(w.next()?.trim_start_matches("0x"), 16).ok()
    })
}

/// The game environment's own programs among the files next to rs-vhd: rs-*.exe.
pub fn is_tool(file: &str) -> bool {
    let f = file.to_ascii_lowercase();
    f.starts_with("rs-") && f.ends_with(".exe")
}

/// `WinRustGame\build.txt` in the image: what it was built from, so the same command gives the same image again, and
/// each program's size and SHA-256, so `rs-vhd verify` can show the image still holds exactly those programs.
pub fn build_manifest(
    (version, commit, compiler): (&str, &str, &str),
    wim: &str,
    index: &str,
    source: Option<&Tool>,
    trimmed: bool,
    setup: Option<&str>,
    tools: &[Tool],
) -> String {
    let mut t = format!("rs-vhd {version}\ncommit {commit}\ncompiler {compiler}\nimage {wim} index {index}\n");
    if let Some(s) = source {
        t += &format!("source {} {}\n", s.size, s.sha256);
    }
    t += &format!("trim {}\n", if trimmed { "yes" } else { "no" });
    if let Some(tier) = setup {
        t += &format!("setup {tier}\n");
    }
    for x in tools {
        t += &format!("tool {} {} {}\n", x.name, x.size, x.sha256);
    }
    t
}

/// One program in the image: file name, size in bytes, SHA-256 in lower-case hex.
#[derive(Debug, Clone, PartialEq)]
pub struct Tool {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

/// What build.txt promises: (trimmed, setup tier, programs).
pub fn parse_manifest(t: &str) -> (bool, Option<String>, Vec<Tool>) {
    let (mut trim, mut setup, mut tools) = (false, None, vec![]);
    for l in t.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        match w[..] {
            ["trim", v] => trim = v == "yes",
            ["setup", v] => setup = Some(v.to_owned()),
            ["tool", n, size, hash] => tools.push(Tool { name: n.into(), size: size.parse().unwrap_or(0), sha256: hash.into() }),
            ["tool", n, size] => tools.push(Tool { name: n.into(), size: size.parse().unwrap_or(0), sha256: String::new() }),
            _ => {}
        }
    }
    (trim, setup, tools)
}

/// v2.0 (alpha.72): the git commit build.txt says its programs were built from, when it says one.
pub fn manifest_commit(t: &str) -> Option<String> {
    t.lines().find_map(|l| match l.split_whitespace().collect::<Vec<_>>()[..] {
        ["commit", c] if c != "unknown" => Some(c.to_owned()),
        _ => None,
    })
}

/// alpha.73: the compiler line of build.txt (`rustc 1.x.y (hash date)`), when known.
pub fn manifest_compiler(t: &str) -> Option<String> {
    t.lines().find_map(|l| l.strip_prefix("compiler ").filter(|c| c.starts_with("rustc ")).map(str::to_owned))
}

/// alpha.77: the `<file.wim>.sha256` rs-vhd capture writes next to its WIM, in sha256sum's format, so a copy on another PC
/// can be checked before it is deployed. `sidecar_sha` reads the hash back (None unless it is 64 hex digits).
pub fn sidecar_line(sha256: &str, file_name: &str) -> String {
    format!("{sha256}  {file_name}\n")
}

pub fn sidecar_sha(t: &str) -> Option<String> {
    let h = t.split_whitespace().next()?.trim_start_matches('\u{feff}').to_ascii_lowercase();
    (h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())).then_some(h)
}

/// alpha.272 `rs-vhd usb`: a file of the Windows install media that is not copied to the stick, because the stick gets the
/// captured image in its place (`sources\install.wim`, `.esd`, or the `.swm` parts of a split one). `rel` is the path
/// under the media's root, with either slash.
pub fn usb_skip(rel: &str) -> bool {
    let r = rel.replace('/', "\\").to_ascii_lowercase();
    let r = r.trim_start_matches('\\');
    r.strip_prefix("sources\\")
        .is_some_and(|f| !f.contains('\\') && f.starts_with("install") && [".wim", ".esd", ".swm"].iter().any(|e| f.ends_with(e)))
}

/// Whether the image has to be split into `.swm` parts: FAT32 (which UEFI starts from) holds files of up to 4 GiB less one
/// byte; `part_mb` is the part size asked for, and a smaller image than that is copied whole.
pub fn usb_split(wim_size: u64, part_mb: u64) -> bool {
    wim_size > 4_294_967_295 || wim_size > part_mb * 1024 * 1024
}

/// v2.0 repeatable: the size and SHA-256 of the official image the VHDX was made from, when build.txt has them.
pub fn manifest_source(t: &str) -> Option<Tool> {
    t.lines().find_map(|l| match l.split_whitespace().collect::<Vec<_>>()[..] {
        ["source", size, hash] => Some(Tool { name: "source".into(), size: size.parse().ok()?, sha256: hash.into() }),
        _ => None,
    })
}

/// v2.0 repeat a build: the create options a build.txt records (edition, --trim, --setup, --tools, --host-drivers) that
/// the command line does not already give, and notes for what build.txt cannot bring back (a driver folder's path;
/// alpha.75: programs of the same bytes, when this rs-vhd, `me` = (commit, compiler), was built from other source).
pub fn like_args(t: &str, given: &[String], me: (&str, &str)) -> (Vec<String>, Vec<String>) {
    let has = |f: &str| given.iter().any(|a| a == f);
    let (mut add, mut notes) = (vec![], vec![]);
    let tools = t.lines().any(|l| l.starts_with("tool "));
    if tools && !has("--tools") && !has("--setup") && !t.lines().any(|l| l.starts_with("setup ")) {
        add.push("--tools".into());
    }
    if tools {
        let (c, r) = (manifest_commit(t), manifest_compiler(t));
        let theirs = match (&c, &r) {
            (Some(c), _) if c != me.0 => Some(format!("commit {c}")),
            (Some(_), Some(r)) if r != me.1 => Some(r.clone()),
            (None, _) => Some("an older version (no commit in build.txt)".to_owned()),
            _ => None,
        };
        if let Some(x) = theirs {
            notes.push(format!(
                "that build's programs came from {x}; this rs-vhd is commit {} with {}, so the programs it puts in the image will have other SHA-256s (for the same bytes, run rs-vhd from that build's kit)",
                me.0, me.1
            ));
        }
    }
    // alpha.182: services an earlier build put back (`back <service>` lines) stay on in the new one
    let back: Vec<&str> = t.lines().filter_map(|l| l.strip_prefix("back ")).map(str::trim).filter(|x| !x.is_empty()).collect();
    if !back.is_empty() && !has("--keep") {
        add.extend(["--keep".into(), back.join(",")]);
    }
    for l in t.lines() {
        match l.split_whitespace().collect::<Vec<_>>()[..] {
            ["image", _, "index", i] if !has("--index") => add.extend(["--index".into(), i.to_owned()]),
            ["trim", "yes"] if !has("--trim") => add.push("--trim".into()),
            ["setup", tier] if !has("--setup") => add.extend(["--setup".into(), tier.to_owned()]),
            ["drivers", "host"] if !has("--drivers") && !has("--host-drivers") => add.push("--host-drivers".into()),
            ["groups", list] if !has("--groups") => add.extend(["--groups".into(), list.to_owned()]),
            ["drivers", "folder"] if !has("--drivers") && !has("--host-drivers") => {
                notes.push("that build added drivers from a folder: give --drivers <folder> again to do the same".into())
            }
            _ => {}
        }
    }
    (add, notes)
}

/// M3 at build time: `--groups a,b` (or `all`) checked against inventory::GROUPS before anything changes; the names as the table
/// spells them, each once, in the order given.
pub fn groups_opt(v: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = vec![];
    for w in v.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        // alpha.142: `all` is every group, the minimal start; build.txt then names each, so --like repeats the same set
        if w.eq_ignore_ascii_case("all") {
            for g in crate::inventory::GROUPS {
                if !out.iter().any(|o| o == g.name) {
                    out.push(g.name.to_owned());
                }
            }
            continue;
        }
        let g = crate::inventory::GROUPS
            .iter()
            .find(|g| g.name.eq_ignore_ascii_case(w))
            .ok_or_else(|| format!("no group {w} (rs-vhd group <dir> lists them)"))?;
        if !out.iter().any(|o| o == g.name) {
            out.push(g.name.to_owned());
        }
    }
    if out.is_empty() {
        return Err("--groups needs one or more group names, separated by commas".into());
    }
    Ok(out)
}

/// alpha.127 `verify`: the groups build.txt says were turned off at build time, each with how many of its services the
/// image's `Windows\WinRust\groups.txt` still records as off. None when build.txt names no groups.
pub fn groups_report(manifest: &str, off: &str) -> Option<String> {
    let list = manifest.lines().find_map(|l| l.strip_prefix("groups "))?;
    let off = crate::inventory::parse_off(off);
    let parts: Vec<String> = list
        .split(',')
        .map(|g| match off.iter().filter(|o| o.0 == g).count() {
            0 => format!("{g} (none recorded off now: turned back on, or nothing in it to turn off)"),
            n => format!("{g} ({n} service(s) off)"),
        })
        .collect();
    // alpha.186: the services put back since (the `back` lines group on writes), which a rebuild with --like keeps on
    let mut back: Vec<&str> = manifest.lines().filter_map(|l| l.strip_prefix("back ")).map(str::trim).collect();
    back.dedup();
    let tail = if back.is_empty() { String::new() } else { format!("; put back since: {} (--like keeps them on)", back.join(", ")) };
    Some(format!("service groups turned off at build time: {}{tail}", parts.join(", ")))
}

/// Each promised program against what is in the image now (None: missing). Empty when all match.
pub fn verify_tools(promised: &[Tool], found: &[(String, Option<Tool>)]) -> Vec<String> {
    let mut bad = vec![];
    for p in promised {
        match found.iter().find(|(n, _)| *n == p.name).and_then(|(_, t)| t.as_ref()) {
            None => bad.push(format!("{} missing", p.name)),
            Some(t) if p.sha256.is_empty() => bad.push(format!("{} has no SHA-256 in build.txt (made before 2.0.0-alpha.5)", t.name)),
            Some(t) if t.size != p.size || t.sha256 != p.sha256 => {
                bad.push(format!("{} changed ({} bytes, sha256 {})", p.name, t.size, t.sha256))
            }
            Some(_) => {}
        }
    }
    bad
}

/// The scheduled task that installs the environment at the first sign-in (v2.0 `create --setup`).
pub const FIRST_LOGON_TASK: &str = r"\WinRust Game\First logon";

/// Windows runs `Windows\Setup\Scripts\SetupComplete.cmd` as SYSTEM once, at the end of the image's first start and
/// before anyone signs in. It only registers the task; the install itself needs the signed-in user (WinRust's shell
/// is set per user), so it runs then.
pub fn setup_complete() -> String {
    format!("schtasks.exe /create /tn \"{FIRST_LOGON_TASK}\" /xml \"%SystemDrive%\\WinRustGame\\first-logon.xml\" /f\r\n")
}

/// Task Scheduler XML: at the first sign-in of an administrator (the group by SID, so any Windows language), one
/// minute in so Windows' own first-sign-in setup is done, elevated, `rs-env firstlogon <tier>` with its output in
/// `WinRustGame\first-logon.log`. rs-env deletes the task before it installs anything, so it runs once.
pub fn first_logon_task(tier: &str, search: bool) -> String {
    let search = if search { " --search" } else { "" };
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>WinRust Game: installs the environment once at the first sign-in, then removes itself.</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><Delay>PT1M</Delay></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><GroupId>S-1-5-32-544</GroupId><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT1H</ExecutionTimeLimit>
    <Enabled>true</Enabled>
  </Settings>
  <Actions Context="Author"><Exec>
    <Command>%SystemRoot%\System32\cmd.exe</Command>
    <Arguments>/c ""%SystemDrive%\WinRustGame\rs-env.exe" firstlogon {tier}{search} &gt; "%SystemDrive%\WinRustGame\first-logon.log" 2&gt;&amp;1"</Arguments>
  </Exec></Actions>
</Task>
"#
    )
}

/// UTF-16LE with a byte order mark, the encoding schtasks /xml reads.
pub fn utf16_file(text: &str) -> Vec<u8> {
    let mut b = vec![0xFF, 0xFE];
    text.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().for_each(|u| b.extend(u.to_le_bytes()));
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_rules() {
        let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(profiles(&n(&["Default", "Public", "All Users", "Default User", "desktop.ini"])).is_empty());
        assert_eq!(profiles(&n(&["Default", "Vincent"])), ["Vincent"]);
        assert!(diskpart_attach(r"D:\WinRustGame\game.vhdx", 'W').contains("assign letter=W"));
    }

    #[test]
    fn features_and_caps() {
        let f = "Feature Name : MicrosoftWindowsPowerShellV2Root\r\nState : Enabled\r\n\r\n\
                 Feature Name : Microsoft-Hyper-V-All\r\nState : Enabled\r\n";
        assert_eq!(features_to_disable(f), ["MicrosoftWindowsPowerShellV2Root"]);
        assert!(features_to_disable(&f.replace("State : Enabled", "State : Disabled")).is_empty());
        let c = "Capability Identity : App.StepsRecorder~~~~0.0.1.0\r\nState : Installed\r\n\r\n\
                 Capability Identity : Microsoft.Windows.WordPad.Extra~~~~0.0.1.0\r\nState : Installed\r\n\r\n\
                 Capability Identity : Media.WindowsMediaPlayer~~~~0.0.12.0\r\nState : Installed\r\n\r\n\
                 Capability Identity : Microsoft.Windows.WordPad~~~~0.0.1.0\r\nState : Installed\r\n\r\n\
                 Capability Identity : VBSCRIPT~~~~\r\nState : Installed\r\n\r\n\
                 Capability Identity : WMIC~~~~\r\nState : Installed\r\n";
        assert_eq!(caps_to_remove(c), ["App.StepsRecorder~~~~0.0.1.0", "Microsoft.Windows.WordPad~~~~0.0.1.0", "WMIC~~~~"]);
        let lpd = "Feature Name : Printing-Foundation-LPDPrintService\r\nState : Enabled\r\n\r\nFeature Name : Printing-Foundation-LPRPortMonitor\r\nState : Disabled\r\n";
        assert_eq!(features_to_disable(lpd), ["Printing-Foundation-LPDPrintService"]);
        let t = "Feature Name : TelnetClient\r\nState : Disabled\r\n";
        assert!(features_to_disable(t).is_empty());
        assert_eq!(features_to_disable(&t.replace("Disabled", "Enabled")), ["TelnetClient"]);
        let g = "Feature Name : Windows-Defender-ApplicationGuard\r\nState : Enabled\r\n";
        assert_eq!(features_to_disable(g), ["Windows-Defender-ApplicationGuard"]);
    }

    #[test]
    fn first_logon() {
        let x = first_logon_task("recommended", true);
        assert!(x.contains("<GroupId>S-1-5-32-544</GroupId>") && x.contains("HighestAvailable") && x.contains("<LogonTrigger>"));
        assert!(x.contains(r#"rs-env.exe" firstlogon recommended --search &gt; "#) && x.contains("2&gt;&amp;1"));
        assert!(!first_logon_task("safe", false).contains("--search"));
        assert!(setup_complete().contains(r#"/tn "\WinRust Game\First logon" /xml "%SystemDrive%\WinRustGame\first-logon.xml""#));
        assert_eq!(&utf16_file("a\nb")[..], &[0xFF, 0xFE, b'a', 0, b'\r', 0, b'\n', 0, b'b', 0]);
    }

    #[test]
    fn tools_and_manifest() {
        assert!(is_tool("rs-session.exe") && is_tool("RS-VHD.EXE"));
        assert!(!is_tool("rs-session.pdb") && !is_tool("WinRust.exe") && !is_tool("rs-.txt"));
        let t = Tool { name: "rs-vhd.exe".into(), size: 1000, sha256: "ab12".into() };
        let m = build_manifest(
            ("2.0.0", "0123456789abcdef0123456789abcdef01234567", "rustc 1.92.0 (ded5c06cf 2025-12-08)"),
            "install.wim",
            "6",
            None,
            true,
            None,
            std::slice::from_ref(&t),
        );
        assert_eq!(
            m,
            "rs-vhd 2.0.0\ncommit 0123456789abcdef0123456789abcdef01234567\ncompiler rustc 1.92.0 (ded5c06cf 2025-12-08)\nimage install.wim index 6\ntrim yes\ntool rs-vhd.exe 1000 ab12\n"
        );
        let src = Tool { name: "source".into(), size: 5_000_000_000, sha256: "cd34".into() };
        let m2 = build_manifest(("2.0.0", "unknown", "unknown"), "a.wim", "1", Some(&src), false, Some("safe"), &[]);
        assert_eq!(
            m2,
            "rs-vhd 2.0.0\ncommit unknown\ncompiler unknown\nimage a.wim index 1\nsource 5000000000 cd34\ntrim no\nsetup safe\n"
        );
        assert_eq!((manifest_commit(&m).as_deref(), manifest_commit(&m2)), (Some("0123456789abcdef0123456789abcdef01234567"), None));
        assert_eq!((manifest_source(&m2), manifest_source(&m)), (Some(src), None));
        assert_eq!((manifest_compiler(&m).as_deref(), manifest_compiler(&m2)), (Some("rustc 1.92.0 (ded5c06cf 2025-12-08)"), None));
        let h = "AB".repeat(32);
        assert_eq!(sidecar_sha(&sidecar_line(&h, "game.wim")), Some(h.to_lowercase()));
        assert_eq!((sidecar_sha("abc  game.wim"), sidecar_sha("")), (None, None));
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let me = ("0123456789abcdef0123456789abcdef01234567", "rustc 1.92.0 (ded5c06cf 2025-12-08)");
        let (add, _) = like_args(&(m2.clone() + "groups printing,fax-phone\n"), &[], me);
        assert_eq!(add, s(&["--index", "1", "--setup", "safe", "--groups", "printing,fax-phone"]));
        let (add, _) = like_args(&(m2.clone() + "groups all\nback Spooler\nback Fax\n"), &[], me);
        assert_eq!(add, s(&["--keep", "Spooler,Fax", "--index", "1", "--setup", "safe", "--groups", "all"]));
        let (add, _) = like_args(&(m2.clone() + "groups printing\n"), &s(&["--groups", "fax-phone"]), me);
        assert_eq!(add, s(&["--index", "1", "--setup", "safe"]));
        assert_eq!(groups_opt("Printing, fax-phone,printing").unwrap(), s(&["printing", "fax-phone"]));
        assert_eq!(groups_opt("printing,nosuch").unwrap_err(), "no group nosuch (rs-vhd group <dir> lists them)");
        assert!(groups_opt(" , ").is_err());
        let all = groups_opt("printing,ALL").unwrap();
        assert_eq!((all.len(), all[0].as_str()), (crate::inventory::GROUPS.len(), "printing"));
        assert_eq!(groups_report("trim no\n", ""), None);
        assert!(
            groups_report("groups printing\nback Spooler\n", "").unwrap().ends_with("; put back since: Spooler (--like keeps them on)")
        );
        assert_eq!(
            groups_report("groups printing,fax-phone\n", "printing Spooler 2\nprinting PrintNotify 3\n").unwrap(),
            "service groups turned off at build time: printing (2 service(s) off), fax-phone (none recorded off now: turned back on, or nothing in it to turn off)"
        );
        let (add, notes) = like_args(&(m2.clone() + "drivers host\n"), &[], me);
        assert_eq!((add, notes), (s(&["--index", "1", "--setup", "safe", "--host-drivers"]), vec![]));
        let (add, notes) = like_args(&(m.clone() + "drivers folder\n"), &s(&["--index", "2"]), me);
        assert_eq!(add, s(&["--tools", "--trim"]));
        assert_eq!(notes.len(), 1);
        // the same build.txt read by an rs-vhd from another commit, or the same commit and another Rust
        let (add, notes) = like_args(&m, &s(&["--tools"]), ("ffff", me.1));
        assert_eq!((add, notes.len()), (s(&["--index", "6", "--trim"]), 1));
        assert!(notes[0].starts_with("that build's programs came from commit 0123456789abcdef0123456789abcdef01234567;"));
        let (_, notes) = like_args(&m, &[], (me.0, "rustc 1.100.1 (20ddd0171 2026-11-25)"));
        assert!(notes[0].starts_with("that build's programs came from rustc 1.92.0"));
        assert_eq!(parse_manifest(&m), (true, None, vec![t.clone()]));
        assert_eq!(parse_manifest(&m2), (false, Some("safe".into()), vec![]));
        let other = Tool { sha256: "ff00".into(), ..t.clone() };
        assert!(verify_tools(std::slice::from_ref(&t), &[("rs-vhd.exe".into(), Some(t.clone()))]).is_empty());
        assert_eq!(
            verify_tools(std::slice::from_ref(&t), &[("rs-vhd.exe".into(), Some(other))]),
            ["rs-vhd.exe changed (1000 bytes, sha256 ff00)"]
        );
        assert_eq!(verify_tools(std::slice::from_ref(&t), &[("rs-vhd.exe".into(), None)]), ["rs-vhd.exe missing"]);
        let old = parse_manifest("tool rs-vhd.exe 1000\n").2;
        assert!(verify_tools(&old, &[("rs-vhd.exe".into(), Some(t))])[0].contains("no SHA-256"));
    }

    #[test]
    fn guid_from_any_language() {
        let en = "The entry was successfully copied to {0cb3b571-2f2e-4343-a879-d86a476d7215}.";
        let zh = "已将该项成功复制到 {0cb3b571-2f2e-4343-a879-d86a476d7215}。";
        assert_eq!(guid(en).as_deref(), Some("{0cb3b571-2f2e-4343-a879-d86a476d7215}"));
        assert_eq!(guid(zh), guid(en));
        assert_eq!(guid("{current} {bootmgr}"), None);
        assert_eq!(guid("{0cb3b571-2f2e-4343-a879-d86a476d721}"), None);
    }

    #[test]
    fn record_round_trip() {
        let r = vec![Rec::File(r"D:\WinRustGame\game.vhdx".into()), Rec::Boot("{0cb3b571-2f2e-4343-a879-d86a476d7215}".into())];
        let text: String = r.iter().map(|x| x.line() + "\n").collect();
        assert_eq!(parse_record(&text), Ok(r));
        assert_eq!(parse_record("boot {current}\n"), Err("boot {current}".into()));
        assert_eq!(parse_record("rm -rf\n"), Err("rm -rf".into()));
    }

    #[test]
    fn appx_selection() {
        let dism = "Image Version: 10.0.26100.1742\n\nDisplayName : Clipchamp.Clipchamp\nVersion : 2.2.8.0\nPackageName : Clipchamp.Clipchamp_2.2.8.0_neutral_~_yxz26nhyzhsrt\nRegions : all\n\nDisplayName : Microsoft.GamingApp\nPackageName : Microsoft.GamingApp_2021.427.138.0_neutral_~_8wekyb3d8bbwe\n\nDisplayName : MSTeams\nPackageName : MSTeams_1.0.0.0_x64__8wekyb3d8bbwe\n";
        assert_eq!(appx_to_remove(dism), ["Clipchamp.Clipchamp_2.2.8.0_neutral_~_yxz26nhyzhsrt", "MSTeams_1.0.0.0_x64__8wekyb3d8bbwe"]);
        assert!(TRIM_APPS.iter().all(|(a, _)| !a.contains("Xbox") && !a.contains("Gaming") && !a.contains("Store")));
    }

    #[test]
    fn offline_registry() {
        let out = "\r\nHKEY_LOCAL_MACHINE\\WRG_SYSTEM\\ControlSet001\\Services\\TrkWks\r\n    Start    REG_DWORD    0x2\r\n";
        assert_eq!(reg_query_dword(out, "Start"), Some(2));
        assert_eq!(reg_query_dword(out, "DelayedAutostart"), None);
        assert_eq!(reg_query_dword("    StartType    REG_DWORD    0x2", "Start"), None);
        assert_eq!(
            (offline_mode(2, false), offline_mode(2, true), offline_mode(3, true), offline_mode(4, false)),
            ("auto", "delayed-auto", "demand", "disabled")
        );
        assert_eq!((start_value("demand"), start_value("disabled")), (3, 4));
    }

    #[test]
    fn device_and_space() {
        assert_eq!(vhd_device(r"D:\WinRustGame\game.vhdx").as_deref(), Some(r"vhd=[D:]\WinRustGame\game.vhdx"));
        assert_eq!(vhd_device(r"\\server\share\x.vhdx"), None);
        assert_eq!(needed_bytes(128, 32 << 30), 170 << 30);
        assert!(diskpart_create(r"D:\g.vhdx", 2, 'W').contains("maximum=2048 type=fixed"));
    }
}

/// ROADMAP 3 (alpha.257): how optional features hang together, from Windows' own servicing manifests
/// (`<image>\Windows\servicing\Packages\*.mum`). An `<update>` with `<selectable>` is an optional feature (its name is
/// the DISM feature name); a `<parent name="...">` inside it is a feature it sits under: turning the parent off turns
/// it off too, and turning it on needs the parent. Returns feature -> its parent features.
pub fn feature_parents(mums: &[String]) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    let attr = |tag: &str, a: &str| -> Option<String> {
        let k = format!("{a}=\"");
        let i = tag.find(&k)? + k.len();
        Some(tag[i..].split('"').next()?.to_owned())
    };
    let mut out: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = Default::default();
    for m in mums {
        let mut rest = m.as_str();
        while let Some(i) = rest.find("<update ") {
            rest = &rest[i..];
            let head_end = rest.find('>').unwrap_or(rest.len());
            let head = &rest[..head_end];
            let body_end = if head.ends_with('/') { head_end } else { rest.find("</update>").unwrap_or(rest.len()) };
            let body = &rest[..body_end];
            if let Some(name) = attr(head, "name")
                && body.contains("<selectable")
            {
                let e = out.entry(name).or_default();
                let mut b = body;
                while let Some(j) = b.find("<parent ") {
                    b = &b[j..];
                    let t = &b[..b.find('>').unwrap_or(b.len())];
                    if let Some(p) = attr(t, "name") {
                        e.insert(p);
                    }
                    b = &b[8..];
                }
            }
            rest = &rest[body_end.max(1)..];
        }
    }
    out
}

/// ROADMAP 3 (alpha.258): servicing packages and the packages they sit under (`<parent>` right inside `<package>`,
/// outside any `<update>`), and which package each optional feature is in. Language-pack copies (`~en-US~` and the
/// like) are folded into their neutral package: they carry the same name.
pub struct Packages {
    pub parents: std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
    pub feature_in: std::collections::BTreeMap<String, String>,
}

pub fn packages(mums: &[String]) -> Packages {
    let ident = |t: &str| -> Option<String> {
        let i = t.find("<assemblyIdentity ")?;
        let tag = &t[i..i + t[i..].find('>')?];
        let k = tag.find("name=\"")? + 6;
        Some(tag[k..].split('"').next()?.to_owned())
    };
    let mut p = Packages { parents: Default::default(), feature_in: Default::default() };
    for m in mums {
        let Some(name) = ident(m) else { continue };
        let e = p.parents.entry(name.clone()).or_default();
        // the package's own parents: everything before its first <update>
        let head = &m[..m.find("<update ").unwrap_or(m.len())];
        let mut b = head;
        while let Some(j) = b.find("<parent") {
            b = &b[j..];
            if let Some(n) = ident(&b[..b.find("</parent>").unwrap_or(b.len())])
                && n != name
            {
                e.insert(n);
            }
            b = &b[7..];
        }
        for f in feature_parents(std::slice::from_ref(m)).into_keys() {
            p.feature_in.entry(f).or_insert_with(|| name.clone());
        }
    }
    p
}

/// The features under `f`, directly or further down: what turning `f` off also turns off.
pub fn feature_children(g: &std::collections::BTreeMap<String, std::collections::BTreeSet<String>>, f: &str) -> Vec<String> {
    let (mut out, mut todo) = (std::collections::BTreeSet::new(), vec![f.to_owned()]);
    while let Some(x) = todo.pop() {
        for (k, ps) in g {
            if ps.contains(&x) && out.insert(k.clone()) {
                todo.push(k.clone());
            }
        }
    }
    out.into_iter().collect()
}

#[cfg(test)]
mod feature_tests {
    #[test]
    fn parents() {
        let a = r#"<assembly><package identifier="x"><parent integrate="delegate"><assemblyIdentity name="P"/></parent>
<update name="IIS-WebServerRole"><selectable disposition="staged"/></update>
<update name="IIS-WebServer"><selectable disposition="staged"/><parent name="IIS-WebServerRole" disposition="detect"/></update>
<update name="hidden1"><component/></update></package></assembly>"#;
        let b = r#"<update name="IIS-HttpLogging"><selectable/><parent name="IIS-WebServer"/></update>"#;
        let g = super::feature_parents(&[a.to_owned(), b.to_owned()]);
        assert_eq!(g.len(), 3);
        assert!(g["IIS-WebServerRole"].is_empty());
        assert!(g["IIS-WebServer"].contains("IIS-WebServerRole"));
        assert!(!g.contains_key("hidden1"));
        assert_eq!(super::feature_children(&g, "IIS-WebServerRole"), ["IIS-HttpLogging", "IIS-WebServer"]);
        assert!(super::feature_children(&g, "IIS-HttpLogging").is_empty());
        let p = super::packages(&[
            format!(r#"<assembly><assemblyIdentity name="IIS-Pkg" version="1"/>{}"#, &a[a.find("<package").unwrap()..]),
            r#"<assembly><assemblyIdentity name="P"/><package><parent><assemblyIdentity name="Foundation"/></parent></package></assembly>"#
                .into(),
        ]);
        assert_eq!(p.parents["IIS-Pkg"].iter().collect::<Vec<_>>(), ["P"]);
        assert_eq!(p.parents["P"].iter().collect::<Vec<_>>(), ["Foundation"]);
        assert_eq!(p.feature_in["IIS-WebServer"], "IIS-Pkg");
    }
}

/// ROADMAP 3 (alpha.260): the deployments (component groups) a feature brings, from the servicing manifests: the
/// `<component>` names inside the feature's own `<update>`, and those of packages under the feature's package that
/// have no optional feature of their own (Telnet Client's files are in Telnet-Client-Opt-Package, under its package).
pub fn feature_deployments(mums: &[String], feature: &str) -> std::collections::BTreeSet<String> {
    let names_in = |body: &str| -> Vec<String> {
        let mut v = vec![];
        let mut b = body;
        while let Some(i) = b.find("<component>") {
            b = &b[i..];
            if let Some(j) = b.find("name=\"") {
                v.extend(b[j + 6..].split('"').next().map(str::to_owned));
            }
            b = &b[11..];
        }
        v
    };
    let pk = packages(mums);
    let mut out = std::collections::BTreeSet::new();
    let Some(home) = pk.feature_in.get(feature) else { return out };
    for m in mums {
        let Some(i) = m.find(&format!("<update name=\"{feature}\"")) else { continue };
        let body = &m[i..i + m[i..].find("</update>").unwrap_or(m.len() - i)];
        out.extend(names_in(body));
    }
    // a feature that names its own components brings those; only one that names none (Telnet Client) takes the
    // components of the packages under its own
    if !out.is_empty() {
        return out.into_iter().filter(|n| !n.ends_with("-LanguagePack")).collect();
    }
    let has_features: std::collections::BTreeSet<&String> = pk.feature_in.values().collect();
    for m in mums {
        let name =
            m.find("<assemblyIdentity ").and_then(|i| m[i..].find("name=\"").map(|j| i + j + 6)).and_then(|k| m[k..].split('"').next());
        if let Some(n) = name
            && pk.parents.get(n).is_some_and(|p| p.contains(home))
            && !has_features.contains(&n.to_owned())
        {
            out.extend(names_in(m));
        }
    }
    out.into_iter().filter(|n| !n.ends_with("-LanguagePack")).collect()
}

fn reg_keys(reg: &str) -> Vec<(&str, Vec<(&str, &str)>)> {
    let mut out: Vec<(&str, Vec<(&str, &str)>)> = vec![];
    for line in reg.lines() {
        if line.starts_with("HKEY_") {
            out.push((line.trim_end(), vec![]));
        } else if let Some(t) = line.strip_prefix("    ")
            && let Some(cur) = out.last_mut()
        {
            let mut parts = t.splitn(3, "    ");
            if let (Some(n), Some(_ty)) = (parts.next(), parts.next()) {
                cur.1.push((n, parts.next().unwrap_or("").trim()));
            }
        }
    }
    out
}

/// `reg query <COMPONENTS>\CanonicalData\Deployments /s`: deployment full name (from its appid value, hex) -> its keys.
pub fn deployment_keys(reg: &str) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut out: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for (key, vals) in reg_keys(reg) {
        let Some(hex) = vals.iter().find(|(n, _)| *n == "appid").map(|(_, d)| *d) else { continue };
        let bytes: Vec<u8> = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()).collect();
        let text = String::from_utf8_lossy(&bytes);
        let name = text.split(',').next().unwrap_or("").trim().to_ascii_lowercase();
        let leaf = key.rsplit('\\').next().unwrap_or("").to_ascii_lowercase();
        out.entry(name).or_default().push(leaf);
    }
    out
}

/// `reg query <COMPONENTS>\DerivedData\Components /s`: deployment key -> the files its components install (f! values).
pub fn deployment_files(reg: &str) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    let mut out: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = Default::default();
    for (_, vals) in reg_keys(reg) {
        let files: Vec<String> = vals.iter().filter_map(|(n, _)| n.strip_prefix("f!")).map(str::to_ascii_lowercase).collect();
        for (n, _) in &vals {
            if let Some(d) = n.strip_prefix("c!") {
                out.entry(d.to_ascii_lowercase()).or_default().extend(files.iter().cloned());
            }
        }
    }
    out
}

/// `reg query <SYSTEM>\Services /s`: each service and the file that runs it: ServiceDll for a shared svchost service,
/// else the program in ImagePath (lower case, name only).
pub fn service_files(reg: &str) -> Vec<(String, String)> {
    let base = |p: &str| {
        let p = p.trim().trim_matches('"');
        let exe = p.find(".exe").map_or(p, |i| &p[..i + 4]);
        exe.rsplit(['\\', '/']).next().unwrap_or("").trim_matches('"').to_ascii_lowercase()
    };
    let mut img: std::collections::BTreeMap<String, String> = Default::default();
    let mut dll: std::collections::BTreeMap<String, String> = Default::default();
    for (key, vals) in reg_keys(reg) {
        let parts: Vec<&str> = key.split('\\').collect();
        let Some(i) = parts.iter().position(|p| p.eq_ignore_ascii_case("Services")) else { continue };
        let Some(svc) = parts.get(i + 1) else { continue };
        let sub = parts.get(i + 2);
        for (n, d) in vals {
            if sub.is_none() && n.eq_ignore_ascii_case("ImagePath") {
                img.insert((*svc).to_owned(), base(d));
            } else if sub.is_some_and(|s| s.eq_ignore_ascii_case("Parameters")) && n.eq_ignore_ascii_case("ServiceDll") {
                dll.insert((*svc).to_owned(), base(d));
            }
        }
    }
    let mut out: Vec<(String, String)> = img.into_iter().map(|(s, f)| (s.clone(), dll.remove(&s).unwrap_or(f))).collect();
    out.sort();
    out
}

/// 12-30: the boot entries that point into a VHDX file, from `bcdedit /enum all /v`. The Windows inside a VHDX registers
/// its own recovery environment at its first start (a "Windows Recovery Environment" loader and a "Windows Recovery"
/// device options object, both on `vhd=[V:]\WinRustGame\game.vhdx`); `rs-vhd remove` deletes the file, so these go too.
/// Loaders first, then device options; nothing that does not name this file.
pub fn entries_on_vhdx(bcd: &str, vhdx: &str) -> Vec<String> {
    let Some((drive, rest)) = vhdx.split_once(':') else { return vec![] };
    let needle = format!("[{drive}:]{rest}").to_lowercase();
    let (mut loaders, mut options) = (vec![], vec![]);
    for block in bcd.replace('\r', "").split("\n\n") {
        let id = block.lines().find_map(|l| l.strip_prefix("identifier").map(|v| v.trim().to_owned()));
        let Some(id) = id.filter(|i| i.starts_with('{')) else { continue };
        if !block.lines().any(|l| l.to_lowercase().contains(&needle)) {
            continue;
        }
        if block.lines().any(|l| l.starts_with("Device options")) { options.push(id) } else { loaders.push(id) }
    }
    loaders.extend(options);
    loaders
}

#[cfg(test)]
mod bcd_tests {
    #[test]
    fn recovery_entries_left_in_a_removed_vhdx() {
        // from the test VM (run 52815580147): bcdedit /enum all /v after rs-vhd remove (shortened)
        let bcd = "Firmware Application (101fffff)\n-------------------------------\nidentifier              {91a94203-04c5-11f2-8d6b-da6928f584c9}\ndescription             UEFI QEMU NVMe Ctrl winrust 1\n\nWindows Boot Loader\n-------------------\nidentifier              {91a94207-04c5-11f2-8d6b-da6928f584c9}\ndevice                  ramdisk=[\\Device\\HarddiskVolume5]\\Recovery\\WindowsRE\\Winre.wim,{91a94208-04c5-11f2-8d6b-da6928f584c9}\ndescription             Windows Recovery Environment\n\nWindows Boot Loader\n-------------------\nidentifier              {91a9420a-04c5-11f2-8d6b-da6928f584c9}\ndevice                  ramdisk=[[V:]\\WinRustGame\\game.vhdx,locate=custom:12000002]\\Recovery\\WindowsRE\\Winre.wim,{91a9420b-04c5-11f2-8d6b-da6928f584c9}\ndescription             Windows Recovery Environment\n\nDevice options\n--------------\nidentifier              {91a94208-04c5-11f2-8d6b-da6928f584c9}\ndescription             Windows Recovery\nramdisksdidevice        partition=\\Device\\HarddiskVolume5\n\nDevice options\n--------------\nidentifier              {91a9420b-04c5-11f2-8d6b-da6928f584c9}\ndescription             Windows Recovery\nramdisksdidevice        vhd=[V:]\\WinRustGame\\game.vhdx,locate=custom:12000002\n";
        assert_eq!(
            super::entries_on_vhdx(bcd, r"V:\WinRustGame\game.vhdx"),
            ["{91a9420a-04c5-11f2-8d6b-da6928f584c9}", "{91a9420b-04c5-11f2-8d6b-da6928f584c9}"]
        );
        assert!(super::entries_on_vhdx(bcd, r"D:\WinRustGame\game.vhdx").is_empty());
    }

    #[test]
    fn menu_wait_and_its_record() {
        let bcd = "identifier              {bootmgr}\ndescription             Windows Boot Manager\ntoolsdisplayorder       {memdiag}\ntimeout                 30\n";
        assert_eq!(super::bootmgr_timeout(bcd), Some(30));
        assert_eq!(super::bootmgr_timeout("identifier {bootmgr}\n"), None);
        let r = super::parse_record("boot {91a9420a-04c5-11f2-8d6b-da6928f584c9}\ntimeout 30\n").unwrap();
        assert!(matches!(r[1], super::Rec::Timeout(30)));
        assert_eq!(r[1].line(), "timeout 30");
        assert!(super::parse_record("timeout soon\n").is_err());
    }

    #[test]
    fn text_menu_record() {
        let bcd = "Windows Boot Loader\n-------------------\nidentifier              {854aa905-04f9-11f2-87de-b1453bc23722}\ndevice                  partition=C:\nbootmenupolicy          Standard\n";
        assert_eq!(super::entry_policy(bcd), Some(("{854aa905-04f9-11f2-87de-b1453bc23722}".into(), Some("Standard".into()))));
        assert_eq!(super::entry_policy("identifier {854aa905-04f9-11f2-87de-b1453bc23722}\n").unwrap().1, None);
        let r = super::parse_record(
            "policy {854aa905-04f9-11f2-87de-b1453bc23722} Standard\npolicy {854aa905-04f9-11f2-87de-b1453bc23722} -\n",
        )
        .unwrap();
        assert_eq!(r[0].line(), "policy {854aa905-04f9-11f2-87de-b1453bc23722} Standard");
        assert!(matches!(&r[1], super::Rec::Policy(_, p) if p == "-"));
        assert!(super::parse_record("policy {854aa905-04f9-11f2-87de-b1453bc23722}\n").is_err());
    }
}

#[cfg(test)]
mod feature_service_tests {
    #[test]
    fn chain() {
        let top = r#"<assembly><assemblyIdentity name="Telnet-Pkg"/><package><parent><assemblyIdentity name="Foundation"/></parent>
<update name="TelnetClient"><selectable/><capability/></update></package></assembly>"#;
        let opt = r#"<assembly><assemblyIdentity name="Telnet-Opt-Pkg"/><package><parent><assemblyIdentity name="Telnet-Pkg"/></parent>
<update name="x1"><component><assemblyIdentity name="Telnet-Opt-Deployment" version="1"/></component></update></package></assembly>"#;
        let lp = r#"<assembly><assemblyIdentity name="Telnet-Opt-Pkg"/><package><parent><assemblyIdentity name="Telnet-Pkg"/></parent>
<update name="x2"><component><assemblyIdentity name="Telnet-Opt-Deployment-LanguagePack"/></component></update></package></assembly>"#;
        let mums = [top.to_owned(), opt.to_owned(), lp.to_owned()];
        assert_eq!(super::feature_deployments(&mums, "TelnetClient").into_iter().collect::<Vec<_>>(), ["Telnet-Opt-Deployment"]);
        let dep = "HKEY_LOCAL_MACHINE\\WRG_CMP\\CanonicalData\\Deployments\\telnet-o..ployment_31bf_10.0_aa\n    appid    REG_BINARY    54656C6E65742D4F70742D4465706C6F796D656E742C2043756C747572653D6E65757472616C\n";
        assert_eq!(super::deployment_keys(dep)["telnet-opt-deployment"], ["telnet-o..ployment_31bf_10.0_aa"]);
        let comp = "HKEY_LOCAL_MACHINE\\WRG_CMP\\DerivedData\\Components\\amd64_telnet\n    c!telnet-o..ployment_31bf_10.0_aa    REG_BINARY    \n    f!telnet.exe    REG_BINARY    00\n";
        assert!(super::deployment_files(comp)["telnet-o..ployment_31bf_10.0_aa"].contains("telnet.exe"));
        let svc = "HKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Services\\Spooler\n    ImagePath    REG_EXPAND_SZ    %SystemRoot%\\System32\\spoolsv.exe\n\nHKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Services\\Fax\n    ImagePath    REG_EXPAND_SZ    %SystemRoot%\\system32\\svchost.exe -k netsvcs\n\nHKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Services\\Fax\\Parameters\n    ServiceDll    REG_EXPAND_SZ    %SystemRoot%\\System32\\fxssvc.dll\n";
        assert_eq!(
            super::service_files(svc),
            [("Fax".to_owned(), "fxssvc.dll".to_owned()), ("Spooler".to_owned(), "spoolsv.exe".to_owned())]
        );
    }
}

#[cfg(test)]
mod usb_tests {
    use super::{usb_skip, usb_split};

    #[test]
    fn skips_only_the_install_image() {
        for f in [r"sources\install.wim", "sources/install.esd", r"\sources\install2.swm", r"SOURCES\INSTALL.SWM"] {
            assert!(usb_skip(f), "{f}");
        }
        for f in [r"sources\boot.wim", "setup.exe", r"efi\boot\bootx64.efi", r"sources\x\install.wim", r"sources\install.txt"] {
            assert!(!usb_skip(f), "{f}");
        }
    }

    #[test]
    fn splits_over_fat32_or_the_part_size() {
        assert!(!usb_split(3_000_000_000, 3800));
        assert!(usb_split(4_294_967_296, 5000));
        assert!(usb_split(50 * 1024 * 1024, 40));
        assert!(!usb_split(40 * 1024 * 1024, 40));
    }
}
