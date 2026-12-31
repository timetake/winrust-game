# WinRust Game

基于 [WinRust](https://github.com/Lemxy/WinRust) 的轻量化 Windows 游戏环境：精简系统后台、用 Rust 和原生 API 替换高占用组件、
优化帧时间和输入延迟，同时保留 Windows NT 内核、原生驱动、DirectX 和反作弊（如 Valorant Vanguard）兼容，
正常桌面照常可用，能和现有 Windows 11 共存并完整恢复。

A lightweight, game-tuned Windows environment on WinRust: fewer background processes, Rust/Win32 replacements for heavy
components, better frame times, while keeping the NT kernel, drivers, DirectX and anti-cheat compatibility.

- [ARCHITECTURE.md](ARCHITECTURE.md)：架构、硬约束（反作弊）、共存与恢复方式
- [METRICS.md](METRICS.md)：可量化指标；CI 结果和实体机结果分开
- [ROADMAP.md](ROADMAP.md)：版本路线图和每项的验证程度

**现状：** v2.0.0-alpha.270。整套环境一条命令装上、一条命令还原：`rs-env`（已实现，CI 验证，收益待实体机，见 [docs/env.md](docs/env.md)）。方式 B 第二个系统 `rs-vhd`（v1.1 起 `--trim` 第一次开机前离线删预装应用，v1.2 起同时离线写入推荐档的服务和策略；已实现，CI 验证创建和删除，启动待实体机；`rs-vhd next --yes --restart` 只让下一次重启进去，见 [docs/mode-b.md](docs/mode-b.md)）。实体机测试清单（按顺序、每项一条命令还原）：[docs/physical-tests.md](docs/physical-tests.md)。测量工具 `rs-bench`（已实现，只读）、精简 `rs-tune`（服务、计划任务、后台策略；**只是配置调整**，可一键还原，见 [docs/trim2.md](docs/trim2.md)）、
反作弊前提检查 `rs-tune check`（已实现）都在 CI 上验证过功能；**精简收益和全部性能结论都还没在实体机上测**。
4:3 拉伸 `rs-display`（已实现，待实体机验证，步骤见 [docs/display-test.md](docs/display-test.md)）。
外壳替换（WinRust 部件，切换和还原在 CI 上验证过，收益待实体机，见 [docs/shell-swap.md](docs/shell-swap.md)）。
游戏会话 `rs-session`（v1.3 起 `auto` 自动认出全屏游戏；已实现，收益待实体机，见 [docs/session.md](docs/session.md)）。
任务管理器和设置换成 WinRust 的 rtaskmgr-win32、rust-settings（CI 上内存约 1/4，见 [docs/components.md](docs/components.md)）。
回放录制 `rs-replay`（已实现，画面和系统声音，30 秒到 5 分钟可设置，显卡编码待实体机，见 [docs/replay.md](docs/replay.md)）。
任何改动都不会自动应用到你的电脑，`rs-tune` 不加 `--yes` 只打印计划。

## 测量：rs-bench（只读）

```
rs-bench idle 60 --env physical --label "原版 Win11" --out base.json     空闲 60 秒后的系统快照
rs-bench frames capture.csv --app VALORANT-Win64-Shipping.exe          PresentMon 录到的帧时间统计
rs-bench diff base.json tuned.json                                     两次结果逐项对比
rs-bench all --out 原始                                                 开机、空闲、驱动、服务一次存进一个文件夹（管理员）
rs-bench diff 原始 改后                                                 两个文件夹逐项对比，并按名字列出只在一边运行的驱动和服务
rs-bench ab a1.csv a2.csv a3.csv vs b1.csv b2.csv b3.csv --app 游戏.exe   多次开/不开的 PresentMon 结果，判断差别是否大于波动
baseline.cmd                                                            套件里：上面这些加反作弊前提、显示器，打包成 zip
```

## 精简：rs-tune（可还原）

```
rs-tune check                      反作弊前提：安全启动、HVCI、VBS、TPM 2.0、测试签名、内核调试
rs-tune list recommended           本机在这一级会改哪些服务、计划任务和策略，每项的原因和代价（只读）
rs-tune apply recommended          只打印计划；加 --yes（管理员）才改，改前先记日志，重启后生效
rs-tune restore                    按日志全部恢复
rs-tune restore <服务> ...         只恢复这几个服务（rs-session history 列出的“被要过的服务”），其余照旧
rs-tune tasks [--untested [--own]|--apps]  列出所有开着的计划任务、什么时候触发、rs-tune 怎么处理（只读；untested 是下一步要看的，--own 只列其中会自己按时间、开机或登录启动的）
rs-session bundle [文件.zip]       history 的输出和它读的文件打成一个 zip，发一个文件就行（里面有什么见 docs/bundle.md）
rs-replay tidy --keep 20g [--yes]  回放文件夹超过 20 GB 时列出（加 --yes 才删）最旧的回放和截图
rs-tune startup                    开机自启项和开/关状态（只读，关哪个由你在任务管理器里决定）
```

## 4:3 拉伸：rs-display

```
rs-display set 1280x960            主屏桌面改成 1280x960 由显卡拉满，显示器信号和副屏都不变
rs-display restore                 回到原来的显示配置（重启也会自动回到原样）
rs-display watch                   Alt+Tab 时记录每块屏的模式变化，结束时写明副屏黑没黑过
rs-display game                    Valorant 自己的设置和拉伸后的桌面对不对得上（分辨率、全屏方式、黑边；只读）
rs-display status                  每块屏的桌面、信号、缩放、HDR，以及硬件加速 GPU 计划开没开
```

实体机测法（开机 5 分钟后、不开其他程序、同一电源计划，每种配置测 3 次）见 [METRICS.md](METRICS.md)。

## 第二系统和最小起步：rs-vhd、rs-env

```
rs-env install --session "--display VALORANT-Win64-Shipping.exe=game:1280x960 --replay 2m" --yes
                                   装在现在的系统上，登录后自动测量；rs-env restore --yes 按反顺序撤销
rs-vhd create --wim <install.wim> --on D: --index <n> --minimal --tools --setup recommended --search --menu 3 --text-menu --yes
                                   第二个系统：最小起步（删预装应用、关全部 19 组服务），现在的 Windows 不动
rs-vhd asked vhd                   在这里看第二系统缺什么服务（读它自己的系统日志），加回：rs-vhd group vhd on <服务> --yes
```

## 外壳替换：WinRust 部件

```
WinRust.exe install topbar rust-explorer --yes     用 WinRust 的任务栏、文件管理换掉 explorer.exe
WinRust.exe rollback --yes                          全部还原
```

可选再加 `rust-search` 换掉 Windows Search。改了什么、怎么救急、CI 数据见 [docs/shell-swap.md](docs/shell-swap.md)。

## 游戏会话：rs-session

```
rs-session run VALORANT-Win64-Shipping.exe --all    游戏期间收起外壳、后台降速、内存紧张时清备用列表，退出就改回
rs-session auto --display VALORANT-Win64-Shipping.exe=game:1280x960 --replay 2m
                                                    后台等全屏游戏：开局按游戏设置拉伸桌面、开回放，每局记帧时间和切屏
rs-session history                                  每个游戏按选项分组的帧时间和对比结论、Alt+Tab、副屏、后台程序、
                                                    空闲时的替换候选、被关掉但有程序要用的服务（只读）
rs-session restore                                  上次会话没正常结束时改回
```

每项可以单独开关，用来做 A/B，见 [docs/session.md](docs/session.md)。

## 回放录制：rs-replay

```
rs-replay run --len 2m      后台录主屏幕，保留最近 2 分钟（30s 到 5m 可设）
rs-replay save              保存（或按 Ctrl+Alt+F10），存到 Videos\Replays
rs-replay save 30s          只存最后 30 秒（不超过 --len），录着 5 分钟也能存短的
rs-replay shot              截一张主屏（录着时也可按 Ctrl+Alt+F11），PNG 存到同一个文件夹，不用开 Game Bar 或截图工具
rs-replay stop
```

桌面复制采集、H.264 编码、10 秒片段磁盘缓冲，保存时不重新编码。默认带系统声音（`--sound off` 关掉）。详见 [docs/replay.md](docs/replay.md)。

## 附属功能：游戏库 rs-game（v0.1–v0.5，已暂停开发）

- **游戏库**：自动找到 Steam（所有库文件夹）、Epic、GOG 已安装的游戏；其他游戏写进
  `%ProgramData%\WinRust\games.txt`，一行一个：`名称 | C:\路径\game.exe`。
- **封面和记录**：Steam 游戏自动显示封面，其他游戏可把 `名称.jpg/png` 放进 `%ProgramData%\WinRust\covers`；
  最近玩过的排最前，底部显示上次玩的时间和总时长。
- **操作**：方向键 / 手柄十字键或左摇杆选游戏，Enter / A 开始，Esc / B 收起，F5 / Y 刷新；
  `Ctrl+Alt+G` 或手柄 Back+Start 随时把游戏库叫回前台。
- **游戏模式**：开游戏时打开 WinRust 的 “Game” 配置（后台吃 CPU 的程序进效率模式，见 `winrust-common::eco`）
  并切到“高性能”电源计划；游戏退出后自动回到游戏库并恢复原样（中途叫回游戏库不会打断）。
- **开机进游戏库**：菜单（手柄 Start / Tab）里打开“开机进入游戏库”，下次登录直接进游戏库，不加载桌面；
  菜单里随时可以调音量、静音、回到桌面、重启、关机、注销；笔记本在顶部显示电量。万一黑屏：Ctrl+Alt+Del → 任务管理器 → 运行 `explorer.exe`，
  再运行 `rs-game --shell-off`。
- **语言**：跟随 WinRust 的界面语言（中文、英文、俄文，日/葡显示英文），切换即时生效。

## 用法

```
rs-game.exe            打开游戏库
rs-game.exe --list     打印找到的游戏（来源、名称、启动目标）
rs-game.exe --running 目录   该目录下有没有程序在运行（yes/no）
rs-game.exe --shell-on / --shell-off   下次登录直接进游戏库 / 恢复正常桌面
rs-game.exe --render out.bmp [宽 高]   用示例游戏画一帧到图片（CI 用来检查界面）
```

## 构建

需要 Rust 1.85+ 和 MSVC 工具链：`cargo build --release`，产物 `target\release\rs-game.exe`。
每次推送 GitHub Actions 都会在 Windows 上做格式检查、clippy、单元测试、构建，并实际运行 exe 做冒烟测试，
渲染截图和 exe 作为构件上传。

## 文档

- [ROADMAP.md](ROADMAP.md)：路线图和每项的验证程度
- [CHANGELOG.md](CHANGELOG.md)：版本记录

## 许可

MIT OR Apache-2.0，与 WinRust 相同。依赖的 `winrust-common` 来自 WinRust（固定在已审阅的提交）。
