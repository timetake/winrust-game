# 版本记录 / Changelog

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
