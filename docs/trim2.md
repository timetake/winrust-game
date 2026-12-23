# 精简第二轮（v0.12）：计划任务、后台、开机自启

全部是**配置调整**（关掉计划任务、写组策略值），不删任何东西。`rs-tune apply <档位> --yes` 先把原状态写进日志再改，
`rs-tune restore` 全部改回（任务重新启用、策略值删除或改回原值）。不加 `--yes` 只打印会改什么。

```
rs-tune list aggressive          看三类改动在这台机器上会改哪些（只读）
rs-tune apply recommended --yes  管理员运行
rs-tune restore                  全部改回
rs-tune startup                  列出开机自启项和开/关状态（只读）
```

## 计划任务（关掉，不删除）

来源：微软 [Windows VDI 优化建议](https://learn.microsoft.com/en-us/windows-server/remote/remote-desktop-services/rds-vdi-recommendations-2004)
的计划任务表，以及各任务在任务计划程序里的说明。那份表是给虚拟桌面的，里面有些任务在游戏电脑上必须保留
（下面“不碰”一栏），所以只挑了收集和上传数据的、和维护上没有用处的。

alpha.135 起每一项都必须在那张表里：ProgramDataUpdater、UsbCeip、反馈中心的 DmClient 和 DmClientOnScenarioDownload、
MapsUpdateTask 不在表里（2004 版和现行的《Optimizing Windows configuration for VDI desktops》都没有），已删掉；之前关过的用
`rs-tune restore` 放回。

| 档位 | 任务 | 做什么 | 代价 |
|---|---|---|---|
| safe | Application Experience\Microsoft Compatibility Appraiser | 兼容性遥测（CompatTelRunner），空闲时读盘、占 CPU | 无 |
| safe | Customer Experience Improvement Program\Consolidator | 客户体验改善计划的数据汇总上传 | 无 |
| safe | Autochk\Proxy | 上传 autochk 统计 | 无 |
| safe | DiskDiagnostic\Microsoft-Windows-DiskDiagnosticDataCollector | 磁盘信息报告给微软 | 无 |
| safe | Maps\MapsToastTask | 地图通知 | 无 |
| recommended | Windows Error Reporting\QueueReporting | 处理并上传排队的错误报告 | 崩溃报告不再自动发给微软 |
| recommended | Diagnosis\RecommendedTroubleshootingScanner | 后台检查推荐的疑难解答 | 不再自动推荐 |
| recommended | Application Experience\StartupAppTask | 扫描开机自启项，太多就弹通知 | 没有这个提示 |
| recommended | Power Efficiency Diagnostics\AnalyzeSystem | 空闲时分析耗电 | 笔记本少一个耗电报告 |
| aggressive | Maintenance\WinSAT | 空闲维护时跑显卡和磁盘评分 | Windows 体验指数不更新 |

**不碰**（代码里有测试保证）：Defrag（固态硬盘 TRIM）、TPM（反作弊）、WindowsUpdate / UpdateOrchestrator / InstallService（更新）、
Windows Defender、SystemRestore（还原点）、Time Synchronization（时钟，登录和反作弊要用）、XblGameSave（Xbox 存档）、
Plug and Play、Shell。

## 后台（组策略值，REG_DWORD）

| 档位 | 值 | 来源 | 做什么 | 代价 |
|---|---|---|---|---|
| recommended | `HKLM\SOFTWARE\Policies\Microsoft\Edge` `StartupBoostEnabled=0` | [Edge 策略：StartupBoostEnabled](https://learn.microsoft.com/DeployEdge/microsoft-edge-browser-policies/startupboostenabled) | 不让 Edge 开机和空闲时预先启动 | Edge 第一次打开慢一点；Edge 设置会显示“由你的组织管理” |
| recommended | `...\Edge` `BackgroundModeEnabled=0` | [Edge 策略：BackgroundModeEnabled](https://learn.microsoft.com/DeployEdge/microsoft-edge-browser-policies/backgroundmodeenabled) | 关掉 Edge 后不留后台进程 | 扩展不在后台跑；同上 |
| recommended | `HKLM\SOFTWARE\Policies\Microsoft\Dsh` `AllowNewsAndInterests=0` | [Policy CSP - NewsAndInterests](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-newsandinterests)（Windows 11 专业版及以上；家庭版文档未列出） | 关掉小组件和它的后台进程 | 任务栏没有小组件 |
| recommended（alpha.198） | `HKLM\SOFTWARE\Policies\Microsoft\Windows\GameDVR` `AllowGameDVR=0` | [Policy CSP - ApplicationManagement：AllowGameDVR](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-applicationmanagement)（GameDVR.admx；文档列出专业版、企业版、教育版，家庭版未列出） | 关掉 Xbox Game Bar 的录制和截图；WinRust 用 rs-replay 录、rs-replay shot 截图 | Game Bar 不能录屏截图，其他小部件还在；游戏模式、反作弊不受影响；**省多少：待实体机** |

原来已经有值的，日志记下原值，还原时写回；原来没有的，还原时删掉。原值不是 DWORD 的不改。

UWP 应用的“后台运行”按应用设置，微软的策略需要多字符串（REG_MULTI_SZ）列表，日志格式还原不了，这一轮**没做**。

## 开机自启

`rs-tune startup` **只读**：列出两个 Run 注册表位置（含 32 位）和两个启动文件夹里的项，以及任务管理器里的开/关状态。
这些都是你自己装的软件，开不开由你决定，在任务管理器 → 启动应用里关；rs-tune 不改。

## 怎么衡量（实体机，待做）

重启后各等 5 分钟，`rs-bench snapshot` 记下 进程数、线程数、提交内存、CPU 空闲占用：
1. 不改；2. `apply recommended --yes` 后重启；3. `restore` 后重启。比较 1 和 2 的差，3 应回到 1。
计划任务的效果主要是**空闲时不再突然读盘、占 CPU**（比如 Compatibility Appraiser），平时进程数变化不大；
Edge 和小组件两条在没开 Edge 时应能少掉几个 msedge.exe、Widgets.exe、WidgetService.exe 进程。

## alpha.146：VDI 指南计划任务表逐项交代

表里 29 个任务：10 个由 rs-tune 关（上面的列表），其余 19 个不动，原因写在 src/tune.rs 的 `NOT_TAKEN_TASKS`，例如 ScheduledDefrag（SSD TRIM）、SR（还原点）、Sqm-Tasks（读取 TPM 和安全启动状态，WinRust 不碰启动安全）、XblGameSaveTask（Xbox 云存档）、FamilySafety 两个（在 rs-tune 从不碰的 Shell 文件夹里，family-safety 服务组管它）。
