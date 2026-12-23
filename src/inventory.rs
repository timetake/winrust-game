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
            None => svcs.iter().filter(|s| is(&s.name, &n)).collect(),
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
/// alpha.124: services Microsoft's "Guidance on disabling system services on Windows IoT Enterprise"
/// (learn.microsoft.com/windows/iot/iot-enterprise/optimize/services) marks "Don't disable", that are not already on
/// rs-tune's KEEP list. Found by alpha.123's untested list, which showed them as candidates. alpha.133: the whole
/// "Don't disable" column of that page (91 services in table order, per-user services by their base name); alpha.124
/// had taken only 16 of them.
pub const DONT_DISABLE: &[&str] = &[
    "AarSvc",
    "AppIDSvc",
    "Appinfo",
    "AppReadiness",
    "AssignedAccessManagerSvc",
    "BDESVC",
    "BFE",
    "BrokerInfrastructure",
    "CertPropSvc",
    "COMSysApp",
    "CoreMessagingRegistrar",
    "CredentialEnrollmentManagerUserSvc",
    "CryptSvc",
    "DcomLaunch",
    "DeviceInstall",
    "DevQueryBroker",
    "Dhcp",
    "diagnosticshub.standardcollector.service",
    "diagsvc",
    "DispBrokerDesktopSvc",
    "DisplayEnhancementService",
    "Dnscache",
    "DoSvc",
    "DPS",
    "DsmSvc",
    "DsSvc",
    "DusmSvc",
    "edgeupdate",
    "edgeupdatem",
    "EFS",
    "embeddedmode",
    "EventLog",
    "EventSystem",
    "fhsvc",
    "FontCache",
    "gpsvc",
    "GraphicsPerfSvc",
    "hidserv",
    "IKEEXT",
    "KeyIso",
    "KtmRm",
    "LanmanWorkstation",
    "LSM",
    "LxpSvc",
    "mpssvc",
    "msiserver",
    "Netman",
    "NetSetupSvc",
    "PerfHost",
    "pla",
    "PolicyAgent",
    "Power",
    "ProfSvc",
    "RemoteRegistry",
    "RpcEptMapper",
    "RpcSs",
    "SamSs",
    "Schedule",
    "seclogon",
    "SecurityHealthService",
    "Sense",
    "SessionEnv",
    "SgrmBroker",
    "SharedRealitySvc",
    "sppsvc",
    "StateRepository",
    "svsvc",
    "SysMain",
    "SystemEventsBroker",
    "TermService",
    "TimeBrokerSvc",
    "TrustedInstaller",
    "UmRdpService",
    "UserManager",
    "UsoSvc",
    "VaultSvc",
    "W32Time",
    "WaaSMedicSvc",
    "WdiSystemHost",
    "WdNisSvc",
    "Wecsvc",
    "WerSvc",
    "WinDefend",
    "WinHttpAutoProxySvc",
    "Winmgmt",
    "WinRM",
    "WManSvc",
    "wmiApSrv",
    "WpnService",
    "WpnUserService",
    "wscsvc",
];

/// A service name or a per-user instance of it (`WpnUserService_3f2a1`).
fn is(svc: &str, name: &str) -> bool {
    let (a, b) = (svc.as_bytes(), name.as_bytes());
    a.eq_ignore_ascii_case(b) || a.len() > b.len() + 1 && a[..b.len()].eq_ignore_ascii_case(b) && a[b.len()] == b'_'
}

pub fn min_set(svcs: &[Svc], keep: &[(&str, &str)]) -> (Vec<(String, String)>, Vec<String>) {
    let mut kept: Vec<(String, String)> = vec![];
    // seeds first, then what they need, so each name carries the first reason found
    let mut todo: std::collections::VecDeque<(String, String)> = svcs
        .iter()
        .filter(|s| s.driver() && s.start <= 1)
        .map(|s| (s.name.clone(), "boot or system-start driver".to_string()))
        .chain(keep.iter().map(|(n, why)| (n.to_string(), why.to_string())))
        .chain(DONT_DISABLE.iter().map(|n| (n.to_string(), "Microsoft IoT Enterprise services guidance: Don't disable".to_string())))
        .collect();
    while let Some((n, why)) = todo.pop_front() {
        let found: Vec<&Svc> = match n.strip_prefix("group:") {
            Some(g) => svcs.iter().filter(|s| s.group.eq_ignore_ascii_case(g)).collect(),
            None => svcs.iter().filter(|s| is(&s.name, &n)).collect(),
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

/// M3: a set of services tried off together in an offline image, then on the machine. Every name is listed as
/// "OK to disable" in Microsoft's "Guidance on disabling system services on Windows IoT Enterprise"
/// (learn.microsoft.com/windows/iot/iot-enterprise/optimize/services); `cost` is what stops working.
pub struct Group {
    pub name: &'static str,
    pub why: &'static str,
    pub cost: &'static str,
    pub services: &'static [&'static str],
}

const fn g(name: &'static str, why: &'static str, cost: &'static str, services: &'static [&'static str]) -> Group {
    Group { name, why, cost, services }
}

pub const GROUPS: &[Group] = &[
    g(
        "hyperv-guest",
        "Hyper-V 虚拟机里才用的客户机服务",
        "本机装进 Hyper-V 虚拟机运行时，关机、对时、心跳不能用",
        &["vmickvpexchange", "vmicguestinterface", "vmicshutdown", "vmicheartbeat", "vmicvmsession", "vmicrdv", "vmictimesync", "vmicvss"],
    ),
    g("printing", "打印", "不能打印，看不到打印机", &["Spooler", "PrintNotify", "PrintWorkflowUserSvc"]),
    g(
        "fax-phone",
        "传真、电话、短信路由",
        "不能收发传真；手机连接里的通话和短信不能用",
        &["Fax", "TapiSrv", "PhoneSvc", "SmsRouter", "MessagingService"],
    ),
    g(
        "dial-up-vpn",
        "拨号和系统自带 VPN",
        "Windows 设置里的 VPN 和拨号连接不能用（自带服务的 VPN 软件一般不受影响）",
        &["RasAuto", "RasMan", "SstpSvc"],
    ),
    g(
        "peer-discovery",
        "局域网设备发现和点对点网络",
        "资源管理器的“网络”里看不到别的设备；通过 Windows UPnP 接口开路由器端口的程序可能打不开端口",
        &["PNRPsvc", "p2psvc", "p2pimsvc", "PNRPAutoReg", "SSDPSRV", "upnphost", "fdPHost", "FDResPub", "lltdsvc"],
    ),
    g(
        "sensors",
        "传感器和定位",
        "自动亮度、旋转屏幕和定位不能用（台式机通常没有这些传感器）",
        &["SensorDataService", "SensrSvc", "SensorService", "lfsvc"],
    ),
    g("smart-card", "智能卡", "智能卡和读卡器登录不能用", &["SCardSvr", "ScDeviceEnum", "SCPolicySvc"]),
    g("wallet-nfc", "支付和 NFC", "NFC 支付不能用", &["SEMgrSvc", "WalletService"]),
    g(
        "enterprise",
        "公司网络才用的功能：域登录、脱机文件、分支缓存、iSCSI、WebDAV 等",
        "不能加入域或用域账户登录；脱机文件、iSCSI 磁盘、映射 WebDAV 网络驱动器不能用",
        &[
            "AppMgmt",
            "EntAppSvc",
            "MSiSCSI",
            "Netlogon",
            "CscService",
            "PeerDistSvc",
            "shpamsvc",
            "SNMPTRAP",
            "RpcLocator",
            "MSDTC",
            "WebClient",
            "AxInstSV",
        ],
    ),
    g(
        "telemetry-demo",
        "遥测、展示机、预览体验、离线地图、物联网路由",
        "不能加入预览体验计划；离线地图不自动更新",
        &["DiagTrack", "RetailDemo", "wisvc", "MapsBroker", "AJRouter"],
    ),
    // alpha.125: both "OK to disable" in the same guidance; found by alpha.123's untested list
    g(
        "file-sharing",
        "把本机的文件夹和打印机共享给别的电脑、跨网络跟踪快捷方式指向的文件",
        "别的电脑打不开这台电脑共享的文件夹；本机访问别人的共享不受影响（那是 Workstation 服务）",
        &["LanmanServer", "TrkWks"],
    ),
    // alpha.131: "OK to disable" in the same guidance; left over in alpha.127's untested list
    g(
        "autoplay",
        "插入 U 盘、光盘、手机时弹出“自动播放”的选择框",
        "插入设备不再弹出自动播放框，要自己打开文件资源管理器去找；设备本身照常能用",
        &["ShellHWDetection"],
    ),
    // alpha.136: four more groups, all "OK to disable" in the same guidance (OK_TO_DISABLE_ALL below)
    g(
        "mixed-reality",
        "Windows 混合现实（头显）：感知模拟、空间数据、空间音效",
        "Windows Mixed Reality 头显和混合现实门户不能用（拿这类头显玩 SteamVR 也不行）",
        &["perceptionsimulation", "spectrum", "VacSvc"],
    ),
    g(
        "mobile-broadband",
        "插 SIM 卡的蜂窝网络（4G/5G 网卡、eSIM）",
        "带 SIM 卡的笔记本不能用蜂窝上网和 eSIM，也不能按蜂窝网络对时；有线和 Wi-Fi 不受影响",
        &["WwanSvc", "wlpasvc", "autotimesvc", "IpxlatCfgSvc"],
    ),
    g(
        "hotspot-media",
        "把本机开成移动热点，以及 Windows Media Player 向局域网共享媒体库",
        "不能把电脑开成 Wi-Fi 热点；媒体库不能共享给局域网里的电视和音箱",
        &["icssvc", "WMPNetworkSvc"],
    ),
    g(
        "backup-sync",
        "Windows 备份和还原（Windows 7 版）、工作文件夹同步",
        "旧版“备份和还原”做不了备份；公司的工作文件夹不同步；文件历史记录、OneDrive、系统还原点不受影响",
        &["SDRSVC", "workfolderssvc"],
    ),
    // alpha.145: Microsoft Family's limits; the Family app itself is already in --trim
    g(
        "family-safety",
        "Microsoft 家庭安全（家长控制）在本机执行的限制",
        "这台电脑上 Microsoft Family 的使用时间、内容过滤和活动报告不起作用",
        &["WpcMonSvc"],
    ),
    // alpha.137: for wired-only machines; both "OK to disable" in the same guidance
    g(
        "bluetooth",
        "蓝牙：配对、音频（耳机、免提）、遥控",
        "蓝牙手柄、蓝牙耳机和音箱、蓝牙鼠标键盘都不能用；只给全用有线或 2.4G 接收器的机器",
        &["bthserv", "BTAGService", "BthAvctpSvc", "BluetoothUserService"],
    ),
    g(
        "wifi-direct",
        "Wi-Fi 直连和 WPS 一键连接",
        "无线投屏（Miracast）和 Wi-Fi 直连设备可能连不上，路由器的 WPS 按钮连不上；普通 Wi-Fi 照常",
        &["WFDSConMgrSvc", "Wcncsvc"],
    ),
];

/// alpha.145: the rest of Microsoft's "OK to disable" column, each with why WinRust does not take it. With GROUPS,
/// rs-tune's OK_TO_DISABLE and KEPT_ON_PURPOSE this accounts for every service in the column (tested), so nothing in it
/// is left undecided. Most are what a game PC needs: network, audio, sign-in, the Store, updates, storage.
pub const NOT_TAKEN: &[(&str, &str)] = &[
    ("ALG", "Internet Connection Sharing's helper; stays with SharedAccess until a physical check"),
    ("SharedAccess", "Hyper-V's default switch and WSL may use it; needs a physical check"),
    ("DeviceAssociationService", "pairing devices (controllers, headsets); needs a physical check"),
    ("BITS", "background downloads for Windows Update, the Store and game launchers"),
    ("ClipSVC", "Store app licenses (Xbox app, Game Pass games)"),
    ("LicenseManager", "Store app licenses"),
    ("InstallService", "Store installs and updates"),
    ("PushToInstall", "Store installs started from another device"),
    ("wlidsvc", "Microsoft account sign-in (Xbox app, Store)"),
    ("TokenBroker", "web sign-in for apps that use a Microsoft account"),
    ("NgcSvc", "Windows Hello PIN"),
    ("NgcCtnrSvc", "Windows Hello PIN"),
    ("NaturalAuthentication", "Dynamic Lock and other sign-in signals"),
    ("HvHost", "Hyper-V host interface, used with VBS that Vanguard needs"),
    ("WEPHOSTSVC", "encryption provider host; BitLocker is never touched"),
    ("EapHost", "802.1X sign-in for wired and Wi-Fi networks"),
    ("dot3svc", "wired network 802.1X"),
    ("WLANSVC", "Wi-Fi"),
    ("NlaSvc", "network location awareness: which network this is, and whether it reaches the internet"),
    ("NcbService", "network connection broker for apps"),
    ("NcaSvc", "network connectivity assistant"),
    ("NcdAutoSetup", "sets up devices found on private networks"),
    ("lmhosts", "NetBIOS name lookup on the local network"),
    ("QWAVE", "network quality of service for audio and video"),
    ("RmSvc", "radio switches and airplane mode"),
    ("Audiosrv", "audio"),
    ("AudioEndpointBuilder", "audio"),
    ("FrameServer", "webcam (streaming, video calls)"),
    ("WarpJITSvc", "Direct3D's WARP software renderer"),
    ("Themes", "desktop themes and visual styles"),
    ("TabletInputService", "touch keyboard and handwriting, also used by input methods"),
    ("WPDBusEnum", "phones, cameras and players over USB (MTP)"),
    ("WiaRpc", "still-image device events; rs-tune turns the scanner service (stisvc) off"),
    ("defragsvc", "drive optimization, including TRIM for SSDs"),
    ("swprv", "restore points and backups (shadow copies)"),
    ("VSS", "restore points and backups (shadow copies)"),
    ("smphost", "Storage Spaces"),
    ("wuauserv", "Windows Update, which brings security fixes"),
];

/// alpha.144: per-user service templates that go with a group's system service. Microsoft's "Per-user services in
/// Windows" (learn.microsoft.com/windows/application-management/per-user-services-in-windows) describes each one and
/// says a template is disabled by setting its Start to 4, after which Windows still creates the per-user copy at sign-in
/// but stopped and disabled. Each is in the same group as the service it goes with, so it is never off alone.
pub const PER_USER: &[(&str, &str)] =
    &[("BluetoothUserService", "bthserv"), ("PrintWorkflowUserSvc", "Spooler"), ("MessagingService", "SmsRouter")];

/// The whole "OK to disable" column of Microsoft's "Guidance on configuring system services" (Windows IoT
/// Enterprise, learn.microsoft.com/en-us/windows/iot/iot-enterprise/optimize/services). Every service a group or
/// rs-tune turns off has to be in it; being in it is not a reason to turn something off (games, audio, network,
/// sign-in and updates stay, see the keep lists).
pub const OK_TO_DISABLE_ALL: &[&str] = &[
    "AxInstSV",
    "AJRouter",
    "ALG",
    "AppMgmt",
    "AppXSVC",
    "BthAvctpSvc",
    "BITS",
    "BTAGService",
    "bthserv",
    "PeerDistSvc",
    "camsvc",
    "autotimesvc",
    "ClipSVC",
    "CDPSvc",
    "DiagTrack",
    "DeviceAssociationService",
    "TrkWks",
    "MSDTC",
    "MapsBroker",
    "EntAppSvc",
    "EapHost",
    "Fax",
    "fdPHost",
    "FDResPub",
    "lfsvc",
    "HvHost",
    "vmickvpexchange",
    "vmicguestinterface",
    "vmicshutdown",
    "vmicheartbeat",
    "vmicvmsession",
    "vmicrdv",
    "vmictimesync",
    "vmicvss",
    "SharedAccess",
    "iphlpsvc",
    "IpxlatCfgSvc",
    "lltdsvc",
    "wlpasvc",
    "wlidsvc",
    "MSiSCSI",
    "NgcSvc",
    "NgcCtnrSvc",
    "swprv",
    "smphost",
    "InstallService",
    "SmsRouter",
    "NaturalAuthentication",
    "Netlogon",
    "NcdAutoSetup",
    "NcbService",
    "NcaSvc",
    "NlaSvc",
    "CscService",
    "defragsvc",
    "WpcMonSvc",
    "SEMgrSvc",
    "PNRPsvc",
    "p2psvc",
    "p2pimsvc",
    "PhoneSvc",
    "PNRPAutoReg",
    "WPDBusEnum",
    "Spooler",
    "PrintNotify",
    "PcaSvc",
    "QWAVE",
    "RmSvc",
    "RasAuto",
    "RasMan",
    "RpcLocator",
    "RetailDemo",
    "SstpSvc",
    "shpamsvc",
    "ShellHWDetection",
    "SCardSvr",
    "ScDeviceEnum",
    "SCPolicySvc",
    "SNMPTRAP",
    "SSDPSRV",
    "WiaRpc",
    "LanmanServer",
    "SensorDataService",
    "SensrSvc",
    "SensorService",
    "Themes",
    "lmhosts",
    "TapiSrv",
    "TabletInputService",
    "upnphost",
    "VSS",
    "VacSvc",
    "WalletService",
    "WarpJITSvc",
    "TokenBroker",
    "WebClient",
    "WFDSConMgrSvc",
    "Audiosrv",
    "AudioEndpointBuilder",
    "SDRSVC",
    "WbioSrvc",
    "FrameServer",
    "Wcncsvc",
    "Wcmsvc",
    "WEPHOSTSVC",
    "stisvc",
    "wisvc",
    "LicenseManager",
    "WMPNetworkSvc",
    "icssvc",
    "spectrum",
    "perceptionsimulation",
    "PushToInstall",
    "WSearch",
    "wuauserv",
    "dot3svc",
    "WLANSVC",
    "workfolderssvc",
    "WwanSvc",
];

/// One line of an image's record of what M3 turned off (`Windows\WinRust\groups.txt`): group, service, Start before.
pub fn parse_off(text: &str) -> Vec<(String, String, u32)> {
    text.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            Some((w.next()?.to_string(), w.next()?.to_string(), w.next()?.parse().ok()?))
        })
        .collect()
}

pub fn off_text(off: &[(String, String, u32)]) -> String {
    off.iter().map(|(g, s, v)| format!("{g} {s} {v}\n")).collect()
}

/// What turning `group` off changes in an image: (service, Start now) for each one present, not kept, not already off by
/// this tool; and why the others are left alone.
pub fn plan_off<'a>(
    group: &'a Group,
    svcs: &[Svc],
    kept: &[(String, String)],
    off: &[(String, String, u32)],
) -> (Vec<(&'a str, u32)>, Vec<String>) {
    let (mut todo, mut left) = (vec![], vec![]);
    for &n in group.services {
        let eq = |x: &str| x.eq_ignore_ascii_case(n);
        match (svcs.iter().find(|s| eq(&s.name)), kept.iter().find(|k| eq(&k.0))) {
            (None, _) => left.push(format!("{n}: not in this image")),
            (_, Some((_, why))) => left.push(format!("{n}: in the minimum set ({why})")),
            (Some(_), _) if off.iter().any(|o| eq(&o.1)) => left.push(format!("{n}: already off")),
            (Some(s), None) if s.start == 4 => left.push(format!("{n}: already disabled in the image")),
            (Some(s), None) => todo.push((n, s.start)),
        }
    }
    (todo, left)
}

/// What else stops when these services are disabled (alpha.140): services and drivers in the image that are not
/// disabled and need one of them, directly or through another, so the plan can say so before anything changes. A
/// dependent in the minimum set never shows up here, because then the service it needs is in the minimum set too and
/// plan_off leaves it alone. Sorted by name, each with the turned-off service it leads back to.
pub fn stops_too(off: &[&str], svcs: &[Svc]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let mut todo: Vec<(String, String)> = off.iter().map(|n| (n.to_string(), n.to_string())).collect();
    while let Some((name, root)) = todo.pop() {
        for s in svcs.iter().filter(|s| s.start != 4 && s.depends.iter().any(|d| d.eq_ignore_ascii_case(&name))) {
            let seen = off.iter().any(|o| o.eq_ignore_ascii_case(&s.name)) || out.iter().any(|o| o.0.eq_ignore_ascii_case(&s.name));
            if !seen {
                out.push((s.name.clone(), root.clone()));
                todo.push((s.name.clone(), root.clone()));
            }
        }
    }
    out.sort();
    out
}

/// alpha.143 `group <dir> why <service>`: one service (or driver) in the image and everything that decides whether it
/// can go: its start, whether the minimum set keeps it and why, its group, Microsoft's column, what it needs and what
/// would stop with it.
pub fn why_lines(name: &str, svcs: &[Svc], kept: &[(String, String)]) -> Vec<String> {
    let eq = |x: &str| x.eq_ignore_ascii_case(name);
    let Some(s) = svcs.iter().find(|s| eq(&s.name)) else { return vec![format!("{name}: not in this image")] };
    let mut out = vec![format!("{}: {}, start {}", s.name, if s.driver() { "driver" } else { "service" }, s.start)];
    out.push(match kept.iter().find(|k| eq(&k.0)) {
        Some((_, why)) => format!("  minimum set: kept ({why})"),
        None => "  minimum set: not in it".into(),
    });
    out.push(match GROUPS.iter().find(|g| g.services.iter().any(|n| eq(n))) {
        Some(g) => format!("  group: {} ({})", g.name, g.cost),
        None => "  group: none".into(),
    });
    let col = if DONT_DISABLE.iter().any(|n| eq(n)) {
        "Don't disable"
    } else if OK_TO_DISABLE_ALL.iter().any(|n| eq(n)) {
        "OK to disable"
    } else {
        "not in either column"
    };
    out.push(format!("  Microsoft's service guidance: {col}"));
    if let Some((_, why)) = KEPT_ON_PURPOSE.iter().chain(NOT_TAKEN).find(|k| eq(k.0)) {
        out.push(format!("  WinRust keeps it: {why}"));
    }
    out.push(format!("  needs: {}", if s.depends.is_empty() { "nothing".into() } else { s.depends.join(", ") }));
    let st = stops_too(&[s.name.as_str()], svcs);
    out.push(format!(
        "  would also stop: {}",
        if st.is_empty() { "nothing".into() } else { st.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", ") }
    ));
    out
}

/// alpha.188: services (not drivers) by start type: (automatic, on demand, off), for the minimal start's before/after.
pub fn start_counts(svcs: &[Svc]) -> (usize, usize, usize) {
    let n = |v: u32| svcs.iter().filter(|s| !s.driver() && s.start == v).count();
    (n(2), n(3), n(4))
}

/// alpha.148 add-on-demand: from the System log's Service Control Manager events (and, alpha.176, DistributedCOM's
/// 10005, a program asking for a COM server whose service is off), the turned-off services something tried to start. 7000 is "the service failed to start" and 7001 "it depends on a service that failed to start"; with
/// error %%1058 ("disabled") as the reason, that service was wanted while off. `names` is (key name, display name), because
/// the events carry the display name. Each line: the service, its group, how many times, and the command that puts it back.
/// alpha.180: `triggered` says whether a service has start triggers (a device, network or policy event starts it): then
/// Windows itself may be what asked, not a program, and the line says so.
pub fn asked_for(events: &[crate::bench::Event], names: &[(String, String)], triggered: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut seen: Vec<(String, usize, String)> = vec![];
    for e in events {
        // 7000: param1 the service, param2 the error; 7001: param1 the one that failed, param2 what it needs, param3 the error
        let (wanted, by, err) = match e.id {
            7000 => (e.get("param1"), None, e.get("param2")),
            7001 => (e.get("param2"), e.get("param1"), e.get("param3")),
            // alpha.176, DistributedCOM 10005: a program asked for a COM server whose service is off; param1 the error,
            // param2 the service, param4 the COM class it wanted
            10005 => (e.get("param2"), e.get("param4"), e.get("param1")),
            _ => continue,
        };
        let (Some(wanted), Some("%%1058" | "1058")) = (wanted, err.map(str::trim)) else { continue };
        // alpha.178: a display name with no service of that name here (deleted since): kept as it is, marked below
        let key = names.iter().find(|n| n.1 == wanted || n.0.eq_ignore_ascii_case(wanted)).map_or(wanted, |n| n.0.as_str());
        match seen.iter_mut().find(|s| s.0.eq_ignore_ascii_case(key)) {
            Some(s) => s.1 += 1,
            None => seen.push((
                key.to_owned(),
                1,
                match (e.id, by) {
                    (10005, Some(c)) => format!(", by a program asking for COM class {}", c.trim()),
                    (_, Some(b)) => format!(", needed by {b}"),
                    _ => String::new(),
                },
            )),
        }
    }
    seen.iter()
        .map(|(k, n, by)| {
            let group = GROUPS.iter().find(|g| g.services.iter().any(|x| x.eq_ignore_ascii_case(k)));
            // a service key has no spaces; a name with spaces is a display name the log kept for a service gone since
            let back = if k.contains(' ') {
                "no service of that name on this Windows now (removed since?)".to_string()
            } else {
                format!("to add it back: rs-tune restore {k} if rs-tune turned it off here, or from the other Windows: rs-vhd group vhd on {k} --yes")
            };
            let trig = if triggered(k) { " (it has start triggers: Windows itself may be what asked, not a program)" } else { "" };
            format!("{k} ({}): asked for {n} time(s) while disabled{by}{trig}; {back}", group.map_or("not in a WinRust group", |g| g.name))
        })
        .collect()
}

/// The record lines `on <what>` puts back: a whole group by name, or one service (to find which of a group breaks something).
pub fn plan_on(what: &str, off: &[(String, String, u32)]) -> Vec<(String, String, u32)> {
    off.iter().filter(|o| o.0.eq_ignore_ascii_case(what) || o.1.eq_ignore_ascii_case(what)).cloned().collect()
}

/// The next places to look (alpha.123): candidates (not in the minimum set) that are services, start automatically at
/// every boot, and are in no M3 group yet, so no one has tested turning them off. Sorted by name.
/// alpha.132: services the same guidance allows turning off that WinRust keeps on purpose, with why (docs/minimal.md).
/// alpha.145: NOT_TAKEN leaves the untested list too.
/// They leave the untested list, which then holds only services nobody has decided about.
pub const KEPT_ON_PURPOSE: &[(&str, &str)] = &[
    ("AppXSvc", "installs and updates Store apps, the Xbox app and Game Bar among them"),
    ("camsvc", "checks apps' camera and microphone permission; voice chat needs it"),
    ("Wcmsvc", "chooses the network to connect to, Wi-Fi auto-connect"),
    ("iphlpsvc", "Teredo, which Xbox party NAT traversal uses"),
    ("cbdhsvc", "clipboard history (Win+V)"),
    ("CDPSvc", "connected devices, Phone Link"),
    ("MDCoreSvc", "Microsoft Defender"),
];

pub fn untested_automatic(svcs: &[Svc], keep: &[(&str, &str)]) -> Vec<String> {
    let (_, rest) = min_set(svcs, keep);
    let mut v: Vec<String> = svcs
        .iter()
        .filter(|s| !s.driver() && s.start == 2 && rest.contains(&s.name))
        .filter(|s| !GROUPS.iter().any(|g| g.services.iter().any(|n| is(&s.name, n))))
        .filter(|s| !KEPT_ON_PURPOSE.iter().chain(NOT_TAKEN).any(|k| is(&s.name, k.0)))
        .map(|s| s.name.clone())
        .collect();
    v.sort_by_key(|n| n.to_ascii_lowercase());
    v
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
    let untested = untested_automatic(svcs, keep);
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
        "{{\n  \"tool\": \"rs-vhd {version}\",\n  \"kind\": \"inventory\",\n  \"source\": {},\n  \"packages\": {},\n  \"packages_installed\": {},\n  \"features\": {},\n  \"features_enabled\": {},\n  \"capabilities\": {},\n  \"capabilities_installed\": {},\n  \"provisioned_apps\": {},\n  \"services\": {},\n  \"services_automatic\": {},\n  \"drivers\": {},\n  \"drivers_boot_or_system\": {},\n  \"drivers_automatic\": {},\n  \"missing_dependencies\": {},\n  \"must_keep\": {},\n  \"candidates\": {},\n  \"candidates_automatic_untested\": {},\n  \"missing\": [{}],\n  \"must_keep_list\": [{}],\n  \"candidate_list\": [{}],\n  \"untested_automatic_list\": [{}],\n  \"package_list\": [{}],\n  \"feature_list\": [{}],\n  \"capability_list\": [{}],\n  \"app_list\": [{}],\n  \"service_list\": [{}]\n}}",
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
        untested.len(),
        list(miss.iter().map(|(a, b)| format!("\n    [{}, {}]", js(a), js(b))).collect()),
        list(kept.iter().map(|(n, w)| format!("\n    [{}, {}]", js(n), js(w))).collect()),
        list(rest.iter().map(|n| format!("\n    {}", js(n))).collect()),
        list(untested.iter().map(|n| format!("\n    {}", js(n))).collect()),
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
        // alpha.133: Dnscache is in Microsoft's "Don't disable" column, so it is kept with no keep list at all
        let (k, r) = min_set(&s[2..], &[]);
        assert!(k.len() == 1 && k[0].0 == "Dnscache" && k[0].1.contains("Don't disable") && r.is_empty(), "{k:?}");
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
    fn untested() {
        let svc = |name: &str, kind: u32, start: u32| Svc {
            name: name.into(),
            kind,
            start,
            image: String::new(),
            depends: vec![],
            group: String::new(),
        };
        let s = [
            svc("Spooler", 0x10, 2),
            svc("WSearch", 0x10, 2),
            svc("Fax", 0x10, 3),
            svc("Dnscache", 0x20, 2),
            svc("Beep", 1, 2),
            svc("EventLog", 0x20, 2),
            svc("WpnUserService_3f2a1", 0xe0, 2),
            svc("cbdhsvc_d7bad", 0xe0, 2),
            svc("AppXSvc", 0x20, 2),
        ];
        // Spooler is in the printing group, Fax is not automatic, Dnscache is kept, Beep is a driver
        // EventLog and the per-user WpnUserService instance are Microsoft's "Don't disable"
        // AppXSvc and the per-user clipboard instance are kept on purpose
        assert_eq!(untested_automatic(&s, &[("Dnscache", "network")]), ["WSearch"]);
        let (k, _) = min_set(&s, &[]);
        assert!(k.contains(&("WpnUserService_3f2a1".into(), "Microsoft IoT Enterprise services guidance: Don't disable".into())));
        assert!(is("cbdhsvc_d998a", "cbdhsvc") && !is("cbdhsvcx", "cbdhsvc") && !is("cbdhsvc_", "cbdhsvc"));
        let j = inventory_json("t", &[], &[], &[], &[], &s, &[("Dnscache", "network")], "t");
        assert!(
            j.contains("\"candidates_automatic_untested\": 1,") && j.contains("\"untested_automatic_list\": [\n    \"WSearch\"\n  ],"),
            "{j}"
        );
    }

    #[test]
    fn groups_off_and_on() {
        let svc = |name: &str, start: u32| Svc {
            name: name.into(),
            kind: 0x10,
            start,
            image: String::new(),
            depends: vec![],
            group: String::new(),
        };
        let svcs = vec![svc("Spooler", 2), svc("PrintNotify", 4), svc("Fax", 3)];
        let printing = GROUPS.iter().find(|g| g.name == "printing").unwrap();
        let (todo, left) = plan_off(printing, &svcs, &[], &[]);
        assert_eq!(todo, vec![("Spooler", 2)]);
        assert_eq!(left, vec!["PrintNotify: already disabled in the image", "PrintWorkflowUserSvc: not in this image"]);
        let kept = vec![("spooler".to_string(), "test".to_string())];
        assert_eq!(plan_off(printing, &svcs, &kept, &[]).1[0], "Spooler: in the minimum set (test)");
        let fax = GROUPS.iter().find(|g| g.name == "fax-phone").unwrap();
        let off = parse_off("printing Spooler 2\nfax-phone Fax 3\n");
        assert_eq!(plan_off(fax, &svcs, &[], &off).1[0], "Fax: already off");
        assert_eq!(plan_off(fax, &svcs, &[], &[]).1[0], "TapiSrv: not in this image");
        assert_eq!(off_text(&off), "printing Spooler 2\nfax-phone Fax 3\n");
        assert_eq!(plan_on("printer", &off), vec![]);
        assert_eq!(plan_on("fax", &off).len(), 1);
        assert_eq!(plan_on("FAX-PHONE", &off).len(), 1);
        assert_eq!(plan_on("spooler", &off)[0].2, 2);
        let mut d = vec![svc("Spooler", 2), svc("PrintNotify", 3), svc("Fax", 3), svc("Old", 4), svc("Far", 3)];
        d[1].depends = vec!["spooler".into()];
        d[2].depends = vec!["PrintNotify".into()];
        d[3].depends = vec!["Spooler".into()];
        assert_eq!(
            stops_too(&["Spooler"], &d),
            [("Fax".to_string(), "Spooler".to_string()), ("PrintNotify".to_string(), "Spooler".to_string())]
        );
        assert!(stops_too(&["Spooler", "PrintNotify", "Fax"], &d).is_empty());
        let ev = |id: u32, p: &[&str]| crate::bench::Event {
            id,
            data: p.iter().enumerate().map(|(i, v)| (format!("param{}", i + 1), v.to_string())).collect(),
        };
        let names = vec![("Spooler".to_string(), "Print Spooler".to_string())];
        let a = asked_for(
            &[ev(7000, &["Print Spooler", "%%1058"]), ev(7001, &["Fax", "Print Spooler", "%%1058"]), ev(7000, &["Other", "%%2"])],
            &names,
            &|_| false,
        );
        assert_eq!(a.len(), 1);
        assert!(a[0].starts_with("Spooler (printing): asked for 2 time(s) while disabled"), "{}", a[0]);
        assert!(
            asked_for(&[ev(7000, &["Gone Service", "%%1058"])], &[], &|_| false)[0]
                .ends_with("no service of that name on this Windows now (removed since?)")
        );
        assert!(asked_for(&[ev(7000, &["Print Spooler", "%%1058"])], &names, &|k| k == "Spooler")[0].contains("(it has start triggers:"));
        assert_eq!(start_counts(&d), (1, 3, 1));
        let c = asked_for(&[ev(10005, &["1058", "BITS", "", "{4991D34B-80A1-4291-83B6-3328366B9097}"])], &[], &|_| false);
        assert_eq!(
            c,
            [
                "BITS (not in a WinRust group): asked for 1 time(s) while disabled, by a program asking for COM class {4991D34B-80A1-4291-83B6-3328366B9097}; to add it back: rs-tune restore BITS if rs-tune turned it off here, or from the other Windows: rs-vhd group vhd on BITS --yes"
            ]
        );
        assert!(a[0].ends_with("rs-vhd group vhd on Spooler --yes"));
        let w = why_lines("spooler", &d, &[]);
        assert_eq!(w[0], "Spooler: service, start 2");
        assert_eq!(w[2], "  group: printing (不能打印，看不到打印机)");
        assert_eq!(w[3], "  Microsoft's service guidance: OK to disable");
        assert_eq!(w[5], "  would also stop: Fax, PrintNotify");
        assert_eq!(why_lines("Nope", &d, &[]), ["Nope: not in this image"]);
        assert_eq!(why_lines("Fax", &d, &[("fax".into(), "test".into())])[1], "  minimum set: kept (test)");
        // nothing a group turns off may be on rs-tune's keep list (anti-cheat, audio, network, security, update)
        for g in GROUPS {
            for s in g.services {
                assert!(!crate::tune::KEEP.iter().any(|k| k.0.eq_ignore_ascii_case(s)), "{s} in {} is on KEEP", g.name);
                assert!(!DONT_DISABLE.iter().any(|k| k.eq_ignore_ascii_case(s)), "{s} in {} is Don't disable", g.name);
                let per_user = PER_USER.iter().any(|p| p.0 == *s && g.services.contains(&p.1));
                assert!(per_user || OK_TO_DISABLE_ALL.iter().any(|k| k.eq_ignore_ascii_case(s)), "{s} in {} has no source", g.name);
            }
        }
    }

    #[test]
    fn sources() {
        // every service in the column is decided: a group, rs-tune, kept on purpose or not taken, and only one of these
        for s in OK_TO_DISABLE_ALL {
            let is = |n: &&str| n.eq_ignore_ascii_case(s);
            let n = [
                GROUPS.iter().any(|g| g.services.iter().any(is)),
                crate::tune::OK_TO_DISABLE.iter().any(is),
                KEPT_ON_PURPOSE.iter().any(|k| is(&k.0)),
                NOT_TAKEN.iter().any(|k| is(&k.0)),
            ];
            assert!(n.iter().any(|x| *x), "{s} is undecided");
            assert!(!(n[2] && n[3]) && !(n[0] && (n[2] || n[3])), "{s} is decided twice");
        }
        for s in crate::tune::OK_TO_DISABLE {
            assert!(OK_TO_DISABLE_ALL.iter().any(|k| k.eq_ignore_ascii_case(s)), "rs-tune's {s} is not in the column");
        }
        for s in OK_TO_DISABLE_ALL {
            assert!(!DONT_DISABLE.iter().any(|k| k.eq_ignore_ascii_case(s)), "{s} in both columns");
        }
        assert_eq!(GROUPS.len(), 19);
    }

    #[test]
    fn dism_lists() {
        let d = "Package Identity : A~31bf~amd64~~1.0\nState : Installed\n\nPackage Identity : B~x\nState : Staged\n";
        assert_eq!(dism_items(d, "Package Identity"), [("A~31bf~amd64~~1.0".into(), "Installed".into()), ("B~x".into(), "Staged".into())]);
        assert_eq!(appx_names("DisplayName : Clipchamp.Clipchamp\nPackageName : Clipchamp_1\n"), ["Clipchamp.Clipchamp"]);
    }
}
