# WinRust Game

基于 [WinRust](https://github.com/Lemxy/WinRust) 的轻量化 Windows 游戏系统：一个全屏、手柄可操作的游戏库（`rs-game.exe`），
开游戏时自动进入游戏模式，用完自动恢复。纯 Rust + Win32/GDI，不用 .NET、Electron 或浏览器内核。

A lightweight, console-style game shell for Windows built on WinRust's shared crate: full-screen library, XInput
controller, game mode while a game runs. Plain Rust and Win32/GDI.

## 现在能做什么（v0.5.0）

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
