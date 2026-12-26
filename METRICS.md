# 指标 / Metrics

所有数字都标来源：**CI**（GitHub Actions `windows-latest`，Windows Server 虚拟机，无独立显卡，只证明功能）或
**实体机**（写明 CPU、GPU、内存、Windows 版本和驱动版本）。只有实体机结果能用来说“变快了”。

## 0. 绝对指标（2026-12-25 放回验收标准）

下面几项是固定的数，和后面各节“相对本机基线”的目标并列，两种都要达到才算过。数字照你 12-25 贴来的差距分析里写的“最初目标”；
12-10 的原文没在仓库和能读到的聊天里找到，以后找到原文以原文为准。全部要实体机测，CI 结果不算。

| 指标 | 绝对目标 | 怎么测 |
|---|---|---|
| 空闲内存（已用物理内存） | ≤ 2.5 GB | `rs-bench idle 60`，`ram_used_mb`，登录后静置 10 分钟 |
| 独占全屏 Alt+Tab | ≤ 100 ms，量到画面真正出来（不只是程序到前台） | `rs-display watch --picture`（alpha.254）量到主屏第一张新画面；需实体机检查 |
| 回放开着时平均 FPS 下降 | ≤ 2% | abtest，录 vs 不录，各 3 次 |
| 即时回放 | 1080p 120 FPS 录得下来（不丢帧，编码跟得上） | `rs-replay run --fps 120` 加 history 的编码落后时间；输出分辨率选项待做（ROADMAP P1-3） |

## 1. 空闲系统（登录后静置 10 分钟，再采样 60 秒；`rs-bench idle 60`）

| 指标 | 怎么测 | 目标（相对本机基线，待实测） |
|---|---|---|
| 进程数 | GetPerformanceInfo | ≤ 基线的 60% |
| 线程数 | GetPerformanceInfo | ≤ 基线的 70% |
| 句柄数 | GetPerformanceInfo | ≤ 基线的 70% |
| 已提交内存（commit） | GetPerformanceInfo | ≤ 基线的 70% |
| 已用物理内存 | 总内存 − 可用 | ≤ 基线的 70% |
| 运行中的服务数 | 服务管理器枚举 | ≤ 基线的 70% |
| 开着的计划任务数（alpha.219） | 任务计划程序枚举（含隐藏的），`tasks_enabled` | 低于基线；每个关掉的都要有来源（`rs-tune tasks`；alpha.235 起 `--untested --own` 只列会自己按时间、开机、登录启动的，先看这些） |
| WinRust 自己常驻的开销（alpha.200） | rs-session、rs-replay 的进程数和内存，`winrust_tools` | 算在上面的数里，越小越好 |
| 空闲 CPU | GetSystemTimes，60 秒平均 | ≤ 0.5%，且不高于基线 |
| DPC + 中断时间 | 每核 DPC/中断时间，60 秒平均 | 不高于基线 |
| 开机到桌面 | 系统诊断日志 BootTime（需管理员） | 不慢于基线 |

两次 `rs-bench all` 的结果用 `rs-bench targets 原版 新` 逐项对照上表（alpha.43；第二次 baseline.cmd 自动附上）。
两边必须是同一个电源计划（idle.json 的 `power_plan`）；不同时 targets 第一行会说明不可比（alpha.102）。

## 2. 游戏帧时间（PresentMon 采集 CSV，`rs-bench frames <csv>` 统计）

同一游戏、同一场景、同一画质、同一电源计划（frames.cmd 自动记下，不同时 `rs-bench ab` 第一行会提示，alpha.104），每种配置至少 3 次、每次 ≥ 60 秒。

| 指标 | 定义 |
|---|---|
| 平均 FPS | 1000 / 平均帧时间 |
| 1% Low FPS | 最慢 1% 帧的平均帧时间换算成 FPS |
| 0.1% Low FPS | 最慢 0.1% 帧同上 |
| P99 帧时间 | 第 99 百分位帧时间（ms） |
| 帧时间标准差 | 越小越稳 |
| 卡顿帧数 | 帧时间 > 2 × 中位数 的帧数 |
| 显示延迟 | PresentMon 的 MsUntilDisplayed（1.x）/ DisplayLatency（2.x）平均，`display_latency_ms`（alpha.23） |
| 经合成器的帧占比 | PresentMode 以 Composed 开头的帧占比，`composed_pct`（alpha.23）：独占全屏/独立翻转应接近 0；高说明游戏画面走了 DWM，多一帧延迟，Alt+Tab 体验也不同 |
| 输入延迟 | PresentMon 2.x 的 AllInputToPhotonLatency（或 ClickToPhotonLatency）平均，`input_latency_ms`（alpha.25；CSV 里没有就是 null） |

目标：平均 FPS 不下降；**1% / 0.1% Low 和 P99 帧时间改善超过噪声**才算优化成功。噪声的判法（alpha.35 起 `rs-bench ab` 自动判）：
两边各至少 3 次，平均值的差大于任一边组内的波动（最大减最小），写 `bigger than the spread`；否则 `within the spread`，不算结果。
后台有负载（下载、浏览器）时也测一遍，这是精简最可能体现差别的场景。

DPC/ISR 延迟（alpha.106，`rs-bench dpc`，abtest 每边一次游戏中运行）：目标是最长的单次 DPC ≤ 100 µs、ISR ≤ 25 µs，
这是微软给驱动作者的上限（《Guidelines for Writing DPC Routines》《Example 15: Measuring DPC/ISR Time》），超过的次数和对应驱动
写在 dpc.json 里。它说明哪个驱动可能造成卡顿，但改善它靠换驱动或改驱动设置，不靠精简系统，所以不算 WinRust 的成败指标。

内存和换页（alpha.112，`rs-bench memory`，abtest 和 DPC 那一次同时测）：每秒一次读微软 Memory 计数器。主要看
`Page Reads/sec`（为解决硬缺页而读盘的次数，微软说明里称它是“造成全系统延迟的那类缺页的主要指标”）在游戏中有几秒不为 0、
总共读进多少 MB，以及最低可用内存和待机缓存。目标：WinRust 一边游戏中的硬缺页读盘秒数和读入量不高于原版；数字只在实体机上有意义。

桌面合成（alpha.116，`rs-bench dwm`，同一次运行里同时测）：每秒一次 dwm.exe 的 CPU（占一个核的百分比，按进程时间算）和它在显卡
3D 引擎上的占用（PDH 的 GPU Engine 计数器，就是任务管理器里那一列的来源）。独占全屏或独立翻转时游戏的画面不经过 DWM（frames 里的
`composed_pct` 说明是哪种），这时剩下的就是副屏、悬浮窗之类的合成开销。目标：WinRust 一边不高于原版；只看实体机。

这两项的目标（alpha.118 起 abtest 报告第 8 段直接写 met / not met，`rs-bench game-targets <原版那边> <WinRust 那边>`）：
有硬缺页读盘的秒数、读入的 MB、DWM 的 CPU、DWM 的显卡 3D 占用（两边显卡都报这项时）都不高于原版。每边只有一次运行，所以只是提示，
结论要重复几次。

排查用、不算成败的两项（alpha.79/81，rs-session 每局报告写出）：整局的 DPC + 中断占比和最忙的核（和第 1 节空闲时的同一项对比，
明显更高说明可能是驱动），以及游戏运行时的系统计时器精度（只记录当时是多少，WinRust 不改它）。

## 3. 切换体验

| 指标 | 怎么测 | 目标 |
|---|---|---|
| 独占全屏 Alt+Tab 到桌面的时间 | 你手动 Alt+Tab，`rs-display watch` 记从松开 Alt 到别的程序到前台的毫秒（alpha.70；不往游戏里发按键）。注意：这是前台焦点，不是画面恢复 | ≤ 100 ms（第 0 节） |
| Alt+Tab 时是否切换显示模式 | 统计 WM_DISPLAYCHANGE 次数 | 桌面已是游戏分辨率时为 0 |
| 4:3 拉伸切换时间 | ChangeDisplaySettingsEx 前后计时 | 待基线 |
| 刷新率（alpha.220） | 每块屏的信号刷新率和它在同一分辨率下能到的最高值（`rs-display status`） | 每块屏都在最高值 |

## 4. 回放录制（录制开 vs 关）

| 指标 | 目标 |
|---|---|
| 平均 FPS 下降 | ≤ 3%（第 0 节的绝对目标更严：≤ 2%，以它为准） |
| 1% Low 下降 | ≤ 5% |
| 录制进程 CPU | ≤ 1 个逻辑核的 5% |
| 录制进程内存 | ≤ 150 MB，缓冲 30 秒到 5 分钟都一样（编码后的片段在磁盘环形缓冲里，不放内存） |
| 保存回放耗时 | 30 秒回放 ≤ 2 秒，5 分钟回放 ≤ 10 秒 |

对照：Xbox Game Bar 录制、显卡厂商录制（NVIDIA/AMD），同一机器同一场景。

## 5. 兼容性（每次发布前，实体机，通过/不通过）

- Vanguard 预检（Vanguard Pre-Check）通过，Valorant 能进对局
- msinfo32：基于虚拟化的安全“正在运行”，内存完整性开，Secure Boot 开，TPM 2.0 就绪
- DirectX 诊断无错误；显卡、音频、手柄、网络正常
- Windows 更新能检查和安装；设置、应用商店能打开
- 中文输入法正常
- `rs-tune restore` 之后，服务启动类型和注册表与应用前一致（用 rs-bench 的快照对比）

## 6. 结果存放

`bench/results/<日期>-<机器标签>-<ci|physical>.json`，路线图和 CHANGELOG 只引用实体机结果作为性能结论。
