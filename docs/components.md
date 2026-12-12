# 组件替换 2（v0.13）：任务管理器和设置

用 WinRust 现成的两个替代品，不自己重写：**rtaskmgr-win32**（替换任务管理器）和 **rust-settings**（替换设置）。
都通过 WinRust 的安装器装和卸，卸载后系统回到原样（CI 检查过）。

```
plugin-launcher install rtaskmgr-win32 rust-settings --yes     装（管理员）
plugin-launcher uninstall rtaskmgr-win32 --yes                  卸一个
```

| 替换 | 怎么替换 | 类型 |
|---|---|---|
| 任务管理器 → rtaskmgr-win32 | 映像劫持（IFEO Debugger）：启动 taskmgr.exe 或按 Ctrl+Shift+Esc 时，Windows 改为启动 rtaskmgr；系统文件不动 | 已实现（WinRust）；卸载后 Debugger 值、计划任务、文件都清掉（CI 检查） |
| 设置 → rust-settings | 一个独立程序加开始菜单快捷方式；Win+I 在 WinRust 外壳下打开它；其它页面仍打开系统设置 | 已实现（WinRust）；不改系统 |

## CI 结果（虚拟机，只看方向，不是性能结果）

打开后等 8 秒，再量 5 秒（同名的所有进程加起来）。

| 组件 | 进程数 | 窗口出现 | 工作集 | 私有内存 | 线程 | 句柄 | 打开时 CPU（4 核） |
|---|---|---|---|---|---|---|---|
| 系统任务管理器 | 1 | 3514 ms | 117.8 MB | 49.3 MB | 27 | 858 | 1.09 % |
| rtaskmgr-win32 | 1 | 81 ms | 33.6 MB | 12.9 MB | 10 | 614 | 0.47 % |
| 系统设置（SystemSettings） | 1 | 1132 ms | 119.4 MB | 33.0 MB | 31 | 1119 | 0 % |
| rust-settings | 1 | 130 ms | 26.8 MB | 4.0 MB | 10 | 375 | 0 % |

- 任务管理器：工作集约 **1/3.5**，线程 27 → 10，打开快约 40 倍，开着时 CPU 一半。游戏里按 Ctrl+Shift+Esc 看一眼最常见，这一项最有用。
- 设置：工作集约 **1/4.5**。系统设置是 UWP 应用，还会用到 ApplicationFrameHost 等进程，表里没算，所以系统那一行**偏小**。
- 两个都只在打开时占资源，关掉后都是 0；收益在“打开那一刻”，不在空闲时。

## 注意

- rtaskmgr 有个“速度”页，里面的精简选项（含关掉 Defender 等）**不要用**：这个项目的精简只走 `rs-tune`，它永远不碰安全、更新和反作弊相关的东西。
- rust-settings 只有显示、声音、电源、网络、蓝牙、应用、更新、个性化等页面；其它设置仍打开系统设置。

## 实体机测试（待做）

1. 装上两个插件。进 Valorant，按 Ctrl+Shift+Esc：rtaskmgr 是否弹出、多久、游戏有没有掉帧或卡一下（和系统任务管理器各试一次）。
2. Vanguard 不报错：开着 rtaskmgr 进一局。
3. 任务管理器里记下 rtaskmgr 和系统任务管理器各自的内存。
4. Win+I（WinRust 外壳下）打开 rust-settings，改一次分辨率再改回，看是否正常。
5. `plugin-launcher uninstall rtaskmgr-win32 --yes`，确认 Ctrl+Shift+Esc 打开的又是系统任务管理器。
