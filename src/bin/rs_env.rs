//! rs-env: the whole environment in one command, and back in one command.
//!
//! `rs-env status`                                   what is installed now (read-only)
//! `rs-env install [safe|recommended|aggressive|none] [--search] [--winrust <plugin-launcher.exe>] [--yes]`
//!     without --yes only prints the plan. With it (as admin): rs-tune at that tier (default recommended), then
//!     WinRust's shell (topbar, rust-explorer), Task Manager (rtaskmgr-win32) and Settings (rust-settings), with
//!     --search also rust-search. Each step is written down before it runs; then the anti-cheat check.
//! `rs-env restore [--yes]`                          undoes exactly what install did, newest first
//! `rs-env firstlogon [tier] [--search] [--winrust <exe>]`   (v2.0) what an image made with `rs-vhd create --setup` runs at
//!     its first sign-in: deletes that one-time task first (so it never runs twice), then `install <tier> --yes`
//!     (with `--session` from session.txt next to it, when rs-vhd create --setup --session wrote one; alpha.166).
//!
//! rs-env changes nothing itself: rs-tune and WinRust's installer make every change and keep their own journals.
//! A plugin that was installed before, or rs-tune changes made before, are left alone and are not undone.
//! rs-tune.exe must sit next to rs-env.exe; plugin-launcher.exe (or WinRust.exe) too, unless --winrust names it.

#[cfg(windows)]
fn main() {
    winrust_game::quiet_closed_pipe();
    std::process::exit(win::main(std::env::args().skip(1).collect()));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("rs-env runs on Windows only");
}

#[cfg(windows)]
mod win {
    use std::fs;
    use std::io::Write;
    use std::path::PathBuf;
    use std::process::Command;
    use winrust_game::env::{Step, parse_list, parse_state, plan, undo_order};
    use winrust_game::tune::Tier;

    use winrust_game::env::{journal_dir, old_journal_dir};
    fn state() -> PathBuf {
        journal_dir().join("game-env.txt")
    }
    fn here(name: &str) -> PathBuf {
        std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join(name))).unwrap_or_else(|| name.into())
    }
    fn winrust(args: &[String]) -> Result<PathBuf, String> {
        if let Some(i) = args.iter().position(|a| a == "--winrust") {
            return args.get(i + 1).map(PathBuf::from).ok_or_else(|| "--winrust needs a path".to_owned());
        }
        ["plugin-launcher.exe", "WinRust.exe"]
            .into_iter()
            .map(here)
            .find(|p| p.exists())
            .ok_or_else(|| "plugin-launcher.exe or WinRust.exe not found next to rs-env.exe (or give --winrust <path>)".to_owned())
    }
    fn tune_exe() -> Result<PathBuf, String> {
        Some(here("rs-tune.exe")).filter(|p| p.exists()).ok_or_else(|| "rs-tune.exe not found next to rs-env.exe".to_owned())
    }
    /// rs-tune already has changes of its own (applied before, outside rs-env).
    fn tune_in_use() -> bool {
        let has = |d: PathBuf| ["game-tune.txt", "game-tune-tasks.txt"].iter().any(|f| fs::metadata(d.join(f)).is_ok_and(|m| m.len() > 0));
        has(journal_dir()) || has(old_journal_dir())
    }
    fn installed(wr: &PathBuf) -> Result<Vec<String>, String> {
        let o = Command::new(wr).arg("list").output().map_err(|e| format!("{}: {e}", wr.display()))?;
        Ok(parse_list(&String::from_utf8_lossy(&o.stdout)))
    }
    /// Runs a step's tool with this console; only its exit code is read (the installer starts programs that never
    /// exit, so its output is not captured).
    fn run(exe: &PathBuf, args: &[&str]) -> Result<(), String> {
        println!("> {} {}", exe.file_name().unwrap_or_default().to_string_lossy(), args.join(" "));
        let s = Command::new(exe).args(args).status().map_err(|e| format!("{}: {e}", exe.display()))?;
        if s.success() { Ok(()) } else { Err(format!("{} {} exited with {}", exe.display(), args.join(" "), s.code().unwrap_or(-1))) }
    }
    fn check(tune: &PathBuf) -> bool {
        println!("> rs-tune check");
        Command::new(tune).arg("check").status().is_ok_and(|s| s.success())
    }
    fn recorded() -> Result<Vec<Step>, String> {
        match fs::read_to_string(state()) {
            Ok(t) => parse_state(&t).map_err(|l| format!("{}: unknown line {l}; nothing changed", state().display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
            Err(e) => Err(format!("{}: {e}", state().display())),
        }
    }
    fn record(s: Step) -> Result<(), String> {
        fs::create_dir_all(journal_dir()).map_err(|e| e.to_string())?;
        let mut f = fs::OpenOptions::new().create(true).append(true).open(state()).map_err(|e| format!("{}: {e}", state().display()))?;
        writeln!(f, "{}", s.line()).and_then(|_| f.sync_all()).map_err(|e| format!("{}: {e}", state().display()))
    }
    const WSEARCH_KEY: &str = r"HKLM\SYSTEM\CurrentControlSet\Services\WSearch";
    fn admin() -> Result<(), String> {
        if winrust_common::proc::elevated() { Ok(()) } else { Err("run as administrator".to_owned()) }
    }

    fn run_cmd(args: &[String]) -> Result<i32, String> {
        let yes = args.iter().any(|a| a == "--yes");
        match args.first().map(String::as_str) {
            Some("--version") => println!("rs-env {}", winrust_game::BUILD),
            // alpha.255 (ROADMAP 7): every change rs-tune and rs-vhd can make, by kind, with how to undo it (prints only)
            Some("changes") => print!("{}", winrust_game::changes::table_md()),
            Some("status") => {
                let done = recorded()?;
                if done.is_empty() {
                    println!("rs-env has nothing installed");
                } else {
                    println!("installed by rs-env (undo: rs-env restore --yes):");
                    done.iter().for_each(|s| println!("  {}", s.line()));
                }
                if let Ok(wr) = winrust(args) {
                    println!("WinRust plugins installed now: {}", installed(&wr)?.join(", "));
                }
                if tune_in_use() {
                    println!("rs-tune has recorded changes (rs-tune list shows them)");
                }
            }
            Some("install") => {
                let tier = match args.get(1).map(String::as_str) {
                    None | Some("--yes" | "--search" | "--winrust" | "--no-measure" | "--session" | "--baseline-secs") => {
                        Some(Tier::Recommended)
                    }
                    Some("none") => None,
                    Some(t) => Some(Tier::parse(t).ok_or("tier: safe, recommended, aggressive or none")?),
                };
                let (tune, wr) = (tune_exe()?, winrust(args)?);
                if !recorded()?.is_empty() {
                    return Err("rs-env is already installed; run rs-env restore --yes first".into());
                }
                let have = installed(&wr)?;
                let in_use = tune_in_use();
                let steps = plan(tier, args.iter().any(|a| a == "--search"), &have, in_use, !args.iter().any(|a| a == "--no-measure"));
                if in_use && tier.is_some() {
                    println!("rs-tune already has changes of its own: left as they are, not applied again, not undone by rs-env");
                }
                if !have.is_empty() {
                    println!("already installed, left alone: {}", have.join(", "));
                }
                // alpha.158 --session "...": options for that rs-session auto, e.g. the stretched desktop for a game
                // and the replay ("--display VALORANT-Win64-Shipping.exe=1280x960 --replay 2m"); checked by
                // rs-session's own parser first, so a typo stops the install here and not silently at sign-in
                let extra = args.iter().position(|a| a == "--session").and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
                if extra.contains('"') {
                    return Err("--session: no quotes inside".into());
                }
                let words: Vec<String> = std::iter::once("auto".to_string()).chain(extra.split_whitespace().map(str::to_owned)).collect();
                winrust_game::session::display_for(&words, None).map_err(|e| format!("--session: {e}"))?;
                let tr = format!("\"{}\" auto {extra}", here("rs-session.exe").display()).trim_end().to_owned();
                println!("plan ({} step(s)):", steps.len());
                steps.iter().for_each(|s| println!("  {}", s.line()));
                if steps.contains(&Step::Measure) {
                    println!("  (measure: at every sign-in, {tr})");
                }
                if !yes {
                    println!("nothing changed; repeat with --yes (as administrator). Explorer is replaced: sign out and in after.");
                    return Ok(2);
                }
                admin()?;
                // alpha.191: the system at rest before anything changes, so `rs-session history` can later say what the
                // install did (rs-bench idle; --baseline-secs 0 skips it)
                let secs = args.iter().position(|a| a == "--baseline-secs").and_then(|i| args.get(i + 1)).map_or("30", String::as_str);
                if secs != "0" && here("rs-bench.exe").exists() {
                    let out = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"WinRust\idle-before-install.json");
                    let _ = fs::create_dir_all(out.parent().unwrap_or(&out));
                    println!("measuring the system at rest for {secs} s before changing anything (rs-bench idle)");
                    let ok = Command::new(here("rs-bench.exe"))
                        .args(["idle", secs, "--env", "physical", "--label", "before rs-env install", "--out"])
                        .arg(&out)
                        .stdout(std::process::Stdio::null())
                        .status()
                        .is_ok_and(|s| s.success());
                    println!("  {}", if ok { out.display().to_string() } else { "could not measure; going on without it".into() });
                }
                let before = check(&tune);
                // each step is written down before it runs, so one that fails halfway is still undone by restore
                for s in steps.iter().filter(|s| matches!(s, Step::Tune(_))) {
                    record(*s)?;
                    if let Step::Tune(t) = s {
                        run(&tune, &["apply", t.name(), "--yes"])?;
                    }
                }
                // alpha.263: with rust-search, Windows' own policy that turns its Search UI off, and WinRust's own switch
                // that keeps it from ending SearchHost whenever it starts (an image block that packaged apps ignore, then a
                // kill on every start). Before the plugins, which read the switch when they install. Only when neither
                // value is there yet; rs-tune already turns the WSearch indexer service off.
                if steps.contains(&Step::SearchUi) {
                    let have =
                        |k: &str, v: &str| Command::new("reg.exe").args(["query", k, "/v", v]).output().is_ok_and(|o| o.status.success());
                    let (k, v) = (winrust_game::env::SEARCH_UI_KEY, winrust_game::env::SEARCH_UI_VALUE);
                    let (kk, kv) = (winrust_game::env::KEEP_SEARCH_KEY, winrust_game::env::KEEP_SEARCH_VALUE);
                    if have(k, v) || have(kk, kv) {
                        println!("{k}\\{v} or {kk}\\{kv} is already set; left as it is");
                    } else {
                        record(Step::SearchUi)?;
                        run(&PathBuf::from("reg.exe"), &["add", k, "/v", v, "/t", "REG_DWORD", "/d", "1", "/f"])?;
                        run(&PathBuf::from("reg.exe"), &["add", kk, "/v", kv, "/t", "REG_DWORD", "/d", "1", "/f"])?;
                        // the WSearch indexer goes with Windows' search (rs-tune does this only at aggressive): its start
                        // mode as it was is kept next to the record, for restore
                        let q = Command::new("reg.exe")
                            .args(["query", WSEARCH_KEY])
                            .output()
                            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
                        if let Some(start) = q.as_deref().ok().and_then(|o| winrust_game::env::reg_dword(o, "Start")) {
                            let delayed = q.as_deref().ok().and_then(|o| winrust_game::env::reg_dword(o, "DelayedAutostart")) == Some(1);
                            fs::write(journal_dir().join("search-ui-wsearch.txt"), format!("{start} {}", u8::from(delayed)))
                                .map_err(|e| e.to_string())?;
                            run(&PathBuf::from("sc.exe"), &["config", "WSearch", "start=", "disabled"])?;
                            let _ = run(&PathBuf::from("sc.exe"), &["stop", "WSearch"]);
                        }
                    }
                }
                // the plugins in one installer run, as WinRust's own install does it: it orders them by its table and
                // only then ends Explorer (separate runs left Explorer running on CI)
                let plugins: Vec<&str> = steps.iter().filter_map(|s| if let Step::Plugin(p) = s { Some(*p) } else { None }).collect();
                if !plugins.is_empty() {
                    plugins.iter().try_for_each(|p| record(Step::Plugin(p)))?;
                    run(&wr, &[&["install"], &plugins[..], &["--yes"]].concat())?;
                }
                // alpha.156: the measuring task last, so nothing it starts can see a half-installed shell
                if steps.contains(&Step::Measure) {
                    record(Step::Measure)?;
                    if !here("rs-session.exe").exists() {
                        return Err("rs-session.exe not found next to rs-env.exe".into());
                    }
                    let task = winrust_game::env::MEASURE_TASK;
                    run(&PathBuf::from("schtasks.exe"), &["/create", "/tn", task, "/tr", &tr, "/sc", "onlogon", "/rl", "highest", "/f"])?;
                    let _ = run(&PathBuf::from("schtasks.exe"), &["/run", "/tn", task]);
                }
                let after = check(&tune);
                println!("installed. Sign out and in once (the shell starts at sign-in); undo everything: rs-env restore --yes");
                if before && !after {
                    println!("an anti-cheat prerequisite changed; run rs-env restore --yes and tell me what rs-tune check printed");
                    return Ok(1);
                }
            }
            Some("firstlogon") => {
                let task = winrust_game::vhd::FIRST_LOGON_TASK;
                let gone = Command::new("schtasks.exe").args(["/delete", "/tn", task, "/f"]).output().is_ok_and(|o| o.status.success());
                println!("first sign-in: task {task} {}", if gone { "deleted" } else { "not there" });
                let mut a = args.to_vec();
                a[0] = "install".into();
                // alpha.166: the --session options rs-vhd create --setup wrote next to this program
                if let Ok(x) = fs::read_to_string(here("session.txt")) {
                    a.extend(["--session".to_string(), x.trim().to_owned()]);
                }
                // alpha.192: no "before" measurement here: the image was trimmed offline before its first start, so it
                // would not show the stock system; compare with the other Windows instead
                a.extend(["--baseline-secs".to_string(), "0".to_string()]);
                a.push("--yes".into());
                return run_cmd(&a);
            }
            Some("restore") => {
                let done = recorded()?;
                if done.is_empty() {
                    println!("rs-env has nothing installed; nothing to restore");
                    return Ok(0);
                }
                let undo = undo_order(&done);
                println!("restore ({} step(s)):", undo.len());
                undo.iter().for_each(|s| println!("  undo {}", s.line()));
                if !yes {
                    println!("nothing changed; repeat with --yes (as administrator)");
                    return Ok(2);
                }
                admin()?;
                let mut failed = vec![];
                for s in &undo {
                    let r = match s {
                        Step::Tune(_) => run(&tune_exe()?, &["restore"]),
                        Step::Plugin(p) => run(&winrust(args)?, &["uninstall", p]),
                        Step::SearchUi => {
                            let f = journal_dir().join("search-ui-wsearch.txt");
                            if let Ok(t) = fs::read_to_string(&f) {
                                let mut w = t.split_whitespace().map(|x| x.parse::<u32>().unwrap_or(0));
                                let (start, delayed) = (w.next().unwrap_or(0), w.next() == Some(1));
                                if let Some(mode) = winrust_game::env::sc_start_mode(start, delayed) {
                                    let _ = run(&PathBuf::from("sc.exe"), &["config", "WSearch", "start=", mode]);
                                    if start == 2 {
                                        let _ = run(&PathBuf::from("sc.exe"), &["start", "WSearch"]);
                                    }
                                }
                                let _ = fs::remove_file(&f);
                            }
                            [
                                (winrust_game::env::SEARCH_UI_KEY, winrust_game::env::SEARCH_UI_VALUE),
                                (winrust_game::env::KEEP_SEARCH_KEY, winrust_game::env::KEEP_SEARCH_VALUE),
                            ]
                            .iter()
                            .filter(|(k, v)| Command::new("reg.exe").args(["query", k, "/v", v]).output().is_ok_and(|o| o.status.success()))
                            .try_for_each(|(k, v)| run(&PathBuf::from("reg.exe"), &["delete", k, "/v", v, "/f"]))
                        }
                        Step::Measure => {
                            let task = winrust_game::env::MEASURE_TASK;
                            let _ = Command::new("schtasks.exe").args(["/end", "/tn", task]).output();
                            let gone =
                                Command::new("schtasks.exe").args(["/query", "/tn", task]).output().is_ok_and(|o| !o.status.success());
                            if gone { Ok(()) } else { run(&PathBuf::from("schtasks.exe"), &["/delete", "/tn", task, "/f"]) }
                        }
                    };
                    if let Err(e) = r {
                        failed.push(e);
                    }
                }
                if !failed.is_empty() {
                    return Err(format!("{}; the record is kept, run restore again", failed.join("; ")));
                }
                fs::remove_file(state()).map_err(|e| e.to_string())?;
                println!("everything rs-env installed is undone");
                // WinRust's shell ended the shell Explorer; the Winlogon value is back, so it returns at sign-in
                let tray: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
                if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW(tray.as_ptr(), std::ptr::null()) }.is_null() {
                    println!("the Windows taskbar is not running yet: sign out and in once to get it back");
                }
            }
            _ => {
                eprintln!(
                    "usage: rs-env status | changes | install [safe|recommended|aggressive|none] [--search] [--no-measure] [--session <rs-session auto options, quoted>] [--winrust <exe>] [--yes] | restore [--yes] | firstlogon [tier] [--search] [--winrust <exe>]"
                );
                return Ok(2);
            }
        }
        Ok(0)
    }

    pub fn main(args: Vec<String>) -> i32 {
        run_cmd(&args).unwrap_or_else(|e| {
            eprintln!("rs-env: {e}");
            1
        })
    }
}
