# 版本记录 / Changelog

## v2.0.0-alpha.59（2026-12-15）

- v1.5：停录时的 `closing a segment` 一行改成写视频编码器在段结束时落后多少毫秒（典型值和最大值，跟得上时接近 0）。
  alpha.56 写的“没编码的帧数”在 CI 上一直是 0，没用；落后的毫秒数才看得出编码器跟不跟得上。实体机清单第 4 项看这一行。
  类型：**测量**。

## v2.0.0-alpha.58（2026-12-15）

- v1.5：撤回 alpha.57。不限速后 CI 虚拟机的软件编码器完全跟不上：段结束时积压到约 150 帧，内存从约 160 MB 涨到 800 MB，
  收尾一段要 40 秒，回放测试失败。结论：原来每段结束时视频落后 1–2 秒、收尾 2–4 秒，是软件编码器跟不上实时、
  写入器限速把录制拖慢后剩下的积压，不是程序的等待。开声音时积压多约 1 秒，原因还没查清。显卡编码器跟得上实时时这项应接近 0，
  实体机看停录时 `closing a segment` 那一行。类型：**撤回**；测量行（alpha.55–56）保留。

## v2.0.0-alpha.57（2026-12-15）

- v1.5：alpha.56 的 CI 结果：每段结束时视频编码器落后约 2 秒（开声音）或约 1 秒（关声音），声音那一路只落后约 0.1 秒；
  收尾时间约是落后时间的 2 倍。试验：关掉写入器的限速（微软文档里的 MF_SINK_WRITER_DISABLE_THROTTLING），看落后和收尾时间是否变小，
  同时看内存有没有因此上涨。类型：**试验**；没收益就撤回。

## v2.0.0-alpha.56（2026-12-15）

- v1.5：alpha.55 的 CI 结果：多出的约 2 秒在每段收尾（Finalize）本身，开声音每段 3.7–4.3 秒、关声音约 1.8 秒，每 10 秒都这样，
  不只保存时。这一版在收尾前读写入器的统计（微软 IMFSinkWriter::GetStatistics），停录时打印每段结束时视频还有几帧没编码、
  落后多少毫秒，看是不是软件编码器跟不上实时、带声音时积压更多。类型：**测量**；不改录制行为。

## v2.0.0-alpha.55（2026-12-15）

- v1.5：`rs-replay stop` 时多打一行：每段收尾（Finalize）通常多少毫秒、最多多少，以及为保存收尾的那几段各多少毫秒。
  用来查开声音时保存多等约 2 秒到底花在编码器收尾上还是别处。类型：**测量**；不改录制行为。

## v2.0.0-alpha.54（2026-12-14）

- v1.5：`rs-replay save` 那一行在拼接耗时后面写出拼接速度（`B ms joining at C MB/s`，文件大小 ÷ 拼接时间）。拼接只是原样抄片段，
  速度就是磁盘的速度：CI 虚拟机在 37–143 MB/s 间跳，所以拼接耗时忽快忽慢；实体机上 C 明显偏低就是回放文件夹所在的盘慢。
  类型：**已实现**；CI 验证打印的速度和文件大小、耗时对得上。

## v2.0.0-alpha.53（2026-12-14）

- v1.5：撤回 alpha.52 的低延迟模式。CI 前后对比，收尾最新片段的时间没有变短（30 秒回放 4.1 → 4.5 秒，5 分钟 4.05 → 4.08 秒，
  2 分钟 1.8 → 2.0 秒），CPU 也没变（约 46–48% 单核）。没有收益就不留。类型：**撤回**；保存慢在虚拟机软件编码器本身，要看实体机显卡编码。

## v2.0.0-alpha.52（2026-12-14）

- v1.5：回放编码打开 Media Foundation 的低延迟模式（MF_LOW_LATENCY，微软文档里的写入器属性，会传给编码器）：编码器不再为重排留帧，
  保存时收尾最新片段要等的更少，压缩率略低。CI 前后对比收尾耗时（alpha.51 起单独写出）。类型：**已实现**；效果以 CI 数字和实体机为准。

## v2.0.0-alpha.51（2026-12-14）

- v1.5：`rs-replay save` 的耗时拆成两段：收尾正在录的片段（等编码器写完）和拼接片段。CI 上 30 秒回放的 4.6 秒里只有 0.5 秒是拼接，
  所以慢在软件编码器收尾，不在拼接；实体机用显卡编码时看第一段是否降下来。类型：**已实现**；CI 验证（两段相加等于总数）。

## v2.0.0-alpha.50（2026-12-14）

- v1.5：`rs-replay save` 的输出写上存了多少秒画面和 METRICS.md 第 4 节的保存耗时目标（30 秒 ≤ 2 秒，5 分钟 ≤ 10 秒，中间按比例），
  达到写 met。类型：**已实现**；CI 验证（结论和数字一致）；实体机的数字以你的电脑为准。

## v2.0.0-alpha.49（2026-12-14）

- v1.4：`rs-display watch` 的切换结论行写上 METRICS.md 第 3 节的目标：桌面已是游戏分辨率时，Alt+Tab 不应改动任何显示器
  （没改写 met，改了写 not met 和最慢多久稳定）。METRICS.md 的“超过噪声”改成和 `rs-bench ab` 一样的判法（差大于组内最大减最小）。
  类型：**已实现**；CI 验证格式，实际结论待实体机。

## v2.0.0-alpha.48（2026-12-14）

- `frames.cmd` 的结果放进 frames 文件夹；`baseline.cmd` 把它们一起打包，并且 a 开头（不开）和 b 开头（开）的都在时，
  自动跑 `rs-bench ab` 写出 ab.txt。会话、回放开/关的 A/B 只要按 a1–a3、b1–b3 起名，最后发一个 zip。类型：**已实现**；CI 验证。
- 第二组测试放子文件夹：`frames replay\a1` 存到 frames\replay，baseline 对它单独比较，写 ab-replay.txt（会话和回放两组 A/B 不混）。CI 验证。

## v2.0.0-alpha.47（2026-12-14）

- v1.3：`rs-session run 游戏.exe --eco-list history`（`auto` 也可以）直接用 `rs-session history` 给出的名单，开局时打印用了哪些。
  类型：**已实现**；CI 验证（第二局从历史里拿到 CPU 占用程序并在整局降级、结束后还原）；帧时间收益待实体机。

## v2.0.0-alpha.46（2026-12-14）

- v1.4：`rs-display watch` 结束时多一行 `second screen: ...`，直接按你的验收写副屏（主屏以外的屏）有没有黑过：
  没黑过写 target met（只代表信号没断，不黑只卡要看录屏），黑过写是哪块、几次、not met；只接一块屏时写这次查不了。
  类型：**已实现**；CI 验证（单屏的提示）；双屏结论待实体机。

## v2.0.0-alpha.45（2026-12-14）

- v1.5：`rs-replay stop` 的自身开销那一行末尾直接写 METRICS.md 第 4 节两项目标达到没有（CPU ≤ 一个核的 5%，内存最高 ≤ 150 MB）。
  FPS 损失仍要用 frames.cmd 做开/关录制的 A/B。类型：**已实现**；CI 验证（结论和数字一致；CI 上开声音的 5 分钟内存超 150 MB，会写 not met）。

## v2.0.0-alpha.44（2026-12-14）

- 套件加 `frames.cmd`：`frames a1` 用 PresentMon（2.x 命令行版，放在套件文件夹或 PATH 里）录 Valorant 60 秒，存 a1.csv 和帧时间 a1.json；
  `frames b1 游戏.exe 90` 换游戏和时长。游戏没开、找不到 PresentMon 会直接说。A/B 6 次不用每次敲长命令。只读。
  类型：**已实现**；CI 只验证用法和没有 PresentMon 时的提示，真实录制待实体机。

- 修正：baseline.cmd 的套件校验改用 .NET 直接算 SHA-256。从 PowerShell 7 窗口里运行时，旧写法的 Get-FileHash 可能加载不了
  （CI 日志里出现过），会把好文件报成不匹配。CI 加了检查：baseline.cmd 输出里不能有“is not recognized”。

## v2.0.0-alpha.43（2026-12-14）

- `rs-bench targets <原版文件夹> <新文件夹>`：按 METRICS.md 第 1 节逐项写出空闲目标达到没有（进程数 ≤ 60%，线程、句柄、已提交、
  已用内存、运行服务 ≤ 70%，空闲 CPU ≤ 0.5% 且不升，DPC+中断不升，开机不慢），最后一行写达到几项。
  第二次 `baseline.cmd` 会把它附在 diff-vs-baseline.txt 末尾。一对快照只是参考，要重复 3 次。类型：**已实现**；CI 验证（输出格式；数值待实体机）。

## v2.0.0-alpha.42（2026-12-14）

- `baseline.cmd 改后` 这类第二次快照：如果旁边已有第一次的 baseline 文件夹，自动跑 `rs-bench diff baseline 改后`，
  结果 diff-vs-baseline.txt 放进同一个 zip。改前改后的对比不用自己敲命令。类型：**已实现**；CI 验证（第一次不生成，第二次生成并含 4 行运行差异）。

## v2.0.0-alpha.41（2026-12-14）

- v1.2：`rs-bench all`（也就是 `baseline.cmd`）多写一个 not-microsoft.txt：正在运行、不是微软的驱动和服务，每行写厂商和文件。
  精简前先看这张短表，比翻 drivers.json / services.json 快。只读，不改任何东西。类型：**已实现**；CI 验证（数量和 JSON 一致，不含微软项）。

## v2.0.0-alpha.40（2026-12-14）

- v1.4：`rs-display watch` 打印的每一行同时写进 `%LOCALAPPDATA%\WinRust\display-watch.txt`（每次运行重新开始，按 Ctrl+C 结束也保留），
  `baseline.cmd` 会把它一起打包。Alt+Tab 测试完不用复制终端输出。类型：**已实现**；CI 验证。

## v2.0.0-alpha.39（2026-12-14）

- `baseline.cmd` 先用 KIT.txt 里的 SHA-256 核对套件里每个程序，结果写进 zip 的 kit-check.txt 并显示在屏幕上：
  下载坏了或被改过会直接写出是哪个文件。类型：**已实现**；CI 验证。

## v2.0.0-alpha.38（2026-12-14）

- `rs-bench ab` 直接吃 PresentMon 的 csv：`rs-bench ab a1.csv a2.csv a3.csv vs b1.csv b2.csv b3.csv --app 游戏.exe`，
  不用先一个个转成 json。类型：**已实现**；CI 验证（10 ms 一帧对 8 ms 一帧，判为大于波动）。

## v2.0.0-alpha.37（2026-12-14）

- v1.5：`rs-replay save 30s` 只存缓冲里最后 30 秒（30 秒到录制时设的 `--len` 之间都行）。可以一直留 5 分钟，
  平时只存一段短的，不用重启录制。热键照旧存满 `--len`。类型：**已实现**；CI 验证（5 分钟和 2 分钟缓冲里各存一次 30 秒）。

## v2.0.0-alpha.36（2026-12-14）

- `rs-bench diff <文件夹A> <文件夹B>` 比较驱动和服务时，除了数量，还按名字列出“只在 A 里运行”和“只在 B 里运行”的
  （各最多 40 个）。方式 B 比较原系统和镜像、或者 rs-tune 前后，能直接看到少了哪些服务和驱动。类型：**已实现**；CI 验证。

## v2.0.0-alpha.35（2026-12-14）

- 新命令 `rs-bench ab a1.json a2.json a3.json vs b1.json b2.json b3.json`：每边跑几次（比如 PresentMon 3 次不开、3 次开），
  每一项给出两边平均、变化百分比和每边自己的波动（最大减最小），变化比波动大才写 `bigger than the spread`。
  实体机第 3、4 项“开/不开”的判断不用手算。类型：**已实现**；CI 验证。

## v2.0.0-alpha.34（2026-12-14）

- `baseline.cmd` 的 zip 里多了：`rs-session history` 的汇总，以及已有的 session-report.txt、session-history.txt、
  上一次回放保存的结果（有就带上，没有就跳过）。做完实体机测试再跑一次 `baseline.cmd 改后`，一个 zip 就把要发我的都带上了。
  类型：**已实现**；CI 验证。

## v2.0.0-alpha.33（2026-12-14）

- v1.3：新命令 `rs-session history`（只读）。看 session-history.txt 里最近 20 局，列出在至少一半的局里后台占用
  一个核 1% 以上的程序、出现几局、平均多少，并给出 `--eco-list` 建议名单（反作弊、声音、语音、显卡程序不会出现在名单里）。
  比只看最后一局更可靠。类型：**已实现**；CI 验证。

## v2.0.0-alpha.32（2026-12-14）

- v1.5：内存走势那一行末尾加上“涨得最多的一次：+X MB，大约第 N 秒”，录 5 分钟时能看出是慢慢涨还是某一刻跳一下。
  alpha.31 的改动没有消除 CI 上带声音 5 分钟录制约 3.5 分钟处的上跳（+57 MB），不录声音时没有；这一行用来定位。
  类型：**已实现**；CI 验证。

## v2.0.0-alpha.31（2026-12-14）

- v1.5：rs-replay 的声音回环整次录制只建一个设备枚举器。没有声音设备时（拔了耳机、CI）每 2 秒重试一次，
  以前每次重试都新建一个。CI 上：带回环重试的 5 分钟录制，私有内存约 3.5 分钟处上跳约 60 MB 不回落；
  不录声音的 5 分钟录制没有（alpha.30）。这次改完 CI 再跑带回环的 5 分钟看是否还跳；原因未确认。
  类型：**已实现**；CI 验证。

## v2.0.0-alpha.30（2026-12-14）

- v1.5：内存走势改在每个片段的一半处取样。alpha.28 在新片段开头取，那时旧片段还在收尾，两个编码器同时在内存里，
  数偏高（CI 上首分钟 185–196 MB，中段只有约 160 MB）。CI 的 5 分钟录制改成不录声音、2 分钟录制走真实声音回环，
  用来分清 CI 上约 3.5 分钟处内存上跳约 60 MB 是声音回环反复重试造成的，还是视频路径。类型：**已实现**；CI 验证。

## v2.0.0-alpha.29（2026-12-14）

- v1.5：rs-replay 开头的 `encoder:` 行不再是 `? (software) -> ? (software)`。微软自带的转换器没有名字，现在按类别写
  `colour converter` / `video encoder`；显卡编码器照旧显示厂商名和 `(hardware)`。实体机第 4 项一眼能看出是不是显卡在编码。
  类型：**已实现**；CI 验证这一行里有编码器。

## v2.0.0-alpha.28（2026-12-14）

- v1.5：rs-replay 每开一个新的 10 秒片段记一次自己的内存，停止时多打印一行
  `memory while recording …: 第一分钟 A MB，最后一分钟 B MB，+/-差值；最高 H MB`，直接回答“录 5 分钟内存是不是一直涨”。
  原来那行的 “MB now” 改成 “MB at stop”：那个数是停下、编码器关掉之后量的，不代表录制时的占用。
  起因：CI 上 5 分钟那次录制时私有内存在约 3.5 分钟处从约 168 MB 跳到约 235 MB 后不再变（软件编码器）；实体机上用这一行看是不是也这样。
  类型：**已实现**；CI 验证这一行和样本数。

## v2.0.0-alpha.27（2026-12-14）

- 套件多一个 `baseline.cmd`：以管理员运行，只读，一次拍下这台电脑的开机时间、空闲占用、驱动、服务、反作弊前提
  （rs-tune check）、显示器（rs-display status）、rs-vhd 状态，打包成一个 zip 发我。`baseline.cmd 改后` 再拍一份，
  `rs-bench diff baseline 改后` 对比。类型：**已实现**；CI 在 Windows 上跑一遍并检查 zip 里的文件。

## v2.0.0-alpha.26（2026-12-14）

- v1.3：每局的后台 CPU 报告同时追加到 `%LOCALAPPDATA%\WinRust\session-history.txt`，保留最近 20 局，最新的在最上面，
  每局一行 `== 日期 时间 游戏`。决定 `--eco-list` 时可以看多局，不只看最后一局。类型：**已实现**；CI 验证。

## v2.0.0-alpha.25（2026-12-14）

- `rs-bench frames` 多给 `input_latency_ms`：PresentMon 2.x 的 AllInputToPhotonLatency（或 ClickToPhotonLatency）平均，
  只算带输入的帧；CSV 里没有这一列就是 null。METRICS 的“输入延迟”从此有数。类型：**已实现**；CI 用已知 CSV 验证。
- `rs-vhd status` 会写出“下一次重启会进游戏系统”（`next` 设了还没用掉时；要管理员才能看到）。CI 验证。

## v2.0.0-alpha.24（2026-12-14）

- v2.0 和现有 Windows 11 共存：`rs-vhd next --yes`（管理员）让**只有下一次重启**进 WinRust 游戏系统，再重启就回到原来的默认系统；
  开机菜单的默认项、顺序都不变。加 `--restart` 直接重启。`rs-vhd remove` 会顺带清掉还没用掉的这次设置。
  类型：**已实现**；CI 验证设置、默认项不变、remove 后启动配置和原来完全一样，真的重启进去待实体机。

## v2.0.0-alpha.23（2026-12-14）

- v1.4：`rs-bench frames` 多给三项：每种 PresentMode 的帧占比（`present_modes`）、经桌面合成器（Composed）的帧占比
  （`composed_pct`），和平均显示延迟（`display_latency_ms`）。你要的独占全屏 4:3 拉伸是否真的没走 DWM，看 composed_pct 是否接近 0。
  类型：**已实现**；CI 用已知 CSV 验证，真实游戏数据待实体机。
- 修：`rs-bench` 读注册表展开后的字符串时可能带出多余字符（CI 上 RpcSs 的 DLL 路径），现在截到第一个空字符。

## v2.0.0-alpha.22（2026-12-14）

- v1.5：`rs-replay` 停止时多打一行它自己的开销：整段录制用了多少 CPU 时间（占一个核心的百分比）、现在和最高的内存。
  和游戏帧时间（PresentMon）一起，就是“开/关录制”对比要的数。类型：**已实现**；CI 验证有这一行，真实显卡编码器的数待实体机。

## v2.0.0-alpha.21（2026-12-14）

- v1.2：`rs-bench services`，和 drivers 一样只读：列出开机启动或正在运行的服务、启动类型、程序文件和厂商，
  跑在 svchost 里的服务记它真正的 DLL（Parameters\\ServiceDll），不是 svchost.exe；非微软的排前面。
  `rs-bench all` 多出 services.json，`rs-bench diff` 也比较它。精简服务之前先用它在你的电脑上拿到数据。
  类型：**已实现**（只读）；CI 验证运行数和 Windows 自己的一致、RpcSs 记到 rpcss.dll。

## v2.0.0-alpha.20（2026-12-14）

- `rs-bench diff <文件夹A> <文件夹B>`：两次 `rs-bench all` 的结果文件夹直接对比（idle、boot、drivers 三个文件逐项给前后和变化百分比），
  比如同一台电脑上原版 Windows 和 WinRust 镜像各跑一次 `rs-bench all`，一条命令出对比表。类型：**已实现**；CI 验证。

## v2.0.0-alpha.19（2026-12-14）

- v1.3：session-report.txt 最后一行直接给下一局可用的 `--eco-list`：本局占一个核心 1% 以上、又不在保留名单
  （反作弊、声音、语音、显卡驱动、系统进程）里的程序，最多 5 个。只是建议，要不要加由你定。类型：**已实现**；CI 验证（模拟的占 CPU 程序被列出）。

## v2.0.0-alpha.18（2026-12-14）

- v1.4：`rs-display watch` 结束时直接给结论。每块屏一行：`never went black`，或 `went black N time(s)`（信号变了几次，
  就是黑/闪了几次）；再一行：几次程序切换动了显示配置，最慢的一次切换后多少毫秒才稳定（只算切换后 3 秒内、下一次切换之前的变化）。
  你验收副屏不闪时，看副屏那一行就行，不用自己数 SIGNAL 行。类型：**已实现**；CI 验证有结论行，真实 Alt+Tab 待你的录屏。

## v2.0.0-alpha.17（2026-12-14）

- v1.1 第三步：`--trim` 多删 4 个微软自己列为弃用的预装应用：地图（2025 年 4 月弃用）、提示（2023 年 11 月）、
  Cortana（2023 年 6 月）、3D 查看器（2026 年 7 月从商店下架）。来源：learn.microsoft.com 的 Deprecated features。
  新一点的镜像里可能本来就没有，没有就跳过。VBScript、Telnet 等也在弃用清单上，但可能有老安装程序要用，先不动；
  家长控制（Family Safety）也在清单上，不替你决定，保留。类型：**配置/离线**；CI 验证名单解析，真实镜像待实体机第 8 项。

## v2.0.0-alpha.16（2026-12-14）

- 实体机测量一条命令：`rs-bench all [秒数] [--out 文件夹] [--label 名字]` 把驱动清单、开机时间（管理员终端才有，
  否则跳过并说明）和空闲 60 秒的快照写进同一个文件夹，测完把文件夹发我就行。只读。类型：**已实现**。CI 验证三个文件都在、能解析。

## v2.0.0-alpha.15（2026-12-14）

- v1.3 第三步，按报告动手：`rs-session ... --eco-list a.exe,b.exe` 让你点名的程序在整局游戏里都进效率模式
  （EcoQoS + 最低优先级），不管它当时忙不忙；名单从 alpha.9 的 session-report.txt 里挑。切到前台的会立刻恢复，
  游戏结束全部还原。反作弊、声音、语音（Discord 等）、显卡程序即使写了也不动，并打印出来。类型：**已实现**。
  CI 验证：点名的安静程序游戏中是 Idle、结束后还原，audiodg.exe 被拒绝。帧时间收益待实体机第 3 项。

## v2.0.0-alpha.14（2026-12-14）

- v2.0 “可重复部署”：`rs-vhd create --wim <install.wim> --on <分区> --like <旧的 build.txt>` 照着之前那次的
  build.txt 再做一遍：版本号（index）、`--trim`、`--setup` 档位、`--host-drivers` 自动带上（命令行写了的以命令行为准），
  而且先核对 install.wim 的 SHA-256 和 build.txt 的 source 行一样，不一样就拒绝。换电脑或删掉重做都能得到同样的镜像。
  用驱动文件夹做的会提示再给一次 `--drivers <文件夹>`（build.txt 不记路径）。类型：**已实现**。CI 验证：选项带上、
  换一个镜像被拒绝（都是试运行，不加 --yes）。
- rs-replay 每帧耗时一行：p99 超过 20 ms 时写“over 20”，不再显示成 20.05。

## v2.0.0-alpha.13（2026-12-14）

- v1.4：`rs-display watch` 同时记下每次切到前台的程序，以及它的窗口是不是盖满整块屏（`covers \\.\DISPLAY1` 就是全屏游戏）。
  这样每次 Alt+Tab 和哪块屏信号变了排在同一条时间线上，能直接看出副屏黑一下是不是 Alt+Tab 引起的。
  用系统的前台切换通知（SetWinEventHook），不轮询。类型：**已实现**（诊断）。CI：显示变化照旧必须记到；
  前台程序那几行 CI 虚拟机不一定给，只打印不强制，**待实体机第 1 项**。

## v2.0.0-alpha.12（2026-12-14）

- v2.0 “可重复”：`build.txt` 多记一行 `source <大小> <SHA-256>`，是做这个 VHDX 用的官方 install.wim 本身的指纹。
  `rs-vhd verify --wim <install.wim>` 额外核对镜像是不是用这个文件做的；同一个 ISO 做两次，两份 build.txt 的 source 行一样。
  计算 SHA-256 改成每次读 1 MB，几 GB 的 WIM 也不占内存。类型：**已实现**。CI 验证：source 行和 Get-FileHash 一致，
  同一个 WIM 通过，换一个文件报“made from another image”。

## v2.0.0-alpha.11（2026-12-14）

- v1.5 第二步，回放录制每帧花多少：`rs-replay` 停止时打印“每帧交给编码器用了多久”（平均、p99、最大）和捕获重开了几次
  （大于 1 次说明切分辨率、全屏切换或锁屏让它重新开始）。用固定大小的计数表，录几个小时也不多占内存。
  这是录制程序自己的开销；对游戏帧时间的影响仍然用 PresentMon 开/关录制对比。类型：**已实现**（测量）。
  CI 验证这一行出现、帧数对得上（CI 是软件编码器，数字不代表你的显卡）。

## v2.0.0-alpha.10（2026-12-14）

- v1.2 驱动部分的“先测量”：`rs-bench drivers [--out f]`，只读列出开机启动或正在运行的每个驱动：启动方式、是否在运行、
  文件、厂商（读文件自带的版本信息）。非微软的排前面（显卡、反作弊、RGB、VPN 这类）。之前路线图写“驱动按实测数据再定”，
  这就是那份数据。不改任何东西。类型：**已实现**（测量）。CI 验证：运行中驱动数和 Windows 自己的统计一致、ACPI 认对。
- 实体机：管理员跑一次 `rs-bench drivers --out drivers.json` 发我，再决定镜像里哪些驱动不装（Vanguard 的 vgk 一律不动）。

## v2.0.0-alpha.9（2026-12-14）

- v1.3 第二步，“按实测决定游戏时暂停什么”的数据来源：每次 rs-session 会话结束，打印并写进
  `%LOCALAPPDATA%\WinRust\session-report.txt`：游戏期间后台一共用了多少 CPU、最忙的 10 个程序各用多少、
  哪些是游戏开始后才启动的（比如更新程序）。只在开始和结束各取一次快照，游戏进行中不多占资源；
  中途启动又退出的程序看不到。类型：**已实现**（测量）。CI 验证：占满一核的测试程序排第一。
- 实体机第 3 项做完把这个文件一起发我，下一步暂停/降级哪些后台就按它来定。

## v2.0.0-alpha.8（2026-12-14）

- v2.0 第五步，第二个系统第一次开机就有显卡、网卡驱动：`rs-vhd create --host-drivers` 用 DISM 把这台电脑装的第三方驱动
  （`/Online /Export-Driver`）导出到临时文件夹，离线加进镜像（`/Image /Add-Driver /Recurse`），然后删掉临时文件夹；
  `--drivers <文件夹>` 加你自己下的驱动包。`build.txt` 记一行 `drivers host|folder`。只用微软自己的 DISM 命令，不改驱动本身。
  类型：**已实现**；CI 只验证计划里有这一步、文件夹不存在会拒绝（CI 的测试镜像不是真 Windows，加不了驱动）。**加进去的驱动能不能用，待实体机第 8 项。**

## v2.0.0-alpha.7（2026-12-14）

- v1.4 第二步，查副屏闪的原因：`rs-display watch [--secs N]`。开着它去游戏里 Alt+Tab，每次显示配置变化打一行：时间、哪块屏、变了什么
  （信号、桌面大小、位置、缩放）。**信号变了就是那块显示器黑一下**；只有桌面或位置变不会黑屏。这样副屏闪不闪、为什么闪，
  有了录屏之外的客观记录：有信号变化说明 Windows 在切换时动了整个显示配置；没有信号变化但录屏里还闪，就是合成器（DWM）的问题，走另一条路查。
  用一个隐藏窗口收 `WM_DISPLAYCHANGE`，没有变化时不占 CPU。类型：**已实现**（诊断工具）。
- CI 验证：watch 开着时 set 4:3 再 restore，两次变化都记下，20 秒内 CPU 不到 1 秒。**你的屏幕上的结果，待实体机第 1 项。**

## v2.0.0-alpha.6（2026-12-14）

- 实体机测试一次下载：CI 多出一个 **`winrust-game-kit`** 包，只在构建和外壳测试都通过后生成。里面是全部 rs-* 程序、
  CI 测过的 WinRust plugin-launcher.exe（固定版本，插件都内嵌）、实体机测试清单，和写着版本与每个文件 SHA-256 的 `KIT.txt`。
  以前要自己按 shell-swap.md 构建 WinRust 才能做第 2、5、7、8 项，现在解压就能做。类型：**已实现**（打包）。

## v2.0.0-alpha.5（2026-12-14）

- v2.0 “可校验”：`build.txt` 里每个程序除了大小，还记 SHA-256（用 Windows 自己的 BCrypt 算，不加依赖），
  启动器 plugin-launcher.exe 也记。新命令 `rs-vhd verify`：**只读**挂上做好的 VHDX，逐个核对程序的大小和 SHA-256，
  精简过的要有精简记录，`--setup` 的要有首次登录任务和 SetupComplete.cmd 那一行；全对返回 0，否则逐条列出问题、返回 1。类型：**已实现**。
- 用法：做好镜像后、打包前、或者在另一台电脑上从 WIM 部署后，各跑一次 `rs-vhd verify`，确认镜像里就是 build.txt 写的那些程序。
- CI 验证：新镜像 verify 通过，SHA-256 和 PowerShell 的 Get-FileHash 一致；往镜像里的 rs-vhd.exe 加一个字节后，verify 返回 1 并点名它。

## v2.0.0-alpha.4（2026-12-14）

- v1.1 第二步，离线关掉/删掉旧组件：`--trim` 在删预装应用之后，还在镜像里关掉 **Windows PowerShell 2.0** 引擎（可选功能，
  只关不删文件，“启用或关闭 Windows 功能”里能再打开），删掉 **步骤记录器** 和 **写字板**（按需功能，“设置 > 可选功能”里能装回）。
  只收微软自己列为“已弃用/已移除”的：PowerShell 2.0（1709 起弃用，2025 年 8 月起 24H2 不再带）、步骤记录器（2023 年 11 月弃用）、
  写字板（24H2 起移除，只有旧镜像里还有）。来源：learn.microsoft.com 的 Deprecated features / Removed features 两页。
  数学输入面板、工作文件夹、XPS 打印机找不到微软的弃用说明，**不删**。镜像里没有的就跳过；关掉的写进 `WinRustGame-trim.txt`。类型：**配置（离线）**。
- 收益预期很小（少几个旧组件和一个旧的 PowerShell 引擎），主要是减少不用的旧东西；不宣称性能提升。
- CI 验证：解析 DISM 输出的单元测试；在 CI 机上只读跑一次 `dism /Online /Get-Features` 和 `/Get-Capabilities`，确认输出格式和解析的一致。
  **真实 Windows 11 镜像里的效果，待实体机第 8 项。**

## v2.0.0-alpha.3（2026-12-14）

- v2.0 第三步，第一次登录自动装好环境：`rs-vhd create ... --trim --setup recommended --yes`（`--setup` 包含 `--tools`）。
  镜像里多放 WinRust 的 plugin-launcher.exe 和一个计划任务定义；Windows 第一次开机做完初始设置时运行
  `Windows\Setup\Scripts\SetupComplete.cmd`，它注册这个任务；**第一个管理员第一次登录**后 1 分钟，任务以这个用户、提权运行
  `rs-env firstlogon recommended`：先删掉任务自己（所以只跑一次），再 `rs-env install recommended --yes`，输出写在
  `C:\WinRustGame\first-logon.log`。不用敲任何命令；还原照旧 `rs-env restore --yes`。类型：**已实现**。
- 为什么放在登录时而不是开机时：WinRust 的外壳按用户设置（HKCU），开机时还没有用户。管理员组按 SID 写，任何语言的 Windows 都对。
- CI 验证：镜像里有启动器、任务定义、SetupComplete.cmd 那一行和 build.txt 的 `setup recommended`；把镜像里的任务定义在 CI 机上注册一次，
  任务计划程序接受，读回是登录触发、管理员组、最高权限、命令对；`rs-env firstlogon` 先删任务再安装（已装时拒绝）。
  **真正的第一次开机和登录，待实体机第 8 项。**

## v2.0.0-alpha.2（2026-12-13）

- v2.0 第二步，打包成可部署的 WIM：`rs-vhd capture --out D:\winrust-game.wim --yes` 把做好的 VHDX（精简过、带程序、**还没开过机**）
  用 DISM 打包成一个 WIM。以后在任何电脑上 `rs-vhd create --wim D:\winrust-game.wim --index 1 --on D: --yes` 就得到同一个精简系统，
  不用再 `--trim`、不用原版 ISO。类型：**已实现**。
- 只打包没开过机的系统：镜像的 `\Users` 里有登录过的用户文件夹就拒绝（开过机的 Windows 绑定了第一台机器，要先 sysprep，这里不做）。
- CI 验证：打包出的 WIM 只有一个镜像、名字对、里面有测试文件和 build.txt；在镜像里放一个用户文件夹后，打包被拒绝并写明原因。

## v2.0.0-alpha.1（2026-12-13）

- v2.0 第一步，可重复部署的镜像：`rs-vhd create --wim <你的 ISO 里的 install.wim> --on D: --index <版本> --trim --tools --yes`
  一条命令得到同样的镜像：固定 VHDX → 写入官方镜像 → 离线删 13 个预装应用 → 离线写入推荐档的服务和策略 → 把 rs-* 程序复制进镜像的
  `\WinRustGame` 文件夹，并写下 `build.txt`（rs-vhd 版本、镜像文件名和版本号、是否精简、每个程序和大小）。第一次开机后在那个文件夹里
  `rs-env install` 就是完整环境。类型：**已实现**。
- CI 验证：在小测试镜像上 `--tools` 后，挂载 VHDX 能找到 rs-vhd.exe 和内容正确的 build.txt。
- 还没做（v2.0 后面几步）：第一次开机自动装好环境、把调好的系统再打包成可直接部署的 WIM。**整套镜像能否启动、Vanguard，待实体机第 8 项。**

## v1.5.0（2026-12-13）

- 回放关键帧按时间来：每 2 秒请编码器出一个关键帧（`CODECAPI_AVEncVideoForceKeyFrame`，微软 H.264 编码器和显卡厂商的编码器都支持）。
  以前用编码器自己的间隔，按帧数算，而桌面复制只在画面变化时出帧，间隔可能从 2 秒到几分钟不等；保存时从“长度之前最近的关键帧”开始，
  所以存出来最多会多出一个 10 秒片段。现在最多多约 2 秒。启动时打印 `key frames: every 2 s`，编码器不支持就照旧并写明。类型：**已实现**。
- 编码一直是 Media Foundation，有显卡编码器（NVENC / AMF / Quick Sync）时帧不离开显存；启动时打印实际用的编码器和它是硬件还是软件。
- CI 验证（软件编码器）：30 秒 / 2 分钟 / 5 分钟三档，保存长度不超过设定 +3 秒，关键帧数量符合每 2 秒一个。
  **显卡编码器的实际路径、录制时对游戏帧时间的影响，待实体机（测试清单回放那一项）。**

## v1.4.0（2026-12-13）

- 4:3 拉伸和游戏会话连起来：`rs-session run VALORANT-Win64-Shipping.exe --display 1280x960 --all` 在游戏**进程一启动、还没进全屏**
  时就把主屏桌面设成 1280x960 拉伸（rs-display 的做法：信号仍是原生分辨率和刷新率，副屏信号不动），游戏退出就还原。
  自动模式写法 `rs-session auto --all --display VALORANT-Win64-Shipping.exe=1280x960`（可以写多个游戏）。
  这样游戏进独占全屏时分辨率已经一致，不会再切一次模式，Alt+Tab 也不会。类型：**已实现**。
- 改桌面这一步先记进会话状态文件；会话被强关后 `rs-session restore` 也会把显示改回去。
- CI 验证：假游戏启动后桌面是设定的尺寸，退出后显示配置和之前完全一样，状态文件清掉。
  **拉伸是否铺满、Alt+Tab 主屏黑多久、副屏闪不闪，仍然只能看你的录屏（测试清单第 1 项）。**

## v1.3.0（2026-12-13）

- 后台进程管理改成自动：`rs-session auto --all` 不用写游戏名，常驻后台，每 2 秒问一次 Windows 前台是不是独占全屏的 Direct3D 程序
  （`SHQueryUserNotificationState`，系统勿扰模式用的同一个接口）；是就给那个程序开会话（效率模式压后台、精简外壳、内存待机列表），
  它退出就全部改回，再等下一个游戏。`--borderless` 把无边框全屏也算上（Windows 分不清它和全屏视频，所以默认不算）。
  保留名单（反作弊、语音、录屏、显卡面板、系统进程）和资源管理器永远不会被当成游戏。类型：**已实现**。
- CI 验证：判断规则的单元测试；虚拟机上没有全屏程序，`auto` 空等 20 秒不开会话、不留状态文件，CPU 和内存占用写进 CI 摘要。
  **Valorant 独占全屏能否被认出、帧时间收益，待实体机。**

## v1.2.0（2026-12-13）

- 精简服务和启动链（镜像部分）：`rs-vhd create ... --trim` 在删完预装应用后，把 rs-tune“推荐”一档的服务启动方式和后台策略
  **离线写进 VHDX 里的注册表**（加载镜像的 SYSTEM/SOFTWARE 配置单元，写完立刻卸载）。也能单独用：`rs-vhd tune-image <已挂载镜像的盘符> --yes`。
  每一项和理由同 [docs/trim2.md](docs/trim2.md)，没有新加任何没依据的注册表项。类型：**配置（离线）**，已实现。
- CI 验证：用 CI 机器自己的 SYSTEM/SOFTWARE 副本当“镜像”，干跑不改；写入后 6 个服务（dmwappushservice、wisvc、RemoteRegistry、
  edgeupdate、edgeupdatem 禁用，TrkWks 改手动）和 3 条策略都对；**运行中的系统一项没变**，配置单元没有留在加载状态。
  第一次跑有个服务的注册表项拒绝写入（权限比管理员还严），改成按备份/还原权限写之后通过。
- 新的只读测量 `rs-bench boot`：读 Windows 自己的开机诊断日志，给出上次开机总耗时、主路径、开机后阶段，以及 Windows 标记为拖慢开机的
  应用、驱动、服务（按拖慢时间排序）。CI 验证解析；CI 用的 Windows Server 没有这个日志（工具会写明 absent），真实数字要你在实体机上跑。
- **驱动没有动**：Windows 只加载硬件存在的驱动，凭推测删驱动没有收益还可能开不了机。先用 `rs-bench boot` 在你的机器上看哪些真的拖慢，
  再按数据决定。

## v1.1.0（2026-12-13）

- 离线移除不必要的组件（第一步：预装应用）：`rs-vhd create ... --trim` 在 VHDX 里、**第一次开机前**用 DISM 离线删掉 13 个预装应用：
  资讯、天气、纸牌、便笺、反馈中心、Microsoft 365 入口、Clipchamp、Copilot、Teams、To Do、新版 Outlook、快速助手、录音机。
  **每一个都在微软自己的“预装商店应用移除策略”清单上**（Windows 11 25H2）；商店、Xbox、游戏栏、照片、画图、记事本、计算器、
  终端、截图、相机、媒体播放器都保留。删掉的写进 VHDX 根目录的 `WinRustGame-removed-apps.txt`，都能从商店装回。不碰当前系统。
- 类型：**配置（离线）**，已实现。CI 验证：干跑列出清单；DISM 列表格式和解析一致；镜像里没有 Windows 时 `--trim` 失败，不加启动项，
  `rs-vhd remove` 把半成品清干净。**在真实 Windows 11 镜像上删除这一步，CI 没跑**（微软的评估版镜像要先注册才能下载），
  第一次真正执行是你在实体机上做第 8 项时。
- 可选功能、服务、驱动、启动链放在 v1.2。

## v0.15.0（2026-12-13）

- 方式 B：`rs-vhd`。第二个 Windows 11 装在固定大小的 VHDX 里**原生启动**（不是虚拟机，内核、驱动、DirectX 都是原样），
  现有系统一点不改。**已实现；CI 验证创建和删除；能否启动、Vanguard 待实体机。** 评估和限制见 [docs/mode-b.md](docs/mode-b.md)。
- `rs-vhd check --on D:`：列出版本、固件、Secure Boot、该分区的 BitLocker 状态和剩余空间；分区加密了就拒绝（**从不替你关 BitLocker**）。
- `rs-vhd create --wim <你自己的官方镜像> --on D: --index <版本> --yes`：固定大小 VHDX（默认 128 GB）→ DISM 写入镜像 →
  用 `bcdedit /copy` 只加一条启动项、放在最后；默认系统、UEFI 启动顺序、EFI 分区里的启动文件都不动（不用 bcdboot）。
- `rs-vhd remove --yes`：只删它自己记下的那条启动项和那个文件。
- CI：干跑不改；2 GB VHDX 创建、写入、加启动项约十几秒，镜像在 VHDX 里，默认启动项没变；重复创建被拒；删除后启动配置和之前完全一样。

## v0.14.0（2026-12-13）

- 整套环境一条命令：`rs-env install [档] --yes` 依次调用 `rs-tune` 和 WinRust 安装程序，装上精简、外壳、rtaskmgr、rust-settings
  （`--search` 另装 rust-search）；`rs-env restore --yes` 按相反顺序全部还原。**已实现；收益待实体机。** 见 [docs/env.md](docs/env.md)。
- 只还原自己装的：之前就有的插件和 `rs-tune` 改动不碰；不用 WinRust 的 `rollback`（会卸掉所有插件），不传 `--lang`（会改界面语言）。
- 装之前和之后各跑一次 `rs-tune check`，反作弊前提被改坏就报错。
- **修正（重要）**：rs-tune 的日志原来放在 `Program Files\WinRust\journal`，而 WinRust 卸掉最后一个插件时会删掉整个
  `Program Files\WinRust`，之后 `rs-tune restore` 找不到日志、什么都没还原。日志改到 `Program Files\WinRust Game\journal`，
  rs-tune 启动时会把旧位置的日志挪过来；没有日志时 `restore` 明说“没有可还原的”，不再说“全部还原”。
- CI：干跑不改任何东西；装上用 12 秒（6 个服务、WinRust 的 5 个计划任务、3 个策略、4 个插件、任务管理器重定向、外壳），
  还原用 50 秒，还原后 259 个服务、全部计划任务、策略、Winlogon、插件列表逐项和原来一致。
- CI 脚本修正：比较函数原名 `Diff`，在 PowerShell 里是 `Compare-Object` 的内置别名，别名优先，之前几轮的“装上改了什么 /
  还原后是否一致”其实没在比。改名后重跑才算真正验证（上一条就是改名后的结果）。
- 还原后如果任务栏还没回来（WinRust 外壳把 Explorer 关了，CI 上就是这样），`rs-env restore` 会提示注销再登录一次；
  Winlogon 的值已经还原，登录时 Explorer 就回来。

## v0.13.0（2026-12-12）

- 组件替换 2：任务管理器用 WinRust 的 **rtaskmgr-win32**，设置用 **rust-settings**。**已实现（WinRust 的插件）；游戏内和 Vanguard 待实体机。**
  见 [docs/components.md](docs/components.md)。
- CI 新增对比：系统任务管理器 117.8 MB 工作集、27 线程、3.5 秒出窗口，rtaskmgr 33.6 MB、10 线程、81 毫秒；
  系统设置 119.4 MB（不含 ApplicationFrameHost），rust-settings 26.8 MB。卸载后 Debugger 值、计划任务、文件都清干净。

## v0.12.0（2026-12-12）

- `rs-tune` 精简第二轮。**只是配置调整，可还原；收益待实体机。** 来源和每项代价见 [docs/trim2.md](docs/trim2.md)。
  - 计划任务：15 个收集或上传数据、维护上没用的任务分三档关掉（不删除），Task Scheduler COM 直接改；
    磁盘 TRIM、TPM、更新、安全、还原点、时钟、Xbox 存档等文件夹永远不碰（有测试）。
  - 后台：Edge 预启动和后台运行、小组件，3 个微软文档里的组策略值（recommended 档）。
  - 开机自启：`rs-tune startup` 只读列出 Run 注册表和启动文件夹的项及任务管理器里的开关，不替你关。
  - 日志：任务单独记在 `game-tune-tasks.txt`，策略值和服务一起记；`restore` 全部改回。
- CI：虚拟机镜像本来就关了这些任务，先打开 3 个再测；aggressive 档改了 8 个服务、3 个任务、3 个策略，还原后 259 个服务、
  210 个任务、3 个策略都和原来一致。UWP 应用逐个限制后台（要多字符串策略）这一轮没做。

## v0.11.1（2026-12-12）

- `rs-replay` 加系统声音。**已实现；真实声卡和音画同步待实体机。** 默认录默认输出设备的声音（WASAPI 环回，不碰游戏），
  48 kHz 立体声 AAC，和画面同一个时钟对齐；`--sound off` 关掉；`probe` 多报声音时长和峰值。
- CI：30 秒用 440 Hz 测试音走同一条路，声音 30.22 秒 / 画面 30.17 秒，峰值 0.54；5 分钟开声音 299.93 / 300.04 秒；
  关声音时没有声轨。开声音 5 分钟时私有内存有跳到 233–285 MB 的时候（关声音一直约 155 MB），工作集 183 MB 超目标，记为待实体机确认。

## v0.11.0（2026-12-12）

- 新：`rs-replay`，回放录制。**已实现；显卡编码和游戏内效果待实体机。** 后台录主屏幕，热键（默认 Ctrl+Alt+F10）或
  `rs-replay save` 把最近 **30 秒到 5 分钟**（`--len`，可设置）存成 MP4：
  - DXGI 桌面复制采集（不注入游戏），Media Foundation H.264 编码（有显卡编码器就用），10 秒片段写磁盘、只留够用的几段，
    内存不随长度增长；保存时不重新编码，直接拼接。
  - 切 4:3、进出独占全屏时自动重连。只有画面，声音在 v0.11.1。用法和实体机测法见 [docs/replay.md](docs/replay.md)。
- CI 新增 replay 任务：录屏后保存 30 秒和 5 分钟并检查文件。结果：存出 30.13 秒 / 300.98 秒，60 帧，
  保存 2.4 秒 / 7.7 秒，工作集约 125 MB（软件编码，不是性能结果）。

## v0.10.0（2026-12-12）

- 新：`rs-session`，游戏会话。**已实现；帧时间收益待实体机。** 等游戏启动后开始，游戏退出就全部改回：
  - `--lean-shell`：用 WinRust 外壳时，游戏期间结束 ShellAppRuntime、开始菜单宿主、搜索宿主（CI 上外壳 368 → 114 MB），
    退出后重新启动 ShellAppRuntime。v0.9 查明是 ShellAppRuntime 在不停拉起另外两个。
  - `--eco`：后台占用超过半个核的程序进入效率模式（EcoQoS + 空闲优先级），反作弊、声音、语音、录制软件永不处理。
  - `--standby`：内存紧张时清空备用列表（需要管理员）。
  - 每项改动先记进会话文件，`rs-session restore` 能在异常退出后改回。用法和实体机 A/B 测法见 [docs/session.md](docs/session.md)。
- CI：后台降速（假游戏 + 占满一个核的程序）、收起外壳、`restore` 都有自动检查。

## v0.9.0（2026-12-12）

- 新：外壳替换，用 WinRust 的 topbar、rust-explorer、rs-shell、reshell 换掉 explorer.exe，可选 rust-search 换掉
  Windows Search。**已实现（WinRust 部件）；收益待实体机。** 切换和还原用 WinRust 自带安装程序，不另写一套。
  用法和还原见 [docs/shell-swap.md](docs/shell-swap.md)。
- CI 新增 shell 任务：编译固定版本的 WinRust，原版 → 替换 → 还原，每步用 rs-bench 测，并核对还原后服务、Winlogon、
  登录任务、搜索拦截、文件夹打开方式全部一致。CI 结果：explorer 157.6 MB 换成 73.2 MB；开始菜单和搜索宿主（约 230 MB）
  结束后会被重新拉起，留到 v0.9.1。
- `rs-bench idle` 新增 `shell_procs`、`shell_ws_mb`、`shell`（外壳和搜索相关进程各自的工作集）。

## v0.8.0（2026-12-12）

- 新：`rs-display`，4:3 拉伸全屏（无黑边）和更快的 Alt+Tab。**已实现，原生代码；效果待实体机验证。**
  - 做法：用 Windows 的显示配置接口（CCD）只把**主屏的桌面分辨率**改成游戏用的 4:3 分辨率，由显卡拉伸到整块屏幕；
    显示器收到的信号（原生分辨率和刷新率）不变，其他屏幕的信号也不变，只把它们的桌面位置挪到紧挨主屏。
    游戏再以同样的分辨率和刷新率进入独占全屏时不需要切模式，Alt+Tab 也就不切模式。保留游戏自己的独占全屏，不用无边框代替。
  - `rs-display status / modes / set 1280x960 / restore`。`set` 前先保存原配置，并逐块屏报告信号是否改变
    （信号改变才会黑屏、闪屏）；不写 Windows 的显示数据库，重启或重新插拔显示器也会回到原样。
  - CI（基础显示适配器，一块虚拟屏）：切换 6 毫秒、还原后配置完全一致。这块虚拟显卡不支持显卡缩放，所以 CI 上信号跟着变了、
    拉伸没生效，这正是 `set` 会报出来的情况；真实显卡上的拉伸、主屏黑屏时长、副屏是否闪烁按
    [docs/display-test.md](docs/display-test.md) 实测。

## v0.7.0（2026-12-11）

- 新：`rs-tune`，可还原的精简配置。这一版只管服务的启动方式，重启后生效。
  - 三级：`safe`（遥测、地图、零售演示、传真、远程注册表等 10 项）、`recommended`（再加 Edge 自动更新、
    程序兼容性助手、链接跟踪、定位、兼容性清点）、`aggressive`（再加预读 SysMain、搜索索引、打印、扫描、
    跨设备、生物识别）。每项写明原因和代价，只会让服务“少启动”，不会反过来。
  - `rs-tune list <级别>`：只读，列出本机哪些会变。`rs-tune apply <级别>` 默认只打印计划；
    加 `--yes`（管理员）才改，每项改之前先把原值记进日志（WinRust 的日志格式，放在 Program Files 里，只有管理员能改）。
  - `rs-tune restore`：按日志倒序全部恢复。
  - `rs-tune check`：反作弊前提检查：安全启动、内存完整性（HVCI）、VBS、TPM 2.0、测试签名、内核调试。
    第一次应用时记下当时状态，之后只要有一项从开变关就报错。
  - 永不改动的服务写成清单并由单元测试把关：反作弊（Vanguard、EAC、BattlEye、FACEIT）、显卡驱动服务、
    音频、输入和中文输入法、Xbox/手柄、网络、防火墙、安全中心、Windows 更新。
- CI 在虚拟机上实测：不加 `--yes` 什么都不变；`aggressive` 应用后至少改了 3 个服务、反作弊检查不变；
  `restore` 后本机全部服务的启动方式和应用前逐个一致。只证明功能，不算性能结果，精简效果要实体机测。

## v0.6.0（2026-12-11）

方向调整：项目重心改为“基于 WinRust 的轻量、为游戏调优的 Windows 环境”。游戏库（v0.1–v0.5）保留，暂停开发。
新的架构、硬约束（不碰反作弊依赖的 VBS/HVCI、安全启动、TPM、IOMMU）、指标和路线图见
[ARCHITECTURE.md](ARCHITECTURE.md)、[METRICS.md](METRICS.md)、[ROADMAP.md](ROADMAP.md)。

- 新：`rs-bench`，只读的测量工具，不改系统任何设置。
  - `rs-bench idle [秒] --env ci|physical --label 说明 --out 文件`：空闲快照，写 JSON。进程、线程、句柄数，
    svchost 个数、运行中的服务数和名单、提交内存、已用内存、内核非分页池、空闲时 CPU 占用、DPC 和中断占比、
    工作集最大的 15 个进程、系统版本。不记录计算机名。
  - `rs-bench frames <PresentMon.csv> --app 游戏.exe`：帧时间统计，平均 FPS、1% Low、0.1% Low（最慢那部分帧的平均）、
    P50、P99、标准差、卡顿帧（超过中位数 2 倍）。支持 PresentMon 1.x 的 MsBetweenPresents 和 2.x 的 FrameTime。
  - `rs-bench diff 前.json 后.json`：两次结果逐项对比，给出变化百分比。
- CI 在 Windows Server 虚拟机上跑一次 `rs-bench idle`，并用已知数据校验帧统计。这只证明工具能用，
  不算性能结果；性能结果只认实体机，每种配置至少 3 次。

## v0.5.0（2026-12-11）

- 新：菜单第一行是音量：左右键 / 摇杆左右每次调 5%，A 静音或取消静音（Core Audio，直接调 COM，不加依赖）。
- 新：笔记本在顶部时钟旁显示电量，充电时带 ⚡，低于 15% 变红；台式机不显示。
- Wi-Fi 还没做（需要 WLAN API，留到下一版）。

## v0.4.0（2026-12-11）

- 新：开机直接进游戏库（外壳模式）。菜单里打开“开机进入游戏库”，或运行 `rs-game --shell-on`，
  下次登录就不进桌面、直接是游戏库，像主机一样；只改当前用户（HKCU Winlogon\Shell），关掉即删除这一项。
  这时不启动资源管理器和开机自启程序，所以更省资源。
- 新：系统菜单（手柄 Start / 键盘 Tab；外壳模式下 B / Esc 也打开）：回到桌面（外壳模式）、开机进入游戏库 开/关、
  重启、关机、注销、关闭游戏库（普通模式）。
- 新：`--shell`、`--shell-on`、`--shell-off`；CI 实测写入和删除这项注册表值，并截一张菜单画面。
- 万一黑屏：Ctrl+Alt+Del → 任务管理器 → 运行新任务 `explorer.exe`，再运行 `rs-game --shell-off`。
- 菜单里的关机、回桌面都用 ShellExecute 启动，不引入进程管理代码。CI：exe 306 KB，空闲工作集 17 MB、私有内存 2.5 MB。

## v0.3.0（2026-12-11）

- 新：开游戏后跟着游戏进程走。只要游戏安装目录里还有程序在跑就算在玩（Steam 用 acf 的 installdir，
  Epic 用 InstallLocation，GOG 用注册表 path，手动列表用 exe 所在目录）；最后一个进程退出约 6 秒后，
  自动结束这一局：关闭游戏模式、记下游玩时长、游戏库回到前台。
- 改：游戏中途按 `Ctrl+Alt+G` 看游戏库不再结束这一局，游戏模式保持，底部提示“仍在运行”。
- 启动器 3 分钟内没把游戏拉起来（更新、登录），或没有安装目录可跟（网址、快捷方式、Windows 自带程序），
  就按原来的方式：回到游戏库时结束。
- 新：`--running <目录>` 打印该目录下有没有程序在跑；CI 用一个临时“游戏”实测启动和退出两种情况。

## v0.2.0（2026-12-11）

- 新：游戏封面。Steam 游戏自动用 Steam 库缓存里的竖版封面（新旧两种目录都找）；任何游戏都可以把
  `名称.jpg` 或 `名称.png` 放进 `%ProgramData%\WinRust\covers` 自定义。GDI+ 解码一次、按格子裁切缩放成普通位图，
  只保留屏幕附近的，圆角显示。
- 新：最近玩过的排在最前面，其余按名称。Steam 游戏读 Steam 自己的游玩记录（localconfig.vdf），
  其他游戏由 rs-game 记录在 `%LOCALAPPDATA%\WinRust\game-stats.txt`（从启动到回到游戏库的时间）。
- 新：底部栏显示上次玩的时间和总游玩时长。
- 仓库已公开，Windows CI 恢复为每次推送都跑。CI：exe 294 KB，空闲工作集 17 MB、私有内存 2.6 MB。

## v0.1.0（2026-12-11）

- 新：全屏游戏库 `rs-game.exe`，网格布局，选中放大加高亮边框，顶部时钟，底部显示当前游戏和按键提示。
- 新：游戏来源 Steam（libraryfolders.vdf + appmanifest，只列完全安装的，过滤运行库）、Epic（Manifests\*.item）、
  GOG（注册表）、手动列表 `%ProgramData%\WinRust\games.txt`；按名称排序、同一启动目标只出现一次。
- 新：键盘和 XInput 手柄操作，摇杆按住会连续移动；`Ctrl+Alt+G` / Back+Start 叫回游戏库；只允许一个实例。
- 新：游戏模式：开游戏时写入 WinRust Game 配置、没有 topbar 时自己跑 EcoQoS 循环、切高性能电源计划；回到游戏库时恢复。
- 新：`--list`、`--render`、`--version`；GitHub Actions Windows 流水线（fmt、clippy、测试、构建、冒烟运行、截图构件）。
- CI 结果（windows-latest）：exe 244 KB，界面空闲工作集 16.6 MB、私有内存 2.4 MB，启动后 4 秒 CPU 62 ms。
- 中文界面用微软雅黑 UI、日文用 Yu Gothic UI 绘制（Segoe UI 的中文标点太窄）。
- CI 改为手动或打版本标签时运行（私有仓库的 Actions 分钟数有限）；日常在开发环境里交叉检查。
