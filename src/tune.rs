//! What `rs-tune profile` may change: a fixed list of services, each with a tier, the start mode it gets, why, and what
//! the user gives up. Never on the list: anything anti-cheat, graphics, audio, input (including the IME), network,
//! security or Windows Update depends on (`KEEP`, checked by a test).

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Tier {
    Safe,
    Recommended,
    Aggressive,
}

impl Tier {
    pub fn parse(s: &str) -> Option<Tier> {
        match s {
            "safe" => Some(Tier::Safe),
            "recommended" => Some(Tier::Recommended),
            "aggressive" => Some(Tier::Aggressive),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Tier::Safe => "safe",
            Tier::Recommended => "recommended",
            Tier::Aggressive => "aggressive",
        }
    }
}

pub struct Svc {
    pub name: &'static str,
    pub tier: Tier,
    /// "demand" or "disabled"
    pub to: &'static str,
    pub why: &'static str,
    pub cost: &'static str,
}

const fn s(name: &'static str, tier: Tier, to: &'static str, why: &'static str, cost: &'static str) -> Svc {
    Svc { name, tier, to, why, cost }
}

use Tier::*;

// alpha.133: RemoteRegistry, edgeupdate, edgeupdatem and SysMain left this list. Microsoft's IoT Enterprise services
// guidance marks all four "Don't disable" (src/inventory.rs DONT_DISABLE), so turning them off had no source.
// alpha.134: dmwappushservice and TroubleshootingSvc ("No guidance" there) and InventorySvc (not on the page) left too.
// Every service left is "OK to disable" on that page (OK_TO_DISABLE below), except WerSvc, which only goes back to
// Manual, its default.
pub const OK_TO_DISABLE: &[&str] = &[
    "DiagTrack",
    "MapsBroker",
    "RetailDemo",
    "wisvc",
    "AJRouter",
    "Fax",
    "PcaSvc",
    "TrkWks",
    "lfsvc",
    "WSearch",
    "Spooler",
    "stisvc",
    "CDPSvc",
    "WbioSrvc",
];

pub const SERVICES: &[Svc] = &[
    s("DiagTrack", Safe, "disabled", "遥测上传，后台常驻", "无"),
    s("MapsBroker", Safe, "disabled", "离线地图后台下载", "离线地图不自动更新"),
    s("RetailDemo", Safe, "disabled", "商店展示机模式", "无"),
    s("wisvc", Safe, "disabled", "Windows 预览体验计划", "不能加入预览体验计划"),
    s("AJRouter", Safe, "disabled", "AllJoyn 物联网路由", "无"),
    s("Fax", Safe, "disabled", "传真", "不能收发传真"),
    s("WerSvc", Safe, "demand", "错误报告；改成用到时才启动", "无"),
    s("PcaSvc", Recommended, "demand", "程序兼容性助手，监视每个启动的程序", "老程序出问题时不再弹兼容性提示"),
    s("TrkWks", Recommended, "demand", "跟踪 NTFS 文件移动的链接", "移动文件后旧快捷方式可能找不到目标"),
    s("lfsvc", Recommended, "demand", "定位服务常驻", "需要定位的应用第一次会慢一点"),
    s("WSearch", Aggressive, "disabled", "搜索索引，后台读盘和占内存", "开始菜单和资源管理器搜索变慢，Outlook 搜索不能用"),
    s("Spooler", Aggressive, "disabled", "打印后台处理", "不能打印"),
    s("stisvc", Aggressive, "demand", "扫描仪和相机导入", "扫描仪第一次用会慢一点"),
    s("CDPSvc", Aggressive, "demand", "跨设备连接平台", "手机连接、附近共享可能不能用"),
    s("WbioSrvc", Aggressive, "demand", "Windows Hello 生物识别", "指纹或人脸登录第一次会慢"),
];

/// A scheduled task `rs-tune` turns off (disabled, not deleted), at or below its tier. Path as Task Scheduler shows it.
pub struct Task {
    pub path: &'static str,
    pub tier: Tier,
    pub why: &'static str,
    pub cost: &'static str,
}

const fn t(path: &'static str, tier: Tier, why: &'static str, cost: &'static str) -> Task {
    Task { path, tier, why, cost }
}

/// Sources for every line: docs/trim2.md. Telemetry and data collection first; nothing that maintains the disk, the TPM,
/// updates, security, restore points or game saves (`KEEP_TASKS`).
// alpha.135: every task here is in the scheduled-task table of Microsoft's "Optimizing Windows configuration for VDI
// desktops" (learn.microsoft.com/windows-server/remote/remote-desktop-services/remote-desktop-services-vdi-optimize-configuration,
// applies to Windows 10 and 11 too). ProgramDataUpdater, UsbCeip, the two Feedback Siuf tasks and MapsUpdateTask are not
// in that table and left.
pub const TASKS: &[Task] = &[
    t(
        r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser",
        Safe,
        "兼容性遥测（CompatTelRunner），空闲时大量读盘和占 CPU",
        "无",
    ),
    t(r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator", Safe, "客户体验改善计划：汇总并上传使用数据", "无"),
    t(r"\Microsoft\Windows\Autochk\Proxy", Safe, "上传 autochk 统计数据", "无"),
    t(r"\Microsoft\Windows\DiskDiagnostic\Microsoft-Windows-DiskDiagnosticDataCollector", Safe, "把磁盘和系统信息报告给微软", "无"),
    t(r"\Microsoft\Windows\Maps\MapsToastTask", Safe, "地图通知", "无"),
    t(r"\Microsoft\Windows\Windows Error Reporting\QueueReporting", Recommended, "处理排队的错误报告并上传", "崩溃报告不再自动发给微软"),
    t(r"\Microsoft\Windows\Diagnosis\RecommendedTroubleshootingScanner", Recommended, "后台检查推荐的疑难解答", "不再自动推荐疑难解答"),
    t(
        r"\Microsoft\Windows\Application Experience\StartupAppTask",
        Recommended,
        "扫描开机自启项，太多时弹通知",
        "没有“开机启动项太多”的提示",
    ),
    t(
        r"\Microsoft\Windows\Power Efficiency Diagnostics\AnalyzeSystem",
        Recommended,
        "空闲时分析耗电",
        "无（台式机）；笔记本少一个耗电报告",
    ),
    t(r"\Microsoft\Windows\Maintenance\WinSAT", Aggressive, "空闲维护时跑一遍显卡和磁盘评分", "Windows 体验指数不再更新"),
];

/// alpha.146: the scheduled-task table of the VDI guide (same page as TASKS' source), every name as written there.
pub const VDI_TASK_TABLE: [&str; 29] = [
    "MNO",
    "AnalyzeSystem",
    "Cellular",
    "Compatibility",
    "Consolidator",
    "Diagnostics",
    "FamilySafetyMonitor",
    "FamilySafetyRefreshTask",
    "MapsToastTask",
    "Microsoft-Windows-DiskDiagnosticDataCollector",
    "NotificationTask",
    "ProcessMemoryDiagnosticEvents",
    "Proxy",
    "QueueReporting",
    "RecommendedTroubleshootingScanner",
    "RegIdleBackup",
    "RunFullMemoryDiagnostic",
    "Scheduled",
    "ScheduledDefrag",
    "SilentCleanup",
    "SpeechModelDownloadTask",
    "Sqm-Tasks",
    "SR",
    "StartComponentCleanup",
    "StartupAppTask",
    "SyspartRepair",
    "WindowsActionDialog",
    "WinSAT",
    "XblGameSaveTask",
];

/// alpha.146: the names in that table rs-tune leaves, each with why; with TASKS this covers the whole table (tested).
pub const NOT_TAKEN_TASKS: &[(&str, &str)] = &[
    ("MNO", "mobile broadband account data; only does anything with a SIM modem"),
    ("Cellular", "cellular devices; only does anything with a SIM modem"),
    ("Diagnostics", "disk usage data for the storage page in Settings"),
    ("FamilySafetyMonitor", "Microsoft Family; in the Shell folder rs-tune never touches, the family-safety service group covers it"),
    ("FamilySafetyRefreshTask", "Microsoft Family; in the Shell folder rs-tune never touches, the family-safety service group covers it"),
    ("NotificationTask", "per-user web interactions; Microsoft gives no effect for turning it off"),
    ("ProcessMemoryDiagnosticEvents", "memory diagnostics after a crash"),
    ("RunFullMemoryDiagnostic", "memory diagnostics after a crash"),
    ("RegIdleBackup", "registry backup"),
    ("Scheduled", "Windows' own maintenance checks"),
    ("ScheduledDefrag", "SSD TRIM and defrag"),
    ("SilentCleanup", "disk cleanup when space runs low"),
    ("SpeechModelDownloadTask", "speech models for voice typing and voice access"),
    ("Sqm-Tasks", "reads TPM, Secure Boot and Measured Boot state; WinRust leaves boot security alone"),
    ("SR", "restore points"),
    ("StartComponentCleanup", "cleans up after Windows updates"),
    ("SyspartRepair", "repairs the system partition"),
    ("WindowsActionDialog", "location notification; location is in the sensors service group"),
    ("XblGameSaveTask", "Xbox cloud game saves"),
];

/// Task folders `rs-tune` never touches, with the reason. A task under one of them in `TASKS` is a bug.
/// alpha.215: Task Scheduler's trigger types (TASK_TRIGGER_TYPE2) as short words.
pub fn trigger_kind(t: i32) -> &'static str {
    match t {
        0 => "event",
        1 => "time",
        2 => "daily",
        3 => "weekly",
        4 => "monthly",
        5 => "monthly-dow",
        6 => "idle",
        7 => "registration",
        8 => "boot",
        9 => "logon",
        11 => "session-change",
        12 => "custom",
        _ => "other",
    }
}

/// alpha.235: whether a task's triggers (as `rs-tune tasks` writes them) start it on their own (a time, boot, logon,
/// idle or sign-in change) rather than only on an event or when something asks for it; those are the ones that can run
/// while nobody asked, so the ones to look at first.
pub fn self_starting(kinds: &str) -> bool {
    kinds.split(',').any(|k| {
        matches!(
            k.trim(),
            "time" | "daily" | "weekly" | "monthly" | "monthly-dow" | "idle" | "registration" | "boot" | "logon" | "session-change"
        )
    })
}

/// alpha.242: when a task last ran, from its LastRunTime and now (both OLE dates, days since 1899-12-30): "never" for a
/// task that has not run (Task Scheduler gives a date before 2000 then), "today", or "N d ago".
pub fn ran_word(last: Option<f64>, now: f64) -> String {
    match last {
        Some(l) if l > 36526.0 => match (now - l).floor() {
            d if d < 1.0 => "today".into(),
            d => format!("{d:.0} d ago"),
        },
        _ => "never".into(),
    }
}

/// alpha.243: from `rs-tune tasks --untested --own` output, the task paths that ran today or fewer than 7 days ago.
pub fn ran_this_week(out: &str) -> Vec<String> {
    out.lines()
        .filter(|l| l.starts_with("untested "))
        .filter_map(|l| {
            let i = l.find(r"\")?;
            let (head, path) = l.split_at(i);
            let recent = head.contains(" today ")
                || head
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .windows(3)
                    .any(|w| w[1] == "d" && w[2] == "ago" && w[0].parse::<u32>().is_ok_and(|d| d < 7));
            recent.then(|| path.trim().to_string())
        })
        .collect()
}

/// Now as an OLE date (days since 1899-12-30), for `ran_word`.
pub fn ole_now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() / 86400.0 + 25569.0)
}

/// alpha.215: what rs-tune does with a task: the tier that disables it, kept (and why), or untested.
pub fn task_class(path: &str) -> String {
    if let Some(t) = TASKS.iter().find(|t| t.path.eq_ignore_ascii_case(path)) {
        return format!("rs-tune {}", t.tier.name());
    }
    match KEEP_TASKS.iter().find(|k| path.to_ascii_lowercase().starts_with(&k.0.to_ascii_lowercase())) {
        Some((_, why)) => format!("kept: {why}"),
        // alpha.217: a task outside \Microsoft\ was put there by an installed program (an updater, a launcher):
        // its own settings or uninstalling it decide, not rs-tune
        None if !path.to_ascii_lowercase().starts_with(r"\microsoft\") => "not Windows (an app's)".into(),
        // alpha.236: a task from Microsoft's VDI table that rs-tune looked at and left on (NOT_TAKEN_TASKS, by its
        // name) was shown as untested; it is kept, with the reason written there
        None => match vdi_kept(path) {
            Some(why) => format!("kept: {why}"),
            None => follows_service(path).unwrap_or_else(|| "untested".into()),
        },
    }
}

/// alpha.249: task folders that belong to one service's feature (the folder is named for it): such a task does its work
/// through that service, so it goes with what is decided for the service (an rs-vhd group from Microsoft's IoT "OK to
/// disable" list, or a service kept on purpose) rather than on its own.
const TASK_SERVICE: &[(&str, &str)] = &[
    (r"\Microsoft\Windows\Work Folders\", "workfolderssvc"),
    (r"\Microsoft\Windows\Printing\", "Spooler"),
    (r"\Microsoft\Windows\Ras\", "RasMan"),
    (r"\Microsoft\Windows\UPnP\", "upnphost"),
    (r"\Microsoft\Windows\Windows Media Sharing\", "WMPNetworkSvc"),
    (r"\Microsoft\Windows\PushToInstall\", "PushToInstall"),
    // alpha.250: Performance Logs and Alerts, and the Program Compatibility Assistant's own database task
    (r"\Microsoft\Windows\PLA\", "pla"),
    (r"\Microsoft\Windows\Application Experience\PcaPatchDbTask", "PcaSvc"),
];

fn follows_service(path: &str) -> Option<String> {
    let low = path.to_ascii_lowercase();
    let svc = TASK_SERVICE.iter().find(|t| low.starts_with(&t.0.to_ascii_lowercase()))?.1;
    if let Some(g) = crate::inventory::GROUPS.iter().find(|g| g.services.iter().any(|s| s.eq_ignore_ascii_case(svc))) {
        return Some(format!("follows {svc} (rs-vhd group {})", g.name));
    }
    if let Some(t) = SERVICES.iter().find(|t| t.name.eq_ignore_ascii_case(svc)) {
        return Some(format!("follows {svc} (rs-tune {}: {})", t.tier.name(), t.to));
    }
    if crate::inventory::DONT_DISABLE.iter().any(|d| d.eq_ignore_ascii_case(svc)) {
        return Some(format!("kept: follows {svc} (Microsoft: don't disable)"));
    }
    crate::inventory::NOT_TAKEN.iter().find(|n| n.0.eq_ignore_ascii_case(svc)).map(|n| format!("kept: follows {svc}: {}", n.1))
}

/// alpha.236: the reason from `NOT_TAKEN_TASKS` for a task path, matched by the task's own name; the two names that
/// could be other tasks' too must also be in the folder the VDI table means.
fn vdi_kept(path: &str) -> Option<&'static str> {
    let low = path.to_ascii_lowercase();
    let name = low.rsplit('\\').next()?;
    NOT_TAKEN_TASKS
        .iter()
        .find(|t| {
            t.0.eq_ignore_ascii_case(name)
                && match name {
                    "diagnostics" => low.contains(r"\diskfootprint\"),
                    "scheduled" => low.contains(r"\diagnosis\"),
                    _ => true,
                }
        })
        .map(|t| t.1)
}

pub const KEEP_TASKS: &[(&str, &str)] = &[
    (r"\Microsoft\Windows\Defrag\", "SSD TRIM / defrag"),
    (r"\Microsoft\Windows\TPM\", "anti-cheat (TPM)"),
    (r"\Microsoft\Windows\WindowsUpdate\", "Windows Update"),
    (r"\Microsoft\Windows\UpdateOrchestrator\", "Windows Update"),
    (r"\Microsoft\Windows\InstallService\", "Windows Update, Store"),
    (r"\Microsoft\Windows\Windows Defender\", "security"),
    (r"\Microsoft\Windows\SystemRestore\", "restore points"),
    (r"\Microsoft\Windows\Time Synchronization\", "clock (sign-in, anti-cheat)"),
    (r"\Microsoft\Windows\XblGameSave\", "Xbox game saves"),
    (r"\Microsoft\XblGameSave\", "Xbox game saves"),
    (r"\Microsoft\Windows\Plug and Play\", "devices"),
    (r"\Microsoft\Windows\Shell\", "desktop"),
    // alpha.216: more of what Windows needs to stay working, safe and up to date (kept, so `rs-tune tasks` leaves fewer
    // to look at; nothing here is ever disabled)
    (r"\Microsoft\Windows\BitLocker\", "BitLocker"),
    (r"\Microsoft\Windows\CertificateServicesClient\", "certificates (sign-in, TLS)"),
    (r"\Microsoft\Windows\Chkdsk\", "disk checks"),
    (r"\Microsoft\Windows\Servicing\", "Windows Update (component servicing)"),
    (r"\Microsoft\Windows\WaaSMedic\", "Windows Update"),
    (r"\Microsoft\Windows\Device Setup\", "drivers for new devices"),
    (r"\Microsoft\Windows\Registry\", "registry backup"),
    (r"\Microsoft\Windows\WindowsColorSystem\", "monitor colour profiles"),
    (r"\Microsoft\Windows\Bluetooth\", "devices"),
    // alpha.217: seen in `rs-tune tasks` on the CI VM, all part of how Windows runs games, input, licensing or security
    (r"\Microsoft\Windows\DirectX\", "DirectX (graphics adapter cache and shader database for games)"),
    (r"\Microsoft\Windows\TextServicesFramework\", "text input and IME"),
    (r"\Microsoft\Windows\input\", "input settings"),
    (r"\Microsoft\Windows\SoftwareProtectionPlatform\", "Windows activation"),
    (r"\Microsoft\Windows\License Manager\", "Store app licences"),
    (r"\Microsoft\Windows\RecoveryEnvironment\", "Windows recovery (WinRE)"),
    (r"\Microsoft\Windows\Windows Filtering Platform\", "firewall"),
    (r"\Microsoft\Windows\ExploitGuard\", "security"),
    (r"\Microsoft\Windows\AppID\", "security (app control)"),
    (r"\Microsoft\Windows\Hotpatch\", "Windows Update"),
    (r"\Microsoft\Windows\Time Zone\", "clock"),
    (r"\Microsoft\Windows\BrokerInfrastructure\", "background tasks of apps"),
    (r"\Microsoft\Windows\StateRepository\", "Store app registrations"),
    (r"\Microsoft\Windows\capabilityaccessmanager\", "app permissions (camera, microphone)"),
    (r"\Microsoft\Windows\Kernel\", "kernel"),
    (r"\Microsoft\Windows\International\", "language settings"),
    (r"\Microsoft\Windows\LanguageComponentsInstaller\", "language settings"),
    (r"\Microsoft\Windows\MUI\", "language settings"),
    // alpha.223: third batch from the CI VM's list: networking, storage, Task Manager and security
    (r"\Microsoft\Windows\Wininet\", "networking (internet cache)"),
    (r"\Microsoft\Windows\WlanSvc\", "Wi-Fi"),
    (r"\Microsoft\Windows\WwanSvc\", "mobile broadband"),
    (r"\Microsoft\Windows\Network Connectivity Status Indicator\", "networking (connection status)"),
    (r"\Microsoft\Windows\SpacePort\", "storage (Storage Spaces)"),
    (r"\Microsoft\Windows\Storage Tiers Management\", "storage"),
    (r"\Microsoft\Windows\Task Manager\", "Task Manager"),
    (r"\Microsoft\Windows\EDP\", "security (data protection)"),
    (r"\Microsoft\Windows\PCRPF\", "security (TPM measurements for BitLocker)"),
    (r"\Microsoft\Windows\Management\Provisioning\", "device setup"),
];

/// A documented policy value `rs-tune` sets (REG_DWORD). Sources: docs/trim2.md.
pub struct Policy {
    pub key: &'static str,
    pub name: &'static str,
    pub value: u32,
    pub tier: Tier,
    pub why: &'static str,
    pub cost: &'static str,
}

pub const POLICIES: &[Policy] = &[
    Policy {
        key: r"HKLM\SOFTWARE\Policies\Microsoft\Edge",
        name: "StartupBoostEnabled",
        value: 0,
        tier: Recommended,
        why: "Edge 开机和空闲时预先启动进程",
        cost: "Edge 第一次打开慢一点；Edge 设置里会显示“由你的组织管理”",
    },
    Policy {
        key: r"HKLM\SOFTWARE\Policies\Microsoft\Edge",
        name: "BackgroundModeEnabled",
        value: 0,
        tier: Recommended,
        why: "关掉 Edge 后它的进程仍在后台运行",
        cost: "关掉 Edge 后扩展不再在后台运行；同样显示“由你的组织管理”",
    },
    Policy {
        key: r"HKLM\SOFTWARE\Policies\Microsoft\Dsh",
        name: "AllowNewsAndInterests",
        value: 0,
        tier: Recommended,
        why: "小组件面板和它的后台进程（Widgets、WidgetService）",
        cost: "任务栏没有小组件",
    },
    // alpha.198: Windows' own Group Policy (GameDVR.admx, Windows Components > Windows Game Recording and Broadcasting).
    // rs-replay does the recording and rs-replay shot the screenshots, so Game Bar's capture is a second recorder.
    Policy {
        key: r"HKLM\SOFTWARE\Policies\Microsoft\Windows\GameDVR",
        name: "AllowGameDVR",
        value: 0,
        tier: Recommended,
        why: "Xbox Game Bar 的录制和截图（后台录制、Win+Alt+R、Win+Alt+PrtSc）；WinRust 用 rs-replay 录和截图",
        cost: "Game Bar 不能录屏和截图（它的其他小部件还在）；游戏模式和反作弊不受影响",
    },
];

/// Scheduled tasks the tier would disable: those that exist and are enabled now (`enabled` = None when missing).
pub fn plan_tasks(tier: Tier, enabled: impl Fn(&str) -> Option<bool>) -> Vec<&'static Task> {
    TASKS.iter().filter(|x| x.tier <= tier && enabled(x.path) == Some(true)).collect()
}

/// Policies the tier would set: those whose current value (None = not set) differs from the target.
pub fn plan_policies(tier: Tier, current: impl Fn(&str, &str) -> Option<u32>) -> Vec<&'static Policy> {
    POLICIES.iter().filter(|p| p.tier <= tier && current(p.key, p.name) != Some(p.value)).collect()
}

/// The task journal: one `task|<path>` line per task rs-tune disabled (it was enabled; restore enables it again).
pub fn task_line(path: &str) -> Option<String> {
    (!path.contains(['\r', '\n', '|'])).then(|| format!("task|{path}"))
}

/// Every recorded task path, oldest first; Err(line number) for a malformed line.
pub fn parse_tasks(text: &str) -> Result<Vec<String>, usize> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| l.trim_end_matches('\r').strip_prefix("task|").filter(|p| p.starts_with('\\')).map(str::to_owned).ok_or(i + 1))
        .collect()
}

/// Task Manager's on/off for a startup entry, from its StartupApproved value (missing = on). The first byte is even when
/// the entry is on (02, 06) and odd when the user turned it off (03, 07).
pub fn startup_on(approved: Option<&[u8]>) -> bool {
    approved.and_then(|b| b.first()).is_none_or(|b| b & 1 == 0)
}

/// Services the tool never changes, with the reason. Any service on this list in `SERVICES` is a bug.
pub const KEEP: &[(&str, &str)] = &[
    ("vgc", "Riot Vanguard"),
    ("vgk", "Riot Vanguard"),
    ("EasyAntiCheat", "Easy Anti-Cheat"),
    ("EasyAntiCheat_EOS", "Easy Anti-Cheat"),
    ("BEService", "BattlEye"),
    ("FACEIT", "FACEIT"),
    ("Audiosrv", "audio"),
    ("AudioEndpointBuilder", "audio"),
    ("hidserv", "input"),
    ("TabletInputService", "IME, touch keyboard"),
    ("TextInputManagementService", "IME"),
    ("XboxGipSvc", "Xbox controllers"),
    ("XblAuthManager", "Xbox / Game Pass games"),
    ("XblGameSave", "Xbox / Game Pass games"),
    ("XboxNetApiSvc", "Xbox / Game Pass games"),
    ("GamingServices", "Xbox / Game Pass games"),
    ("NVDisplay.ContainerLocalSystem", "NVIDIA driver"),
    ("AMD External Events Utility", "AMD driver"),
    ("Dhcp", "network"),
    ("Dnscache", "network"),
    ("NlaSvc", "network"),
    ("netprofm", "network"),
    ("WlanSvc", "network"),
    ("mpssvc", "firewall"),
    ("WinDefend", "security"),
    ("wscsvc", "security"),
    ("SecurityHealthService", "security"),
    ("wuauserv", "Windows Update"),
    ("UsoSvc", "Windows Update"),
    ("BITS", "Windows Update"),
    ("TrustedInstaller", "Windows Update"),
    ("Schedule", "system"),
    ("RpcSs", "system"),
    ("DcomLaunch", "system"),
    ("ProfSvc", "system"),
    ("PlugPlay", "system"),
    ("Power", "system"),
    ("Themes", "desktop"),
    ("Winmgmt", "system, anti-cheat checks"),
    ("TPM", "anti-cheat (TPM)"),
    ("tbs", "anti-cheat (TPM)"),
];

/// What anti-cheat (Vanguard and the like) depends on, read by `rs-tune check`. Nothing in this project may turn any of it off.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Guard {
    pub secure_boot: bool,
    /// Memory integrity (HVCI) running.
    pub hvci: bool,
    /// Virtualization-based security's isolated user mode running.
    pub vbs: bool,
    pub tpm2: bool,
    pub test_signing: bool,
    pub kernel_debug: bool,
}

const CI_TESTSIGN: u32 = 0x02;
const CI_DEBUGMODE: u32 = 0x80;
const CI_HVCI_KMCI: u32 = 0x400;
const CI_HVCI_IUM: u32 = 0x2000;

impl Guard {
    /// From SystemCodeIntegrityInformation's options, the Secure Boot state and the TPM version.
    pub fn new(ci_options: u32, secure_boot: bool, tpm2: bool) -> Guard {
        Guard {
            secure_boot,
            hvci: ci_options & CI_HVCI_KMCI != 0,
            vbs: ci_options & CI_HVCI_IUM != 0,
            tpm2,
            test_signing: ci_options & CI_TESTSIGN != 0,
            kernel_debug: ci_options & CI_DEBUGMODE != 0,
        }
    }

    fn fields(&self) -> [(&'static str, bool); 6] {
        [
            ("secure_boot", self.secure_boot),
            ("hvci", self.hvci),
            ("vbs", self.vbs),
            ("tpm2", self.tpm2),
            ("test_signing", self.test_signing),
            ("kernel_debug", self.kernel_debug),
        ]
    }

    pub fn line(&self) -> String {
        self.fields().iter().map(|(k, v)| format!("{k}={}", if *v { "on" } else { "off" })).collect::<Vec<_>>().join(" ")
    }

    pub fn parse(l: &str) -> Option<Guard> {
        let mut g = Guard::default();
        for kv in l.split_whitespace() {
            let (k, v) = kv.split_once('=')?;
            let on = match v {
                "on" => true,
                "off" => false,
                _ => return None,
            };
            match k {
                "secure_boot" => g.secure_boot = on,
                "hvci" => g.hvci = on,
                "vbs" => g.vbs = on,
                "tpm2" => g.tpm2 = on,
                "test_signing" => g.test_signing = on,
                "kernel_debug" => g.kernel_debug = on,
                _ => return None,
            }
        }
        Some(g)
    }

    /// Problems for anti-cheat now, and compared with `before` (the state when the first change was applied).
    pub fn problems(&self, before: Option<Guard>) -> Vec<String> {
        let mut p = vec![];
        if self.test_signing {
            p.push("test signing is on (anti-cheat refuses to run)".to_owned());
        }
        if self.kernel_debug {
            p.push("kernel debugging is on (anti-cheat refuses to run)".to_owned());
        }
        if let Some(b) = before {
            for ((k, was), (_, now)) in b.fields().iter().zip(self.fields()).take(4) {
                if *was && !now {
                    p.push(format!("{k} was on before rs-tune and is off now"));
                }
            }
        }
        p
    }
}

fn rank(mode: &str) -> u8 {
    match mode {
        "auto" => 3,
        "delayed-auto" => 2,
        "demand" => 1,
        _ => 0, // disabled
    }
}

/// What applying `tier` would change: `(service, current mode)` for each listed service at or below the tier that exists
/// and starts more readily than its target. A service already as quiet as (or quieter than) its target is left alone.
pub fn plan(tier: Tier, current: impl Fn(&str) -> Option<String>) -> Vec<(&'static Svc, String)> {
    SERVICES.iter().filter(|s| s.tier <= tier).filter_map(|s| current(s.name).filter(|m| rank(m) > rank(s.to)).map(|m| (s, m))).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn vdi_table_decided() {
        use super::*;
        for n in VDI_TASK_TABLE {
            let taken = TASKS.iter().any(|t| t.path.rsplit('\\').next().unwrap().contains(n));
            let left = NOT_TAKEN_TASKS.iter().any(|t| t.0 == n);
            assert!(taken != left, "{n}: taken {taken}, left {left}");
        }
        assert!(NOT_TAKEN_TASKS.iter().all(|t| VDI_TASK_TABLE.contains(&t.0)));
    }

    use super::*;

    #[test]
    fn never_touches_kept_services() {
        for s in SERVICES {
            assert!(!KEEP.iter().any(|(k, _)| k.eq_ignore_ascii_case(s.name)), "{} is on the keep list", s.name);
            assert!(["demand", "disabled"].contains(&s.to), "{}", s.name);
        }
        let mut names: Vec<_> = SERVICES.iter().map(|s| s.name.to_lowercase()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), SERVICES.len(), "a service is listed twice");
        for s in SERVICES.iter().filter(|s| s.name != "WerSvc") {
            assert!(OK_TO_DISABLE.contains(&s.name), "{}: not \"OK to disable\" in Microsoft's guidance", s.name);
        }
        for s in SERVICES.iter().filter(|s| s.to == "disabled") {
            assert!(
                !crate::inventory::DONT_DISABLE.iter().any(|d| d.eq_ignore_ascii_case(s.name)),
                "{}: Microsoft says don't disable",
                s.name
            );
        }
    }

    #[test]
    fn plan_is_cumulative_and_never_loosens() {
        let cur = |n: &str| match n {
            "DiagTrack" => Some("auto".to_owned()),
            "WerSvc" => Some("disabled".to_owned()), // quieter than its target: untouched
            "PcaSvc" => Some("auto".to_owned()),
            "WSearch" => Some("auto".to_owned()),
            _ => None,
        };
        let names = |t| plan(t, cur).iter().map(|(s, _)| s.name).collect::<Vec<_>>();
        assert_eq!(names(Safe), ["DiagTrack"]);
        assert_eq!(names(Recommended), ["DiagTrack", "PcaSvc"]);
        assert_eq!(names(Aggressive), ["DiagTrack", "PcaSvc", "WSearch"]);
        assert_eq!(plan(Safe, cur)[0].1, "auto");
        assert_eq!(Tier::parse("recommended"), Some(Recommended));
        assert_eq!(Tier::parse("max"), None);
    }

    #[test]
    fn tasks_and_policies() {
        for x in TASKS {
            assert!(x.path.starts_with(r"\Microsoft\Windows\"), "{}", x.path);
            for (k, why) in KEEP_TASKS {
                assert!(!x.path.to_lowercase().starts_with(&k.to_lowercase()), "{} is kept ({why})", x.path);
            }
            assert_eq!(parse_tasks(&task_line(x.path).unwrap()), Ok(vec![x.path.to_owned()]));
        }
        let on = |p: &str| match p {
            r"\Microsoft\Windows\Autochk\Proxy" => Some(true),
            r"\Microsoft\Windows\Maps\MapsToastTask" => Some(false), // already off: untouched
            r"\Microsoft\Windows\Maintenance\WinSAT" => Some(true),
            _ => None,
        };
        let names = |t| plan_tasks(t, on).iter().map(|x| x.path).collect::<Vec<_>>();
        assert_eq!(names(Safe), [r"\Microsoft\Windows\Autochk\Proxy"]);
        assert_eq!(names(Aggressive).len(), 2);
        let cur = |_: &str, n: &str| (n == "StartupBoostEnabled").then_some(0);
        assert!(plan_policies(Safe, cur).is_empty());
        assert_eq!(
            plan_policies(Recommended, cur).iter().map(|p| p.name).collect::<Vec<_>>(),
            ["BackgroundModeEnabled", "AllowNewsAndInterests", "AllowGameDVR"]
        );
        assert_eq!(parse_tasks("task|\\A\\B\r\n\ntask|\\C\n"), Ok(vec![r"\A\B".to_owned(), r"\C".to_owned()]));
        assert_eq!(parse_tasks("task|\\A\nsvc|x|auto\n"), Err(2));
        assert_eq!(task_line("\\a|b"), None);
        assert!(startup_on(None) && startup_on(Some(&[2, 0])) && startup_on(Some(&[6])));
        assert!(!startup_on(Some(&[3, 0])) && !startup_on(Some(&[7])));
    }

    #[test]
    fn task_classes() {
        assert_eq!(task_class(r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator"), "rs-tune safe");
        assert_eq!(task_class(r"\Microsoft\Windows\TPM\Tpm-Maintenance"), "kept: anti-cheat (TPM)");
        assert_eq!(task_class(r"\Vendor\Updater"), "not Windows (an app's)");
        assert_eq!(task_class(r"\Microsoft\Windows\Flighting\OneSettings\RefreshCache"), "untested");
        assert!(task_class(r"\Microsoft\Windows\DiskFootprint\Diagnostics").starts_with("kept: disk usage"));
        assert!(task_class(r"\Microsoft\Windows\Location\WindowsActionDialog").starts_with("kept: location"));
        assert_eq!(task_class(r"\Microsoft\Windows\Other\Diagnostics"), "untested");
        assert_eq!(task_class(r"\Microsoft\Windows\Printing\PrintJobCleanupTask"), "follows Spooler (rs-vhd group printing)");
        assert!(task_class(r"\Microsoft\Windows\PushToInstall\LoginCheck").starts_with("kept: follows PushToInstall: Store"));
        assert_eq!(task_class(r"\Microsoft\Windows\PLA\GAEvents"), "kept: follows pla (Microsoft: don't disable)");
        assert_eq!(task_class(r"\Microsoft\Windows\Application Experience\PcaPatchDbTask"), "follows PcaSvc (rs-tune recommended: demand)");
        assert!(TASK_SERVICE.iter().all(|t| follows_service(&format!("{}x", t.0)).is_some()), "every task folder's service is decided");
        assert!(task_class(r"\Microsoft\Windows\DirectX\DXGIAdapterCache").starts_with("kept: DirectX"));
        assert_eq!(trigger_kind(9), "logon");
        assert!(self_starting("custom,daily") && self_starting("logon") && self_starting("registration,boot"));
        assert_eq!((ran_word(Some(46000.5), 46000.9), ran_word(Some(46000.0), 46003.2)), ("today".into(), "3 d ago".into()));
        let out = "header\n\nuntested                 daily                  today      \\Microsoft\\Windows\\A\\B\nuntested                 logon                  12 d ago   \\Microsoft\\Windows\\C\nuntested                 boot                   3 d ago    \\Microsoft\\Windows\\D\n";
        assert_eq!(ran_this_week(out), vec![r"\Microsoft\Windows\A\B".to_string(), r"\Microsoft\Windows\D".to_string()]);
        assert_eq!((ran_word(Some(0.0), 46000.0), ran_word(None, 46000.0)), ("never".into(), "never".into()));
        assert!(!self_starting("on demand") && !self_starting("custom,custom") && !self_starting("event"));
    }

    #[test]
    fn guard_line_and_problems() {
        let g = Guard::new(0x01 | 0x400 | 0x2000, true, true);
        assert!(g.hvci && g.vbs && !g.test_signing);
        assert_eq!(g.line(), "secure_boot=on hvci=on vbs=on tpm2=on test_signing=off kernel_debug=off");
        assert_eq!(Guard::parse(&g.line()), Some(g));
        assert!(g.problems(Some(g)).is_empty());
        let off = Guard { hvci: false, ..g };
        assert_eq!(off.problems(Some(g)), ["hvci was on before rs-tune and is off now"]);
        assert!(off.problems(None).is_empty(), "off without a baseline is how the machine came, not a regression");
        assert_eq!(Guard::new(0x02 | 0x80, false, false).problems(None).len(), 2);
        assert_eq!(Guard::parse("hvci=maybe"), None);
    }
}
