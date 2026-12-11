# 版本记录 / Changelog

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
