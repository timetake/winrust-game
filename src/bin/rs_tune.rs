//! rs-tune: the reversible trimming profile. Nothing changes without `--yes`, and `restore` puts every change back.
//!
//! `rs-tune list [safe|recommended|aggressive]`     what the tier would change on this machine (read-only)
//! `rs-tune apply <tier> [--yes]`                   without --yes only prints the plan; with it (as admin) changes service
//!                                                  start modes, disables scheduled tasks and sets policy values
//! `rs-tune restore`                                puts back every recorded change, newest first
//! `rs-tune restore <service>...`                    puts back only those services (alpha.196); the rest stays recorded
//! `rs-tune tasks`                                   every enabled scheduled task, its triggers and rs-tune's class (alpha.215)
//! `rs-tune check`                                  anti-cheat prerequisites; exit code 1 when one is broken or was lost
//! `rs-tune startup`                                what starts with Windows and whether it is on (read-only)
//!
//! Every change is written to a journal (services and policies in WinRust's format, tasks in their own file; in Program
//! Files so only an admin can edit it) before it is made.

#[cfg(windows)]
fn main() {
    std::process::exit(win::main(std::env::args().skip(1).collect()));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("rs-tune runs on Windows only");
}

#[cfg(windows)]
mod win {
    use std::fs;
    use std::io::Write;
    use std::path::PathBuf;
    use winrust_common::journal::{Entry, parse_all};
    use winrust_common::{reg, svc};
    use winrust_game::tune::{
        Guard, KEEP, KEEP_TASKS, POLICIES, SERVICES, TASKS, Tier, parse_tasks, plan, plan_policies, plan_tasks, startup_on, task_line,
    };

    fn dir() -> PathBuf {
        winrust_game::env::journal_dir()
    }
    /// Moves a journal left in WinRust's folder by v0.14.0 or earlier into ours, where WinRust's uninstall cannot delete it.
    fn migrate() {
        for f in ["game-tune.txt", "game-tune-tasks.txt", "game-tune-guard.txt"] {
            let (old, new) = (winrust_game::env::old_journal_dir().join(f), dir().join(f));
            if old.exists() && !new.exists() && fs::create_dir_all(dir()).is_ok() && fs::rename(&old, &new).is_ok() {
                println!("moved {} to {}", old.display(), new.display());
            }
        }
    }
    fn journal() -> PathBuf {
        dir().join("game-tune.txt")
    }
    fn task_journal() -> PathBuf {
        dir().join("game-tune-tasks.txt")
    }
    fn baseline() -> PathBuf {
        dir().join("game-tune-guard.txt")
    }

    fn current(name: &str) -> Option<String> {
        svc::start_mode(name).map(str::to_owned)
    }

    /// A policy's current DWORD; Some(u32::MAX) stands for "set, but not a DWORD" (never planned over: see `policy_ok`).
    fn policy(key: &str, name: &str) -> Option<u32> {
        reg::get_dword(key, name).or_else(|| reg::exists(key, Some(name)).then_some(u32::MAX))
    }

    /// Task Scheduler through COM: enabled state and on/off for tasks by full path.
    mod tasks {
        use windows::Win32::Foundation::{VARIANT_FALSE, VARIANT_TRUE};
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
        use windows::Win32::System::TaskScheduler::{IRegisteredTask, ITaskService, TASK_ENUM_HIDDEN, TASK_TRIGGER_TYPE2, TaskScheduler};
        use windows::Win32::System::Variant::VARIANT;
        use windows::core::BSTR;

        pub struct Tasks(ITaskService);

        impl Tasks {
            pub fn open() -> Option<Tasks> {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                    let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER).ok()?;
                    let v = VARIANT::default();
                    s.Connect(&v, &v, &v, &v).ok()?;
                    Some(Tasks(s))
                }
            }
            fn get(&self, path: &str) -> Option<IRegisteredTask> {
                let (folder, name) = path.rsplit_once('\\')?;
                let folder = if folder.is_empty() { "\\" } else { folder };
                unsafe { self.0.GetFolder(&BSTR::from(folder)).and_then(|f| f.GetTask(&BSTR::from(name))).ok() }
            }
            /// None when the task does not exist on this machine.
            pub fn enabled(&self, path: &str) -> Option<bool> {
                self.get(path).and_then(|t| unsafe { t.Enabled() }.ok()).map(|v| v.as_bool())
            }
            pub fn set(&self, path: &str, on: bool) -> bool {
                self.get(path).is_some_and(|t| unsafe { t.SetEnabled(if on { VARIANT_TRUE } else { VARIANT_FALSE }) }.is_ok())
            }
            /// alpha.215: every enabled task (hidden ones too) with the kinds of its triggers, read only.
            pub fn all_enabled(&self) -> Vec<(String, Vec<&'static str>)> {
                let mut out = vec![];
                let mut folders = vec![String::from("\\")];
                while let Some(f) = folders.pop() {
                    let Ok(folder) = (unsafe { self.0.GetFolder(&BSTR::from(f.as_str())) }) else { continue };
                    if let Ok(subs) = unsafe { folder.GetFolders(0) } {
                        let n = unsafe { subs.Count() }.unwrap_or(0);
                        for i in 1..=n {
                            if let Ok(sub) = unsafe { subs.get_Item(&VARIANT::from(i)) }
                                && let Ok(p) = unsafe { sub.Path() }
                            {
                                folders.push(String::from_utf16_lossy(&p));
                            }
                        }
                    }
                    let Ok(tasks) = (unsafe { folder.GetTasks(TASK_ENUM_HIDDEN.0) }) else { continue };
                    let n = unsafe { tasks.Count() }.unwrap_or(0);
                    for i in 1..=n {
                        let Ok(t) = (unsafe { tasks.get_Item(&VARIANT::from(i)) }) else { continue };
                        if !unsafe { t.Enabled() }.is_ok_and(|v| v.as_bool()) {
                            continue;
                        }
                        let Ok(path) = (unsafe { t.Path() }) else { continue };
                        let mut kinds = vec![];
                        if let Ok(trig) = unsafe { t.Definition() }.and_then(|d| unsafe { d.Triggers() }) {
                            let mut c = 0;
                            let _ = unsafe { trig.Count(&mut c) };
                            for j in 1..=c {
                                if let Ok(x) = unsafe { trig.get_Item(j) } {
                                    let mut ty = TASK_TRIGGER_TYPE2(0);
                                    if unsafe { x.Type(&mut ty) }.is_ok() {
                                        kinds.push(winrust_game::tune::trigger_kind(ty.0));
                                    }
                                }
                            }
                        }
                        out.push((String::from_utf16_lossy(&path), kinds));
                    }
                }
                out.sort();
                out
            }
        }
    }
    use tasks::Tasks;

    fn task_entries() -> Result<Vec<String>, String> {
        match fs::read_to_string(task_journal()) {
            Ok(t) => parse_tasks(&t).map_err(|l| format!("{}: bad line {l}", task_journal().display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
            Err(e) => Err(format!("{}: {e}", task_journal().display())),
        }
    }

    fn record_task(path: &str) -> Result<(), String> {
        if task_entries()?.iter().any(|p| p.eq_ignore_ascii_case(path)) {
            return Ok(());
        }
        let line = task_line(path).ok_or("cannot record the task")?;
        fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
        let mut f = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(task_journal())
            .map_err(|e| format!("{}: {e}", task_journal().display()))?;
        writeln!(f, "{line}").and_then(|_| f.sync_all()).map_err(|e| e.to_string())
    }

    /// Startup entries: (where, name, command, on). Run keys and the two Startup folders, with Task Manager's on/off.
    fn startup() -> Vec<(String, String, String, bool)> {
        const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
        const OK: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
        let mut out = vec![];
        for (root, run, approved) in [
            ("HKCU", RUN.to_owned(), "Run"),
            ("HKLM", RUN.to_owned(), "Run"),
            ("HKLM", RUN.replace("SOFTWARE", r"SOFTWARE\WOW6432Node"), "Run32"),
        ] {
            let ok = reg::values(&format!(r"{root}\{OK}\{approved}"));
            for (name, ty, data) in reg::values(&format!(r"{root}\{run}")) {
                let cmd = reg::text(ty, &data).unwrap_or_default();
                let a = ok.iter().find(|(n, _, _)| n.eq_ignore_ascii_case(&name)).map(|(_, _, b)| b.as_slice());
                out.push((format!(r"{root}\Run"), name, cmd, startup_on(a)));
            }
        }
        for (root, base) in [("HKCU", std::env::var("APPDATA")), ("HKLM", std::env::var("ProgramData"))] {
            let Ok(base) = base else { continue };
            let folder = PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
            let ok = reg::values(&format!(r"{root}\{OK}\StartupFolder"));
            for e in fs::read_dir(&folder).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let a = ok.iter().find(|(n, _, _)| n.eq_ignore_ascii_case(&name)).map(|(_, _, b)| b.as_slice());
                out.push((format!("{root} Startup folder"), name, e.path().display().to_string(), startup_on(a)));
            }
        }
        out
    }

    fn entries() -> Result<Vec<Entry>, String> {
        match fs::read_to_string(journal()) {
            Ok(t) => parse_all(&t).map_err(|l| format!("{}: bad line {l}", journal().display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
            Err(e) => Err(format!("{}: {e}", journal().display())),
        }
    }

    /// Writes the old mode down before the change; a service already in the journal keeps its original.
    fn record(e: Entry) -> Result<(), String> {
        if entries()?.iter().any(|x| x.same(&e)) {
            return Ok(());
        }
        let line = e.line().ok_or("cannot record the old start mode")?;
        fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
        let mut f =
            fs::OpenOptions::new().create(true).append(true).open(journal()).map_err(|e| format!("{}: {e}", journal().display()))?;
        writeln!(f, "{line}").and_then(|_| f.sync_all()).map_err(|e| e.to_string())
    }

    mod guard {
        use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
        use windows_sys::Win32::System::TpmBaseServices::{TPM_DEVICE_INFO, Tbsi_GetDeviceInfo};
        use winrust_game::tune::Guard;

        #[link(name = "ntdll")]
        unsafe extern "system" {
            fn NtQuerySystemInformation(class: u32, info: *mut core::ffi::c_void, len: u32, ret: *mut u32) -> i32;
        }

        pub fn read() -> Guard {
            // SYSTEM_CODEINTEGRITY_INFORMATION (class 103): { Length, CodeIntegrityOptions }
            let mut ci = [8u32, 0];
            unsafe { NtQuerySystemInformation(103, ci.as_mut_ptr().cast(), 8, std::ptr::null_mut()) };
            let key: Vec<u16> = r"SYSTEM\CurrentControlSet\Control\SecureBoot\State".encode_utf16().chain([0]).collect();
            let name: Vec<u16> = "UEFISecureBootEnabled".encode_utf16().chain([0]).collect();
            let (mut sb, mut len) = (0u32, 4u32);
            unsafe {
                RegGetValueW(
                    HKEY_LOCAL_MACHINE,
                    key.as_ptr(),
                    name.as_ptr(),
                    RRF_RT_REG_DWORD,
                    std::ptr::null_mut(),
                    (&mut sb as *mut u32).cast(),
                    &mut len,
                )
            };
            let mut tpm = TPM_DEVICE_INFO { structVersion: 1, ..Default::default() };
            let tpm2 = unsafe { Tbsi_GetDeviceInfo(size_of::<TPM_DEVICE_INFO>() as u32, (&mut tpm as *mut TPM_DEVICE_INFO).cast()) } == 0
                && tpm.tpmVersion == 2;
            Guard::new(ci[1], sb == 1, tpm2)
        }
    }

    fn tier(args: &[String], i: usize, default: Option<Tier>) -> Result<Tier, String> {
        args.get(i).and_then(|t| Tier::parse(t)).or(default).ok_or_else(|| "tier: safe, recommended or aggressive".to_owned())
    }

    fn check() -> i32 {
        let g = guard::read();
        let before = fs::read_to_string(baseline()).ok().and_then(|t| Guard::parse(t.trim()));
        println!("{}", g.line());
        if let Some(b) = before {
            println!("before rs-tune: {}", b.line());
        }
        let p = g.problems(before);
        for x in &p {
            println!("PROBLEM: {x}");
        }
        if !g.hvci || !g.secure_boot || !g.tpm2 {
            println!("note: Vanguard may require Secure Boot, TPM 2.0 and memory integrity (HVCI); rs-tune never changes them");
        }
        i32::from(!p.is_empty())
    }

    fn run(args: &[String]) -> Result<i32, String> {
        migrate();
        match args.first().map(String::as_str) {
            Some("--version") => println!("rs-tune {}", winrust_game::BUILD),
            Some("list") => {
                let t = tier(args, 1, Some(Tier::Recommended))?;
                let todo = plan(t, current);
                println!("tier {} on this machine: {} change(s), applied after a restart\n", t.name(), todo.len());
                for s in SERVICES.iter().filter(|s| s.tier <= t) {
                    let now = current(s.name);
                    let mark = if todo.iter().any(|(x, _)| x.name == s.name) { "*" } else { " " };
                    println!(
                        "{mark} {:<20} {:<12} -> {:<9} [{}] {}；代价：{}",
                        s.name,
                        now.as_deref().unwrap_or("(none)"),
                        s.to,
                        s.tier.name(),
                        s.why,
                        s.cost
                    );
                }
                println!("\n* = would change. never touched: {}", KEEP.iter().map(|k| k.0).collect::<Vec<_>>().join(", "));
                let ts = Tasks::open();
                let todo_t = ts.as_ref().map(|ts| plan_tasks(t, |p| ts.enabled(p))).unwrap_or_default();
                println!("\nscheduled tasks ({} would be disabled):", todo_t.len());
                for x in TASKS.iter().filter(|x| x.tier <= t) {
                    let now = match ts.as_ref().and_then(|ts| ts.enabled(x.path)) {
                        Some(true) => "enabled",
                        Some(false) => "disabled",
                        None => "(none)",
                    };
                    let mark = if todo_t.iter().any(|y| y.path == x.path) { "*" } else { " " };
                    println!("{mark} {:<9} [{}] {}  {}；代价：{}", now, x.tier.name(), x.path, x.why, x.cost);
                }
                println!("never touched: {}", KEEP_TASKS.iter().map(|k| k.0).collect::<Vec<_>>().join(", "));
                let todo_p = plan_policies(t, policy);
                println!("\npolicies ({} would be set):", todo_p.len());
                for p in POLICIES.iter().filter(|p| p.tier <= t) {
                    let mark = if todo_p.iter().any(|y| y.name == p.name) { "*" } else { " " };
                    let now = policy(p.key, p.name).map_or("(not set)".to_owned(), |v| v.to_string());
                    println!("{mark} {}\\{} {now} -> {} [{}] {}；代价：{}", p.key, p.name, p.value, p.tier.name(), p.why, p.cost);
                }
            }
            Some("apply") => {
                let t = tier(args, 1, None)?;
                let todo = plan(t, current);
                let ts = Tasks::open().ok_or("cannot open Task Scheduler")?;
                let todo_t = plan_tasks(t, |p| ts.enabled(p));
                // a policy value set to something that is not a DWORD is left alone (the journal could not restore it)
                let todo_p: Vec<_> = plan_policies(t, policy).into_iter().filter(|p| policy(p.key, p.name) != Some(u32::MAX)).collect();
                if !args.iter().any(|a| a == "--yes") {
                    for (s, from) in &todo {
                        println!("would set {} {from} -> {}", s.name, s.to);
                    }
                    for x in &todo_t {
                        println!("would disable task {}", x.path);
                    }
                    for p in &todo_p {
                        println!("would set policy {}\\{} = {}", p.key, p.name, p.value);
                    }
                    println!("dry run: nothing changed. Run `rs-tune apply {} --yes` as administrator to apply.", t.name());
                    return Ok(0);
                }
                let g = guard::read();
                if !baseline().exists() {
                    fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
                    fs::write(baseline(), g.line() + "\n").map_err(|e| format!("{}: {e}", baseline().display()))?;
                }
                let mut failed = vec![];
                for (s, from) in &todo {
                    record(Entry::Svc { name: s.name.into(), mode: from.clone() })?;
                    if svc::set_start(s.name, s.to) {
                        println!("set {} {from} -> {}", s.name, s.to);
                    } else {
                        failed.push(s.name);
                    }
                }
                let mut failed: Vec<String> = failed.into_iter().map(str::to_owned).collect();
                for x in &todo_t {
                    record_task(x.path)?;
                    if ts.set(x.path, false) {
                        println!("disabled task {}", x.path);
                    } else {
                        failed.push(x.path.to_owned());
                    }
                }
                for p in &todo_p {
                    let old = reg::get_dword(p.key, p.name).map(|v| ("REG_DWORD".to_owned(), v.to_string()));
                    record(Entry::Reg { key: p.key.into(), name: p.name.into(), old })?;
                    if reg::set_dword(p.key, p.name, p.value) {
                        println!("set policy {}\\{} = {}", p.key, p.name, p.value);
                    } else {
                        failed.push(p.name.to_owned());
                    }
                }
                let n = todo.len() + todo_t.len() + todo_p.len() - failed.len();
                if !failed.is_empty() {
                    println!("could not change (run as administrator?): {}", failed.join(", "));
                }
                println!("{n} change(s) recorded in {}; undo: rs-tune restore", dir().display());
                return Ok(i32::from(!failed.is_empty()));
            }
            // alpha.196 (add what is needed): put back only the named services, as rs-session history and rs-bench
            // asked name them; the rest of the journal stays, so `rs-tune restore` still undoes everything else
            Some("restore") if args.len() > 1 => {
                let names = &args[1..];
                let all = entries()?;
                let (mut kept, mut failed, mut done) = (vec![], vec![], vec![]);
                for e in all {
                    match &e {
                        Entry::Svc { name, mode } if names.iter().any(|n| n.eq_ignore_ascii_case(name)) => {
                            if svc::start_mode(name).is_none() || svc::set_start(name, mode) {
                                println!("restored {name} -> {mode}");
                                done.push(name.clone());
                            } else {
                                failed.push(name.clone());
                                kept.push(e);
                            }
                        }
                        _ => kept.push(e),
                    }
                }
                for n in names.iter().filter(|n| !done.iter().chain(&failed).any(|d| d.eq_ignore_ascii_case(n))) {
                    println!("{n}: rs-tune did not change it (nothing recorded), left as it is");
                }
                let text: String = kept.iter().filter_map(|e| e.line()).map(|l| l + "\n").collect();
                fs::write(journal(), text).map_err(|e| format!("{}: {e}", journal().display()))?;
                if !failed.is_empty() {
                    return Err(format!("could not restore (run as administrator?): {}", failed.join(", ")));
                }
            }
            Some("restore") => {
                if entries()?.is_empty() && task_entries()?.is_empty() {
                    println!("nothing recorded in {}; nothing to restore", dir().display());
                    return Ok(0);
                }
                let mut failed = vec![];
                for e in entries()?.iter().rev() {
                    match e {
                        Entry::Svc { name, mode } => {
                            if svc::start_mode(name).is_none() || svc::set_start(name, mode) {
                                println!("restored {name} -> {mode}");
                            } else {
                                failed.push(name.clone());
                            }
                        }
                        Entry::Reg { key, name, old: None } => {
                            if reg::delete_value(key, name) {
                                println!("removed policy {key}\\{name}");
                            } else {
                                failed.push(name.clone());
                            }
                        }
                        Entry::Reg { key, name, old: Some((_, d)) } => {
                            if d.parse().is_ok_and(|v| reg::set_dword(key, name, v)) {
                                println!("restored policy {key}\\{name} = {d}");
                            } else {
                                failed.push(name.clone());
                            }
                        }
                    }
                }
                let recorded = task_entries()?;
                if !recorded.is_empty() {
                    let ts = Tasks::open().ok_or("cannot open Task Scheduler")?;
                    for p in recorded.iter().rev() {
                        if ts.enabled(p).is_none() || ts.set(p, true) {
                            println!("enabled task {p}");
                        } else {
                            failed.push(p.clone());
                        }
                    }
                }
                if !failed.is_empty() {
                    return Err(format!(
                        "could not restore (run as administrator?): {}; the journal is kept for a retry",
                        failed.join(", ")
                    ));
                }
                let _ = fs::remove_file(journal());
                let _ = fs::remove_file(task_journal());
                let _ = fs::remove_file(baseline());
                println!("everything restored");
            }
            Some("check") => return Ok(check()),
            Some("startup") => {
                let all = startup();
                println!(
                    "{} startup entries, {} on (turn one off in Task Manager > Startup apps; rs-tune leaves them to you)\n",
                    all.len(),
                    all.iter().filter(|e| e.3).count()
                );
                for (at, name, cmd, on) in &all {
                    println!("{:<3} {:<22} {:<28} {cmd}", if *on { "on" } else { "off" }, at, name);
                }
            }
            // alpha.215: every enabled scheduled task with what starts it and what rs-tune does with it, read only, so
            // the next trimming is chosen from what this machine runs (the next step after the 15 sourced tasks)
            Some("tasks") => {
                let ts = Tasks::open().ok_or("cannot open Task Scheduler")?;
                let all = ts.all_enabled();
                let rows: Vec<(String, String, String)> = all
                    .iter()
                    .map(|(p, k)| {
                        (p.clone(), if k.is_empty() { "on demand".to_string() } else { k.join(",") }, winrust_game::tune::task_class(p))
                    })
                    .collect();
                let untested = rows.iter().filter(|r| r.2 == "untested").count();
                println!(
                    "{} enabled scheduled tasks; {untested} untested (neither in rs-tune's list nor kept on purpose), {} put there by apps; read only\n",
                    rows.len(),
                    rows.iter().filter(|r| r.2.starts_with("not Windows")).count()
                );
                for (p, k, c) in &rows {
                    println!("{c:<24} {k:<22} {p}");
                }
            }
            _ => {
                eprintln!("usage: rs-tune list [tier] | apply <safe|recommended|aggressive> [--yes] | restore | check | startup | tasks");
                return Ok(2);
            }
        }
        Ok(0)
    }

    pub fn main(args: Vec<String>) -> i32 {
        run(&args).unwrap_or_else(|e| {
            eprintln!("rs-tune: {e}");
            1
        })
    }
}
