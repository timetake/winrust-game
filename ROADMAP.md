# 路线图 / Roadmap

长期目标：基于 WinRust 的**完整轻量 Windows 系统环境**，不是一组优化工具。逐步用原生、精简的实现替换系统里冗余低效的组件，
同时保留 NT 内核、原生驱动、DirectX 和游戏兼容体系（含 Vanguard 等反作弊），正常桌面可用，与 Windows 11 共存并可完整恢复。
架构见 [ARCHITECTURE.md](ARCHITECTURE.md)，指标见 [METRICS.md](METRICS.md)。

三条线同时推进：**A 系统精简**（配置）、**B 组件替换**（新代码替换系统组件）、**C 游戏路径**（显示模式、调度、回放）。
不做没有依据的注册表优化：每项改动都要写明作用机制和来源，并在实体机上测出收益，测不出就删掉。

## 标记

| 标记 | 含义 |
|---|---|
| **已实现** | 本项目自己写的原生代码，替换或新增了功能 |
| **配置** | 只改 Windows 已有的设置（服务启动方式、注册表、计划任务），没有替换任何组件 |
| **CI** | 在 GitHub Actions Windows Server 虚拟机上跑过，只证明功能正确，不代表性能 |
| **待实体机** | 还没在真实电脑上测过；性能和兼容结论都以实体机为准（每种配置至少 3 次） |

## 现状（2026-12-12）

| 项 | 类型 | 验证 | 说明 |
|---|---|---|---|
| `rs-bench` 测量工具 v0.6 | 已实现 | CI | 空闲快照、帧时间统计（PresentMon）、结果对比。系统基线：待实体机 |
| `rs-tune` 服务精简 v0.7 | 配置 | CI（应用→还原后全部服务一致） | 三级服务启动方式 + 日志还原；**精简收益：待实体机** |
| `rs-tune` 精简 2 v0.12：计划任务、后台策略、自启列表 | 配置（自启列表只读） | CI（先打开 3 个任务，应用→还原后 210 个任务、259 个服务、3 个策略全部一致） | 15 个遥测/诊断计划任务，Edge 预启动和后台、小组件 2 类策略；来源见 docs/trim2.md；**空闲进程、读盘收益：待实体机** |
| 组件替换 2 v0.13：rtaskmgr-win32、rust-settings | 已实现（WinRust 插件） | CI（和系统任务管理器、设置对比；卸载后还原检查） | 任务管理器工作集 117.8 → 33.6 MB、出窗口 3.5 s → 81 ms；设置 119.4 → 26.8 MB；**游戏内 Ctrl+Shift+Esc、Vanguard：待实体机** |
| 整套环境 `rs-env` v0.14：一条命令装上、一条命令还原 | 已实现（只调用 rs-tune 和 WinRust 安装程序） | CI（干跑不改；装上后逐项到位；还原后服务、任务、策略、外壳、插件全部一致） | 只还原自己装的；装前装后跑 `rs-tune check`；**整套的空闲内存、进程数、游戏帧时间、Vanguard：待实体机**，见 [docs/env.md](docs/env.md) |
| `rs-tune check` 反作弊前提检查 v0.7 | 已实现 | CI（与 Win32_DeviceGuard、bcdedit 交叉核对） | 安全启动、HVCI、VBS、TPM 2.0、测试签名、内核调试 |
| `rs-display` 4:3 拉伸、Alt+Tab v0.8 | 已实现 | CI（切换和还原） | 只改主屏桌面分辨率，显卡拉伸，显示器信号不变；**拉伸、黑屏时长、副屏不闪：待实体机**，步骤见 [docs/display-test.md](docs/display-test.md) |
| 外壳替换 v0.9 | 已实现（WinRust 部件） | CI（切换、还原后全部一致） | explorer 158 MB → WinRust 四件 73 MB；开始菜单和搜索宿主（约 230 MB）由 ShellAppRuntime 拉起，结束三者后外壳 118 MB，放进 v0.10 游戏会话；**重新登录后的效果、Vanguard：待实体机**，见 [docs/shell-swap.md](docs/shell-swap.md) |
| `rs-session` 游戏会话 v0.10 | 已实现 | CI（后台降速、收起外壳、崩溃后还原） | 游戏期间收起外壳（CI 上 114 MB）、后台程序效率模式、内存紧张时清备用列表；**帧时间收益、Vanguard：待实体机**，测法见 [docs/session.md](docs/session.md) |
| `rs-replay` 回放录制 v0.11 | 已实现（画面 + 系统声音） | CI（30 秒、5 分钟保存，长度和帧数核对） | 桌面复制 + H.264，10 秒片段磁盘缓冲，不重编码拼接；CI 上存出 30.13 / 300.98 秒，保存 2.4 / 7.7 秒，工作集约 125 MB（软件编码，无声音）；v0.11.1 加声音后音画长度差 ≤ 0.1 秒，开声音 5 分钟工作集 183 MB（超目标）；**显卡编码、独占全屏画面、FPS 损失、真实声卡、内存：待实体机**，测法见 [docs/replay.md](docs/replay.md) |
| 游戏库 rs-game v0.1–v0.5 | 已实现 | CI；待实体机 | 附属功能，已暂停 |

## 版本计划

| 版本 | 线 | 内容 | 类型 | 衡量（实体机） |
|---|---|---|---|---|
| v0.8.0 | C | **显示模式原型** `rs-display`：列出显示模式；用 CCD（`SetDisplayConfig`）把桌面切到 4:3 分辨率并设为全屏拉伸（`DISPLAYCONFIG_SCALING_STRETCHED`，写入 Windows 的显示数据库，游戏用同一分辨率独占全屏时沿用）；`restore` 回到原模式。验证独占全屏下 Alt+Tab 是否不再切模式、4:3 是否拉伸。不用强制无边框代替 | 已实现 | 拉伸是否生效（截屏比例）、Alt+Tab 黑屏时间、模式切换次数；NVIDIA/AMD/Intel 各至少一台 |
| v0.9.0 | B | **组件替换 1：外壳**。接入 WinRust 的 topbar / rust-explorer / rust-search，替换 explorer 任务栏、StartMenuExperienceHost、SearchHost 的常驻部分；能一键回到原版外壳 | 已实现（WinRust 部件） | 空闲进程数、内存（CI 虚拟机上这三个原版组件合计约 400 MB 工作集，仅供参考） |
| v0.10.0 | C | **游戏会话**：进游戏时结束 ShellAppRuntime、开始菜单和搜索宿主，退出时拉回（CI 上外壳 368→118 MB）；游戏运行时压后台（WinRust eco 的 EcoQoS）、游戏进程优先级和电源计划、清备用内存（WinRust mem）、按游戏开关全屏优化。每项可单独开关做 A/B，收益测不出的去掉 | 已实现 + 配置 | 1%/0.1% Low、P99 帧时间，空载和有后台负载两种 |
| v0.11.0 | C | **回放录制** `rs-replay`：DXGI 桌面复制（不注入游戏；原计划 Windows Graphics Capture，理由见 docs/replay.md）→ 显卡硬件编码（Media Foundation：NVENC/AMF/QSV）→ 编码后的片段写进磁盘环形缓冲（内存占用不随时长增长），热键保存最近 **30 秒到 5 分钟**（可设置）为 MP4 | 已实现 | 开/关录制的 FPS、1% Low、CPU、内存、保存耗时；对照 Game Bar 和显卡厂商录制 |
| v0.11.1 | C | 回放加系统声音（WASAPI 环回 → AAC，和画面同一时钟） | 已实现（CI 用测试音验证；真实声卡待实体机） | 音画同步、CPU 增量、内存 |
| v0.12.0 | A | **精简 2**：计划任务、后台应用、开机自启，同样分级、记日志、可还原；每项写明来源 | 配置（已实现；UWP 逐应用后台限制没做，自启只列出） | 空闲进程、线程、内存、CPU 唤醒 |
| v0.13.0 | B | **组件替换 2**：按实测，替换仍偏重的组件（候选：设置里的后台宿主、通知和小组件相关进程、任务管理器用 WinRust rtaskmgr）；输入法、安全中心、更新保留 | 已实现（任务管理器、设置用 WinRust 插件，CI 对比过；通知和小组件进程在 v0.12 用策略关掉） | 进程数、内存 |
| v0.14.0 | 全部 | **方式 A 一键装上、一键还原**：`rs-env` | 已实现（CI） | 还原后和原来一致 |
| v0.15.0 | 全部 | **方式 B：`rs-vhd`**：固定大小 VHDX + DISM 写入你自己的官方镜像 + 只加一条启动项，一条命令删掉；评估见 [docs/mode-b.md](docs/mode-b.md) | 已实现（CI 创建、删除） | 能否启动、Vanguard：实体机 |
| v1.0.0 | 全部 | **完整环境与恢复**：方式 A（当前系统 + 配置 + 替换组件，一键全部还原）定型（v0.14 已实现，待实体机）；方式 B（VHDX 原生启动的第二个 Windows 11，已评估：可行，见 docs/mode-b.md）；METRICS.md 第 5 节兼容性清单全部通过 | — | 实体机全量 |
| v1.1.0 | B（方式 B 镜像） | **离线移除不必要的 Windows 组件**：在 VHDX 里、第一次开机前，用 DISM 离线删预装应用和可选功能（不碰当前系统）；每项写明来源，保留商店、Xbox/游戏栏、媒体组件、输入法、安全中心、更新 | 已实现：17 个预装应用（`rs-vhd create --trim`；alpha.17 加了微软弃用的地图、提示、Cortana、3D 查看器）；alpha.4 第二步：关掉 PowerShell 2.0、删步骤记录器和写字板（只收微软列为弃用/移除的）。配置/离线；CI 验证解析和失败清理，真实镜像待实体机 | 首次开机后进程、内存、磁盘占用；游戏和 Vanguard 正常 |
| v1.2.0 | A + B | **精简系统服务、驱动及启动链**：开机启动的服务、驱动和启动项按依据分级，镜像里离线设置，当前系统走 rs-tune（可还原） | 已实现镜像部分：rs-tune 推荐档的服务和策略离线写进 VHDX（`--trim`/`tune-image`，配置/离线，CI 验证）；`rs-bench boot` 只读测开机和慢启动项。驱动按实测数据再定，alpha.10：`rs-bench drivers` 只读列出开机启动/运行中的驱动和厂商（CI 验证）；alpha.21：`rs-bench services` 同样列出服务（svchost 里的记到真正的 DLL，CI 验证）；alpha.41：结果里加 not-microsoft.txt，只列正在运行的非微软驱动和服务（CI 验证）；alpha.43：`rs-bench targets` 按 METRICS.md 逐项判空闲目标（CI 验证格式）；alpha.93：`rs-bench startup` 只读列出登录自启程序和厂商（CI 验证）；alpha.94：`rs-bench diff` 按名字比较两边的自启程序（CI 验证）；alpha.95：每项写任务管理器里的开/关（CI 验证）；alpha.96：开机/登录触发的计划任务也列进去（CI 验证）；alpha.97：not-microsoft.txt 也列开着的非微软自启项（CI 验证）；alpha.98：diff 写两边开关不同的自启项（CI 验证）；alpha.101：idle.json 和 diff 写电源计划（CI 验证）；alpha.102：targets 遇到两边电源计划不同先提示不可比（CI 验证） | 开机时间、空闲进程/线程/内存 |
| v1.3.0 | C | **重构游戏运行期间的后台进程管理**：在 rs-session 基础上，按实测决定哪些后台在游戏时暂停、降优先级或推迟 | 已实现第一步：`rs-session auto` 自动认出独占全屏游戏并开/关会话（不用写游戏名）；CI 验证空闲开销，识别和收益待实体机；alpha.9：每次会话结束输出后台 CPU 报告（session-report.txt），下一步按它定（CI 验证）；alpha.15：`--eco-list` 按报告点名整局降级（CI 验证）；alpha.19：报告末行直接给出下一局可用的 `--eco-list`（CI 验证）；alpha.26：最近 20 局的报告存进 session-history.txt（CI 验证）；alpha.33：`rs-session history` 汇总多局里常占 CPU 的后台程序（CI 验证）；alpha.47：`--eco-list history` 直接用这份名单（CI 验证）；alpha.79：报告加一行整局的 DPC + 中断占比和最忙的核，用来分辨卡顿来自驱动还是后台程序（CI 验证）；alpha.80：`rs-session history` 汇总多局的这一行（CI 验证）；alpha.81：报告记游戏运行时的系统计时器精度（只测量，CI 验证）；alpha.85：报告记开局和结束时的进程、线程、已提交内存（CI 验证）；alpha.87：`rs-session history` 也汇总多局的计时器精度和一局里进程、线程的增减（CI 验证）；alpha.88：报告和汇总加游戏期间最低可用内存（CI 验证）；alpha.91：报告加游戏期间硬页面读取（CI 验证）；alpha.92：history 汇总这一项（CI 验证）；alpha.99：报告记游戏时的电源计划（CI 验证）；alpha.104：frames.cmd 记每次录制的电源计划，ab 遇到不同计划先提示不可比（CI 验证）；alpha.100：history 汇总多局的电源计划（CI 验证） | 1%/0.1% Low、P99 帧时间、输入延迟 |
| v1.4.0 | C | **优化全屏切换、多显示器和 DWM 交互**：4:3 拉伸独占全屏、Alt+Tab 时副屏不闪 | 已实现第一步：`rs-session --display` 在游戏进全屏前设好拉伸桌面、退出还原（CI 验证设置和还原）；alpha.7：`rs-display watch` 记录每块屏的信号/模式变化，查副屏闪的原因（CI 验证）；alpha.13：同一时间线记前台程序和是否盖满整屏；alpha.18：结束时按屏给结论（黑没黑过、几次）和切换后多久稳定（CI 验证）；alpha.23：`rs-bench frames` 报告经合成器的帧占比和显示延迟（CI 验证）；alpha.70：watch 给每次 Alt+Tab 计时（松开 Alt 到程序到前台、到各屏稳定的毫秒）；alpha.83：`rs-display status` 写每块屏 HDR 开没开（只读，CI 验证）；alpha.84：watch 记 HDR 开关变化（CI 验证）；alpha.86：set 时主屏开着 HDR 就提示（CI 验证不误报）；alpha.89：status 写每块屏驱动是否支持多平面叠加（只读，CI 验证）；alpha.103：status 写系统是否允许撕裂（窗口化可变刷新的前提，只读，CI 验证）；副屏闪不闪待你的录屏 | 你的录屏：Alt+Tab 耗时、副屏是否闪烁 |
| v1.5.0 | C | **优化 GPU 硬件编码回放**：rs-replay 的捕获和编码路径 | 已实现第一步：按时间每 2 秒一个关键帧，保存长度最多多约 2 秒（CI 验证软件编码器）；alpha.11：停止时报告每帧交给编码器的耗时和捕获重开次数（CI 验证）；alpha.22：停止时报告录制程序自己的 CPU 和内存（CI 验证）；alpha.28：报告录制期间第一分钟和最后一分钟的内存，看是否一直涨（CI 验证）；alpha.32：写出涨得最多的一次和第几秒；alpha.37：`rs-replay save 30s` 从更长的缓冲里只存最后一段（CI 验证）；alpha.45/50/51：停录和保存时按 METRICS 第 4 节写目标，保存耗时拆成收尾和拼接；alpha.54：写拼接速度（就是磁盘速度）；alpha.55–63：查收尾慢，停录时写每段收尾毫秒、编码器落后毫秒、每秒收进/编出帧数；四种改法（写入器低延迟、不限速、降帧、编码器低延迟）在 CI 上都没用，已撤回，等实体机数据；alpha.64–66：保存时收尾和拼接同时进行，CI 上 5 分钟保存从约 8.2 秒降到约 4.2 秒；alpha.90：停录时写录制程序自己最多用的显存（CI 验证）；显卡编码器路径和帧时间影响待实体机 | 开/关录制的帧时间、CPU、显存 |
| v2.0.0 | 全部 | **构建独立、可重复部署的 WinRust 系统镜像**：从官方镜像一条命令生成精简好的 VHDX/WIM，可重复、可校验 | 第一步已实现（2.0.0-alpha.1）：`rs-vhd create --trim --tools` 一条命令出精简 VHDX，程序和 build.txt 在镜像里；alpha.2：`rs-vhd capture` 打包成可在别的电脑部署的 WIM（CI 验证）；alpha.3：`--setup` 第一次登录自动 `rs-env install`（CI 验证任务定义）；alpha.5：`rs-vhd verify` 按 build.txt 的 SHA-256 只读校验镜像（CI 验证）；alpha.14：`create --like <build.txt>` 照旧的 build.txt 重做、先核对源镜像（CI 验证试运行）；alpha.12：build.txt 记源镜像 SHA-256，`verify --wim` 核对来源（CI 验证）；alpha.8：`--host-drivers` 离线加本机驱动（CI 只验证计划）；alpha.24：`rs-vhd next` 只让下一次重启进游戏系统，默认项不变（CI 验证）；alpha.65：可重复构建，同一提交在两个文件夹各构建一次逐字节相同（CI 验证，见 docs/reproducible.md）；alpha.67：KIT.txt 写明套件程序和干净重建是否相同；alpha.72–73：build.txt、`--version` 记下源码提交和 Rust 版本；alpha.74：固定 Rust 版本；alpha.75：`--like` 带上 `--tools`，程序来源不同时提示；alpha.76：所有 `--version` 写明提交和 Rust 版本；alpha.77：打包的 WIM 带 .sha256，部署前核对；alpha.78：8 个程序的 `--version` 都写明提交和 Rust（CI 验证） | 实体机全量；**12-31 虚拟机端到端：最小镜像 `capture --fast` 成 7.8 GB WIM，Windows 安装程序装到全新虚拟机，WinRust 随镜像装好，`verify --here` 9 个程序全一致（83 进程、1554 MB，虚拟机数字）** |

## 最先做：实体机测试套件（Vincent 12-16 列的 5 项）

| # | 内容 | 现状 |
|---|---|---|
| 1 | 原版 Win11 与 WinRust 自动化 A/B | alpha.105：`abtest stock` / `abtest winrust` / `abtest compare`（CI 验证；真实数字待实体机） |
| 2 | 帧时间、1% Low、0.1% Low、DPC 延迟 | 帧时间三项已有（frames.cmd + `rs-bench frames`）；alpha.106 `rs-bench dpc`：DPC/ISR 每次多少微秒、最慢的驱动，进了 `all` 和 abtest（CI 验证；真实数字待实体机） |
| 3 | 双显示器 4:3 拉伸切屏 | alpha.107 `switchtest`：对照、拉伸、保持比例三段，每段 Alt+Tab 5 次，记副屏黑没黑和毫秒数，自动还原（CI 验证；验收以你的录屏为准） |
| 4 | 回放开启前后损耗 | alpha.105 起包含在 abtest 里（开/不开各 3 次，METRICS 第 4 节目标）；**12-31/01-01**：v2.0 的 WIM 用 Windows 自己的图形安装程序装到第二台已跑通（虚拟机），alpha.272 `rs-vhd usb` 在 Windows 上把它做成安装 U 盘（CI 验证，实体 U 盘启动待实体机）。安装界面就用微软的安装程序，不另写 |
| 5 | 可直接下载、安装、测试、卸载的 Release | alpha.108：套件里有 START-HERE.txt（下载、测原版、安装、测 WinRust、卸载）；推送 v 标签时 CI 打包成 zip 放进**草稿**预发布（不公开）。打标签和公开发布等你同意；**01-01 虚拟机排序**（完整成品空闲 60 秒）：内存前几是 Defender（不碰）、开始菜单宿主 133 MB 和 ShellAppRuntime 81 MB（上游 WinRust 有意依赖：商店应用、设置、截图工具剪贴板、通知；游戏时已收起）、OneDrive 115 MB（用户自己的启动项）、dwm；CPU 前几是 Defender、System、svchost、rs-session 78 ms/分钟。没有剩下不碰安全组件、又不改上游设计就能换的常驻进程；再往下要按实体机的排序 |

## 接下来：从 NT 起步的最小化系统（Vincent 12-16 对照 12-10 最初构想）

最初的说法是“先从 NT 开始，需要什么就加入什么”。现在的路线是完整 Windows 11 往下删。两条路的终点一样（只留需要的），
差别在方法。如实说明能做到哪一步：

- **不能字面上从内核往上搭。** 微软不提供客户端 Windows 的单独内核加组件的安装方式，组件只能整包装、整包删（DISM 的包、功能、
  能力、预装应用）。最小的官方形态 Windows PE 不能当日常系统：微软《Windows PE 简介》写明它“不是通用操作系统，只能用于部署和恢复”，连续运行一段时间（Windows 10 1803 起 240 小时）后会自动重启。
- **Vanguard 需要完整的客户端 Windows 10/11**，在 Windows 11 上还要 TPM 2.0 和安全启动（Valorant 支持页《Troubleshooting the VAN 9001, VAN 9003, or VAN 9090 Error on Windows 11》）。
  所以安全启动、TPM、VBS、内存完整性和它们依赖的服务一律保留，最小集合里写明。
- **能做的等价做法：** 自上而下删到一个逐项验证过的最小集合。每删一项都要有依据和一条撤销路径，删坏了用二分法找出是哪一项。
- **能小到什么程度现在说不出数字**，要在你的电脑上一组一组删、一组一组测才知道。不会先给承诺的数字。

| # | 内容 | CI 能验证 | 只能实机 |
|---|---|---|---|
| M1 | 组件清单和依赖图：从官方镜像离线读出全部包、功能、能力、预装应用、服务（含依赖的服务）和驱动（启动类型），生成依赖图。alpha.109 `rs-vhd inventory`（CI 验证）；alpha.123 列出还没分组测过的自动启动服务（CI 验证） | 读取完整、依赖图和镜像一致 | 对 Win11 官方镜像跑一次（挂载即可，不改系统） |
| M2 | 最小启动集合：必须保留的清单（启动链、登录、WDDM/DirectX、音频、网络、输入、Vanguard 及其安全前提、更新服务栈），每项写依据。alpha.110 起点：`must_keep_list` / `candidate_list`；alpha.124 加进微软标 Don't disable 的 16 个服务（CI 验证）；alpha.133 补全为 91 个，并从 rs-tune 删掉其中被误关的 4 个（CI 验证）（alpha.110 CI 验证，见 docs/minimal.md） | 清单里的每项在镜像中存在、依赖闭合 | 开机、登录、进游戏 |
| M3 | 按组移除、逐组验证：每次删一组生成一个镜像版本，记下删了什么、为什么。alpha.111 `rs-vhd group`：10 组（alpha.125 加 file-sharing，alpha.131 加 autoplay，alpha.136 加 mixed-reality、mobile-broadband、hotspot-media、backup-sync，alpha.137 加 bluetooth、wifi-direct，alpha.145 加 family-safety，共 19 组；alpha.145 起这一栏的 119 个服务每个都有归宿：组、rs-tune、故意保留或不收，逐个写原因）；alpha.140 关组之前列出连带停掉的服务（CI 镜像上只有蓝牙组会连带停掉每个用户的 BluetoothUserService）；alpha.141–142 最小起步：`group off all` / `create --groups all` 一次关掉 18 组（CI 镜像上 43 个服务），再按需 `on` 加回，`on all` 全部放回后每个服务的启动方式和原来一样（CI 验证），每项出自微软 IoT Enterprise 服务指南的 OK to disable，先关不删，可按组或按单个放回（CI 验证，见 docs/minimal.md）；alpha.117 `group vhd` 直接改 rs-vhd 做的镜像，不用自己挂载（CI 验证）；alpha.121 `create --groups` 做镜像时一起关，build.txt 记下、--like 重复（CI 验证） | 离线删除成功、镜像健康检查通过 | 开机、游戏、Vanguard、睡眠、更新；坏了二分定位 |
| M4 | 深度离线精简：rs-vhd --trim 从预装应用扩到包和能力。alpha.115 第一步：按微软弃用/移除清单加 Family Safety、Mixed Reality Portal、Telnet Client、WMIC，VBScript 写明不收的原因（CI 验证，见 docs/minimal.md）；alpha.122 第二步：Paint 3D、Application Guard（CI 验证） | 同 M3 | 同 M3 |
| M5 | Rust 原生替换：先按空闲快照里实际占内存和 CPU 最多的系统进程排序，只换排在前面的。alpha.114 `rs-bench rank`：排序并标出不换的（写原因）、shell、服务宿主和候选（CI 验证）；alpha.128–129 末尾列出剩下的候选，CI 上剩下的全是运行器和云代理（标为 not Windows），实际名单要实体机的 idle.json；alpha.130 先给实体机常见进程分好类 | 功能能跑 | 内存和 CPU 是否真的下降 |

性能研究（都只能实机得出结论，CI 只验证工具能跑）：

| 项目 | 做法和边界 |
|---|---|
| 13900K 大小核调度 | 只动后台：把后台进程放到能效核（微软文档的 CPU Sets API）和电源计划里有文档的异构调度设置；不打开、不调整游戏进程。alpha.113 `rs-session --ecores`（CI 验证）；alpha.119 记下电源计划的长/短线程调度策略，两边不同就说不可比（只读，CI 验证） |
| DPC/ISR 来源 | alpha.106 `rs-bench dpc` 找出最慢的驱动；改善靠换驱动或驱动设置，由你决定 |
| 内存和换页 | 测游戏中的硬缺页和待机内存，判断精简有没有让游戏少换页。alpha.112 `rs-bench memory`，abtest 报告第 6 段（CI 验证） |
| DWM 合成开销 | 测游戏中 DWM 的 CPU/GPU；独占全屏或独立翻转时 DWM 不参与，`composed_pct` 已能看出。alpha.116 `rs-bench dwm`，abtest 报告第 7 段（CI 验证）；alpha.118 报告第 8 段按目标写达没达到（CI 验证） |
| 输入延迟 | PresentMon 2.x 的输入到画面延迟（已在 frames 里） |
| 显示切换 | 桌面 16:9、游戏 4:3、独占全屏、副屏不黑；拉伸和保持比例两种（alpha.107 `switchtest`），以你的录屏为准 |

## 正常用就会攒数据（2026-12-23，alpha.148–157）

你不用专门测：`rs-env install` 装上后，登录时自动运行只测量的 `rs-session auto`，下面这些都从正常使用里攒下来，`rs-session history` 一条命令看结论。
每项都是“已实现，要实机数据”：CI 只证明功能能跑，不是性能结果。

| 以前卡在“要你的电脑” | 现在怎么拿到数据 |
|---|---|
| 帧时间、1% Low、0.1% Low | 每局游戏自动读 DXGI 的 Present 事件（不用 PresentMon），按这局开的选项分组比较（alpha.150–151） |
| 回放损耗 | `--replay` 让回放跟着游戏走，history 把开和不开的局分开比（alpha.157） |
| 4:3 拉伸、副屏不闪、Alt+Tab | 拉伸的局自动跑 display watch，记副屏黑没黑、每次 Alt+Tab 毫秒（alpha.152）；录屏仍是最终验收 |
| M5 用 Rust 换掉哪些进程 | 没人用电脑时每 20 小时测一次空闲，自动排出候选（alpha.153） |
| 最小起步后缺什么 | `rs-bench asked` 从系统日志找出被关掉、但有程序想启动的服务，并给出加回命令（alpha.148） |

仍然只能由你决定的：每组服务关不关（`rs-vhd group`）、SharedAccess 等三个服务、驱动（没有微软依据，不动）。

## 2026-12-23 第二轮（alpha.159–252）

| 版本 | 内容 | 类型 | 验证 |
|---|---|---|---|
| alpha.159 | `rs-display game`：读 Valorant 的 GameUserSettings.ini，对照拉伸桌面的分辨率、独占全屏、黑边，写明该在游戏里改哪项（只读，不改游戏文件） | 已实现 | CI 用样例文件；效果要实机 |
| alpha.160 | `rs-vhd create --minimal` = `--trim --groups all`：最小起步一条命令，缺什么由 `rs-bench asked` 找出再加回 | 已实现 | CI 验证计划；实机要你用 |
| alpha.161 | `rs-session history` 按选项组合对比 1% Low（alpha.171 起写出碰巧的机会，小于 1/20 才说“真差别”） | 已实现 | CI 从替身游戏一路跑到结论（alpha.167）；结论要实机数据 |
| alpha.162 | `--display game`：拉伸桌面的尺寸直接取游戏设置里的分辨率 | 已实现 | CI 用替身游戏验证；效果要实机 |
| alpha.163 | 每局记下硬件加速 GPU 计划开没开（图形内核接口，不碰注册表），history 分开比 | 已实现 | CI 验证能读；效果要实机数据 |
| alpha.164 | 空闲快照时顺带跑 `rs-bench asked`，history 列出被关掉但有程序要用的服务和加回命令 | 已实现 | CI 验证；名单要实机 |
| alpha.165 | history 汇总 Alt+Tab 毫秒数、有几局换了显示模式 | 已实现 | CI 验证计算；数字要实机 |
| alpha.166 | `rs-vhd create --setup --session`：第二系统第一次登录就自动测量、自动拉伸 | 已实现 | CI 验证文件和检查；第一次登录要实机 |
| alpha.167–168 | `rs-display game` 查“最后确认的分辨率”；窗口化全屏直接用拉伸后的桌面，也算对（以前判错） | 已实现 | 单元测试；效果要实机 |
| alpha.169 | rs-session 自己用效率模式跑，帧事件丢了会写明 | 已实现 | CI 验证效率模式开、没丢事件；对游戏的影响要实机 |
| alpha.170–171 | 对比结论只写不同的那几项，并写出碰巧的机会 | 已实现 | 单元测试 |
| alpha.172 | 窗口化全屏时 `--display game` 不照设置文件设桌面（那个分辨率不起作用） | 已实现 | 单元测试 |
| alpha.173–174 | M5 替换：`rs-replay shot` 截图，录着时热键 Ctrl+Alt+F11，没录时单独截一张就退出，不用 Game Bar 或截图工具 | 已实现，排名要实机 | CI 验证 PNG、尺寸、内存、无残留进程 |
| alpha.175 | 最小起步的依赖检查：CI 镜像关掉 19 组后自动服务 70 → 66，没有自动服务依赖被关掉的服务（固定检查） | 已实现 | CI；你的 Windows 11 要实机 |
| alpha.176、178、180 | 按需加回：也读 DCOM 10005；已不存在的服务不给错误命令；有启动触发器的服务注明可能是 Windows 自己要的 | 已实现 | 单元测试 + CI（DCOM 那条 CI 运行器不记事件，只靠单元测试） |
| alpha.177、184 | 每局记下游戏自己的设置和显示模式、DWM 的 CPU；history 按独占全屏 / 窗口化全屏分开比 | 已实现 | CI；结论要实机数据 |
| alpha.179、181 | M5 分类补齐（24H2 快速设置宿主、WMIADAP、运行器程序），CI 上替换候选为 0 | 已实现 | 单元测试 + CI |
| alpha.182 | 加回的服务记进 build.txt，`--like` 重建自动 `--keep` | 已实现 | CI 验证记录和计划；重建要实机 |
| alpha.183 | 空闲快照顺带测 DPC/ISR，history 列出最慢的驱动 | 已实现 | CI；数字要实机 |
| alpha.185 | `rs-vhd asked vhd`：在原来的 Windows 里读第二系统的日志，列出要加回的服务和这里能运行的命令 | 已实现 | CI 用导出的日志副本；读你的第二系统要实机 |
| alpha.186 | `rs-vhd verify` 列出后来加回的服务 | 已实现 | 单元测试 |
| alpha.187 | 空闲快照读 Windows 自己记的开机时间，history 显示 | 已实现 | CI（CI 机器的日志里没有开机记录）；数字要实机 |
| alpha.188 | 做镜像时数关组前后的服务（自动 / 按需 / 关闭），写进 build.txt | 已实现 | CI 只编译（CI 小镜像里没有 Windows）；要实机做镜像 |
| alpha.189 | history 一次只看一个选项，其他混在一起，各 3 局就比 | 已实现 | 单元测试；结论要实机数据 |
| alpha.190 | 每局都记 Alt+Tab 和副屏，history 把拉伸和不拉伸的局分开比 | 已实现 | 单元测试 + CI；结论要实机和录屏 |
| alpha.191–192 | `rs-env install` 改动前先测一次空闲，history 拿它和以后的空闲快照比（第二系统第一次登录时不测，因为镜像已离线精简过） | 已实现 | CI 验证测量；数字要实机 |
| alpha.193 | `rs-session auto` 按名字认出 Valorant，窗口化全屏的局也记得到 | 已实现 | 编译和单元测试；实机待用 |
| alpha.194 | `rs-display game`：窗口化全屏只有桌面是 4:3 才算 ok | 已实现 | 单元测试 |
| alpha.195 | 装前和现在对比时列出哪些服务不跑了、哪些是新跑的 | 已实现 | 单元测试；数字要实机 |
| alpha.196 | 按需加回在现在的 Windows 上也能做：`rs-tune restore <服务>` 只恢复这几个，其余改动保留 | 已实现 | CI 在虚拟机上单独恢复一个服务，只有它回去 |
| alpha.197 | 被要过的服务每行写出两种加回办法（rs-tune / rs-vhd） | 已实现 | 单元测试 + CI |
| alpha.198 | 推荐档加微软组策略 AllowGameDVR=0：Game Bar 的录制截图由 rs-replay 替换 | 配置（有微软文档） | CI 应用→还原一致；省多少要实机 |
| alpha.199 | CI 端到端：装完再测一次空闲，history 必须列出装前和现在的变化 | CI 验证 | 虚拟机数字只证明链路通 |
| alpha.200 | 空闲测量记下 WinRust 自己常驻工具的进程和内存，history 单独列出 | 已实现 | 单元测试 + CI；数字要实机 |
| alpha.201 | history 列出反作弊前提的现状（rs-tune check，只读） | 已实现 | CI 验证 |
| alpha.202 | DPC/ISR 最慢的驱动写明是什么、往哪里查（16 个常见驱动） | 已实现 | 单元测试；排名要实机 |
| alpha.203 | history 最后一行写出要看的事（反作弊问题、被要过的服务） | 已实现 | CI 验证 |
| alpha.204 | 空闲排名认得 NVIDIA、AMD、Realtek 的常见程序（不是 Windows，不算替换候选），Game Bar 和设置的进程 | 已实现 | 单元测试；排名要实机 |
| alpha.205 | `rs-bench diff` 两次空闲测量列出内存变化最大的程序 | 已实现 | 单元测试 + CI；数字要实机 |
| alpha.206 | 每次空闲快照记一行，history 列出最早和最新的对比（后台有没有越来越多） | 已实现 | CI 验证；数字要实机 |
| alpha.207 | history 里游戏时常忙的后台程序写明是什么（同一套分类） | 已实现 | 单元测试；要实机数据 |
| alpha.208 | `rs-display game` 查显示模式是否已确认；文档写明 history 每行怎么看 | 已实现 | 单元测试 |
| alpha.209 | `rs-session bundle`：平时攒的数据打成一个 zip | 已实现 | CI 验证 |
| alpha.210 | session-history.txt 留 60 局（原来 20），每个选项更快攒够 3 局 | 已实现 | 单元测试 |
| alpha.211 | `--display <游戏>=game:1280x960`：窗口化全屏时也拉伸桌面 | 已实现 | CI 验证；画面要实机录屏 |
| alpha.212 | history 第一行写记了几局、最新和最早的时间 | 已实现 | 单元测试 + CI |
| alpha.213 | 每局记下 Windows 游戏模式开关（只读），history 按它比帧时间 | 已实现 | CI 验证；结论要实机 |
| alpha.214 | 每局记下“窗口化游戏优化”开关（只读），history 按它比帧时间 | 已实现 | 单元测试 + CI；结论要实机 |
| alpha.215 | `rs-tune tasks`：所有开着的计划任务、触发方式和分类（只读），下一步精简从 untested 里挑 | 已实现 | CI 验证；列表要实机 |
| alpha.216 | 更多 Windows 必需的计划任务标成“留着”（从不关），untested 更少 | 已实现 | CI 验证 |
| alpha.217 | 计划任务第二批：DirectX、输入、激活、恢复等标成留着；软件自己放的任务单独归类 | 已实现 | 单元测试 + CI |
| alpha.218 | bundle 的 zip 里也有计划任务和登录启动程序的列表 | 已实现 | CI 验证 |
| alpha.219 | 空闲测量数开着的计划任务，装前和现在的对比多这一行 | 已实现 | CI 验证；数字要实机 |
| alpha.220 | `rs-display status` 提示屏幕没跑在最高刷新率（比如 240 Hz 屏跑 60 Hz） | 已实现 | 单元测试；要实机 |
| alpha.221 | history 也列出没跑在最高刷新率的屏，算进“to look at” | 已实现 | CI 验证 |
| alpha.222 | `rs-tune tasks --untested / --apps` 过滤 | 已实现 | CI 验证 |
| alpha.223 | 计划任务第三批“留着”：网络、存储、任务管理器、安全 | 已实现 | CI 验证 |
| alpha.224 | 每局查主屏有没有被游戏切到更低的刷新率 | 已实现 | 单元测试；要实机 |
| alpha.225 | history 汇总多局的主屏刷新率 | 已实现 | 单元测试；要实机 |
| alpha.226 | “to look at”也算主屏降刷新率和副屏黑屏 | 已实现 | CI 验证 |
| alpha.227 | `rs-display game` 写出游戏设置文件里的帧数上限 | 已实现 | 单元测试 |
| alpha.228 | rs-replay 开始时查盘上空间够不够存 3 段 | 已实现 | 单元测试 |
| alpha.229 | 回放和截图文件名带上游戏名（不打开游戏进程） | 已实现 | 单元测试 + CI |
| alpha.230 | `rs-replay tidy --keep 20g`：回放文件夹超量时删最旧的（加 --yes 才删） | 已实现 | CI 验证 |
| alpha.231 | bundle 的 zip 里也有显示器状态和反作弊前提 | 已实现 | CI 验证 |
| alpha.232 | `rs-display status` 写出窗口化游戏优化和游戏模式开关 | 已实现 | CI 验证 |
| alpha.233 | bundle 写明 zip 里有什么；START-HERE 加最省事的三条命令 | 已实现 | CI 验证 |
| alpha.234 | 回放保存卡住时写出卡在哪个片段、哪一步（CI 偶发卡住的定位） | 只加诊断 | CI 验证 |
| alpha.235 | `rs-tune tasks` 把没归类的任务分成“自己会启动”和“只在被请求时跑”，`--untested --own` 只列前者 | 已实现（只读） | CI 验证；收益需实体机 |
| alpha.236 | 修正：VDI 表里看过、故意留着的任务不再算 untested | 已实现（只读） | CI 验证 |
| alpha.237 | `rs-display game` 原样写出游戏的兼容性设置（属性 > 兼容性） | 已实现（只读） | CI 验证；影响需实体机 |
| alpha.238 | bundle 加 game-settings.txt（游戏显示设置和兼容性设置） | 已实现 | CI 验证 |
| alpha.239 | 每局选项行记下游戏有没有兼容性设置，history 能按它比较 | 已实现（只读） | CI 验证；差别需实体机 |
| alpha.240 | history 的“要看的”一行提到游戏有兼容性设置 | 已实现 | CI 验证 |
| alpha.241 | 回放保存没回应时也写出录制循环卡在哪一步（CI 偶发卡住的定位，第二步） | 只加诊断 | CI 验证 |
| alpha.242 | `rs-tune tasks` 写出每个任务上次跑的时间，和最近 7 天跑过的没归类任务数 | 已实现（只读） | CI 验证 |
| alpha.243 | history 列出没有来源、最近 7 天跑过的计划任务 | 已实现（只读） | CI 验证 |
| alpha.244 | bundle 加 inventory.json（这台 Windows 的包、功能、服务、驱动和依赖） | 已实现（只读） | CI 验证 |
| alpha.245 | bundle.md 说明 zip 里每个文件，放进套件 | 文档 | CI 验证套件 |
| alpha.246 | 修正：0/1 Hz 不算刷新率，不再给假的“刷新率偏低”和“主屏掉帧率” | 已实现 | CI 验证 |
| alpha.247 | 代码简化（调用其他程序的重复写法）；CI 汇总驱动数修正、外壳进程名单 | 简化 | CI 验证 |
| alpha.248 | 输出管道被提前关掉时安静结束，不再像崩溃 | 已实现 | CI 验证 |
| alpha.249 | 以服务功能命名的计划任务归到那个服务的决定下（打印、拨号、UPnP 等）；IoT 服务表全部有归属 | 已实现（只读） | CI 验证 |
| alpha.250 | PLA、PcaPatchDbTask 也归到各自服务的决定下 | 已实现（只读） | CI 验证 |
| alpha.251 | 装前装后对比每行写出 METRICS 目标和达到没有 | 已实现 | CI 验证；数字需实体机 |
| alpha.252 | --trim 补上弃用的行式打印机协议（LPD/LPR）；弃用表 2025–2026 年的应用和功能全部覆盖 | 已实现 | CI 验证；镜像需实体机 |

## 2026-12-25 转向：开发重心放回系统本身

你 12-25 贴来一份差距分析，又说分析里三个目标中的第三个排第一：**以 NT 为基础、大量 Rust 原生组件组成的极简游戏操作系统**。
所以顺序是：最小可启动集合（从 NT 起步、按需加组件）、组件依赖、镜像构建、Rust 原生替换排最前；虚拟机自动化测试是验证这些的手段，一起做；
优化工具类的增量（更多监测指标、服务分类、诊断报告）排最后。下面逐项对着仓库核过。分析里的完成度百分比是那份分析的估计，这里不改。

| 顺序 | 项 | 核对结果 | 状态 |
|---|---|---|---|
| 1 | 最小可启动集合：从 NT 起步，需要什么再加（“先从 NT 开始，然后需要什么就加入什么”） | 属实：现在是完整 Win11 往下删；已有依赖图（M1）、保留清单（M2）、19 组服务（M3）、离线删应用和功能（M4），但没开机验证过最小镜像 | 进行中：12-26 虚拟机测试最后一段写好：装好的 Windows 里用 `rs-vhd create --minimal`（精简 + 关掉全部服务组）从同一个安装镜像做 VHDX，放进自动登录应答，重启进去量内存、进程、正在跑的服务，和原版对比。12-30：虚拟机里最小镜像开机、自动登录、重启都正常；只精简镜像比原版少 5 个进程，省得多的是装上 WinRust（docs/vm-results.md）；最小镜像加 WinRust：87–88 进程、36 个 svchost、约 1590 MB（原版第一次登录 138、74、2517 MB）；开机 28.7 秒（原版 28.0，要 --text-menu）；切回原系统并删镜像后启动配置改回原样 |
| 2 | 虚拟机自动测试：安装、启动、登录、重启、还原（手段，和第 1 项一起） | Linux 运行器上 QEMU/KVM | **12-28 跑通**：Windows 11 企业评估版自动装、自动登录、原版 → rs-env 装 → 重启 → 还原 → 重启，约 20 分钟，结果在 docs/vm-results.md；找到并修了“全新 Windows 11 上程序启动不了”（alpha.261）。最小镜像那一步在补 |
| 3 | 更完整的组件依赖（包、功能、服务、驱动之间） | M1 已有服务和驱动的依赖；包和功能之间的依赖还没有 | 进行中：alpha.257 `rs-vhd features` 从服务清单读出功能和功能的上下级；alpha.258 加上包和包、功能在哪个包；alpha.260 `--services` 连上功能和它装的服务 |
| 4 | 镜像构建：可安装的定制 ISO 和图形化安装程序 | 现在有 VHDX 和 WIM（v2.0），没有 ISO 和安装界面 | 进行中：12-26 `.github/ci/make-iso.sh` 从微软 ISO 做我们自己的安装 ISO（根目录放应答文件、可换成 rs-vhd capture 的精简 WIM、超过 4 GB 自动拆成 .swm、UEFI 用微软自带的免按键启动镜像）；CI 在替身目录上检查 BIOS 和 UEFI 两个启动项都在、文件放对了；虚拟机安装改用它。真 ISO 能不能装要等下载地址；图形安装界面还没做；**12-31/01-01**：v2.0 的 WIM 用 Windows 自己的图形安装程序装到第二台已跑通（虚拟机），alpha.272 `rs-vhd usb` 在 Windows 上把它做成安装 U 盘（CI 验证，实体 U 盘启动待实体机）。安装界面就用微软的安装程序，不另写 |
| 5 | Rust 替换更深的系统组件（后台服务、图形路径） | 属实：现在换的是外壳、文件管理、任务管理器、设置、搜索、截图回放，多数来自上游 WinRust | 待做；先按空闲时最占资源的进程排序（M5），虚拟机里也能先排一次；**01-01 虚拟机排序**（完整成品空闲 60 秒）：内存前几是 Defender（不碰）、开始菜单宿主 133 MB 和 ShellAppRuntime 81 MB（上游 WinRust 有意依赖：商店应用、设置、截图工具剪贴板、通知；游戏时已收起）、OneDrive 115 MB（用户自己的启动项）、dwm；CPU 前几是 Defender、System、svchost、rs-session 78 ms/分钟。没有剩下不碰安全组件、又不改上游设计就能换的常驻进程；再往下要按实体机的排序 |
| 6 | Rust 外壳和原生外壳重复驻留 | 属实，12-28 虚拟机真实登录后确认：explorer 没了，但 StartMenuExperienceHost（137 MB）、SearchHost（111 MB）、ShellHost（40 MB）还在（docs/vm-results.md） | SearchHost：alpha.263 `rs-env install --search` 用微软的“完全关闭搜索界面”策略，虚拟机里真实登录后不再运行（进程 91 → 89）。StartMenuExperienceHost 和 ShellHost 还在，待做 |
| 7 | 更深离线精简：分清禁用、卸载、彻底移除 | 属实：服务是禁用、应用是卸载（可从商店装回）、功能是关掉或删除，没有统一写明每项属于哪种 | alpha.255 分清楚了：`rs-env changes` 和 docs/what-changes.md 按禁用、卸载、关闭、彻底移除四类列每一项和恢复办法；“更深”（多删什么）还要第 1 项的虚拟机验证 |
| 8 | 绝对性能指标放回验收标准 | 属实：METRICS 只有相对目标。12-10 原文没找到，数字照你贴来的分析 | **已做**：METRICS 第 0 节（空闲内存 ≤2.5 GB、Alt+Tab ≤100 ms、回放 FPS 降 ≤2%、1080p 120 FPS） |
| 9 | 游戏保持 4:3，切出桌面恢复原生分辨率，且不改物理信号 | 属实：现在整局把桌面设成 1280x960，切出来桌面也是 1280x960 | alpha.256 已实现 `rs-display try/prepare/unprepare`（按微软缩放数据库的规则）；CI 功能检查；显卡驱动照不照做需实体机检查 |
| 10 | Alt+Tab 量到画面真正恢复，不只是前台焦点 | 属实：现在记“程序到前台”的毫秒数，模式变化时另记“显示器稳定” | alpha.254 已实现 `rs-display watch --picture`：量到主屏第一张新画面，对照 ≤100 ms；CI 功能检查；默认不开，开着对全屏游戏有没有影响需实体机检查 |
| 11 | 回放 GPU 缩放、自定义输出分辨率（720p 到原始） | 属实：rs-replay 只有 --fps、--mbps、--len | alpha.253 已实现 `--res 720/1080/1440/native`，GPU 上缩放；CI 检查文件大小对、能保存；开销需实体机检查 |
| 12 | 游戏 CPU 调度 | 有后台效率模式、大小核分配，不碰游戏进程 | 已有第一步；再往下需实体机 |
| 13 | 独占全屏 Alt+Tab 和双屏不闪黑 | 提前把桌面设成游戏分辨率、GPU 缩放、信号不变，有信号监测 | 已实现，需实体机检查（你的录屏） |
| 最后 | 优化工具类增量：更多监测指标、服务分类、诊断报告 | 分析说得对，最近很多版本在这上面 | 排到最后，只在支撑上面各项时才做 |
| — | 实际游戏体验验收 | 没有实机结果 | 需实体机 |

## 下一步候选（2026-12-25 记）

| 项 | 卡在哪 | 怎么推进 |
|---|---|---|
| 让商店应用不在后台运行（Privacy/LetAppsRunInBackground = 2） | 12-25 再查：微软《Remove background task resource restrictions》（2023-02-24）写明这组策略管的是 UWP 应用；微软支持文章《Windows background apps and your privacy》写“桌面应用不在已安装应用里，用应用自己的设置”。也就是说游戏、启动器、Discord、Vanguard 这些桌面程序都不受它影响。组策略对应的注册表位置仍没读到原文（Privacy CSP 页面能取到的部分在 LetAppsAccessGraphicsCaptureProgrammatic 处截断） | **暂不加**：对游戏的预期收益小，又没有原文注册表位置。以后读到原文、且实体机空闲数据显示商店应用的后台进程占得多，再按原文加 |
| 更深的离线精简（M4） | 12-25 又对了微软弃用表（12-14 更新）和已移除表（8-25 更新）：只差 LPD/LPR 和 3D Builder，alpha.252 已加；26H2 新功能页、Search 策略页没有关后台的开关 | 新的弃用或移除公布后再加 |
| Rust 替换（M5） | 要按你电脑上空闲时真正占内存和 CPU 最多的系统进程排序；CI 上剩下的全是运行器和云代理 | bundle 里的 idle-rank.txt |
| Recall（屏幕快照）策略 | 12-25 读了微软《Manage Recall for Windows clients》（2025-12-10）：只在 Copilot+ PC 上有，默认不保存快照，要用户自己打开 | **不加**：游戏台式机一般没有它，有也默认关着 |
| 关多平面叠加（MPO）治副屏闪 | NVIDIA 支持文章网页抓不到，没读到原文 | 读到原文、且你的录屏显示副屏闪时再加，默认不开 |
| 计划任务里剩下的 untested（CI 虚拟机上 43 个，alpha.235 起分开：17 个会自己按时间、开机或登录启动，其余只在被请求时跑；alpha.236 把 VDI 表里看过的移出 untested） | 没有微软来源说可以关。12-25 又对了一遍现行的《Optimizing Windows configuration for VDI desktops》计划任务表（29 项，和 rs-tune 用的一致），这些都不在表里 | 用你 `rs-session bundle` 里的 tasks.txt（alpha.242 起有上次运行时间；history 列出最近 7 天跑过的），先找真的在跑的那几个的来源 |
| WinRust 外壳到底少几个进程 | 12-25 CI 输出写出：装上以后（CI 不能注销再登录）还有一个 explorer.exe（187 MB）、SearchHost、StartMenuExperienceHost、ShellHost，旁边多了 reshell、rs-shell、rust-explorer、topbar，所以 CI 上外壳进程 4 → 8～10。按 docs/shell-swap.md，StartMenuExperienceHost 和 SearchHost 登录后也会被 ShellAppRuntime 拉起来（只在游戏会话里结束），所以重启后也未必少；外壳省的是内存（explorer 157 MB → 四个部件约 73 MB），不是进程数 | 需实体机检查：重启后 `rs-session history` 的“since rs-env install”一节会写出真实进程数 |
| 帧时间、1% Low、副屏、刷新率的结论 | 要你的电脑 | `rs-env install` 以后正常玩，攒几局后 `rs-session bundle` 发我 |

## 已完成：游戏库（附属功能，已暂停）

| 版本 | 内容 | 类型 | 验证 |
|---|---|---|---|
| v0.1.0 | 全屏游戏库、Steam/Epic/GOG/手动列表、键盘+XInput、游戏模式（Game 配置 + 高性能电源） | 已实现 | CI；待实体机 |
| v0.2.0 | 封面图、最近玩过排在前面、游玩时长 | 已实现 | CI；待实体机 |
| v0.3.0 | 跟踪游戏进程：游戏退出自动回到游戏库并关闭游戏模式 | 已实现 | CI；待实体机 |
| v0.4.0 | 开机直接进游戏库（外壳模式）、系统菜单 | 已实现 | CI；待实体机；方向调整前已推送，之后不再开发 |
| v0.5.0 | 菜单里调音量、静音；顶部显示电量 | 已实现 | CI；待实体机；同上 |

## 原则

- 先测量，再改；每项改动都要能在实体机上 A/B 对比，没有收益的删掉。
- 性能、原生实现、代码简洁、好维护优先：Win32 API，运行时不用 PowerShell/.NET；常驻部分不轮询、不动画。
- 不做过度抽象、多余的兼容层和防御性代码；但每个系统改动都先记旧值，能还原。
- 反作弊兼容是硬要求：不注入、不挂钩、不关 VBS/HVCI/Secure Boot/TPM，不碰反作弊服务。
