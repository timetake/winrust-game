# 最小化系统（M1、M2）：Windows 11 镜像由什么组成、从哪里开始删

路线和可行性见 [ROADMAP.md](../ROADMAP.md) 的“从 NT 起步的最小化系统”。这一页说怎么用工具，**只读，不改任何系统**。

## M1：组件清单和依赖图（alpha.109）

管理员终端：

```
rs-vhd inventory --out this-windows.json
```

读当前这个 Windows。要读 Windows 11 官方镜像（不安装、不启动）：

```
md C:\wr-mount
dism /Mount-Image /ImageFile:D:\sources\install.wim /Index:<专业版的序号> /MountDir:C:\wr-mount
rs-vhd inventory C:\wr-mount --out win11.json
dism /Unmount-Image /MountDir:C:\wr-mount /Discard
```

`/Discard` 表示卸载时不保存任何改动，镜像文件原样不变。序号用 `dism /Get-WimInfo /WimFile:D:\sources\install.wim` 查。

结果里有：全部包、功能（开没开）、能力、预装应用；每个服务和驱动的启动方式（0 启动时、1 系统、2 自动、3 手动、4 禁用）、
依赖谁（`depends`）、被谁依赖（`needed_by`）；以及指向不存在的服务或组的依赖（`missing`，删过东西后用它查有没有删断）。

## M2：从哪里开始（alpha.110）

同一个结果里还有起点：

- `must_keep_list`：一定保留的，每项写原因。来源只有三种：启动时或系统启动的驱动（Start 0 或 1，由启动加载器或内核加载，
  微软的 Services 注册表文档）；rs-tune 的保留清单（反作弊、音频、输入、网络、安全、更新、核心系统，原因见 src/tune.rs 的 KEEP）；
  以及它们依赖的一切（原因写 `needed by <谁>`）。
- `candidate_list`：其余的服务和驱动。**这不是删除清单**，只是下一步一组一组测试的对象：每组先在镜像里关掉，进系统测开机、登录、
  游戏、Vanguard、睡眠、更新，没问题才算可以去掉；有问题用二分法找出是哪一个，再把它加进保留清单并写明原因。

- alpha.124：保留清单加上第四个来源，微软同一份 IoT Enterprise 服务指南里标 “Don't disable” 的 16 个服务（事件日志、加密服务、
  组策略客户端、本地会话管理器、状态存储库、用户管理器、字体缓存等，见 src/inventory.rs 的 `DONT_DISABLE`）。这是 alpha.123 的名单在 CI
  虚拟机上暴露出来的：它们原来被算成 candidate。每个用户一份的服务（`WpnUserService_3f2a1` 这种）按原名算。
- alpha.133：重新核对那份指南，标 “Don't disable” 的其实有 91 个（alpha.124 只收了 16 个），全部收进 `DONT_DISABLE`。
  核对时发现 rs-tune 一直在关其中 4 个：远程注册表（RemoteRegistry）、Edge 更新（edgeupdate、edgeupdatem）、SysMain。
  这 4 项没有依据，已从 rs-tune 删掉，离线镜像测试也改成检查它们保持原样。**如果你之前在自己电脑上跑过 rs-tune，
  `rs-tune restore` 会把它们放回去**；之后再跑 rs-tune 不会再动它们。错误报告（WerSvc）只是设回“手动”（它本来的默认），不算关掉，保留。
- alpha.134：rs-tune 剩下的服务逐个对那份指南：WAP 推送（dmwappushservice）和推荐的疑难解答（TroubleshootingSvc）写的是 No guidance，
  兼容性清点（InventorySvc）指南里没有，三个都删掉。现在 rs-tune 关的 14 个服务在指南里全是 OK to disable（`OK_TO_DISABLE`，测试会检查），
  另外只有 WerSvc 设回它默认的“手动”。
- alpha.125：按这份名单加第 11 组 `file-sharing`（Server 服务 LanmanServer、分布式链接跟踪 TrkWks，指南里都是 OK to disable）。
  代价：别的电脑打不开本机共享的文件夹；本机去访问别人的共享照常。名单上的 IP Helper 也是 OK to disable，但它提供 Teredo，
  Xbox 联机组队的 NAT 穿透要用，所以不收；剪贴板历史（cbdhsvc）、设备互联（CDPSvc）关了会少掉 Win+V 和手机连接，先不收。
- alpha.131：第 12 组 `autoplay`（Shell Hardware Detection，指南里 OK to disable）。代价：插入 U 盘、光盘不再弹“自动播放”框，设备照常能用。
- alpha.136：第 13–16 组，都在指南的 OK to disable 一栏：`mixed-reality`（perceptionsimulation、spectrum、VacSvc；代价：WMR 头显不能用）、`mobile-broadband`（WwanSvc、wlpasvc、autotimesvc、IpxlatCfgSvc；代价：SIM 卡蜂窝上网和 eSIM 不能用）、`hotspot-media`（icssvc、WMPNetworkSvc；代价：不能开移动热点、不能向局域网共享媒体库）、`backup-sync`（SDRSVC、workfolderssvc；代价：旧版备份和还原、工作文件夹不能用）。SharedAccess（Internet 连接共享）虽然也在这一栏，没放进来：Hyper-V 默认交换机和 WSL 的网络可能用到它，要先实测。新加常量 `OK_TO_DISABLE_ALL` 是这一栏的全文，测试要求每个组和 rs-tune 关的服务都在里面，而且不和 Don't disable 一栏重叠。
- alpha.137：第 17、18 组，也在 OK to disable 一栏，只给全用有线外设的机器：`bluetooth`（bthserv、BTAGService、BthAvctpSvc；代价：蓝牙手柄、耳机、鼠标键盘都不能用）、`wifi-direct`（WFDSConMgrSvc、Wcncsvc；代价：Miracast 投屏、Wi-Fi 直连、WPS 可能不能用）。DeviceAssociationService 也在这一栏，没放进来：配对其他设备也走它，要先实测。
- 12-18 复查 M4 的两个来源：微软弃用功能表里还在 Windows 11 镜像里的应用、可选功能和按需功能都已在 `--trim` 里（VBScript 不收，原因见上）；“Policy-Based Removal of Pre-installed Microsoft Store Apps”的 25 个应用里，没收的是照片、画图、截图工具、计算器、相机、媒体播放器、记事本、终端和 4 个 Xbox 组件，因为玩游戏或日常要用。M4 下一步要等新的来源，不另找理由删。
- alpha.140：`group ... off` 的计划先算依赖：镜像里还开着、又直接或间接需要这一组某个服务的，写成 `also stops: X (needs Y)`。最小启动集合里的不会出现在这里（它需要的服务本身就在集合里，整组计划会跳过）。 CI 镜像上 18 组里只有 bluetooth 有连带项：每个用户的 BluetoothUserService 需要 bthserv。
- alpha.141–142：最小起步。`off all` 一次关掉全部组（CI 镜像上是 43 个服务），用一段时间，缺什么用 `on <组或服务>` 加回；`create --groups all` 在做镜像时就这样做。CI 验证 `on all` 之后镜像里每个服务的启动方式都和原来一样。
- alpha.143 `why`：CI 镜像上 SharedAccess 需要 BFE、没有服务需要它；DeviceAssociationService 什么都不需要、也没有服务需要它。注册表里看不出 Hyper-V 默认交换机、WSL、设备配对在运行时用不用它们，所以这两个仍要实体机确认后才放进组。
- alpha.144：per-user 服务（每个用户登录时各生成一份，名字后面带一串字母数字）跟着系统服务进组：BluetoothUserService（蓝牙）、PrintWorkflowUserSvc（打印）、MessagingService（短信）。微软的 [Per-user services in Windows](https://learn.microsoft.com/windows/application-management/per-user-services-in-windows) 写明关模板就是 Start=4。其他 per-user 服务（剪贴板 cbdhsvc、通知 WpnUserService、屏幕捕获 CaptureService、游戏录制 BcastDVRUserService 等）不动。
- alpha.145：这一栏的 119 个服务每个都有归宿。没收的 38 个写在 src/inventory.rs 的 `NOT_TAKEN`，每个一句原因（网络、声音、Wi‑Fi、登录、Windows Hello、Store、更新、还原点、SSD TRIM 等玩游戏或日常要用的，以及 SharedAccess、ALG、DeviceAssociationService 三个要实体机确认的）。`rs-vhd group V: why <服务>` 会写出这句原因。新加 family-safety 组（WpcMonSvc）；enterprise 组加 AxInstSV。
  alpha.127 时 CI 名单还剩 31 个，其余的这样处理：
  - 同一份指南也是 OK to disable、但不收：AppXSvc（商店应用的安装和更新，Xbox 应用、Game Bar 都靠它）、camsvc（应用用摄像头和麦克风前的权限检查，
    语音聊天要用）、Wcmsvc（决定连哪个网络、Wi‑Fi 自动连接）；
  - Windows Defender 的 MDCoreSvc 属于安全，保留；
  - docker、MSMQ、W3SVC、SQLWriter、sshd、vmms、RdAgent、WindowsAzureGuestAgent、UALSVC、AppHostSvc、Net*Activator 等是 CI 虚拟机
    （Windows Server 加上 GitHub 装的软件）才有的服务，Windows 11 家用镜像里没有；
  - 剩下的里面 LanmanWorkstation、W32Time、WpnService、edgeupdate 指南写的是 Don't disable（alpha.133 起算保留）；
    SENS、StorSvc 指南写“No guidance”；WSAIFabricSvc、WSLService 指南里没有。这四个不动。
  - alpha.132 起这些“故意保留”的（上面三个，加上 IP Helper、剪贴板历史、设备互联、Defender）写进 src/inventory.rs 的 `KEPT_ON_PURPOSE`，
    不再出现在未测名单里，名单只剩还没人决定过的服务。
- `untested_automatic_list`（alpha.123）：candidate 里每次开机都自动启动、又还不在任何 M3 组里的服务。这些是下一步最值得看的：
  开机就占内存和线程，但还没有人试过关掉它。只是一份待查名单，要先找到微软的依据才会加进组里。

CI 只能证明读取完整、数字对得上（虚拟机是 Windows Server）；Windows 11 上的结果和每组能不能去掉都要在实体机上确认。

## M3：一组一组关，逐组验证（alpha.111）

在挂载好的镜像上（例如 `rs-vhd create` 之后、第一次开机之前挂上的 VHDX，或 `dism /Mount-Image` 挂载的 install.wim）：

```
rs-vhd group V:                          列出各组和哪些已经关了
rs-vhd group V: off printing             只显示会改什么
rs-vhd group V: off printing --yes       在镜像里关掉这一组（管理员）
rs-vhd group V: on Spooler --yes         只放回一个服务
rs-vhd group V: on printing --yes        整组放回
rs-vhd group V: off all --yes            最小起步：所有组一次全关（alpha.141）
rs-vhd group V: on all --yes             全部放回
rs-vhd create ... --groups all           做镜像时就从最小起步（alpha.142）
rs-vhd create ... --minimal              同上，再加 --trim：最小起步一条命令（alpha.160）
rs-vhd group V: why SharedAccess         只读：留不留、为什么、需要什么、关了还会停掉什么（alpha.143）
rs-bench asked                           在镜像里运行：被关掉、但有程序想启动的服务，和加回的命令（alpha.148）
```

- 每组的服务都在微软 [Guidance on disabling system services on Windows IoT Enterprise](https://learn.microsoft.com/windows/iot/iot-enterprise/optimize/services)
  的 “OK to disable” 一栏；组的列表、原因和代价在 src/inventory.rs 的 `GROUPS`。
- 只把启动方式改成禁用（Start=4），不删文件；原来的值记在镜像的 `Windows\WinRust\groups.txt`，`on` 按记录放回。
- 最小启动集合里的服务（M2 的 `must_keep_list`）一律不动，会写 `left alone: ... in the minimum set`。
- 实体机上的做法：每关一组，开机、登录、进一局 Valorant（Vanguard）、睡眠唤醒、检查更新；有问题就整组放回，再一个一个放回找出是谁，
  把它加进保留清单并写明原因。
- alpha.117 起不用自己挂载：在原来的 Windows 里把文件夹换成 `vhd`，就是 `rs-vhd create` 做的那个 VHDX，这一条命令里挂上、改完、卸下
  （只列出或只看计划时只读挂载）。例如 `rs-vhd group vhd off printing --yes`，然后 `rs-vhd next --yes --restart` 进去试。
- alpha.121 起可以在做镜像时一起关：`rs-vhd create ... --groups printing,fax-phone`，在第一次开机前关掉这些组，计划里逐组写原因和代价；
  组名先核对，写错一个就什么都不做。用了 `--tools` 时 build.txt 记一行 `groups printing,fax-phone`，`--like` 照着再做一遍时会带上。
  这是把已经实机验证过的组固定进镜像用的；还没验证的组仍然按上面一组一组试。

## M4：深度离线精简（alpha.115 第一步）

`rs-vhd create --trim` 在第一次开机前离线删掉的东西，只收微软在
[已弃用的功能](https://learn.microsoft.com/windows/whats-new/deprecated-features) 页面写明弃用或已移除的项。看过但不收：DirectAccess、Remote Mailslots、NTLM（都是系统内置协议，不是能单独删的组件；改它们属于网络和安全设置，不在精简范围）；
旧版控制台（以后才会变成按需功能，现在删不了）。
每项都可以放回（应用从 Microsoft Store，功能从“启用或关闭 Windows 功能”，按需功能从“设置 > 可选功能”）。

| 类型 | 项目 | 微软的说法 |
|---|---|---|
| 预装应用 | Family Safety | 2026 年 11 月：计划在以后的版本里移除 |
| 预装应用 | Mixed Reality Portal | 2023 年 12 月弃用，Windows 11 24H2 已移除（只有旧镜像带着） |
| 可选功能 | Telnet Client | 2026 年 11 月：以后的版本里移除（默认关闭，只在镜像里开着时关掉） |
| 可选功能 | LPD Print Service、LPR Port Monitor（行式打印机协议） | 2025 年 2 月再次列入弃用（Windows Server 2012 起弃用）；默认关闭，只在镜像里开着时关掉（alpha.252） |
| 按需功能 | WMIC | 已弃用，24H2 起不再作为按需功能提供（只有旧镜像带着） |
| 预装应用（alpha.122） | Paint 3D（Microsoft.MSPaint） | 2024 年 8 月弃用，2024 年 11 月 4 日从商店下架；新版画图 Microsoft.Paint 不动 |
| 可选功能（alpha.122） | Microsoft Defender Application Guard | 2024 年 10 月更新：Windows 11 24H2 起不再提供（只在旧镜像开着时关掉） |
| 不收 | VBScript | 已弃用，但旧游戏安装包的 MSI 自定义动作还在用；删了可能装不上游戏 |

之前已有的（v1.1）：PowerShell 2.0、步骤记录器、写字板，以及 17 个预装应用（地图、提示、Cortana 等）。
这一步之后，再往下删就不是“微软说不要了”的东西，而是 M1 清单里能用、但游戏用不到的组件；那些按 M3 的方式一组一组关、实机验证，
不直接删。

## M5：先量，再决定换哪个（alpha.114）

```
rs-bench all 60 --out result
rs-bench rank result\idle.json
```

按内存（同名进程加起来）和空闲 60 秒里的 CPU 排出程序，每个后面写类别：

- `stays: <原因>`：NT 内核、启动链、登录、安全、DWM（DirectX 画面要经过它）、音频、Vanguard 等，不替换；
- `shell`：WinRust 的 shell 已经替代（Explorer、开始菜单、搜索等）；
- `service host`：svchost 里是一个个服务，按服务精简（M3 `rs-vhd group`），不整体替换；
- 已经有办法去掉的（alpha.120）：Edge（rs-tune 推荐档的微软策略让它不预先启动、关掉后不留后台）、打印后台（`rs-vhd group off printing`）、
  OneDrive 和 Teams（任务管理器“启动应用”里的开关；`--trim` 删预装的 Teams）。这些不用写替代品；
- alpha.120 起 sihost、ctfmon（输入法）、RuntimeBroker、taskhostw、WmiPrvSE（驱动、游戏和反作弊都会查询 WMI）、Windows 安全中心也算 `stays`；
- `candidate`：值得考虑。只挑排在前面、确实占内存或 CPU 的；替换以后用同一条命令量，数字没下降就不换。
- `not Windows`（alpha.129）：不是 Windows 自带的，在 CI 上就是跑测试的程序本身：GitHub 运行器、Azure 虚拟机代理、Visual Studio 遥测、
  任务自己开的 PowerShell 和终端。游戏机上一般没有，不算候选。

- alpha.130 先把实体机上常见、CI 上没有的几个分好类：
  - `stays`：Windows 安全中心的托盘图标、SmartScreen、Windows 更新（MoUsoCoreWorker，带来安全补丁）、NVIDIA 显卡驱动装的 NVDisplay.Container；
  - `host`：dllhost、conhost、backgroundTaskHost、msedgewebview2 只是“壳”，里面跑的是什么才决定能不能去掉，要看它的父进程或命令行；
  - 已有办法：手机连接（PhoneExperienceHost）用设置里该应用“高级选项”的“后台应用权限：从不”
    （微软支持文章 [Windows background apps and your privacy](https://support.microsoft.com/en-us/windows/privacy/windows-background-apps-and-your-privacy)）；
    Xbox Game Bar 只在按 Win+G 时运行，rs-replay 录制不依赖它。

最后一行 `candidates left`（alpha.128）列出剩下的候选。CI 虚拟机上（alpha.128 那次）剩下的 7 个全是上面这类，
也就是说 **CI 上能看到的 Windows 程序都已经分好类，没有一个值得写 Rust 替代品**。真正的替换名单只能从实体机的
`idle.json` 来：那里有显卡驱动的控制面板、厂商工具、手机连接、小组件等 CI 上没有的进程。

## 加回的服务重建时保留（alpha.182）

`rs-vhd group vhd on <服务> --yes` 会在镜像的 build.txt 里记一行 `back <服务>`。先把 build.txt 复制出来，以后 `rs-vhd create ... --like build.txt` 重建时自动带上 `--keep`，这些服务保持开着。

## 在原来的 Windows 里看第二系统缺什么（alpha.185）

`rs-vhd asked vhd`：只读挂上第二系统，读它的系统日志，列出被关掉、但有程序要用的服务，以及在这里运行的加回命令 `rs-vhd group vhd on <服务> --yes`。
