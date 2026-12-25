# rs-session bundle：zip 里有什么，拿来做什么

`rs-session bundle` 在 `%LOCALAPPDATA%\WinRust` 里收集 WinRust 自己写下的文件，打成一个 `rs-session-data.zip`。
全部只读：生成 zip 不改系统里的任何东西。建议在管理员终端里运行（inventory.json 需要管理员）。

没有文档、密码、浏览记录、聊天记录或游戏账号。文件里会有程序、服务、计划任务、驱动的名字，登录启动程序的命令行，
和 Windows 用户文件夹的路径（里面有用户名）。

| 文件 | 来自 | 内容 | 用来决定什么 |
|---|---|---|---|
| history.txt | `rs-session history` | 多局汇总：后台谁在占 CPU、帧时间按选项比较、Alt+Tab、副屏、DPC、内存、计时器、装前装后对比、“to look at” | 下一局的 `--eco-list`、哪个选项真的有用（每边至少 3 局） |
| session-history.txt | 每局结束时写 | 最近 60 局的原始记录 | 同上，history 读不出的细节 |
| session-report.txt | 最近一局 | 最近一局的完整报告 | 单局问题 |
| idle-auto.json、idle-rank.txt、idle-history.txt | 空闲快照（rs-session auto） | 空闲时的进程、线程、内存、CPU 和排名，按天的趋势 | 下一步精简哪些后台 |
| idle-before-install.json | `rs-env install` 前测的 30 秒 | 改动前的空闲数字 | 装上以后到底省了多少 |
| dpc-auto.json、boot-auto.json | 空闲快照 | DPC/中断、开机时间 | 卡顿是驱动还是后台；开机变快没有 |
| asked.txt | 事件日志 | 被关掉、但有程序来找的服务 | 哪个服务要放回去 |
| tasks.txt | `rs-tune tasks` | 所有开着的计划任务、触发方式、上次运行时间、rs-tune 的分类 | 下一批计划任务找来源 |
| startup.txt | `rs-tune startup` | 开机自启项和开关状态 | 只列给你看，rs-tune 不改 |
| displays.txt | `rs-display status` | 每块屏的分辨率、刷新率、HDR、MPO、GPU 调度、窗口化游戏优化、游戏模式 | 4:3 拉伸和副屏闪的原因 |
| game-settings.txt | `rs-display game` | Valorant 设置文件和桌面对不对得上，兼容性设置（没有 Valorant 设置文件时没有这个） | 黑边、全屏模式、兼容性框 |
| anti-cheat.txt | `rs-tune check` | 安全启动、HVCI、VBS、TPM、测试签名 | 反作弊能不能跑（WinRust 从不改这些） |
| inventory.json | `rs-vhd inventory` | 这台 Windows 的包、功能、预装应用、服务、驱动和依赖（不是管理员时没有这个） | 最小系统从你的电脑出发 |

不想发某个文件，可以打开 zip 删掉再发；history.txt 一个文件就能看出大部分结论。
