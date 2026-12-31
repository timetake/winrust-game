# 实体机测试清单（按顺序做）

CI 只能证明能编译、能切换、能还原，**不能证明性能变好**。下面这些只能在你的电脑上测。
每项单独做，做完就还原，互不影响。工具都从 GitHub Actions 最新一次成功运行里取：
下载一个就够：最新一次成功运行页面底部的 **`winrust-game-kit`**（2.0.0-alpha.6 起），解压到一个文件夹，里面有 rs-bench、rs-tune、rs-display、
rs-session、rs-replay、rs-env、rs-vhd、WinRust 的 plugin-launcher.exe（CI 测过的固定版本，所有插件都在里面）和这份清单，
`KIT.txt` 里有版本和每个文件的 SHA-256。不用自己构建 WinRust。
都不碰 Vanguard、VBS、内存完整性、安全启动。

**alpha.149 起不装 PresentMon 也能测帧时间**：管理员终端 `rs-bench present 60 --app VALORANT-Win64-Shipping.exe --out frames\a1.json`，输出和 `frames` 一样，`rs-bench ab` 照样能比。

**第一次先做套件里的 FIRST-TEST.txt**（alpha.139）：约 30 分钟，空闲读数和 rank、双屏 4:3 切屏、回放，只测量、不安装。下面是完整清单。

## 不专门测也行：装好以后平时就攒数据（alpha.153–247）

`rs-env install --yes` 装好以后，`rs-session auto` 在登录时自动运行：每局游戏记一份报告，没人用电脑时大约每 20 小时测一次空闲。
攒几天以后，在管理员终端跑 `rs-session bundle`，把生成的 rs-session-data.zip 发我就行（里面有 `rs-session history` 的输出和它读的文件，逐个说明见 [bundle.md](bundle.md)）。各行是什么：

| 行 | 是什么 | 怎么看 |
|---|---|---|
| 每个游戏的帧时间、1% Low，按选项分组 | 每局的 PresentMon/DXGI 帧数据 | 范围不重叠、碰巧的机会 1/20 以下才算真差别 |
| Alt+Tab、副屏（拉伸和不拉伸分开） | 每局切屏多久、副屏有没有黑 | 4:3 拉伸那几局副屏应该一直不黑 |
| DWM during the game | 游戏时桌面合成器用的 CPU | 独占全屏应接近 0 |
| idle snapshot (M5) | 空闲时还剩哪些可替换的程序 | candidates left 越少越好 |
| since rs-env install | 装之前和现在的进程、线程、内存，哪些服务不跑了 | 一次各测一次，只是参考 |
| WinRust's own background tools | WinRust 自己常驻的开销 | 已经算在上面的数字里 |
| idle snapshots over N day(s) | 最早和最新一次空闲的对比 | 后来装的软件让后台变多会在这里看到 |
| anti-cheat prerequisites now | 内存完整性、安全启动、TPM、Vanguard 服务 | 有 PROBLEM 就先别玩，告诉我 |
| boot | Windows 自己测的开机时间 | 和装之前比 |
| idle snapshot DPC/ISR | 空闲时最慢的驱动和它是什么 | 超过微软 100 us 的次数越少越好 |
| turned-off services asked for | 被关掉但有程序要用的服务 | 每行写了怎么加回（`rs-tune restore <服务>`） |
| refresh rate | 没跑在最高刷新率的屏 | 照提示在 设置 > 系统 > 屏幕 > 高级显示 里改 |
| scheduled tasks that ... ran in the last 7 days | 没有来源、会自己启动、最近一周真的跑过的计划任务（alpha.243） | 下一批精简从这里找来源，你不用管 |
| options: … compat-settings | 每局记下 Valorant 有没有“属性 > 兼容性”里的设置（alpha.239） | `rs-display game` 原样列出；够局数后按它比较 |
| to look at | 最后一行：要看的事 | nothing 就是没事 |

这些都只读，不改系统。数字只在你的电脑上算数。

## 原版 Win11 对 WinRust：三条命令（alpha.105）

管理员终端，在套件文件夹里，PresentMon 命令行版放进同一个文件夹，Valorant 开着：

1. 原版 Windows 11 上：`abtest stock`。先空闲测 1 分钟（别动电脑），再提示你进游戏跑 3 次不录、3 次开着回放录，
   每次到同一路线起点按任意键，录 60 秒。
2. 进 WinRust（`rs-vhd next` 重启进镜像，或 `rs-env install` 之后）：`abtest winrust`，同样做一遍。
3. 两边都在同一个套件文件夹里时：`abtest compare stock winrust`，把 `ab-report.zip` 发我。

每边还会多一次“只测 DPC/ISR”的游戏运行（alpha.106）：同样进游戏按任意键，测 60 秒，不录帧时间。alpha.112 起这一次同时每秒记一次内存和硬缺页（`rs-bench memory`），报告第 6 段。alpha.116 起还同时记桌面合成 dwm.exe 的 CPU 和显卡占用（`rs-bench dwm`），报告第 7 段。报告第 8 段把这两项按 METRICS 第 2 节的目标直接写达到没达到（alpha.118）。

报告里有空闲目标、两边的平均 FPS、1% Low、0.1% Low、P99、卡顿次数、开回放的损耗，以及 DPC/ISR 最长多少微秒、哪个驱动最慢。两边电源计划不同时第一行会直接说不可比。
只要空闲对比：`abtest stock 0`。

## 双屏 4:3 切屏：一条命令（alpha.107）

在套件文件夹里运行 `switchtest`（不需要管理员），手机同时拍主屏和副屏。它分三段（对照、拉伸、保持比例），每段提示你进游戏
Alt+Tab 5 次，最后自动还原，写 `switch-report.zip`。详细说明见 [display-test.md](display-test.md) 的 E 节。

## 4:3 游戏、桌面保持原生分辨率（alpha.256，可选，两分钟）

想要的是：游戏里 4:3 拉伸，Alt+Tab 出来桌面还是原来的大小，显示器信号不变（主屏和副屏都不黑）。

1. `rs-display try 1280x960`：像游戏那样切到 1280x960 一秒再切回，告诉你现在游戏会拿到什么缩放、信号变不变。只改一秒，自动回来。
2. `rs-display prepare 1280x960`：在 Windows 的显示数据库里记下“1280x960 由显卡拉伸”，桌面回到原来大小（会黑屏三次）。打印的那行说游戏现在拿到什么、信号变不变。
3. 再进游戏试 Alt+Tab，录屏。要撤销：`rs-display unprepare`。

这是按微软“Scaling the desktop image”页面写的（游戏不指定缩放时用数据库里的值），显卡驱动听不听要你的机器上看。和 `rs-display set` 二选一：set 是整局把桌面也设成 1280x960。

## 只有半小时：最先做这 5 步（alpha.40）

都在套件文件夹里开终端，管理员只有第 1、5 步需要。做完发我两个 zip 和手机录像。

1. 右键“以管理员身份运行” `baseline.cmd`（约 1 分钟，别动电脑），屏幕上应显示 `kit: all ... match KIT.txt`。
2. 关掉游戏，`rs-display set 1280x960`；另开一个终端 `rs-display watch`。
3. 开 Valorant（1280x960 全屏），手机 120 帧以上录屏，Alt+Tab 切出切回各 5 次，盯副屏有没有闪；回到 watch 那个终端按 Ctrl+C，再 `rs-display restore`。
   watch 最后几行直接写结论：`second screen: ... never went black` / `went black ... not met`，以及切换有没有改动显示器（target none）。
   alpha.70 起最后一行 `Alt+Tab: N seen; ...` 是每次 Alt+Tab 从松开 Alt 到程序到前台的毫秒（典型值和最慢值）。
4. `rs-replay run --len 5m`，打 5 分钟以上，`rs-replay save 30s`，再 `rs-replay save`（存满 5 分钟），最后 `rs-replay stop`。
   每次 save 会写是否达到保存耗时目标；stop 会写 CPU、内存两项目标和编码器是不是 `(hardware)`。
5. 管理员运行 `baseline.cmd 改后`：zip 里会带上 watch 的记录、回放结果，以及和第 1 步对比的 diff-vs-baseline.txt。


开始前先在套件文件夹里右键“以管理员身份运行” `baseline.cmd`（alpha.27；只读，约 1 分钟，别动电脑），
它把开机时间、空闲占用、驱动、服务、反作弊前提（Secure Boot/TPM/内存完整性）、显示器、rs-vhd 状态打包成 `baseline.zip`，
把这个 zip 发我就行（alpha.34 起，做过游戏会话或回放之后再跑，zip 里也带上会话报告和回放结果）。也可以手动跑 `rs-bench all --out 原始 --label 原始`，把“原始”文件夹留着，之后每项的对比都用它：改完再跑一次 `rs-bench all --out 改后`，然后 `rs-bench diff 原始 改后` 直接出对比表（alpha.20）。

| # | 测什么 | 大约 | 要准备 | 记下哪些数 | 一条命令还原 | 详细步骤 |
|---|---|---|---|---|---|---|
| 1 | 4:3 拉伸（无黑边）+ Alt+Tab | 20 分钟 | 手机能录 120–240 帧；Valorant 设成 1280x960 全屏 | Alt+Tab 切出和切回各 5 次：主屏黑屏多少毫秒、副屏有没有闪/卡；画面是不是拉满没黑边；同时 PresentMon 录 60 秒，`rs-bench frames` 看 composed_pct（alpha.23） | `rs-display restore` | [display-test.md](display-test.md)（v1.4 起可加做 C：`rs-session --display` 自动设置和还原；alpha.7 起做的时候另开终端跑 `rs-display watch`，输出一起发我；alpha.18 起最后几行直接写副屏黑没黑过；alpha.83/84 起 status 和 watch 写每块屏 HDR 开没开、有没有切换；alpha.89 起 status 还写 MPO yes/no，录屏前先跑一次 `rs-display status` 发我） |
| 2 | 外壳替换（WinRust 部件） | 20 分钟 | 关掉其他程序 | 替换前后各重新登录一次跑 `rs-bench idle`：内存、进程数、线程数、CPU | `WinRust.exe rollback --yes` | [shell-swap.md](shell-swap.md) |
| 3 | 游戏会话 rs-session | 30 分钟 | PresentMon 2.x 命令行版放进套件文件夹；训练场固定路线 60 秒 | 不开 3 次（`frames a1`…`a3`）、开 3 次（`frames b1`…`b3`），之后 `baseline.cmd 改后` 会自动写 ab.txt：平均 FPS、1% Low、帧时间；`rs-bench ab` 的结果（alpha.35，自动判断差别是否大于波动）；每次会话结束的 `%LOCALAPPDATA%\WinRust\session-report.txt`（alpha.79 起里面的 DPC + 中断一行和 baseline.zip 里空闲时 `rs-bench idle` 的 `dpc_pct` + `isr_pct` 对比，明显更高说明可能是驱动；alpha.81/85/88 起还有计时器精度、进程线程数和最低可用内存三行，可用内存接近 0 的那几局卡顿先算换页；多玩几局后跑 `rs-session history` 一起发我） | `rs-session restore`（只在会话没正常结束时需要） | [session.md](session.md) |
| 4 | 回放 rs-replay | 30 分钟 | 同 3；耳机或音箱 | 是否 `(hardware)` 编码；开/不开录制的 FPS 和 1% Low（`frames replay\a1`…`replay\a3` 不录、`frames replay\b1`…`replay\b3` 录，结果单独写 ab-replay.txt，alpha.71 起最后两行直接写 METRICS 第 4 节的目标：平均 FPS 降幅 ≤ 3%、1% Low 降幅 ≤ 5% 达没达到）；30 秒和 5 分钟保存耗时；声音是否对得上；5 分钟内内存是不是一直涨；`rs-replay stop` 后打印的每帧耗时那一行和 `rs-replay itself`（它自己用了多少 CPU、内存）和 `memory while recording`（第一分钟和最后一分钟的内存，alpha.28）这两行；`rs-replay save` 那一行里的 `closing the newest segment`（显卡编码应远小于 CI 虚拟机的约 4 秒）；停录时 `closing a segment` 一行里视频编码器落后多少毫秒（接近 0 说明编码器跟得上，CI 虚拟机是 1–2 秒） | `rs-replay stop` | [replay.md](replay.md) |
| 5 | 任务管理器/设置换成 rtaskmgr、rust-settings | 15 分钟 | 进一局 Valorant | 游戏里 Ctrl+Shift+Esc 弹出多久、有没有掉帧；Vanguard 是否报错；两者内存 | `plugin-launcher uninstall rtaskmgr-win32 --yes` 和 `plugin-launcher uninstall rust-settings --yes` | [components.md](components.md) |
| 6 | 精简 rs-tune（服务、计划任务、后台） | 30 分钟（含 3 次重启） | 管理员终端 | 重启后 `rs-bench idle`：不改 / `apply recommended --yes` / `restore` 三次比较 | `rs-tune restore` | [trim2.md](trim2.md) |
| 7 | 整套环境 rs-env（前 6 项都过了再做） | 40 分钟（含 2 次重启） | 管理员终端；rs-env、rs-tune、plugin-launcher 放一起 | 原版 / 整套 / 还原后各一次 `rs-bench idle 60`；桌面和 Vanguard 是否正常 | `rs-env restore --yes` | [env.md](env.md) |

## 顺序和注意

- 第 1 项最重要：Alt+Tab 主屏黑屏时间和副屏不闪是验收标准，以你的录屏为准。
- 3、4 用同一条训练场路线，数字才能比。
- 同时用了 rs-tune 和 WinRust 部件时，反着还原：先 `WinRust.exe rollback --yes`，再 `rs-tune restore`。
- 有任何一项不对，把那一项“记下哪些数”那一列的结果和终端输出发给我就行。

## 8. 方式 B：rs-vhd（可选，约 1 小时，前面几项之后）

1. `rs-vhd check --on <没加密的分区>`，看有没有 problem。
2. 管理员：`rs-vhd create --wim <ISO 里的 install.wim> --on <分区> --index <你的版本> --minimal --setup recommended --search --host-drivers --menu 3 --text-menu --yes`（12-31 起推荐这一套，虚拟机里验证过：`--minimal` 是裁剪加全部服务组；`--menu 3 --text-menu` 把启动菜单改成 3 秒的文字菜单，否则有两个系统时每次开机多约 30 秒，删镜像时两项都改回；`--host-drivers`：把这台电脑的显卡、网卡等驱动离线加进去；`--trim`：第一次开机前删 17 个预装应用，并写入推荐档的服务和策略；`--setup`：rs-vhd 同一文件夹里的程序和 plugin-launcher.exe 复制进镜像的 C:\WinRustGame，第一次登录后自动装好环境）。
   做完先跑一次 `rs-vhd verify`，应该打印 verified。
3. 重启，启动菜单选 “WinRust Game”，完成初始设置；登录后等 1～2 分钟，看 `C:\WinRustGame\first-logon.log` 最后一行是 installed，注销再登录一次；装显卡驱动、Riot 客户端，进一局 Valorant（看 Vanguard 是否正常）。
4. 两边各跑 `rs-bench idle 60 --env physical`，并记一次同一个游戏的加载时间。
   进去以后管理员跑 `rs-bench all --out 镜像`，回到原系统也跑一次 `rs-bench all --out 原系统`，再 `rs-bench diff 原系统 镜像`：开机时间、空闲占用、驱动、服务一次对比完（只读，alpha.21；alpha.36 起还按名字列出只在一边运行的驱动和服务）。alpha.93 起文件夹里还有 startup.json：登录时自启的程序（微软文档里的 Run、RunOnce 注册表键和启动文件夹），每项写厂商和任务管理器里开没开（alpha.95），alpha.96 起还有开机/登录时触发的计划任务，开着的、非微软的排在前面。只列出，不改；哪些要关由你在任务管理器的“启动应用”里决定。alpha.94 起 `rs-bench diff 原系统 镜像` 也按名字列出只在一边自启的程序，alpha.98 起再列两边开关不同的。alpha.97 起 not-microsoft.txt 末尾也有开着的非微软自启项。alpha.101 起 diff 先写两边的电源计划，不一样时空闲数字不能直接比。
5. 回到原系统，`rs-vhd remove --yes`；启动菜单里那一项消失，原系统没有任何变化。

还原：`rs-vhd remove --yes`（在原来的系统里运行）。

## 9. 最小系统：一组一组关服务（M3，可选，第 8 项之后）

在原来的 Windows 里，管理员终端（镜像要已经用第 8 项做好）：

1. `rs-vhd group vhd`：列出 19 组和哪些已经关了。
2. `rs-vhd group vhd off <组名> --yes`：在镜像里关掉一组（只改启动方式，不删文件）。一次只关一组。
3. `rs-vhd next --yes --restart` 进镜像：登录、进一局 Valorant（Vanguard 正常）、睡眠再唤醒、检查一次更新、`rs-bench idle 60 --env physical`。
4. 回原系统。都正常就关下一组；有问题就 `rs-vhd group vhd on <组名> --yes` 整组放回，再一个服务一个服务地关，找出是哪一个，告诉我。

另一种做法（alpha.141，“先从最小开始，需要什么再加”）：`rs-vhd group vhd off all --yes` 一次全关，进镜像用一段时间，在镜像里跑 `rs-bench asked` 看哪些被关掉的服务有程序想用，再回原来的 Windows 用它列出的 `rs-vhd group vhd on <服务名> --yes` 加回来。

还原：`rs-vhd group vhd on <组名> --yes`（全部放回：`on all`），或者直接 `rs-vhd remove --yes`。

验证过的组可以在下次做镜像时直接带上：`rs-vhd create ... --groups <组名,组名>`（换电脑或删掉重做时，`--like build.txt` 会自动带上）。

