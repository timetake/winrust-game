# 游戏会话 rs-session（v0.10）

游戏运行期间临时改几样东西，游戏一退出就改回去。不改游戏进程本身，不碰反作弊，不留下任何重启后还在的设置。

```
rs-session run VALORANT-Win64-Shipping.exe --all      等游戏启动，开会话；游戏退出就收尾，然后结束
rs-session run <游戏.exe> --lean-shell --eco          只开其中几项（做 A/B 时一项一项开）
rs-session auto --all                                 v1.3：不用写游戏名，常驻后台；哪个程序进了独占全屏就给它开会话，退出就收尾，再等下一个
rs-session auto --all --borderless                    无边框全屏也算（Windows 分不清无边框游戏和全屏视频，所以默认不算）
rs-session run VALORANT-Win64-Shipping.exe --all --display 1280x960
                                                      v1.4：游戏一启动就设好 4:3 拉伸桌面（还没进全屏），退出就还原
rs-session auto --all --display VALORANT-Win64-Shipping.exe=1280x960
                                                      自动模式里同样，可以写多个 --display
rs-session restore                                    上次会话没正常结束（被强关、断电）时，把它留下的改动改回去
```

自动模式判断全屏用的是 Windows 自己的 `SHQueryUserNotificationState`（勿扰模式也靠它）：独占全屏的 Direct3D 程序返回
“D3D 全屏”。每 2 秒查一次，别的什么都不做。系统和保留名单里的程序（反作弊、语音、录屏、驱动面板）不会被当成游戏。
**待实体机验证：** Valorant 独占全屏时 Windows 是否报告为 D3D 全屏（预期是），会话是否在进游戏后几秒内自动开始。

| 选项 | 做什么 | 依据 | 类型 |
|---|---|---|---|
| `--lean-shell` | 结束 ShellAppRuntime、开始菜单宿主、搜索宿主；游戏退出后重新启动 ShellAppRuntime，另外两个随它回来 | 用 WinRust 外壳时它们没人用；CI 上外壳 368 → 114 MB。Explorer 还是外壳时自动跳过（Explorer 会马上把它们拉起来） | 已实现 |
| `--eco` | 每 5 秒找后台里平均占用超过半个核的程序，给它效率模式（EcoQoS + 空闲优先级），游戏退出或它被切到前台就恢复原优先级 | 和 Windows 任务管理器的“效率模式”同一个接口；规则照 WinRust 的游戏模式。永不处理：游戏本身、Vanguard / EAC / BattlEye / FACEIT、声音、显卡驱动、Discord、OBS 等 | 已实现 |
| `--eco-list a.exe,b.exe`（alpha.15） | 点名的程序整局游戏都进效率模式，不管忙不忙；名单照 session-report.txt 挑（alpha.19 起报告最后一行直接写好了建议名单；alpha.26 起最近 20 局（alpha.210 起 60 局）都在 session-history.txt，最新的在最上面；alpha.33 起 `rs-session history` 汇总这些局里一半以上都在后台占 CPU 的程序，并给出名单） | 同上，保护名单里的写了也不动，会打印出来 | 已实现 |
| `--ecores`（alpha.113） | 和 `--eco` 或 `--eco-list` 一起用：大小核 CPU（如 13900K）上，进了效率模式的后台程序只能在能效核上跑（微软 CPU Sets 接口 SetProcessDefaultCpuSets）；切回前台或游戏结束就解除，`restore` 也会解除 | 游戏、反作弊、声音、语音不碰；非大小核 CPU 只打印一行；不在 `--all` 里 | 已实现，效果待实体机 A/B |
| `--standby` | 空闲内存低于 max(512 MB, 内存 5%) 且备用列表超过 1 GB 时清空备用列表，最多每分钟一次。需要管理员 | 和 ISLC 的做法一样（WinRust 的 mem 模块）。只在内存紧张时才有用，16 GB 以上、后台不多的电脑多半一次都不会触发 | 已实现 |
| `--verbose` | 每 5 秒打印后台最忙的 3 个程序 | 排查用 | — |

每一项改动在做之前先写进 `%LOCALAPPDATA%\WinRust\session.txt`，正常结束时删除。

会话结束时的报告 `%LOCALAPPDATA%\WinRust\session-report.txt`：后台各程序整局用了多少 CPU，最后给出可用的 `--eco-list`。
alpha.79 起还多一行 `DPC + interrupts during the game`：整局里 CPU 花在 DPC 和中断处理上的比例，以及最忙的核。这和
`rs-bench idle` 的 `dpc_pct` + `isr_pct` 是同一个计数（每个核的 SystemProcessorPerformanceInformation），开局和结束各读一次。
驱动的 DPC 和中断会抢在所有线程前面运行，所以如果它明显高于空闲时，或者某一个核特别高，卡顿更可能来自驱动（网卡、声卡、
存储、显卡），去掉后台程序帮不了，要用 Windows Performance Recorder 查是哪一个驱动。这一行只给数，不判断好坏；判断要实体机上和空闲时对比。
alpha.80 起 `rs-session history` 也汇总最近各局的这一行（平均、最高、单核最高），多局都高才值得去查驱动。
alpha.87 起它也汇总计时器精度（各局见到的最细到最粗）和平均每局进程、线程的增减，例如 `system timer in 5 game(s): 0.50 to 15.62 ms`、`during a game, on average across 5 game(s): +2 processes, -40 threads`。
alpha.88 起报告还有一行 `lowest available RAM while the game ran: 4100 MB of 16000 MB (26%)`：整局里可用内存的最低点（每 5 秒读一次），汇总里取各局最低。接近 0 时卡顿多半来自换页，先关掉占内存的后台再比较；不对游戏进程开句柄。
alpha.91 起再加一行 `hard page reads while the game ran: N pages/s on average, M at most`：Windows 计数器 \Memory\Pages Input/sec，从磁盘读回内存页的速度。最低可用内存低、这一行又持续不为 0 的局，卡顿先算换页。注意它也包括从磁盘读入程序和数据文件（硬页错误不只来自页面文件）：CI 虚拟机可用内存 83% 时测试局平均也有 734 页/秒、最高 4240，开局加载时尤其高，所以单看这一行不能断定内存不够，要和最低可用内存一起看。
alpha.92 起 `rs-session history` 也汇总这一行：各局平均和最差那一局。
alpha.81 起再多一行 `system timer resolution while the game ran`：游戏运行时每 5 秒读一次系统计时器精度，写最细和最粗。
按微软 [timeBeginPeriod 文档](https://learn.microsoft.com/en-us/windows/win32/api/timeapi/nf-timeapi-timebeginperiod)，
计时器按所有程序请求里最细的那个运行，Windows 10 2004 起只有请求过的程序才保证拿到，Windows 11 起最小化或被遮住的程序也不保证。
所以这里显示约 15.6 ms 说明没有程序要求更细；显示 0.5–1 ms 说明有程序要求了，但不一定是游戏。会话只读，不改计时器。
alpha.85 起还有一行 `system when the game started / ended`：游戏开始和结束时整个系统的进程数、线程数和已提交内存（GetPerformanceInfo，和 `rs-bench idle` 同一个来源），看游戏期间后台有没有越开越多。

## CI 结果（虚拟机，只证明功能）

- `--eco`：一个占满一个核的后台 PowerShell 在会话开始 5 秒后进入效率模式，游戏退出后回到原优先级；
  手工留下的会话文件 `restore` 能改回。
- `--lean-shell`（WinRust 外壳下）：游戏运行期间三个进程都没有再出现，外壳工作集 114 MB；游戏退出后 ShellAppRuntime 立即回来。
- 帧时间、1% Low：虚拟机没有显卡，**测不了，必须实体机**。

## 实体机 A/B（待做）

准备：[PresentMon](https://github.com/GameTechDev/PresentMon) 命令行版，Valorant 训练场同一条路线（或同一张自定义地图），画质、分辨率、帧率上限都固定。

1. 开机 5 分钟后，后台照平时打游戏的样子开着（浏览器、Discord 等），不要特意关。
2. **A（关）**：不开 rs-session，进训练场，`PresentMon --process_name VALORANT-Win64-Shipping.exe --timed 60 --output_file a1.csv`，同一条路线跑 60 秒。重复 3 次（a1、a2、a3）。
   alpha.44 起套件里有 `frames.cmd`（PresentMon 2.x 命令行版放在同一文件夹）：`frames a1` 就是这一条命令，顺带写出 a1.json。
   alpha.48 起结果放在 frames 文件夹；不开叫 a1、a2、a3，开了叫 b1、b2、b3，之后跑一次 `baseline.cmd 改后`，zip 里就有这些文件和 A/B 结果 ab.txt。
3. **B（开）**：先 `rs-session run VALORANT-Win64-Shipping.exe --all --verbose`，再进游戏，同样录 3 次（b1、b2、b3）。
4. 每个文件 `rs-bench frames a1.csv --app VALORANT-Win64-Shipping.exe --out a1.json`，再 `rs-bench diff a1.json b1.json`。
5. 判定：平均 FPS 不降；1% Low、0.1% Low、P99 帧时间的差异要大于 3 次之间的波动才算有用。哪一项测不出差别就从默认里去掉。
   alpha.35 起一条命令直接判：`rs-bench ab a1.json a2.json a3.json vs b1.json b2.json b3.json`（alpha.38 起可以直接给 PresentMon 的 csv：`rs-bench ab a1.csv a2.csv a3.csv vs b1.csv b2.csv b3.csv --app VALORANT-Win64-Shipping.exe`，第 4 步可以省掉），每项给出两边平均、变化和组内波动，最后一列写 `bigger than the spread`（算数）或 `within the spread`（不算）。
6. 再加一组“有后台负载”：一边下载大文件或开着视频网页，一边重复 A/B，后台降速最可能在这里看出差别。
7. Vanguard：会话开着打一局匹配，确认没有被踢、没有报错。

把 `rs-session` 的输出和 json 发回来，我来整理结果。

alpha.47 起可以写 `--eco-list history`：直接用 `rs-session history` 给出的那串名单（最近几局里一半以上的局都占 CPU 的后台程序），
不用自己复制。名单为空时什么都不降级。反作弊、声音、语音、显卡程序照样不碰。

alpha.99 起报告还有一行游戏开始和结束时的电源计划名称，例如 `power plan while the game ran: Balanced`。只读：
rs-session 不改电源计划。实体机上如果 1% Low 偏低，先看这一行是不是“平衡”或厂商的省电计划。
alpha.100 起 `rs-session history` 也按次数汇总多局开局时的电源计划。

## alpha.150：每局自动记帧时间

会话开始时 rs-session 开一个只读的 ETW 跟踪，只收游戏进程的 DXGI Present 事件（和 PresentMon 的 MsBetweenPresents 同一个量）。会话结束时报告多一行 `frames (DXGI events): …`：帧数、平均 FPS、1% Low、0.1% Low、P99、卡顿次数。没有管理员权限时写 `not measured`；不走 DXGI 的程序（例如 OpenGL、Vulkan 直接出图）写 `fewer than 10 frames`。

## alpha.151：按选项比较

每局报告记一行 `options: lean-shell …, eco …, ecores …, standby …, eco-list …, display …`。`rs-session history` 末尾按游戏列出每种选项组合：几局、平均 FPS、1% Low（括号里是最低到最高）、0.1% Low，都是中位数。例如开 `--eco` 和不开各玩几局，就能直接看出有没有差别，不用专门测。

## alpha.152：拉伸会话自动记切屏

用了 `--display`（或 `rs-session auto` 里为这个游戏设了拉伸）时，整局都在跑 `rs-display watch`，报告末尾的 `display:` 几行就是它的结论：几次显示器变化、几次信号变化（屏幕黑一下）、副屏有没有黑过、Alt+Tab 的典型和最慢毫秒数。

## alpha.153：空闲时自动测一次

`rs-session auto` 等游戏的时候，如果键盘鼠标 10 分钟没动，每 20 小时测一次 60 秒空闲，结果在 %LOCALAPPDATA%\WinRust\idle-auto.json 和 idle-rank.txt。idle-rank.txt 的最后一行列出这台电脑上值得用 Rust 换掉的程序（M5）。
