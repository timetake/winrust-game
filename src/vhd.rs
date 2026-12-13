//! rs-vhd (mode B): a second Windows 11 in a fixed-size VHDX that boots natively (not a VM), next to the current one.
//! What it creates is written down first, so `remove` takes away exactly that: one boot entry and one file.
//! See docs/mode-b.md for the limits (no BitLocker on the host volume, no hibernation, page file outside the VHDX).

/// One thing rs-vhd made: the VHDX file, or the boot entry pointing at it.
#[derive(Clone, Debug, PartialEq)]
pub enum Rec {
    File(String),
    Boot(String),
}

impl Rec {
    pub fn line(&self) -> String {
        match self {
            Rec::File(f) => format!("file {f}"),
            Rec::Boot(g) => format!("boot {g}"),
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
            _ => Err(l.to_owned()),
        })
        .collect()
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

pub fn diskpart_detach(file: &str) -> String {
    format!("select vdisk file=\"{file}\"\ndetach vdisk\nexit\n")
}

/// v1.1: preinstalled Store apps removed from the image before its first start. Every one is on Microsoft's own list of
/// apps its removal policy may take out ("Policy-Based Removal of Pre-installed Microsoft Store Apps", Windows 11
/// 25H2), and none is needed to play: the Store, Xbox and Game Bar apps, Photos, Paint, Notepad, Calculator, Terminal,
/// the snipping tool, Camera and Media Player stay. Each can be put back from the Microsoft Store.
pub const TRIM_APPS: [(&str, &str); 13] = [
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
];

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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn device_and_space() {
        assert_eq!(vhd_device(r"D:\WinRustGame\game.vhdx").as_deref(), Some(r"vhd=[D:]\WinRustGame\game.vhdx"));
        assert_eq!(vhd_device(r"\\server\share\x.vhdx"), None);
        assert_eq!(needed_bytes(128, 32 << 30), 170 << 30);
        assert!(diskpart_create(r"D:\g.vhdx", 2, 'W').contains("maximum=2048 type=fixed"));
    }
}
