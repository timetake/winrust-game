# 实体机测试：4:3 拉伸和 Alt+Tab（rs-display v0.8）

CI 虚拟机只有基础显示适配器和一块虚拟屏，只能证明“切换和还原”能跑通。**拉伸是否铺满、Alt+Tab 主屏黑多久、副屏闪不闪，
只能在你的电脑上测。** 下面每一步都可以随时用 `rs-display restore` 回到原样；重启电脑或重新插拔显示器也会自动回到原样
（rs-display 不写 Windows 的显示数据库）。它不碰游戏进程，也不改任何反作弊相关的设置。

## 准备

1. 从 GitHub Actions 最新一次成功运行的 artifact 里取 `rs-display.exe`，放到任意文件夹，在那里打开终端（不需要管理员）。
2. 手机录像设为 120 或 240 帧，镜头同时拍到主屏和副屏，录整个过程。
3. 记下：显卡型号和驱动版本、主屏分辨率和刷新率、副屏分辨率和刷新率、接口（DP/HDMI）、游戏和它的显示模式设置。
4. 运行 `rs-display status`，把输出存下来（`rs-display status > before.txt`）。
   alpha.83 起每块屏最后写 `HDR on` 或 `HDR off`（按微软《Use DirectX with Advanced Color》文档的方法读：输出的颜色空间是
   ST.2084/BT.2020 就是 HDR 开着）。主屏开着 HDR、游戏是 SDR 独占全屏时，进出游戏可能让显示器在 HDR 和 SDR 之间切换而黑一下；
   副屏闪的话也先看它是不是 HDR。这只是记录，rs-display 不改 HDR 设置；要不要关 HDR 测一次对照，由你决定。
   alpha.89 起再写 `MPO yes` 或 `MPO no`：显卡驱动是否支持多平面叠加（微软 IDXGIOutput2::SupportsOverlays 文档：
   只有主显卡的输出、并且支持多平面叠加时才返回是，所以接在别的显卡上的屏总是 no）。录屏对比时把这一列一起记下，
   方便以后对照副屏闪烁和驱动的关系。只读，不改任何设置。

## A. 对照组：不用 rs-display

1. 桌面保持原分辨率。游戏设为 1280×960（或你常用的 4:3）、**全屏**（不是无边框/窗口化全屏）、刷新率和桌面一样。
2. 进游戏后 Alt+Tab 切到桌面再切回，重复 5 次，每次间隔 3 秒。
3. 退出游戏。

## B. 用 rs-display

1. 关掉游戏，运行 `rs-display set 1280x960`。
   - 输出里每块屏都应是 `signal unchanged`（显示器收到的信号没变，所以不该黑屏、副屏不该闪）。
   - alpha.86 起：主屏开着 HDR 时，最后会多一行提示 SDR 游戏独占全屏可能让它在 HDR/SDR 之间切换而黑屏。如果 Alt+Tab 还黑，可以关掉 HDR 再测一次对照（设置 > 系统 > 屏幕），由你决定；rs-display 不改它。
   - 如果主屏出现黑边而不是拉满：在显卡控制面板把缩放设为“全屏”、在“GPU”上执行缩放，再运行一次。记下是否需要这一步。
2. 打开游戏，设置同 A：1280×960、全屏、刷新率和输出最后一行提示的一样。
3. 同样 Alt+Tab 5 次。
4. 退出游戏，运行 `rs-display restore`，确认 `rs-display status` 和 before.txt 一样。

## C（v1.4）. 不用手动 set/restore

B 做完后再测一次：先运行 `rs-session run VALORANT-Win64-Shipping.exe --display 1280x960`（rs-session.exe 和 rs-display.exe 放同一个文件夹），
再从 Riot 客户端启动游戏，同样 Alt+Tab 5 次。退出游戏后看 `rs-display status` 是否回到原样。

## D（2.0.0-alpha.7）. 让程序记下哪块屏换了模式

A、B 做的时候，另开一个终端先运行 `rs-display watch`，再去游戏里 Alt+Tab 切出切回各 5 次，回来按 Ctrl+C。
它每次显示配置变化都打一行：时间、哪块屏、变了什么。`SIGNAL ... -> ...` 表示那块显示器的信号变了，就是黑一下/闪一下；
只有 desktop、moved、scaling 变化不会让显示器黑屏。最后一行是总数。把整段输出和录屏一起发给我（alpha.40 起输出同时存在 `%LOCALAPPDATA%\WinRust\display-watch.txt`，跑一次 `baseline.cmd 改后` 就会打包进去）：
副屏如果有 SIGNAL 行，就是 Windows 在 Alt+Tab 时改了整个显示配置，能知道是哪一步；如果录屏里副屏闪了但这里没有 SIGNAL 行，
那就不是换模式，而是合成器（DWM）重绘，要换另一条路查。没有变化时它不占 CPU。
alpha.84 起开头每块屏也写 HDR 开没开；显示配置变化时如果某块屏 HDR 开关变了，会多一行 `HDR on -> off`（或反过来）。
alpha.92 起开头每块屏也写 `MPO yes/no`，和 status 一样。
alpha.13 起还会打 `front: 程序名` 行：每次切到前台的程序，盖满整块屏时后面跟 `covers \\.\DISPLAY1`，
这样能看出每次 SIGNAL 是紧跟在哪次 Alt+Tab 后面。
alpha.18 起结束时直接给结论：每块屏一行 `never went black`（没黑过）或 `went black N time(s)`（黑了几次），
再一行“几次切换动了显示配置、最慢的那次切换后多少毫秒才稳定”。副屏那行是 `never went black`、录屏里也不闪，这一项就过了。
alpha.70 起还给每次 Alt+Tab 计时：从松开 Alt（Windows 这时才切换）到别的程序到前台多少毫秒、到各块屏不再变化多少毫秒，
每次一行 `Alt+Tab N: ...`，最后一行 `Alt+Tab: N seen; ...` 是典型值和最慢值。它只用 Windows 的原始键盘输入“看”Alt 和 Tab
两个键（和按键显示软件一样只读，不发送也不拦截按键，别的键一律不记）。这是 METRICS 第 3 节“Alt+Tab 到桌面的时间”的测法，
目标等你的第一次结果当基线再定；手机录屏仍是验收标准。

## E（alpha.107）. 一条命令做完 A、B 和保持比例

套件文件夹里运行 `switchtest`（默认 1280×960、每段 60 秒；别的分辨率：`switchtest 1440x1080`）。它按顺序提示你：
A 对照（桌面不动）、B 拉伸铺满（`rs-display set`）、C 保持 4:3 两侧黑边（`rs-display set --keep-aspect`）。
D（alpha.259）桌面保持原来大小、游戏的 4:3 由显卡拉伸（`rs-display prepare`，结束自动 `unprepare`）：这一段 Alt+Tab 出来桌面就是原生分辨率。
每段回到终端按任意键后，进游戏 Alt+Tab 切出切回 5 次；同时 `rs-display watch` 记下每块屏有没有黑、每次 Alt+Tab 多少毫秒。
结束自动 `rs-display restore`，并核对显示配置和开始时一样。把 `switch-report.zip` 和手机录像一起发我。

## 要记下的结果

| 项 | A 不用 | B 用 rs-display |
|---|---|---|
| 进入游戏时主屏黑屏时长（数视频帧） | | |
| 每次 Alt+Tab 主屏黑屏时长（5 次） | | |
| 副屏有没有闪、卡（5 次） | | |
| 画面是否拉满、无黑边 | | |
| `set` 输出里有没有 `SIGNAL CHANGED` | — | |
| 需不需要改显卡控制面板的缩放设置 | — | |

把表格和 `set` 的输出发给我。通过标准：B 的 Alt+Tab 主屏黑屏明显短于 A（目标：看不到黑屏），副屏 5 次都不闪不卡，画面拉满。
NVIDIA、AMD、Intel 各有一台测过才算这一项完成。

alpha.46 起 `rs-display watch` 最后一行专门写副屏（不在 0,0 的那块屏）：`second screen: ... never went black` 表示信号没断过，
`went black ... target not met` 表示副屏黑过。只看得出“黑一下”这种闪，不黑只卡的那种还是以你的录屏为准。

alpha.103 起 `rs-display status` 最后一行写 `tearing allowed (variable refresh in windowed games): yes/no`：
系统（显卡驱动和 Windows）是否允许撕裂。微软的可变刷新率文档把它作为窗口化/无边框游戏用 G-Sync/FreeSync 的前提。
独占全屏不受这一行影响。只读。

## alpha.159：游戏自己的设置要和桌面一致

`rs-display set 1280x960` 之后运行 `rs-display game`：读 Valorant 的 GameUserSettings.ini，看分辨率是不是 1280x960、是独占全屏还是窗口化全屏（两种都行：窗口化全屏直接用拉伸后的桌面，Alt+Tab 完全不换模式）、黑边关没关。都 ok 时，Alt+Tab 不需要换显示模式，主屏和副屏都不该黑。哪一项不对，就在游戏设置里改那一项（不改文件）。

`--display game`（alpha.162）：不用自己写尺寸，取游戏设置里的分辨率，两边自然一致。
