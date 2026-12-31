//! rs-vhd (mode B): a second Windows 11 in a VHDX that boots natively, next to the current one. See docs/mode-b.md.
//!
//! `rs-vhd check --on <D:>`                      what decides whether it can go there (read-only)
//! `rs-vhd create --wim <install.wim|esd> --on <D:> [--index <n>] [--size <GB>] [--name <menu name>] [--trim] [--tools] [--setup <tier>] [--groups <a,b>] [--yes]`
//!     (alpha.121) --groups turns off M3 service groups (inventory::GROUPS) in the image before its first start; build.txt
//!     records them and --like repeats them; `rs-vhd group vhd on <group> --yes` puts one back.
//!     without --index lists the editions in the image; without --yes only prints the plan. With both (as admin):
//!     fixed-size VHDX at <D:>\WinRustGame\game.vhdx (default 128 GB), the image written into it with DISM, and one
//!     boot menu entry added last. --trim (v1.1) also removes preinstalled Store apps from the image before its
//!     first start (list in winrust_game::vhd::TRIM_APPS; each can be put back from the Microsoft Store). --tools (v2.0)
//!     copies the rs-*.exe programs next to rs-vhd into the image's \WinRustGame folder with build.txt (what it was built from).
//!     --setup <safe|recommended|aggressive|none> [--search] [--winrust <exe>] (v2.0) also puts WinRust's launcher there and
//!     makes the image's first start register a task that runs `rs-env firstlogon <tier>` once, at the first sign-in of
//!     an administrator: the whole environment with no command typed (log in \WinRustGame\first-logon.log).
//!     --session "<rs-session auto options>" (alpha.166) with --setup: those options for the measuring rs-session auto
//!     (as rs-env install --session), e.g. "--display VALORANT-Win64-Shipping.exe=game --replay 2m".
//!     --host-drivers (v2.0) adds this PC's third-party drivers to the image offline, --drivers <dir> those in a folder,
//!     so the first start already has the graphics and network drivers. --like <build.txt> (v2.0) repeats an earlier
//!     build: its edition, --trim, --setup, --tools and --host-drivers, and only from the same official image (SHA-256).
//!     The current Windows, the default entry and the firmware boot order are not touched.
//! `rs-vhd capture --out <file.wim> [--fast] [--yes]`   (v2.0) the VHDX's Windows, before its first start, captured with DISM
//!     into a WIM; `create --wim <that file> --index 1` then gives the same trimmed image on any PC.
//! `rs-vhd verify [--wim <file>] [--here]`      (v2.0) the made VHDX, attached read-only, against its build.txt: each program's
//!     size and SHA-256, the trim list, the first-logon task; with --wim also that it was made from that very image
//!     (build.txt keeps the source image's size and SHA-256). 0 when all match, 1 with each problem.
//! `rs-vhd tune-image <dir> [--tier safe|recommended|aggressive] [--yes]`   (v1.2) rs-tune's service start modes and
//!     policies written offline into the Windows image at <dir> (its SYSTEM and SOFTWARE hives); create --trim runs it
//!     at the recommended tier. Same list and reasons as rs-tune; the image is not running, so nothing else changes.
//! `rs-vhd next [--yes] [--restart]`              (v2.0) only the next restart goes into the VHDX (one-time boot sequence);
//!     the restart after that comes back to the usual default. --restart restarts right away.
//! `rs-vhd remove [--yes]`                        deletes that boot entry and that file, nothing else
//! `rs-vhd status`                                what rs-vhd made (read-only)
//! `rs-vhd inventory [<image dir>] [--out file]`   (M1) what a Windows image (a mounted one, or this Windows) is made of:
//!     DISM packages, features, capabilities and provisioned apps, every service and driver with its start type, what
//!     it depends on and what needs it, and the dependencies that point at nothing. Read-only; needs an administrator.
//! `rs-vhd group <image dir | vhd> [off|on <group, service or all>] [--yes]`   (M3) a group of services (winrust_game::inventory::GROUPS,
//!     each from Microsoft's "OK to disable" list) set to Disabled in an offline image, or put back as they were, so one
//!     group at a time can be tried on the machine; `on <service>` puts back one to find which of a group breaks
//!     something. Without off/on lists the groups. Never touches the minimum set. Record: <dir>\Windows\WinRust\groups.txt.
//! `rs-vhd asked <vhd | image dir>` (alpha.185, read-only) the services that image asked for while they were off, from its
//!     own System log, with the command to put each back from here.
//!     `vhd` (alpha.117) in place of the folder: the VHDX rs-vhd made, attached for that one command and detached again
//!     (read-only unless --yes changes it), so a group is tried from the current Windows before restarting into it.
//!
//! It never turns BitLocker off: an encrypted volume is refused (native VHD boot cannot use one).

#[cfg(windows)]
fn main() {
    winrust_game::quiet_closed_pipe();
    std::process::exit(win::main(std::env::args().skip(1).collect()));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("rs-vhd runs on Windows only");
}

#[cfg(windows)]
mod win {
    use std::fs;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetLogicalDrives, GetVolumeInformationW};
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW};
    use windows_sys::Win32::System::SystemInformation::{FIRMWARE_TYPE, GetFirmwareType, GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use winrust_game::env::journal_dir;
    use winrust_game::tune::{POLICIES, Tier, plan};
    use winrust_game::vhd::{
        FIRST_LOGON_TASK, Rec, TRIM_APPS, TRIM_CAPS, TRIM_FEATURES, Tool, appx_to_remove, bootmgr_timeout, build_manifest, caps_to_remove,
        diskpart_attach, diskpart_attach_ro, diskpart_create, diskpart_detach, entries_on_vhdx, entry_policy, features_to_disable,
        first_logon_task, groups_opt, groups_report, guid, is_tool, like_args, manifest_commit, manifest_compiler, manifest_source,
        needed_bytes, offline_mode, parse_manifest, parse_record, profiles, reg_query_dword, setup_complete, sidecar_line, sidecar_sha,
        start_value, usb_skip, usb_split, utf16_file, verify_tools, vhd_device,
    };

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }
    fn state() -> PathBuf {
        journal_dir().join("game-vhd.txt")
    }
    fn opt<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
        args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
    }
    fn reg_sz(key: &str, name: &str) -> Option<String> {
        let mut buf = [0u16; 128];
        let mut len = (buf.len() * 2) as u32;
        let r = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w(key).as_ptr(),
                w(name).as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut len,
            )
        };
        (r == 0).then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
    }
    fn reg_dword(key: &str, name: &str) -> Option<u32> {
        let (mut v, mut len) = (0u32, 4u32);
        let r = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w(key).as_ptr(),
                w(name).as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&mut v as *mut u32).cast(),
                &mut len,
            )
        };
        (r == 0).then_some(v)
    }
    fn free_bytes(vol: &str) -> Option<u64> {
        let mut free = 0u64;
        let ok = unsafe { GetDiskFreeSpaceExW(w(&format!("{vol}\\")).as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
        (ok != 0).then_some(free)
    }
    fn ram() -> u64 {
        let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        unsafe { GlobalMemoryStatusEx(&mut m) };
        m.ullTotalPhys
    }
    /// BitLocker conversion status of the volume: "0" fully decrypted, "none" no BitLocker on this Windows, else encrypted
    /// or converting. Read through WMI, whose numbers do not depend on the language.
    fn bitlocker(vol: &str) -> String {
        let ps = format!(
            "try {{ $v = Get-CimInstance -Namespace root/CIMV2/Security/MicrosoftVolumeEncryption -ClassName Win32_EncryptableVolume -Filter \"DriveLetter='{vol}'\" -ErrorAction Stop; if ($v) {{ (Invoke-CimMethod -InputObject $v -MethodName GetConversionStatus).ConversionStatus }} else {{ 'none' }} }} catch {{ 'none' }}"
        );
        Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_else(|e| format!("unknown ({e})"))
    }
    fn free_letter() -> Option<char> {
        let used = unsafe { GetLogicalDrives() };
        ('E'..='Z').rev().find(|c| used & (1 << (*c as u32 - 'A' as u32)) == 0)
    }
    fn volume(args: &[String]) -> Result<String, String> {
        let v = opt(args, "--on").ok_or("--on <D:> is needed: the volume that will hold the VHDX")?.trim_end_matches('\\').to_uppercase();
        if v.len() == 2 && v.ends_with(':') && v.as_bytes()[0].is_ascii_uppercase() {
            Ok(v)
        } else {
            Err(format!("--on {v}: give a drive like D:"))
        }
    }

    /// Prints each item; returns the problems that stop `create`.
    fn check(vol: &str, size_gb: u64) -> Vec<String> {
        let mut bad = vec![];
        let nt = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        println!(
            "Windows: {} {} build {}",
            reg_sz(nt, "ProductName").unwrap_or_default(),
            reg_sz(nt, "DisplayVersion").unwrap_or_default(),
            reg_sz(nt, "CurrentBuild").unwrap_or_default()
        );
        println!(
            "edition: {} (Microsoft lists no edition limit for native VHDX boot; Home is not verified)",
            reg_sz(nt, "EditionID").unwrap_or_default()
        );
        let mut fw: FIRMWARE_TYPE = 0;
        unsafe { GetFirmwareType(&mut fw) };
        println!(
            "firmware: {}",
            match fw {
                1 => "BIOS",
                2 => "UEFI",
                _ => "unknown",
            }
        );
        let sb = reg_dword(r"SYSTEM\CurrentControlSet\Control\SecureBoot\State", "UEFISecureBootEnabled");
        println!(
            "Secure Boot: {} (left as it is; Vanguard needs it on Windows 11)",
            match sb {
                Some(1) => "on",
                Some(_) => "off",
                None => "not reported",
            }
        );
        match bitlocker(vol).as_str() {
            "0" => println!("BitLocker on {vol}: fully decrypted, ok"),
            "none" => println!("BitLocker on {vol}: not available on this Windows, ok"),
            s => {
                println!("BitLocker on {vol}: status {s} (encrypted or converting)");
                bad.push(format!("{vol} uses BitLocker; native VHD boot cannot use an encrypted host volume. Choose an unencrypted volume (rs-vhd never turns BitLocker off)"));
            }
        }
        let need = needed_bytes(size_gb, ram());
        match free_bytes(vol) {
            Some(f) => {
                println!("free on {vol}: {} GB, needed {} GB ({size_gb} GB VHDX + page file the size of RAM + 10 GB)", f >> 30, need >> 30);
                if f < need {
                    bad.push(format!("{vol} has {} GB free, {} GB needed", f >> 30, need >> 30));
                }
            }
            None => bad.push(format!("{vol} not found")),
        }
        bad
    }

    fn recorded() -> Result<Vec<Rec>, String> {
        match fs::read_to_string(state()) {
            Ok(t) => parse_record(&t).map_err(|l| format!("{}: unknown line {l}; nothing changed", state().display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
            Err(e) => Err(format!("{}: {e}", state().display())),
        }
    }
    fn record(r: &Rec) -> Result<(), String> {
        fs::create_dir_all(journal_dir()).map_err(|e| e.to_string())?;
        let mut f = fs::OpenOptions::new().create(true).append(true).open(state()).map_err(|e| format!("{}: {e}", state().display()))?;
        writeln!(f, "{}", r.line()).and_then(|_| f.sync_all()).map_err(|e| format!("{}: {e}", state().display()))
    }
    fn run(exe: &str, args: &[&str]) -> Result<(), String> {
        println!("> {exe} {}", args.join(" "));
        let s = Command::new(exe).args(args).status().map_err(|e| format!("{exe}: {e}"))?;
        if s.success() { Ok(()) } else { Err(format!("{exe} {} exited with {}", args.join(" "), s.code().unwrap_or(-1))) }
    }
    fn bcdedit(args: &[&str]) -> Result<String, String> {
        println!("> bcdedit {}", args.join(" "));
        let o = Command::new("bcdedit.exe").args(args).output().map_err(|e| format!("bcdedit: {e}"))?;
        let out = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
        if o.status.success() { Ok(out) } else { Err(format!("bcdedit {} failed: {}", args.join(" "), out.trim())) }
    }
    fn diskpart(script: &str) -> Result<(), String> {
        let p = std::env::temp_dir().join(format!("rs-vhd-{}.txt", std::process::id()));
        fs::write(&p, script).map_err(|e| e.to_string())?;
        let r = run("diskpart.exe", &["/s", &p.to_string_lossy()]);
        let _ = fs::remove_file(&p);
        r
    }
    fn admin() -> Result<(), String> {
        if winrust_common::proc::elevated() { Ok(()) } else { Err("run as administrator".to_owned()) }
    }

    /// v1.1: offline, in the image mounted at `letter`, before its first start. A package that fails is reported and
    /// skipped (the rest of the system is unaffected); the list of what went is left in the image's root.
    fn dism_out(image: &str, what: &str) -> Result<String, String> {
        println!("> dism /English {image} {what}");
        let o = Command::new("dism.exe").args(["/English", image, what]).output().map_err(|e| format!("dism: {e}"))?;
        if !o.status.success() {
            return Err(format!("dism {what} failed on the image (exit {})", o.status.code().unwrap_or(-1)));
        }
        Ok(String::from_utf8_lossy(&o.stdout).into_owned())
    }

    fn trim(letter: char) -> Result<(), String> {
        let image = format!("/Image:{letter}:\\");
        println!("> dism /English {image} /Get-ProvisionedAppxPackages");
        let o = Command::new("dism.exe")
            .args(["/English", &image, "/Get-ProvisionedAppxPackages"])
            .output()
            .map_err(|e| format!("dism: {e}"))?;
        if !o.status.success() {
            return Err(format!("dism could not list the image's apps (exit {})", o.status.code().unwrap_or(-1)));
        }
        let pkgs = appx_to_remove(&String::from_utf8_lossy(&o.stdout));
        let mut gone = vec![];
        for p in &pkgs {
            match run("dism.exe", &["/English", &image, "/Remove-ProvisionedAppxPackage", &format!("/PackageName:{p}")]) {
                Ok(()) => gone.push(p.clone()),
                Err(e) => println!("warning: {e}; kept"),
            }
        }
        println!("removed {} of {} preinstalled app(s) found from the list; put any back from the Microsoft Store", gone.len(), pkgs.len());
        // optional features off (payload kept) and deprecated Features on Demand removed; one that fails is kept
        let mut off = vec![];
        for f in features_to_disable(&dism_out(&image, "/Get-Features")?) {
            match run("dism.exe", &["/English", &image, "/Disable-Feature", &format!("/FeatureName:{f}"), "/NoRestart"]) {
                Ok(()) => off.push(format!("feature {f}")),
                Err(e) => println!("warning: {e}; kept"),
            }
        }
        for c in caps_to_remove(&dism_out(&image, "/Get-Capabilities")?) {
            match run("dism.exe", &["/English", &image, "/Remove-Capability", &format!("/CapabilityName:{c}")]) {
                Ok(()) => off.push(format!("capability {c}")),
                Err(e) => println!("warning: {e}; kept"),
            }
        }
        println!("turned off {} optional feature(s) and capability(ies) found from the list", off.len());
        let tuned = tune_image(&format!("{letter}:"), Tier::Recommended)?;
        tuned.iter().for_each(|t| println!("  {t}"));
        let list: String =
            gone.iter().map(|p| format!("app {p}\r\n")).chain(off.iter().chain(&tuned).map(|t| t.clone() + "\r\n")).collect();
        fs::write(format!("{letter}:\\WinRustGame-trim.txt"), list).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Lets this process write an offline hive past its key permissions, as backup and restore tools do (some service
    /// keys only take writes from the service manager or TrustedInstaller). Needs an administrator.
    fn restore_privileges() -> Result<(), String> {
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, LUID};
        use windows_sys::Win32::Security::{
            AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES,
            TOKEN_PRIVILEGES,
        };
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
        unsafe {
            let mut tok: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut tok) == 0 {
                return Err("cannot open the process token".into());
            }
            for name in ["SeRestorePrivilege", "SeBackupPrivilege"] {
                let mut luid = LUID { LowPart: 0, HighPart: 0 };
                LookupPrivilegeValueW(std::ptr::null(), w(name).as_ptr(), &mut luid);
                let tp = TOKEN_PRIVILEGES {
                    PrivilegeCount: 1,
                    Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }],
                };
                // succeeds without the privilege too; GetLastError tells (ERROR_NOT_ALL_ASSIGNED = 1300)
                if AdjustTokenPrivileges(tok, 0, &tp, 0, std::ptr::null_mut(), std::ptr::null_mut()) == 0 || GetLastError() == 1300 {
                    CloseHandle(tok);
                    return Err(format!("{name} not available (run as administrator)"));
                }
            }
            CloseHandle(tok);
        }
        Ok(())
    }

    /// Sets a DWORD under HKLM\<sub> with backup-restore semantics (key permissions are not checked).
    fn set_dword(sub: &str, name: &str, value: u32) -> Result<(), String> {
        use windows_sys::Win32::System::Registry::{
            HKEY, KEY_SET_VALUE, REG_DWORD, REG_OPTION_BACKUP_RESTORE, RegCloseKey, RegCreateKeyExW, RegSetValueExW,
        };
        let mut k: HKEY = std::ptr::null_mut();
        let r = unsafe {
            RegCreateKeyExW(
                HKEY_LOCAL_MACHINE,
                w(sub).as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_BACKUP_RESTORE,
                KEY_SET_VALUE,
                std::ptr::null(),
                &mut k,
                std::ptr::null_mut(),
            )
        };
        if r != 0 {
            return Err(format!(r"HKLM\{sub}: error {r}"));
        }
        let r = unsafe { RegSetValueExW(k, w(name).as_ptr(), 0, REG_DWORD, (&value as *const u32).cast(), 4) };
        unsafe { RegCloseKey(k) };
        if r == 0 { Ok(()) } else { Err(format!(r"HKLM\{sub}\{name}: error {r}")) }
    }

    /// ROADMAP 3 (alpha.260): service -> the deployments whose files run it, from the image's (or this Windows')
    /// COMPONENTS hive and its services. Needs an administrator (loading hives).
    type ServiceMap = (
        std::collections::BTreeMap<String, Vec<String>>,
        Vec<(String, String)>,
        std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
    );
    fn services_by_deployment(root: &str, dir: Option<&str>) -> Result<ServiceMap, String> {
        admin()?;
        // this Windows may already have it loaded as HKLM\COMPONENTS (after servicing); an image's is loaded here
        let (cmp, loaded) = if dir.is_none() && reg(&["query", r"HKLM\COMPONENTS", "/ve"]).is_ok() {
            (r"HKLM\COMPONENTS".to_owned(), false)
        } else {
            reg(&["load", r"HKLM\WRG_CMP", &format!(r"{root}\Windows\System32\config\COMPONENTS")])?;
            (r"HKLM\WRG_CMP".to_owned(), true)
        };
        let deps = reg(&["query", &format!(r"{cmp}\CanonicalData\Deployments"), "/s"]);
        let comps = reg(&["query", &format!(r"{cmp}\DerivedData\Components"), "/s"]);
        if loaded {
            let _ = reg(&["unload", r"HKLM\WRG_CMP"]);
        }
        let svcs = match dir {
            None => reg(&["query", r"HKLM\SYSTEM\CurrentControlSet\Services", "/s"])?,
            Some(d) => {
                reg(&["load", r"HKLM\WRG_INV", &format!(r"{d}\Windows\System32\config\SYSTEM")])?;
                let cur = reg(&["query", r"HKLM\WRG_INV\Select", "/v", "Current"])
                    .ok()
                    .and_then(|o| winrust_game::vhd::reg_query_dword(&o, "Current"))
                    .unwrap_or(1);
                let q = reg(&["query", &format!(r"HKLM\WRG_INV\ControlSet{cur:03}\Services"), "/s"]);
                reg(&["unload", r"HKLM\WRG_INV"])?;
                q?
            }
        };
        Ok((
            winrust_game::vhd::deployment_keys(&deps?),
            winrust_game::vhd::service_files(&svcs),
            winrust_game::vhd::deployment_files(&comps?),
        ))
    }

    fn reg(args: &[&str]) -> Result<String, String> {
        let o = Command::new("reg.exe").args(args).output().map_err(|e| format!("reg: {e}"))?;
        let out = String::from_utf8_lossy(&o.stdout).into_owned();
        if o.status.success() {
            Ok(out)
        } else {
            Err(format!("reg {} failed: {}", args.join(" "), String::from_utf8_lossy(&o.stderr).trim()))
        }
    }

    /// M1 (alpha.109): what the Windows image at `dir` (or this Windows, with None) is made of, as inventory JSON.
    /// Read-only: DISM lists, and the Services key (an offline image's SYSTEM hive is loaded under HKLM\WRG_INV and unloaded).
    fn inventory(dir: Option<&str>) -> Result<String, String> {
        use winrust_game::inventory::*;
        let image = dir.map_or("/Online".to_string(), |d| format!("/Image:{d}\\"));
        let packages = dism_items(&dism_out(&image, "/Get-Packages")?, "Package Identity");
        let features = dism_items(&dism_out(&image, "/Get-Features")?, "Feature Name");
        let caps = dism_items(&dism_out(&image, "/Get-Capabilities")?, "Capability Identity");
        let appx = appx_names(&dism_out(&image, "/Get-ProvisionedAppxPackages")?);
        let svcs = match dir {
            None => parse_services(&reg(&["query", r"HKLM\SYSTEM\CurrentControlSet\Services", "/s"])?),
            Some(d) => {
                reg(&["load", r"HKLM\WRG_INV", &format!(r"{d}\Windows\System32\config\SYSTEM")])?;
                // the control set Windows starts with (Select\Current), 1 when it cannot be read
                let cur = reg(&["query", r"HKLM\WRG_INV\Select", "/v", "Current"])
                    .ok()
                    .and_then(|o| winrust_game::vhd::reg_query_dword(&o, "Current"))
                    .unwrap_or(1);
                let r = reg(&["query", &format!(r"HKLM\WRG_INV\ControlSet{cur:03}\Services"), "/s"]);
                reg(&["unload", r"HKLM\WRG_INV"])?;
                parse_services(&r?)
            }
        };
        Ok(inventory_json(
            dir.unwrap_or("this Windows"),
            &packages,
            &features,
            &caps,
            &appx,
            &svcs,
            winrust_game::tune::KEEP,
            env!("CARGO_PKG_VERSION"),
        ))
    }

    /// M3: `off` sets a group's services to Disabled (4) in the offline image at `dir`, `on` puts back the Start values
    /// recorded when they were turned off. The image's SYSTEM hive is loaded under HKLM\WRG_GRP and always unloaded.
    /// Returns the lines to print; exit 2 when only planned (no --yes).
    /// `group <dir> ...` on an image folder: list the groups, or turn one off or on.
    fn group_cmd(dir: &str, args: &[String], yes: bool) -> Result<i32, String> {
        if !Path::new(&format!(r"{dir}\Windows\System32\config\SYSTEM")).is_file() {
            return Err(format!(r"{dir}\Windows\System32\config\SYSTEM not found: not a Windows image"));
        }
        match (args.get(2).map(String::as_str), args.get(3)) {
            (Some(act @ ("off" | "on")), Some(what)) => {
                admin()?;
                let (lines, code) = group(dir, act, what, yes)?;
                lines.iter().for_each(|l| println!("{l}"));
                Ok(code)
            }
            (Some("why"), Some(what)) => {
                admin()?;
                why(dir, what).map(|l| l.iter().for_each(|l| println!("{l}"))).map(|_| 0)
            }
            (None | Some("--yes"), _) => {
                let off = winrust_game::inventory::parse_off(
                    &fs::read_to_string(format!(r"{dir}\Windows\WinRust\groups.txt")).unwrap_or_default(),
                );
                for g in winrust_game::inventory::GROUPS {
                    let n = off.iter().filter(|o| o.0 == g.name).count();
                    let state = if n > 0 { format!("OFF ({n})") } else { "on".to_string() };
                    println!("{:<15} {:<8} {} ({})", g.name, state, g.why, g.services.join(" "));
                }
                Ok(0)
            }
            _ => Err("group <dir or vhd> [off|on <group, service or all>] [--yes] | why <service>".into()),
        }
    }

    /// alpha.185: the image's own System log (Windows\System32\winevt\Logs\System.evtx), queried as rs-bench asked
    /// does, then read by rs-bench next to this program. Read-only.
    fn asked_offline(dir: &str) -> Result<i32, String> {
        let evtx = format!(r"{dir}\Windows\System32\winevt\Logs\System.evtx");
        if !Path::new(&evtx).is_file() {
            return Err(format!("{evtx} not found (the image has not started yet, or this is not a Windows image)"));
        }
        let q = "*[System[(Provider[@Name='Service Control Manager'] and (EventID=7000 or EventID=7001)) or (Provider[@Name='Microsoft-Windows-DistributedCOM'] and EventID=10005)]]";
        let out = Command::new("wevtutil.exe")
            .args(["qe", &evtx, "/lf:true", &format!("/q:{q}"), "/c:2000", "/rd:true", "/f:xml"])
            .output()
            .map_err(|e| format!("wevtutil: {e}"))?;
        if !out.status.success() {
            return Err(format!("wevtutil could not read {evtx}: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        let tmp = std::env::temp_dir().join(format!("rs-vhd-asked-{}.xml", std::process::id()));
        fs::write(&tmp, &out.stdout).map_err(|e| e.to_string())?;
        let bench = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("rs-bench.exe");
        let r = Command::new(&bench).arg("asked").arg(&tmp).status().map_err(|e| format!("{}: {e}", bench.display()));
        let _ = fs::remove_file(&tmp);
        r.map(|s| s.code().unwrap_or(1))
    }

    /// alpha.188: the image's services by start type (automatic, on demand, off), read from its SYSTEM hive.
    fn start_counts(dir: &str) -> Result<(usize, usize, usize), String> {
        let hive = r"HKLM\WRG_CNT";
        restore_privileges()?;
        reg(&["load", hive, &format!(r"{dir}\Windows\System32\config\SYSTEM")])?;
        let r: Result<(usize, usize, usize), String> = (|| {
            let cur = reg(&["query", r"HKLM\WRG_CNT\Select", "/v", "Current"])
                .ok()
                .and_then(|o| winrust_game::vhd::reg_query_dword(&o, "Current"))
                .unwrap_or(1);
            let svcs = winrust_game::inventory::parse_services(&reg(&["query", &format!(r"{hive}\ControlSet{cur:03}\Services"), "/s"])?);
            Ok(winrust_game::inventory::start_counts(&svcs))
        })();
        let u = reg(&["unload", hive]);
        let r = r?;
        u?;
        Ok(r)
    }

    /// alpha.143: read-only, one service and what decides whether it can go (inventory::why_lines).
    fn why(dir: &str, what: &str) -> Result<Vec<String>, String> {
        use winrust_game::inventory::*;
        let hive = r"HKLM\WRG_GRP";
        restore_privileges()?;
        reg(&["load", hive, &format!(r"{dir}\Windows\System32\config\SYSTEM")])?;
        let r: Result<Vec<String>, String> = (|| {
            let cur = reg(&["query", r"HKLM\WRG_GRP\Select", "/v", "Current"])
                .ok()
                .and_then(|o| winrust_game::vhd::reg_query_dword(&o, "Current"))
                .unwrap_or(1);
            let svcs = parse_services(&reg(&["query", &format!(r"HKLM\WRG_GRP\ControlSet{cur:03}\Services"), "/s"])?);
            let (kept, _) = min_set(&svcs, winrust_game::tune::KEEP);
            Ok(why_lines(what, &svcs, &kept))
        })();
        let u = reg(&["unload", hive]);
        let r = r?;
        u?;
        Ok(r)
    }

    fn group(dir: &str, act: &str, what: &str, yes: bool) -> Result<(Vec<String>, i32), String> {
        use winrust_game::inventory::*;
        let rec = format!(r"{dir}\Windows\WinRust\groups.txt");
        let off = parse_off(&std::fs::read_to_string(&rec).unwrap_or_default());
        let hive = r"HKLM\WRG_GRP";
        restore_privileges()?;
        reg(&["load", hive, &format!(r"{dir}\Windows\System32\config\SYSTEM")])?;
        let r = (|| {
            let cur = reg(&["query", r"HKLM\WRG_GRP\Select", "/v", "Current"])
                .ok()
                .and_then(|o| winrust_game::vhd::reg_query_dword(&o, "Current"))
                .unwrap_or(1);
            let key = |n: &str| format!(r"WRG_GRP\ControlSet{cur:03}\Services\{n}");
            let mut lines = vec![];
            let mut off = off.clone();
            let (todo, verb): (Vec<(String, String, u32, u32)>, &str) = if act == "off" {
                // alpha.141: `all` is the minimal start ("from NT, add what is needed"): every group at once, then
                // `on <group or service>` adds back what turns out to be needed
                let grs: Vec<&Group> = if what.eq_ignore_ascii_case("all") {
                    GROUPS.iter().collect()
                } else {
                    vec![
                        GROUPS
                            .iter()
                            .find(|g| g.name.eq_ignore_ascii_case(what))
                            .ok_or_else(|| format!("no group {what} (rs-vhd group <dir> lists them)"))?,
                    ]
                };
                let svcs = parse_services(&reg(&["query", &format!(r"HKLM\WRG_GRP\ControlSet{cur:03}\Services"), "/s"])?);
                let (kept, _) = min_set(&svcs, winrust_game::tune::KEEP);
                let mut all = vec![];
                for gr in grs {
                    let (todo, left) = plan_off(gr, &svcs, &kept, &off);
                    lines.extend(left.iter().map(|l| format!("  left alone: {l}")));
                    lines.push(format!("  {}: {}; what stops working: {}", gr.name, gr.why, gr.cost));
                    all.extend(todo.iter().map(|&(n, was)| (gr.name.to_string(), n.to_string(), was, 4)));
                }
                let names: Vec<&str> = all.iter().map(|t| t.1.as_str()).collect();
                lines.extend(stops_too(&names, &svcs).iter().map(|(n, root)| format!("  also stops: {n} (needs {root})")));
                (all, "Disabled")
            } else {
                let back = if what.eq_ignore_ascii_case("all") { off.clone() } else { plan_on(what, &off) };
                if back.is_empty() {
                    return Err(format!("{what}: nothing turned off under that name in this image"));
                }
                (back.into_iter().map(|(g, n, was)| (g, n, 4, was)).collect(), "back")
            };
            for (g, n, from, to) in &todo {
                lines.push(format!("  {n} ({g}): Start {from} -> {to}"));
                if yes {
                    set_dword(&key(n), "Start", *to)?;
                    if act == "off" {
                        off.push((g.clone(), n.clone(), *from));
                    } else {
                        off.retain(|o| !(o.0 == *g && o.1 == *n));
                    }
                    // the record follows every change, so a failure halfway still leaves it true
                    std::fs::create_dir_all(format!(r"{dir}\Windows\WinRust")).map_err(|e| e.to_string())?;
                    std::fs::write(&rec, off_text(&off)).map_err(|e| format!("{rec}: {e}"))?;
                }
            }
            // alpha.182: a service put back is written into the image's build.txt as `back <service>`, so a rebuild with
            // --like keeps it on instead of turning it off again with its group
            let build = format!(r"{dir}\WinRustGame\build.txt");
            if yes && act == "on" && Path::new(&build).is_file() {
                let mut f = std::fs::OpenOptions::new().append(true).open(&build).map_err(|e| format!("{build}: {e}"))?;
                for (_, n, _, _) in &todo {
                    writeln!(f, "back {n}").map_err(|e| e.to_string())?;
                }
                lines.push(format!("  build.txt: {} service(s) recorded as put back (a rebuild with --like keeps them on)", todo.len()));
            }
            let n = todo.len();
            lines.push(match (yes, n) {
                (_, 0) => "nothing to change".to_string(),
                (true, _) => format!("{n} service(s) {verb} in the image; record: {rec}"),
                (false, _) => format!("would set {n} service(s) {verb} in the image at {dir}; repeat with --yes (as administrator)"),
            });
            Ok((lines, if yes || n == 0 { 0 } else { 2 }))
        })();
        let u = reg(&["unload", hive]);
        let r = r?;
        u?;
        Ok(r)
    }

    /// v1.2: rs-tune's services and policies, offline, in the image at `dir`. Returns what it changed.
    fn tune_image(dir: &str, tier: Tier) -> Result<Vec<String>, String> {
        let (sys, soft) = (r"HKLM\WRG_SYSTEM", r"HKLM\WRG_SOFTWARE");
        restore_privileges()?;
        reg(&["load", sys, &format!(r"{dir}\Windows\System32\config\SYSTEM")])?;
        let r = reg(&["load", soft, &format!(r"{dir}\Windows\System32\config\SOFTWARE")]).and_then(|_| {
            let mut done = vec![];
            let key = |n: &str| format!(r"{sys}\ControlSet001\Services\{n}");
            let current = |n: &str| {
                let out = reg(&["query", &key(n)]).ok()?;
                Some(offline_mode(reg_query_dword(&out, "Start")?, reg_query_dword(&out, "DelayedAutostart") == Some(1)).to_owned())
            };
            for (svc, was) in plan(tier, current) {
                set_dword(&format!(r"WRG_SYSTEM\ControlSet001\Services\{}", svc.name), "Start", start_value(svc.to))?;
                done.push(format!("service {} {was} -> {} ({})", svc.name, svc.to, svc.why));
            }
            for p in POLICIES.iter().filter(|p| p.tier <= tier) {
                set_dword(&p.key.replacen(r"HKLM\SOFTWARE", "WRG_SOFTWARE", 1), p.name, p.value)?;
                done.push(format!("policy {}\\{}={} ({})", p.key, p.name, p.value, p.why));
            }
            Ok(done)
        });
        // always unloaded, also after a failure, or the image's hives stay locked
        let u1 = reg(&["unload", soft]);
        let u2 = reg(&["unload", sys]);
        let done = r?;
        u1.and(u2)?;
        Ok(done)
    }

    /// The environment's programs into the image, with a note of what the image was built from.
    /// --drivers <folder> or --host-drivers: driver packages added to the image offline, so its first start already has
    /// the graphics, network and chipset drivers. --host-drivers takes this PC's own third-party drivers (DISM
    /// /Export-Driver), exported to a temporary folder that is deleted afterwards.
    fn drivers_opt(args: &[String]) -> Result<Option<String>, String> {
        match (opt(args, "--drivers"), args.iter().any(|a| a == "--host-drivers")) {
            (Some(_), true) => Err("--drivers and --host-drivers: pick one".into()),
            (Some(d), false) if !Path::new(d).is_dir() => Err(format!("{d} is not a folder")),
            (Some(d), false) => Ok(Some(d.to_owned())),
            (None, true) => Ok(Some("host".into())),
            (None, false) => Ok(None),
        }
    }
    fn drivers(letter: char, from: &str) -> Result<(), String> {
        let image = format!("/Image:{letter}:\\");
        let tmp = std::env::temp_dir().join("rs-vhd-host-drivers");
        let dir = if from == "host" {
            let _ = fs::remove_dir_all(&tmp);
            fs::create_dir_all(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
            run("dism.exe", &["/English", "/Online", "/Export-Driver", &format!("/Destination:{}", tmp.display())])?;
            tmp.display().to_string()
        } else {
            from.to_owned()
        };
        let res = run("dism.exe", &["/English", &image, "/Add-Driver", &format!("/Driver:{dir}"), "/Recurse"]);
        if from == "host" {
            let _ = fs::remove_dir_all(&tmp);
        }
        res?;
        let note = format!(r"{letter}:\WinRustGame\build.txt");
        if Path::new(&note).exists() {
            let mut f = fs::OpenOptions::new().append(true).open(&note).map_err(|e| e.to_string())?;
            writeln!(f, "drivers {}", if from == "host" { "host" } else { "folder" }).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// --setup: what the first sign-in installs (rs-env firstlogon <tier>) and WinRust's launcher to install it with.
    struct Setup {
        tier: String,
        search: bool,
        winrust: PathBuf,
        /// alpha.166: rs-env install's --session options, written to \WinRustGame\session.txt for the first sign-in
        session: Option<String>,
    }
    fn setup_opts(args: &[String]) -> Result<Option<Setup>, String> {
        let Some(tier) = opt(args, "--setup") else { return Ok(None) };
        if tier != "none" && Tier::parse(tier).is_none() {
            return Err("--setup takes safe, recommended, aggressive or none (the rs-tune tier)".into());
        }
        let winrust =
            match opt(args, "--winrust") {
                Some(p) => PathBuf::from(p),
                None => {
                    let here = std::env::current_exe().map_err(|e| e.to_string())?;
                    let dir = here.parent().ok_or("no program folder")?.to_path_buf();
                    ["plugin-launcher.exe", "WinRust.exe"].iter().map(|n| dir.join(n)).find(|p| p.exists()).ok_or(
                        "--setup needs WinRust's plugin-launcher.exe next to rs-vhd.exe (or --winrust <path>); it goes into the image",
                    )?
                }
            };
        if !winrust.is_file() {
            return Err(format!("{} not found", winrust.display()));
        }
        let session = opt(args, "--session").map(str::to_owned);
        if let Some(x) = &session {
            if x.contains('"') {
                return Err("--session: no quotes inside".into());
            }
            let words: Vec<String> = std::iter::once("auto".to_string()).chain(x.split_whitespace().map(str::to_owned)).collect();
            winrust_game::session::display_for(&words, None).map_err(|e| format!("--session: {e}"))?;
        }
        Ok(Some(Setup { tier: tier.to_owned(), search: args.iter().any(|a| a == "--search"), winrust, session }))
    }
    /// Windows' first start runs SetupComplete.cmd, which registers the first-sign-in task; an image that already has
    /// a SetupComplete.cmd keeps it, with the line added at the end.
    fn setup(letter: char, s: &Setup) -> Result<(), String> {
        let dest = format!(r"{letter}:\WinRustGame");
        fs::write(format!(r"{dest}\first-logon.xml"), utf16_file(&first_logon_task(&s.tier, s.search))).map_err(|e| e.to_string())?;
        let scripts = format!(r"{letter}:\Windows\Setup\Scripts");
        fs::create_dir_all(&scripts).map_err(|e| format!("{scripts}: {e}"))?;
        let mut f = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(format!(r"{scripts}\SetupComplete.cmd"))
            .map_err(|e| format!("SetupComplete.cmd: {e}"))?;
        f.write_all(setup_complete().as_bytes()).map_err(|e| e.to_string())?;
        if let Some(x) = &s.session {
            fs::write(format!(r"{dest}\session.txt"), x).map_err(|e| format!("session.txt: {e}"))?;
        }
        println!("first sign-in installs the environment (task {FIRST_LOGON_TASK}, rs-env firstlogon {})", s.tier);
        Ok(())
    }

    /// Size and SHA-256 (Windows' own BCrypt) of a file.
    /// Size and SHA-256 of a file of any size (an install.wim is several GB), read 1 MB at a time.
    fn tool(path: &Path, name: &str) -> Result<Tool, String> {
        use std::io::Read;
        use windows_sys::Win32::Security::Cryptography::*;
        let mut f = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (mut h, mut out, mut buf, mut size) = (std::ptr::null_mut(), [0u8; 32], vec![0u8; 1 << 20], 0u64);
        let fail = |st: i32| format!("SHA-256 of {name} failed (0x{st:08x})");
        let st = unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut h, std::ptr::null_mut(), 0, std::ptr::null(), 0, 0) };
        if st != 0 {
            return Err(fail(st));
        }
        let res = (|| loop {
            let n = f.read(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
            if n == 0 {
                let st = unsafe { BCryptFinishHash(h, out.as_mut_ptr(), 32, 0) };
                return if st == 0 { Ok(()) } else { Err(fail(st)) };
            }
            size += n as u64;
            let st = unsafe { BCryptHashData(h, buf.as_ptr(), n as u32, 0) };
            if st != 0 {
                return Err(fail(st));
            }
        })();
        unsafe { BCryptDestroyHash(h) };
        res?;
        Ok(Tool { name: name.into(), size, sha256: out.iter().map(|b| format!("{b:02x}")).collect() })
    }

    fn tools(
        letter: char,
        wim: &str,
        index: &str,
        trimmed: bool,
        set: Option<&Setup>,
        groups: &[String],
        keep: &[String],
    ) -> Result<(), String> {
        let here = std::env::current_exe().map_err(|e| e.to_string())?;
        let here = here.parent().ok_or("no program folder")?;
        let dest = format!(r"{letter}:\WinRustGame");
        fs::create_dir_all(&dest).map_err(|e| format!("{dest}: {e}"))?;
        let mut copied = vec![];
        for e in fs::read_dir(here).map_err(|e| e.to_string())?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if is_tool(&name) {
                let to = PathBuf::from(format!(r"{dest}\{name}"));
                fs::copy(e.path(), &to).map_err(|e| format!("{name}: {e}"))?;
                copied.push(tool(&to, &name)?);
            }
        }
        if let Some(s) = set {
            let to = PathBuf::from(format!(r"{dest}\plugin-launcher.exe"));
            fs::copy(&s.winrust, &to).map_err(|e| format!("{}: {e}", s.winrust.display()))?;
            copied.push(tool(&to, "plugin-launcher.exe")?);
        }
        copied.sort_by(|a, b| a.name.cmp(&b.name));
        let wim_name = Path::new(wim).file_name().map_or(wim.into(), |f| f.to_string_lossy());
        // the official image itself, so a second build can show it started from the same file
        let source = tool(Path::new(wim), "source")?;
        let mut m = build_manifest(
            (env!("CARGO_PKG_VERSION"), env!("WINRUST_COMMIT"), env!("WINRUST_RUSTC")),
            &wim_name,
            index,
            Some(&source),
            trimmed,
            set.map(|s| s.tier.as_str()),
            &copied,
        );
        if !groups.is_empty() {
            m += &format!("groups {}\n", groups.join(","));
        }
        for k in keep {
            m += &format!("back {k}\n");
        }
        fs::write(format!(r"{dest}\build.txt"), m).map_err(|e| e.to_string())?;
        println!("copied {} program(s) into the image's \\WinRustGame", copied.len());
        Ok(())
    }

    /// v2.0: the made VHDX, attached read-only, against its build.txt: every program there with the same size and
    /// SHA-256, the trim list when it was trimmed, the first-logon task and its SetupComplete line when it has --setup.
    /// alpha.77: a WIM from rs-vhd capture has <wim>.sha256 next to it: a damaged copy stops here, before anything changes
    fn check_sidecar(wim: &str) -> Result<(), String> {
        let side = format!("{wim}.sha256");
        if let Ok(t) = fs::read_to_string(&side) {
            let want = sidecar_sha(&t).ok_or(format!("{side} has no SHA-256 in it"))?;
            let w = tool(Path::new(wim), "the WIM")?;
            if w.sha256 != want {
                return Err(format!(
                    "{wim} does not match {side} (sha256 {}, expected {want}): the copy is damaged, copy it again",
                    w.sha256
                ));
            }
            println!("{wim}: matches {side}");
        }
        Ok(())
    }

    /// The file system of a drive (`FAT32`, `NTFS`, ...), from Windows.
    fn volume_fs(drive: &str) -> Option<String> {
        let root: Vec<u16> = format!("{drive}\\").encode_utf16().chain([0]).collect();
        let mut name = [0u16; 32];
        let ok = unsafe {
            GetVolumeInformationW(
                root.as_ptr(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                name.as_mut_ptr(),
                name.len() as u32,
            )
        };
        (ok != 0).then(|| String::from_utf16_lossy(&name[..name.iter().position(|&c| c == 0).unwrap_or(0)]))
    }

    /// Every file under `dir`, as (path under `dir`, full path, size).
    fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, PathBuf, u64)>) -> Result<(), String> {
        for e in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let r = if rel.is_empty() { name.clone() } else { format!(r"{rel}\{name}") };
            let md = e.metadata().map_err(|e| format!("{r}: {e}"))?;
            if md.is_dir() {
                walk(&e.path(), &r, out)?;
            } else {
                out.push((r, e.path(), md.len()));
            }
        }
        Ok(())
    }

    /// alpha.272 v2.0: a Windows installer USB stick that installs the image `capture` made, for another PC: the files of
    /// Microsoft's own install media (an ISO opened in Explorer) and the captured WIM in place of its install image, split
    /// into .swm parts when FAT32 cannot hold it (Windows Setup reads those). The stick must already be FAT32 and empty:
    /// rs-vhd never formats or deletes anything on it.
    fn usb(args: &[String], yes: bool) -> Result<i32, String> {
        let wim = opt(args, "--wim").ok_or("--wim <file.wim> is needed (the image rs-vhd capture made)")?;
        let media = opt(args, "--media")
            .ok_or("--media <folder> is needed: your Windows 11 ISO opened in Explorer (its drive, like F:\\) or a copy of its files")?;
        let on =
            opt(args, "--on").ok_or("--on <E:> is needed: the USB stick, formatted FAT32 and empty")?.trim_end_matches('\\').to_uppercase();
        if !(on.len() == 2 && on.ends_with(':') && on.as_bytes()[0].is_ascii_uppercase()) {
            return Err(format!("--on {on}: give a drive like E:"));
        }
        let part_mb = match opt(args, "--part-mb") {
            Some(v) => v.parse::<u64>().ok().filter(|n| (1..=4000).contains(n)).ok_or("--part-mb takes 1 to 4000")?,
            None => 3800,
        };
        let media = Path::new(media);
        for f in [r"sources\boot.wim", r"efi\boot\bootx64.efi", "setup.exe"] {
            if !media.join(f).is_file() {
                return Err(format!("{} has no {f}: not Windows install media", media.display()));
            }
        }
        if !Path::new(wim).is_file() {
            return Err(format!("{wim} not found"));
        }
        check_sidecar(wim)?;
        let fsname = volume_fs(&on).ok_or(format!("{on}: no such drive"))?;
        if fsname != "FAT32" {
            return Err(format!(
                "{on} is {fsname}: a stick formatted FAT32 is needed (UEFI starts from FAT32); rs-vhd never formats a drive, nothing changed"
            ));
        }
        let root = PathBuf::from(format!("{on}\\"));
        let busy: Vec<String> = fs::read_dir(&root)
            .map_err(|e| format!("{on}: {e}"))?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| !n.eq_ignore_ascii_case("System Volume Information"))
            .collect();
        if !busy.is_empty() {
            return Err(format!("{on} is not empty ({}): give an empty stick; nothing changed", busy.join(", ")));
        }
        let mut files = vec![];
        walk(media, "", &mut files)?;
        files.retain(|f| !usb_skip(&f.0));
        let w = fs::metadata(wim).map_err(|e| format!("{wim}: {e}"))?.len();
        let need = files.iter().map(|f| f.2).sum::<u64>() + w;
        let free = free_bytes(&on).unwrap_or(0);
        if need > free {
            return Err(format!("{on} has {} MB free, {} MB needed; nothing changed", free >> 20, need >> 20));
        }
        let split = usb_split(w, part_mb);
        println!(
            "plan: copy {} files of the install media ({} MB) from {} to {on}, then {}",
            files.len(),
            (need - w) >> 20,
            media.display(),
            if split {
                format!("DISM splits {wim} ({} MB) into {on}\\sources\\install*.swm, {part_mb} MB each", w >> 20)
            } else {
                format!("{wim} ({} MB) as {on}\\sources\\install.wim", w >> 20)
            }
        );
        println!("the stick then starts Windows Setup, which installs the captured image (index 1)");
        if !yes {
            println!("nothing changed; repeat with --yes");
            return Ok(2);
        }
        if split {
            admin()?;
        }
        for (rel, path, _) in &files {
            let to = root.join(rel);
            if let Some(d) = to.parent() {
                fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
            }
            fs::copy(path, &to).map_err(|e| format!("{rel}: {e}"))?;
        }
        let sources = root.join("sources");
        fs::create_dir_all(&sources).map_err(|e| format!("{}: {e}", sources.display()))?;
        if split {
            run(
                "dism.exe",
                &[
                    "/English",
                    "/Split-Image",
                    &format!("/ImageFile:{wim}"),
                    &format!(r"/SWMFile:{on}\sources\install.swm"),
                    &format!("/FileSize:{part_mb}"),
                ],
            )?;
        } else {
            fs::copy(wim, sources.join("install.wim")).map_err(|e| format!("install.wim: {e}"))?;
        }
        println!("done: {on} installs the captured image; start the other PC from it (its boot menu, often F12 or F8)");
        Ok(0)
    }

    /// The checks of `verify` on one Windows: `root` is the attached VHDX's drive (`Z:`) or, with `--here`, this
    /// running Windows' own drive.
    fn verify_root(root: &str, wim: &Option<Tool>) -> Result<(usize, Vec<String>), String> {
        let dir = format!(r"{root}\WinRustGame");
        let m =
            fs::read_to_string(format!(r"{dir}\build.txt")).map_err(|_| "no WinRustGame\\build.txt in the image (made without --tools)")?;
        let (trim, setup, promised) = parse_manifest(&m);
        let found: Vec<(String, Option<Tool>)> = promised
            .iter()
            .map(|p| {
                let f = PathBuf::from(format!(r"{dir}\{}", p.name));
                (p.name.clone(), f.is_file().then(|| tool(&f, &p.name)).transpose().ok().flatten())
            })
            .collect();
        let mut bad = verify_tools(&promised, &found);
        match (&wim, manifest_source(&m)) {
            (Some(w), Some(s)) if w.size != s.size || w.sha256 != s.sha256 => bad.push(format!(
                "made from another image: build.txt has {} bytes sha256 {}, --wim is {} bytes sha256 {}",
                s.size, s.sha256, w.size, w.sha256
            )),
            (Some(_), None) => bad.push("build.txt has no source SHA-256 (made before 2.0.0-alpha.12)".into()),
            _ => {}
        }
        if trim && !Path::new(&format!(r"{root}\WinRustGame-trim.txt")).exists() {
            bad.push("build.txt says trimmed but WinRustGame-trim.txt is missing".into());
        }
        if setup.is_some() {
            if !Path::new(&format!(r"{dir}\first-logon.xml")).exists() {
                bad.push("first-logon.xml missing".into());
            }
            let sc = fs::read_to_string(format!(r"{root}\Windows\Setup\Scripts\SetupComplete.cmd")).unwrap_or_default();
            if !sc.contains(&setup_complete()) {
                bad.push("SetupComplete.cmd does not register the first-logon task".into());
            }
        }
        println!("{}", m.trim_end());
        let off = fs::read_to_string(format!(r"{root}\Windows\WinRust\groups.txt")).unwrap_or_default();
        if let Some(g) = groups_report(&m, &off) {
            println!("{g}");
        }
        // alpha.72: where to rebuild from to check the programs byte for byte (docs/reproducible.md)
        if let Some(c) = manifest_commit(&m) {
            let with = manifest_compiler(&m).map(|r| format!(" with {r}")).unwrap_or_default();
            println!(
                "programs built from commit {c}{with}: rebuilding it with that Rust and CARGO_HOME=C:\\wr-cargo should give the same SHA-256"
            );
        }
        Ok((promised.len(), bad))
    }

    fn verify(args: &[String]) -> Result<i32, String> {
        // --wim <install.wim>: also check that the VHDX was made from this very image (same size and SHA-256)
        let wim = match opt(args, "--wim") {
            Some(w) => Some(tool(Path::new(w), "source")?),
            None => None,
        };
        // alpha.271 --here: this running Windows, e.g. one installed from a WIM that rs-vhd capture made (the test VM's
        // redeploy check found that verify could only check a VHDX that rs-vhd itself had made on this PC)
        if args.iter().any(|a| a == "--here") {
            let root = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
            let (n, bad) = verify_root(&root, &wim)?;
            return Ok(verify_report(n, &bad));
        }
        let Some(file) = recorded()?.into_iter().find_map(|r| if let Rec::File(f) = r { Some(f) } else { None }) else {
            return Err("rs-vhd has made no VHDX to verify".into());
        };
        admin()?;
        let letter = free_letter().ok_or("no free drive letter")?;
        diskpart(&diskpart_attach_ro(&file, letter))?;
        let res = verify_root(&format!("{letter}:"), &wim);
        diskpart(&diskpart_detach(&file))?;
        let (n, bad) = res?;
        Ok(verify_report(n, &bad))
    }

    fn verify_report(n: usize, bad: &[String]) -> i32 {
        if bad.is_empty() {
            println!("verified: {n} program(s) match build.txt{}", if n == 0 { " (it lists none)" } else { "" });
            0
        } else {
            bad.iter().for_each(|b| println!("problem: {b}"));
            1
        }
    }

    /// v2.0: the VHDX's Windows, trimmed and with the programs, as a WIM that `create --wim` deploys on any machine.
    fn capture(args: &[String], yes: bool) -> Result<i32, String> {
        let out = opt(args, "--out").ok_or("--out <file.wim> is needed")?;
        if Path::new(out).exists() {
            return Err(format!("{out} already exists; nothing changed"));
        }
        let Some(file) = recorded()?.into_iter().find_map(|r| if let Rec::File(f) = r { Some(f) } else { None }) else {
            return Err("rs-vhd has made no VHDX to capture (rs-vhd create first)".into());
        };
        println!("plan: attach {file}, check nobody has signed in to it yet, DISM captures it into {out}, detach");
        println!("deploy it later, on any PC: rs-vhd create --wim {out} --index 1 --on <D:> --yes");
        if !yes {
            println!("nothing changed; repeat with --yes (as administrator)");
            return Ok(2);
        }
        admin()?;
        // alpha.270 --fast: DISM's fast compression and no /Verify pass (a bigger WIM, made in a fraction of the time)
        let fast = args.iter().any(|a| a == "--fast");
        let letter = free_letter().ok_or("no free drive letter")?;
        diskpart(&diskpart_attach(&file, letter))?;
        let res = (|| {
            let users: Vec<String> = fs::read_dir(format!(r"{letter}:\Users"))
                .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
                .unwrap_or_default();
            let signed = profiles(&users);
            if !signed.is_empty() {
                return Err(format!(
                    "this Windows has been started and signed in to ({}); only a never-started image can be captured for other machines",
                    signed.join(", ")
                ));
            }
            let mut dism = vec![
                "/English".to_string(),
                "/Capture-Image".to_string(),
                format!("/ImageFile:{out}"),
                format!(r"/CaptureDir:{letter}:\"),
                "/Name:WinRust Game".to_string(),
                // alpha.269: Microsoft's "Deploy a custom image" (learn.microsoft.com): Windows Setup needs both a name
                // and a description, and an image without them does not install correctly
                "/Description:WinRust Game minimal image (rs-vhd capture)".to_string(),
                if fast { "/Compress:fast" } else { "/Compress:max" }.to_string(),
                // alpha.77: DISM's own checks (learn.microsoft.com, DISM image management options): /Verify checks
                // for errors while capturing, /CheckIntegrity adds the table DISM uses to find a damaged .wim later
                "/CheckIntegrity".to_string(),
            ];
            if !fast {
                dism.push("/Verify".to_string());
            }
            run("dism.exe", &dism.iter().map(String::as_str).collect::<Vec<_>>())
        })();
        diskpart(&diskpart_detach(&file))?;
        res?;
        // alpha.77: its SHA-256 next to it, so create --wim can check a copy on another PC before deploying it
        let w = tool(Path::new(out), "the WIM")?;
        let name = Path::new(out).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        fs::write(format!("{out}.sha256"), sidecar_line(&w.sha256, &name)).map_err(|e| format!("{out}.sha256: {e}"))?;
        println!("captured: {out} ({} bytes, sha256 {}); copy {name}.sha256 along with it", w.size, w.sha256);
        Ok(0)
    }

    fn create(args: &[String], yes: bool) -> Result<i32, String> {
        if !recorded()?.is_empty() {
            return Err("rs-vhd already made a VHDX; run rs-vhd remove --yes first".into());
        }
        let text_menu = args.iter().any(|a| a == "--text-menu");
        let menu = match opt(args, "--menu") {
            Some(v) => Some(v.parse::<u32>().ok().filter(|s| *s <= 999).ok_or("--menu takes the boot menu's wait in seconds (0 to 999)")?),
            None => None,
        };
        // --like <build.txt>: the same build again (another PC, or after remove), from the same official image
        let mut all = args.to_vec();
        let like = match opt(args, "--like") {
            Some(p) => {
                let t = fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?;
                let (add, notes) = like_args(&t, args, (env!("WINRUST_COMMIT"), env!("WINRUST_RUSTC")));
                println!("as in {p}: {}", if add.is_empty() { "(nothing to add)".into() } else { add.join(" ") });
                notes.iter().for_each(|n| println!("note: {n}"));
                all.extend(add);
                Some(t)
            }
            None => None,
        };
        // alpha.160 --minimal: start from the least ("from NT, add what is needed"): --trim and every service group;
        // add back what turns out to be needed with `group vhd on <group or service>` (rs-bench asked names it)
        if all.iter().any(|a| a == "--minimal") {
            if !all.iter().any(|a| a == "--trim") {
                all.push("--trim".into());
            }
            if opt(&all, "--groups").is_none() {
                all.extend(["--groups".to_string(), "all".to_string()]);
            }
            println!("--minimal: --trim and --groups all; add back later with rs-vhd group vhd on <group or service> --yes");
        }
        let args = &all[..];
        let vol = volume(args)?;
        let wim = opt(args, "--wim").ok_or("--wim <install.wim or install.esd> is needed (from your own Windows 11 ISO)")?;
        if !Path::new(wim).is_file() {
            return Err(format!("{wim} not found"));
        }
        check_sidecar(wim)?;
        if let Some(s) = like.as_deref().and_then(manifest_source) {
            let w = tool(Path::new(wim), "source")?;
            if (w.size, &w.sha256) != (s.size, &s.sha256) {
                return Err(format!("{wim} is not the image that build was made from (sha256 {}, build.txt has {})", w.sha256, s.sha256));
            }
            println!("{wim}: same image as that build (sha256 {})", w.sha256);
        }
        let Some(index) = opt(args, "--index") else {
            println!("editions in {wim} (pick one with --index):");
            run("dism.exe", &["/English", "/Get-WimInfo", &format!("/WimFile:{wim}")])?;
            return Ok(2);
        };
        let size: u64 = opt(args, "--size").unwrap_or("128").parse().map_err(|_| "--size takes whole GB")?;
        let name = opt(args, "--name").unwrap_or("WinRust Game");
        let file = format!(r"{vol}\WinRustGame\game.vhdx");
        let dev = vhd_device(&file).ok_or("bad path")?;
        let bad = check(&vol, size);
        println!("plan:");
        println!("  1. fixed {size} GB VHDX {file}");
        println!("  2. DISM writes image {index} of {wim} into it");
        let trimming = args.iter().any(|a| a == "--trim");
        let set = setup_opts(args)?;
        let drv = drivers_opt(args)?;
        let with_tools = set.is_some() || args.iter().any(|a| a == "--tools");
        let groups = opt(args, "--groups").map_or(Ok(vec![]), groups_opt)?;
        // alpha.182 --keep a,b: services of those groups left on (what an earlier build put back; --like fills it in)
        let keep: Vec<String> =
            opt(args, "--keep").map(|v| v.split(',').map(|x| x.trim().to_owned()).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
        if !keep.is_empty() && groups.is_empty() {
            return Err("--keep goes with --groups (or --minimal): it names services of those groups to leave on".into());
        }
        if trimming {
            let names: Vec<&str> = TRIM_APPS.iter().map(|(_, n)| *n).collect();
            println!(
                "  2b. remove preinstalled apps from the image (Store, Xbox, Game Bar, Photos, Paint, Notepad stay): {}",
                names.join(", ")
            );
            let off: Vec<&str> = TRIM_FEATURES.iter().chain(&TRIM_CAPS).map(|(n, _)| *n).collect();
            println!("  2c. turn off old optional features and remove deprecated ones (each can be put back): {}", off.join(", "));
        }
        if with_tools {
            println!("  2d. copy the rs-*.exe programs next to rs-vhd into the image's \\WinRustGame folder and write build.txt there");
        }
        if let Some(s) = &set {
            println!(
                "  2e. also WinRust's {} as plugin-launcher.exe, and at the first sign-in of an administrator: rs-env firstlogon {}{} (once, as that user, elevated)",
                s.winrust.display(),
                s.tier,
                if s.search { " --search" } else { "" }
            );
            if let Some(x) = &s.session {
                println!("      with the measuring rs-session auto {x} (session.txt)");
            }
        }
        match drv.as_deref() {
            Some("host") => {
                println!("  2f. this PC's third-party drivers (graphics, network, chipset…) exported with DISM and added to the image")
            }
            Some(d) => println!("  2f. the drivers in {d} added to the image (DISM /Add-Driver /Recurse)"),
            None => {}
        }
        if !groups.is_empty() {
            println!(
                "  2g. turn off these service groups before the image first starts (rs-vhd group vhd on <group> --yes puts one back):"
            );
            for g in winrust_game::inventory::GROUPS.iter().filter(|g| groups.iter().any(|n| n == g.name)) {
                println!("      {}: {}; what stops working: {}", g.name, g.why, g.cost);
            }
            if !keep.is_empty() {
                println!("  2h. then put these back on, as an earlier build had them: {}", keep.join(", "));
            }
        }
        println!("  3. boot menu entry \"{name}\" copied from the current one, device {dev}, added last (default unchanged)");
        println!("undo: rs-vhd remove --yes");
        if !bad.is_empty() {
            return Err(bad.join("; "));
        }
        if Path::new(&file).exists() {
            return Err(format!("{file} already exists; nothing changed"));
        }
        if !yes {
            println!("nothing changed; repeat with --yes (as administrator)");
            return Ok(2);
        }
        admin()?;
        let letter = free_letter().ok_or("no free drive letter")?;
        fs::create_dir_all(format!(r"{vol}\WinRustGame")).map_err(|e| e.to_string())?;
        // written down before each step, so a step that fails halfway is still taken away by remove
        record(&Rec::File(file.clone()))?;
        diskpart(&diskpart_create(&file, size, letter))?;
        let applied = run(
            "dism.exe",
            &["/English", "/Apply-Image", &format!("/ImageFile:{wim}"), &format!("/Index:{index}"), &format!("/ApplyDir:{letter}:\\")],
        );
        let mut counts = None;
        let trimmed = applied
            .and_then(|_| if trimming { trim(letter) } else { Ok(()) })
            .map(|_| {
                // alpha.188: the services by start type before the groups, to say what the minimal start left
                if !groups.is_empty() {
                    counts = start_counts(&format!("{letter}:")).ok();
                }
            })
            .and_then(|_| {
                groups
                    .iter()
                    .try_for_each(|g| group(&format!("{letter}:"), "off", g, true).map(|(l, _)| l.iter().for_each(|l| println!("{l}"))))
            })
            .and_then(|_| {
                keep.iter().try_for_each(|k| match group(&format!("{letter}:"), "on", k, true) {
                    Ok((l, _)) => {
                        l.iter().for_each(|l| println!("{l}"));
                        Ok(())
                    }
                    // not in these groups, or not in this image: nothing to put back
                    Err(e) if e.contains("nothing turned off") => {
                        println!("  --keep {k}: {e}");
                        Ok(())
                    }
                    Err(e) => Err(e),
                })
            })
            .and_then(|_| if with_tools { tools(letter, wim, index, trimming, set.as_ref(), &groups, &keep) } else { Ok(()) })
            .map(|_| {
                if let (Some((a0, d0, o0)), Ok((a1, d1, o1))) = (counts, start_counts(&format!("{letter}:"))) {
                    let line = format!("services automatic {a0} -> {a1}, on demand {d0} -> {d1}, off {o0} -> {o1}");
                    println!("  {line} (the image's own services, before and after the groups)");
                    let build = format!(r"{letter}:\WinRustGame\build.txt");
                    if let Ok(mut f) = fs::OpenOptions::new().append(true).open(&build) {
                        let _ = writeln!(f, "{line}");
                    }
                }
            })
            .and_then(|_| set.as_ref().map_or(Ok(()), |s| setup(letter, s)))
            .and_then(|_| drv.as_deref().map_or(Ok(()), |d| drivers(letter, d)));
        diskpart(&diskpart_detach(&file))?;
        trimmed?;
        let out = bcdedit(&["/copy", "{current}", "/d", name])?;
        let g = guid(&out).ok_or_else(|| format!("no entry id in bcdedit's answer: {}", out.trim()))?;
        record(&Rec::Boot(g.clone()))?;
        bcdedit(&["/set", &g, "device", &dev])?;
        bcdedit(&["/set", &g, "osdevice", &dev])?;
        bcdedit(&["/displayorder", &g, "/addlast"])?;
        // 12-30 --menu <s>: with two systems the boot menu waits at every start (Windows' default 30 s, seen in the VM
        // as 30 s more on each start); the old wait is recorded first, so remove puts it back
        // 12-31 --text-menu: the boot manager's text menu (bootmenupolicy Legacy) on this Windows' entry and the new one;
        // with Windows' graphical menu every start waited about 31 s in the test VM. The old policy is recorded first.
        if text_menu {
            let cur = bcdedit(&["/enum", "{current}", "/v"])?;
            let (id, old) = entry_policy(&cur).ok_or("no id for this Windows' boot entry in bcdedit's answer")?;
            record(&Rec::Policy(id.clone(), old.clone().unwrap_or_else(|| "-".into())))?;
            bcdedit(&["/set", &id, "bootmenupolicy", "legacy"])?;
            bcdedit(&["/set", &g, "bootmenupolicy", "legacy"])?;
            println!("boot menu: text menu (was {}); rs-vhd remove puts it back", old.as_deref().unwrap_or("not set"));
        }
        if let Some(s) = menu {
            let old = bcdedit(&["/enum", "{bootmgr}"]).ok().as_deref().and_then(bootmgr_timeout).unwrap_or(30);
            record(&Rec::Timeout(old))?;
            bcdedit(&["/timeout", &s.to_string()])?;
            println!("boot menu wait: {old} s -> {s} s (rs-vhd remove puts {old} s back)");
        }
        println!("done. Restart and pick \"{name}\" in the boot menu; its first start sets up Windows. Undo: rs-vhd remove --yes");
        Ok(0)
    }

    /// v2.0: the next restart only goes into the VHDX (Windows' one-time boot sequence); the restart after that comes back
    /// to the usual default. Nothing else in the boot configuration changes. `--restart` restarts right away.
    fn next(args: &[String], yes: bool) -> Result<i32, String> {
        let Some(g) = recorded()?.into_iter().find_map(|r| if let Rec::Boot(g) = r { Some(g) } else { None }) else {
            println!("rs-vhd has made no boot entry; nothing to start");
            return Ok(1);
        };
        if !yes {
            println!("would make only the next restart go into {g} (bcdedit /bootsequence); repeat with --yes (as administrator)");
            return Ok(2);
        }
        admin()?;
        bcdedit(&["/bootsequence", &g])?;
        println!("the next restart goes into the WinRust game system once; restarting from there comes back here");
        if args.iter().any(|a| a == "--restart") {
            Command::new("shutdown.exe").args(["/r", "/t", "0"]).status().map_err(|e| format!("shutdown: {e}"))?;
        }
        Ok(0)
    }

    fn remove(yes: bool) -> Result<i32, String> {
        let made = recorded()?;
        if made.is_empty() {
            println!("rs-vhd has made nothing; nothing to remove");
            return Ok(0);
        }
        println!("remove ({} item(s)):", made.len());
        made.iter().rev().for_each(|r| println!("  {}", r.line()));
        if !yes {
            println!("nothing changed; repeat with --yes (as administrator)");
            return Ok(2);
        }
        admin()?;
        let mut failed = vec![];
        for r in made.iter().rev() {
            let res = match r {
                // gone already (deleted by hand) counts as removed
                Rec::Boot(g) if bcdedit(&["/enum", g]).is_err() => Ok(()),
                Rec::Boot(g) => {
                    // a one-time start set by `next` and not used yet goes with the entry
                    if bcdedit(&["/enum", "{bootmgr}"])
                        .is_ok_and(|o| o.to_lowercase().lines().any(|l| l.starts_with("bootsequence") && l.contains(&g.to_lowercase())))
                    {
                        bcdedit(&["/deletevalue", "{bootmgr}", "bootsequence"])?;
                    }
                    bcdedit(&["/delete", g]).map(drop)
                }
                Rec::Timeout(t) => bcdedit(&["/timeout", &t.to_string()]).map(drop),
                Rec::Policy(g, p) if p == "-" => bcdedit(&["/deletevalue", g, "bootmenupolicy"]).map(drop),
                Rec::Policy(g, p) => bcdedit(&["/set", g, "bootmenupolicy", p]).map(drop),
                Rec::File(f) if !Path::new(f).exists() => Ok(()),
                Rec::File(f) => {
                    // 12-30: the recovery environment that Windows in the VHDX registered for itself (found in the test VM)
                    if let Ok(all) = bcdedit(&["/enum", "all", "/v"]) {
                        for id in entries_on_vhdx(&all, f) {
                            if let Err(e) = bcdedit(&["/delete", &id]) {
                                println!("warning: {e}");
                            }
                        }
                    }
                    let _ = diskpart(&diskpart_detach(f)); // fails when it is not attached; that is fine
                    let r = fs::remove_file(f).map_err(|e| format!("{f}: {e}"));
                    if let Some(d) = Path::new(f).parent() {
                        let _ = fs::remove_dir(d); // only when empty
                    }
                    r
                }
            };
            if let Err(e) = res {
                failed.push(e);
            }
        }
        if !failed.is_empty() {
            return Err(format!("{}; the record is kept, run remove again", failed.join("; ")));
        }
        fs::remove_file(state()).map_err(|e| e.to_string())?;
        println!("removed: the boot entry and the VHDX are gone; the current Windows was never changed");
        Ok(0)
    }

    fn run_cmd(args: &[String]) -> Result<i32, String> {
        let yes = args.iter().any(|a| a == "--yes");
        match args.first().map(String::as_str) {
            Some("--version") => {
                println!("rs-vhd {}", winrust_game::BUILD)
            }
            Some("check") => {
                let size: u64 = opt(args, "--size").unwrap_or("128").parse().map_err(|_| "--size takes whole GB")?;
                let bad = check(&volume(args)?, size);
                bad.iter().for_each(|b| println!("problem: {b}"));
                return Ok(if bad.is_empty() { 0 } else { 1 });
            }
            Some("status") => {
                let made = recorded()?;
                if made.is_empty() {
                    println!("rs-vhd has made nothing");
                } else {
                    println!("made by rs-vhd (undo: rs-vhd remove --yes):");
                    made.iter().for_each(|r| println!("  {}", r.line()));
                    // reading {bootmgr} needs an administrator; without one this line is left out
                    if let Ok(o) = Command::new("bcdedit.exe").args(["/enum", "{bootmgr}"]).output() {
                        let o = String::from_utf8_lossy(&o.stdout).to_lowercase();
                        if made.iter().any(|r| matches!(r, Rec::Boot(g) if o.lines().any(|l| l.starts_with("bootsequence") && l.contains(&g.to_lowercase())))) {
                            println!("  the next restart goes into it once (rs-vhd next)");
                        }
                    }
                }
            }
            Some("create") => return create(args, yes),
            Some("tune-image") => {
                let dir =
                    args.get(1).filter(|d| !d.starts_with("--")).ok_or("tune-image needs the image folder (a mounted image, like V:)")?;
                let dir = dir.trim_end_matches('\\');
                if !Path::new(&format!(r"{dir}\Windows\System32\config\SYSTEM")).is_file() {
                    return Err(format!(r"{dir}\Windows\System32\config\SYSTEM not found: not a Windows image"));
                }
                let tier = Tier::parse(opt(args, "--tier").unwrap_or("recommended")).ok_or("--tier is safe, recommended or aggressive")?;
                if !yes {
                    println!(
                        "would write rs-tune {} service start modes and policies into the image at {dir}; repeat with --yes (as administrator)",
                        tier.name()
                    );
                    return Ok(2);
                }
                admin()?;
                let done = tune_image(dir, tier)?;
                done.iter().for_each(|t| println!("  {t}"));
                println!("{} change(s) written into the image", done.len());
            }
            // M3 (alpha.111): one group of services at a time, off in an offline image or back on
            Some("group") => {
                let at =
                    args.get(1).filter(|d| !d.starts_with("--")).ok_or("group needs the image folder (a mounted image, like V:) or vhd")?;
                // alpha.117: `vhd` is the VHDX rs-vhd made, attached for this one command (read-only unless --yes changes it)
                if at.eq_ignore_ascii_case("vhd") {
                    let Some(file) = recorded()?.into_iter().find_map(|r| if let Rec::File(f) = r { Some(f) } else { None }) else {
                        return Err("rs-vhd has made no VHDX (rs-vhd create first)".into());
                    };
                    admin()?;
                    let change = yes && matches!(args.get(2).map(String::as_str), Some("off" | "on"));
                    let letter = free_letter().ok_or("no free drive letter")?;
                    diskpart(&if change { diskpart_attach(&file, letter) } else { diskpart_attach_ro(&file, letter) })?;
                    println!("{file} attached as {letter}:{}", if change { "" } else { " (read-only)" });
                    let res = group_cmd(&format!("{letter}:"), args, yes);
                    diskpart(&diskpart_detach(&file))?;
                    return res;
                }
                return group_cmd(at.trim_end_matches('\\'), args, yes);
            }
            // alpha.185: from this Windows, the services the other one (the VHDX, or an image folder) asked for while they
            // were off, read from its own System log; the add-back command it prints is to be run right here
            Some("asked") => {
                let at = args.get(1).filter(|d| !d.starts_with("--")).ok_or("asked needs vhd or an image folder")?;
                if at.eq_ignore_ascii_case("vhd") {
                    let Some(file) = recorded()?.into_iter().find_map(|r| if let Rec::File(f) = r { Some(f) } else { None }) else {
                        return Err("rs-vhd has made no VHDX (rs-vhd create first)".into());
                    };
                    admin()?;
                    let letter = free_letter().ok_or("no free drive letter")?;
                    diskpart(&diskpart_attach_ro(&file, letter))?;
                    println!("{file} attached as {letter}: (read-only)");
                    let res = asked_offline(&format!("{letter}:"));
                    diskpart(&diskpart_detach(&file))?;
                    return res;
                }
                return asked_offline(at.trim_end_matches('\\'));
            }
            // M1 (alpha.109): packages, features, capabilities, apps, services and drivers with their dependencies
            // alpha.257 (ROADMAP 3): optional features and the ones they sit under, from the servicing manifests of this
            // Windows or a mounted image (read-only, no administrator needed)
            Some("features") => {
                let root = args
                    .get(1)
                    .filter(|d| !d.starts_with("--"))
                    .map_or_else(|| std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()), |d| d.trim_end_matches('\\').to_owned());
                let dir = format!(r"{root}\Windows\servicing\Packages");
                let mut mums = vec![];
                for e in std::fs::read_dir(&dir).map_err(|e| format!("{dir}: {e}"))?.flatten() {
                    if e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("mum")) {
                        let b = std::fs::read(e.path()).unwrap_or_default();
                        mums.push(String::from_utf8_lossy(&b).into_owned());
                    }
                }
                let g = winrust_game::vhd::feature_parents(&mums);
                let pk = winrust_game::vhd::packages(&mums);
                let under = g.values().filter(|p| !p.is_empty()).count();
                println!("{} optional features in {} manifests under {dir}; {under} sit under another feature", g.len(), mums.len());
                println!(
                    "{} packages; {} sit under another package",
                    pk.parents.len(),
                    pk.parents.values().filter(|p| !p.is_empty()).count()
                );
                let pick = args.iter().position(|a| a == "--feature").and_then(|i| args.get(i + 1));
                // alpha.260 --services: also the services each feature's files run (needs an administrator)
                let svc = if args.iter().any(|a| a == "--services") {
                    let dir = args.get(1).filter(|d| !d.starts_with("--")).map(String::as_str);
                    let (keys, svcs, files) = services_by_deployment(&root, dir)?;
                    println!("services: {} services, {} deployments, {} with files", svcs.len(), keys.len(), files.len());
                    Some((keys, svcs, files))
                } else {
                    None
                };
                let names: Vec<String> = match pick {
                    Some(f) => vec![f.clone()],
                    None if args.iter().any(|a| a == "--all") => g.keys().cloned().collect(),
                    None => TRIM_FEATURES.iter().map(|(f, _)| (*f).to_owned()).collect(),
                };
                for f in names {
                    let parents: Vec<&str> = g.get(&f).map(|p| p.iter().map(String::as_str).collect()).unwrap_or_default();
                    let kids = winrust_game::vhd::feature_children(&g, &f);
                    let pkg = pk.feature_in.get(&f).map_or(String::new(), |n| {
                        let up: Vec<&str> = pk.parents.get(n).map(|s| s.iter().map(String::as_str).collect()).unwrap_or_default();
                        format!("; in package {n}{}", if up.is_empty() { String::new() } else { format!(" (under {})", up.join(", ")) })
                    });
                    let runs = svc.as_ref().map_or(String::new(), |(keys, svcs, files)| {
                        let fs: std::collections::BTreeSet<&String> = winrust_game::vhd::feature_deployments(&mums, &f)
                            .iter()
                            .flat_map(|d| keys.get(&d.to_ascii_lowercase()).into_iter().flatten())
                            .flat_map(|k| files.get(k).into_iter().flatten())
                            .collect();
                        let names: Vec<&str> = svcs.iter().filter(|(_, file)| fs.contains(file)).map(|(s, _)| s.as_str()).collect();
                        format!("; services: {}", if names.is_empty() { "none".to_owned() } else { names.join(", ") })
                    });
                    println!(
                        "{f}: {}; under it: {}{pkg}{runs}",
                        if !g.contains_key(&f) {
                            "not in this image".to_owned()
                        } else if parents.is_empty() {
                            "top level".to_owned()
                        } else {
                            format!("needs {}", parents.join(", "))
                        },
                        if kids.is_empty() {
                            "nothing (turning it off turns off nothing else)".to_owned()
                        } else {
                            format!("{} ({})", kids.len(), kids.join(", "))
                        }
                    );
                }
                return Ok(0);
            }
            Some("inventory") => {
                admin()?;
                let dir = args.get(1).filter(|d| !d.starts_with("--")).map(|d| d.trim_end_matches('\\'));
                if let Some(d) = dir.filter(|d| !Path::new(&format!(r"{d}\Windows\System32\config\SYSTEM")).is_file()) {
                    return Err(format!(r"{d}\Windows\System32\config\SYSTEM not found: not a Windows image"));
                }
                let j = inventory(dir)?;
                let n: std::collections::HashMap<String, f64> = winrust_game::bench::json_numbers(&j).into_iter().collect();
                let g = |k: &str| n.get(k).copied().unwrap_or(0.0);
                match opt(args, "--out") {
                    Some(f) => std::fs::write(f, format!("{j}\n")).map_err(|e| format!("{f}: {e}"))?,
                    None => println!("{j}"),
                }
                eprintln!(
                    "{} packages ({} installed), {} features ({} on), {} capabilities ({} installed), {} provisioned apps",
                    g("packages"),
                    g("packages_installed"),
                    g("features"),
                    g("features_enabled"),
                    g("capabilities"),
                    g("capabilities_installed"),
                    g("provisioned_apps")
                );
                eprintln!(
                    "{} services ({} automatic), {} drivers ({} start at boot or with the system, {} automatic); {} dependencies point at nothing",
                    g("services"),
                    g("services_automatic"),
                    g("drivers"),
                    g("drivers_boot_or_system"),
                    g("drivers_automatic"),
                    g("missing_dependencies")
                );
                eprintln!(
                    "minimum set to start from: {} kept (boot/system drivers, rs-tune's keep list, and what they need), {} candidates to test one group at a time",
                    g("must_keep"),
                    g("candidates")
                );
            }
            Some("remove") => return remove(yes),
            Some("capture") => return capture(args, yes),
            Some("usb") => return usb(args, yes),
            Some("verify") => return verify(args),
            Some("next") => return next(args, yes),
            _ => {
                eprintln!(
                    "usage: rs-vhd check --on <D:> | create --wim <file> --on <D:> [--index <n>] [--size <GB>] [--name <text>] [--trim] [--tools] [--setup <tier> [--search] [--winrust <exe>]] [--drivers <dir> | --host-drivers] [--groups <a,b> [--keep <services>]] [--like <build.txt>] [--menu <s>] [--text-menu] [--yes] | capture --out <file.wim> [--fast] [--yes] | usb --wim <file.wim> --media <ISO drive or folder> --on <E:> [--yes] | verify [--wim <file>] [--here] | tune-image <dir> [--tier <t>] [--yes] | next [--yes] [--restart] | remove [--yes] | status | inventory [<image dir>] [--out file] | features [<image dir>] [--feature <name> | --all] [--services] | group <image dir | vhd> [off|on <name>] [--yes] | asked <image dir | vhd>"
                );
                return Ok(2);
            }
        }
        Ok(0)
    }

    pub fn main(args: Vec<String>) -> i32 {
        run_cmd(&args).unwrap_or_else(|e| {
            eprintln!("rs-vhd: {e}");
            1
        })
    }
}
