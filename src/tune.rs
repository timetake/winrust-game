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

pub const SERVICES: &[Svc] = &[
    s("DiagTrack", Safe, "disabled", "遥测上传，后台常驻", "无"),
    s("dmwappushservice", Safe, "disabled", "遥测用的 WAP 推送路由", "无"),
    s("MapsBroker", Safe, "disabled", "离线地图后台下载", "离线地图不自动更新"),
    s("RetailDemo", Safe, "disabled", "商店展示机模式", "无"),
    s("wisvc", Safe, "disabled", "Windows 预览体验计划", "不能加入预览体验计划"),
    s("RemoteRegistry", Safe, "disabled", "远程改注册表", "别的电脑不能远程读写本机注册表"),
    s("AJRouter", Safe, "disabled", "AllJoyn 物联网路由", "无"),
    s("Fax", Safe, "disabled", "传真", "不能收发传真"),
    s("WerSvc", Safe, "demand", "错误报告；改成用到时才启动", "无"),
    s("TroubleshootingSvc", Safe, "disabled", "推荐的疑难解答，后台扫描", "不再自动推荐疑难解答"),
    s("edgeupdate", Recommended, "disabled", "Edge 自动更新（开机常驻）", "Edge 不自动更新，要手动在 Edge 设置里更新"),
    s("edgeupdatem", Recommended, "disabled", "Edge 自动更新（按需）", "同上"),
    s("PcaSvc", Recommended, "demand", "程序兼容性助手，监视每个启动的程序", "老程序出问题时不再弹兼容性提示"),
    s("TrkWks", Recommended, "demand", "跟踪 NTFS 文件移动的链接", "移动文件后旧快捷方式可能找不到目标"),
    s("lfsvc", Recommended, "demand", "定位服务常驻", "需要定位的应用第一次会慢一点"),
    s("InventorySvc", Recommended, "demand", "兼容性评估清点，定期扫描", "无"),
    s("SysMain", Aggressive, "disabled", "预读和内存压缩，后台读盘", "机械硬盘上开程序变慢；固态硬盘影响小"),
    s("WSearch", Aggressive, "disabled", "搜索索引，后台读盘和占内存", "开始菜单和资源管理器搜索变慢，Outlook 搜索不能用"),
    s("Spooler", Aggressive, "disabled", "打印后台处理", "不能打印"),
    s("stisvc", Aggressive, "demand", "扫描仪和相机导入", "扫描仪第一次用会慢一点"),
    s("CDPSvc", Aggressive, "demand", "跨设备连接平台", "手机连接、附近共享可能不能用"),
    s("WbioSrvc", Aggressive, "demand", "Windows Hello 生物识别", "指纹或人脸登录第一次会慢"),
];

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
    }

    #[test]
    fn plan_is_cumulative_and_never_loosens() {
        let cur = |n: &str| match n {
            "DiagTrack" => Some("auto".to_owned()),
            "WerSvc" => Some("disabled".to_owned()), // quieter than its target: untouched
            "PcaSvc" => Some("auto".to_owned()),
            "SysMain" => Some("auto".to_owned()),
            _ => None,
        };
        let names = |t| plan(t, cur).iter().map(|(s, _)| s.name).collect::<Vec<_>>();
        assert_eq!(names(Safe), ["DiagTrack"]);
        assert_eq!(names(Recommended), ["DiagTrack", "PcaSvc"]);
        assert_eq!(names(Aggressive), ["DiagTrack", "PcaSvc", "SysMain"]);
        assert_eq!(plan(Safe, cur)[0].1, "auto");
        assert_eq!(Tier::parse("recommended"), Some(Recommended));
        assert_eq!(Tier::parse("max"), None);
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
