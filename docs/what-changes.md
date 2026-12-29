# WinRust Game 改了什么：禁用、卸载、关闭、彻底移除

由 `rs-env changes` 生成（src/changes.rs），和程序里的清单一致；CI 检查两者相同。
rs-tune 只改启动方式、任务状态和策略，全部能用 `rs-tune restore` 恢复；rs-vhd 只改你另建的 VHDX 镜像，不碰正在用的 Windows；`rs-vhd --trim` 在镜像里还会做 rs-tune 推荐档的禁用。

## 禁用（东西还在，只改启动方式或状态）：106 项

| 项 | 由谁改 | 怎么恢复 |
|---|---|---|
| 服务 DiagTrack（禁用） | rs-tune apply | rs-tune restore |
| 服务 MapsBroker（禁用） | rs-tune apply | rs-tune restore |
| 服务 RetailDemo（禁用） | rs-tune apply | rs-tune restore |
| 服务 wisvc（禁用） | rs-tune apply | rs-tune restore |
| 服务 AJRouter（禁用） | rs-tune apply | rs-tune restore |
| 服务 Fax（禁用） | rs-tune apply | rs-tune restore |
| 服务 WerSvc（改成手动） | rs-tune apply | rs-tune restore |
| 服务 PcaSvc（改成手动） | rs-tune apply | rs-tune restore |
| 服务 TrkWks（改成手动） | rs-tune apply | rs-tune restore |
| 服务 lfsvc（改成手动） | rs-tune apply | rs-tune restore |
| 服务 WSearch（禁用） | rs-tune apply | rs-tune restore |
| 服务 Spooler（禁用） | rs-tune apply | rs-tune restore |
| 服务 stisvc（改成手动） | rs-tune apply | rs-tune restore |
| 服务 CDPSvc（改成手动） | rs-tune apply | rs-tune restore |
| 服务 WbioSrvc（改成手动） | rs-tune apply | rs-tune restore |
| 计划任务 \Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser | rs-tune apply | rs-tune restore |
| 计划任务 \Microsoft\Windows\Customer Experience Improvement Program\Consolidator | rs-tune apply | rs-tune restore |
| 计划任务 \Microsoft\Windows\Autochk\Proxy | rs-tune apply | rs-tune restore |
| 计划任务 \Microsoft\Windows\DiskDiagnostic\Microsoft-Windows-DiskDiagnosticDataCollector | rs-tune apply | rs-tune restore |
| 计划任务 \Microsoft\Windows\Maps\MapsToastTask | rs-tune apply | rs-tune restore |
| 计划任务 \Microsoft\Windows\Windows Error Reporting\QueueReporting | rs-tune apply | rs-tune restore |
| 计划任务 \Microsoft\Windows\Diagnosis\RecommendedTroubleshootingScanner | rs-tune apply | rs-tune restore |
| 计划任务 \Microsoft\Windows\Application Experience\StartupAppTask | rs-tune apply | rs-tune restore |
| 计划任务 \Microsoft\Windows\Power Efficiency Diagnostics\AnalyzeSystem | rs-tune apply | rs-tune restore |
| 计划任务 \Microsoft\Windows\Maintenance\WinSAT | rs-tune apply | rs-tune restore |
| 策略 HKLM\SOFTWARE\Policies\Microsoft\Edge\StartupBoostEnabled = 0 | rs-tune apply | rs-tune restore |
| 策略 HKLM\SOFTWARE\Policies\Microsoft\Edge\BackgroundModeEnabled = 0 | rs-tune apply | rs-tune restore |
| 策略 HKLM\SOFTWARE\Policies\Microsoft\Dsh\AllowNewsAndInterests = 0 | rs-tune apply | rs-tune restore |
| 策略 HKLM\SOFTWARE\Policies\Microsoft\Windows\GameDVR\AllowGameDVR = 0 | rs-tune apply | rs-tune restore |
| 策略 HKLM\SOFTWARE\Policies\Microsoft\Windows\Windows Search\DisableSearch = 1（搜索界面；只在 --search 时） | rs-env install --search | rs-env restore |
| 服务 WSearch（禁用；只在 --search 时，rust-search 代替它） | rs-env install --search | rs-env restore |
| 服务 vmickvpexchange（hyperv-guest 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 vmicguestinterface（hyperv-guest 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 vmicshutdown（hyperv-guest 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 vmicheartbeat（hyperv-guest 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 vmicvmsession（hyperv-guest 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 vmicrdv（hyperv-guest 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 vmictimesync（hyperv-guest 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 vmicvss（hyperv-guest 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 Spooler（printing 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 PrintNotify（printing 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 PrintWorkflowUserSvc（printing 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 Fax（fax-phone 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 TapiSrv（fax-phone 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 PhoneSvc（fax-phone 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 SmsRouter（fax-phone 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 MessagingService（fax-phone 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 RasAuto（dial-up-vpn 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 RasMan（dial-up-vpn 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 SstpSvc（dial-up-vpn 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 PNRPsvc（peer-discovery 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 p2psvc（peer-discovery 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 p2pimsvc（peer-discovery 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 PNRPAutoReg（peer-discovery 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 SSDPSRV（peer-discovery 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 upnphost（peer-discovery 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 fdPHost（peer-discovery 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 FDResPub（peer-discovery 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 lltdsvc（peer-discovery 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 SensorDataService（sensors 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 SensrSvc（sensors 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 SensorService（sensors 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 lfsvc（sensors 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 SCardSvr（smart-card 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 ScDeviceEnum（smart-card 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 SCPolicySvc（smart-card 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 SEMgrSvc（wallet-nfc 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 WalletService（wallet-nfc 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 AppMgmt（enterprise 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 EntAppSvc（enterprise 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 MSiSCSI（enterprise 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 Netlogon（enterprise 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 CscService（enterprise 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 PeerDistSvc（enterprise 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 shpamsvc（enterprise 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 SNMPTRAP（enterprise 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 RpcLocator（enterprise 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 MSDTC（enterprise 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 WebClient（enterprise 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 AxInstSV（enterprise 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 DiagTrack（telemetry-demo 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 RetailDemo（telemetry-demo 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 wisvc（telemetry-demo 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 MapsBroker（telemetry-demo 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 AJRouter（telemetry-demo 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 LanmanServer（file-sharing 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 TrkWks（file-sharing 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 ShellHWDetection（autoplay 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 perceptionsimulation（mixed-reality 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 spectrum（mixed-reality 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 VacSvc（mixed-reality 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 WwanSvc（mobile-broadband 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 wlpasvc（mobile-broadband 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 autotimesvc（mobile-broadband 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 IpxlatCfgSvc（mobile-broadband 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 icssvc（hotspot-media 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 WMPNetworkSvc（hotspot-media 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 SDRSVC（backup-sync 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 workfolderssvc（backup-sync 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 WpcMonSvc（family-safety 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 bthserv（bluetooth 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 BTAGService（bluetooth 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 BthAvctpSvc（bluetooth 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 BluetoothUserService（bluetooth 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 WFDSConMgrSvc（wifi-direct 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |
| 服务 Wcncsvc（wifi-direct 组） | rs-vhd group | rs-vhd group <镜像> on <组> --yes |

## 卸载（从镜像里拿掉，商店能装回）：21 项

| 项 | 由谁改 | 怎么恢复 |
|---|---|---|
| 应用 News（Microsoft.BingNews） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Weather（Microsoft.BingWeather） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Solitaire（Microsoft.MicrosoftSolitaireCollection） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Sticky Notes（Microsoft.MicrosoftStickyNotes） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Feedback Hub（Microsoft.WindowsFeedbackHub） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Microsoft 365 (Office) hub（Microsoft.MicrosoftOfficeHub） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Clipchamp video editor（Clipchamp.Clipchamp） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Copilot（Microsoft.Copilot） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Teams（MSTeams） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 To Do（Microsoft.Todos） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 new Outlook（Microsoft.OutlookForWindows） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Quick Assist (remote help)（MicrosoftCorporationII.QuickAssist） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Sound Recorder（Microsoft.WindowsSoundRecorder） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Maps (deprecated April 2025)（Microsoft.WindowsMaps） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Tips (deprecated November 2023)（Microsoft.Getstarted） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Cortana (deprecated June 2023)（Microsoft.549981C3F5F10） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 3D Viewer (taken off the Store July 2026)（Microsoft.Microsoft3DViewer） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 3D Builder (removed, July 2024; only older images have it)（Microsoft.3DBuilder） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Family Safety (planned for removal, November 2026)（MicrosoftCorporationII.MicrosoftFamily） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Mixed Reality Portal (removed in Windows 11 24H2; only older images have it)（Microsoft.MixedReality.Portal） | rs-vhd --trim | 从 Microsoft Store 装回 |
| 应用 Paint 3D (deprecated August 2024, gone from the Store; the new Paint, Microsoft.Paint, stays)（Microsoft.MSPaint） | rs-vhd --trim | 从 Microsoft Store 装回 |

## 关闭（可选功能关掉，文件留着）：5 项

| 项 | 由谁改 | 怎么恢复 |
|---|---|---|
| 可选功能 MicrosoftWindowsPowerShellV2Root | rs-vhd --trim | “启用或关闭 Windows 功能”里勾回 |
| 可选功能 TelnetClient | rs-vhd --trim | “启用或关闭 Windows 功能”里勾回 |
| 可选功能 Windows-Defender-ApplicationGuard | rs-vhd --trim | “启用或关闭 Windows 功能”里勾回 |
| 可选功能 Printing-Foundation-LPDPrintService | rs-vhd --trim | “启用或关闭 Windows 功能”里勾回 |
| 可选功能 Printing-Foundation-LPRPortMonitor | rs-vhd --trim | “启用或关闭 Windows 功能”里勾回 |

## 彻底移除（按需功能的文件删掉，加回要重新下载）：3 项

| 项 | 由谁改 | 怎么恢复 |
|---|---|---|
| 按需功能 App.StepsRecorder | rs-vhd --trim | 设置 > 系统 > 可选功能里加回（要联网下载） |
| 按需功能 WMIC | rs-vhd --trim | 设置 > 系统 > 可选功能里加回（要联网下载） |
| 按需功能 Microsoft.Windows.WordPad | rs-vhd --trim | 设置 > 系统 > 可选功能里加回（要联网下载） |
