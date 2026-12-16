# 外壳替换（v0.9）

用 WinRust 自己的部件替换 Windows 外壳，切换和还原都用 WinRust 自带的安装程序（有改动日志，可整体回滚），本项目不再另写一套。

## 换掉什么

| 原版 | 替换 | 说明 |
|---|---|---|
| explorer.exe（任务栏、桌面、文件窗口） | topbar（任务栏和开始菜单）+ rust-explorer（文件管理和桌面图标）+ rs-shell（外壳守护）+ reshell（快捷键，topbar 挂了就把任务栏还回来） | 登录后 explorer 被结束，AutoRestartShell 设为 0 |
| Windows Search（WSearch 服务、SearchHost.exe） | rust-search（NTFS 索引 + Alt+Space） | **可选**。WSearch 设为禁用，SearchHost 用映像劫持（IFEO）挡住 |

不用的部件：`purge`（不可逆，删系统应用）；rtaskmgr 的“关闭基于虚拟化的安全/内存完整性”开关（会让 Vanguard 不能用，本项目永远不碰）。

## 切换和还原（管理员）

WinRust 安装程序 `WinRust.exe`（发布页下载，或用 WinRust `c46def6` 提交自己编译出的 `plugin-launcher.exe`，两者是同一个程序）：

```
WinRust.exe install topbar rust-explorer --yes                 外壳替换
WinRust.exe install rust-search topbar rust-explorer --yes     连搜索一起换
WinRust.exe rollback --yes                                     全部还原，Explorer 立即回来
```

黑屏时的救急：Ctrl+Alt+Del → 任务管理器 → 运行 `explorer.exe`，再执行 `rollback --yes`。

还原内容（CI 上逐项核对过）：全部 259 个服务的启动方式、Winlogon 的 Shell 和 AutoRestartShell、rs-overlay 登录任务、
SearchHost 的拦截、文件夹默认打开方式。WinRust 安装时还会改 PcaSvc、InventorySvc、lfsvc、cbdhsvc、DoSvc 的启动方式和
svchost 拆分阈值，这些也记在它的日志里一并还原。其中 DoSvc（传递优化）在微软 IoT Enterprise 服务指南里标的是 Don't disable，
这是 WinRust 上游安装程序的改动，不是 rs-tune 的。

和 `rs-tune` 一起用时：两边都可能改 PcaSvc、lfsvc、WSearch（alpha.134 起 rs-tune 不再动 InventorySvc）。**按相反顺序还原**（后装的先还原），
每边日志里记的才是对方改之前的值。

## CI 结果（Windows Server 虚拟机，无显卡，只证明能用和方向，不是性能结论）

运行 48949471422，每个状态空闲 20 秒取样：

| 状态 | 外壳进程 | 外壳工作集 | 进程 | 线程 | 内存占用 |
|---|---|---|---|---|---|
| 原版 | 3 | 396.7 MB | 139 | 1274 | 2716 MB |
| WinRust 外壳 + 搜索 | 9 | 367.9 MB | 151 | 1421 | 2892 MB |
| 还原后 | 3 | 419.1 MB | 143 | 1431 | 2921 MB |

- explorer.exe 157.6 MB → topbar 30.5 + rust-explorer 26.6 + rs-shell 9.7 + reshell 6.4 = **73.2 MB，少 84 MB**。
- rust-search 自己占 64 MB（索引 rs.exe 50.8 MB）。这台虚拟机原本没跑 SearchIndexer，所以在 CI 上它只增不减；
  实体机上 WSearch 一般在跑，要实测两者谁大，再决定默认装不装。
- **StartMenuExperienceHost（127 MB）和 SearchHost（104 MB）还在**：它们是登录时启动的，explorer 结束后不跟着走；
  手动结束后 20 秒内又被拉起来。两个都是由 DcomLaunch 服务按应用激活（`-ServerName:...`）启动的，这条路径不经过
  IFEO，所以 SearchHost 的 IFEO 拦截挡不住（运行 48950107728）。这两个合计约 230 MB，是外壳里最大的一块；
  请求激活的是 ShellAppRuntime：rs-shell 在 Explorer 结束后特意启动它，让商店应用（计算器、Xbox 等）没有 Explorer
  也能打开。CI 运行 48950892568 里把 ShellAppRuntime 和这两个宿主一起结束，30 秒内都没有再起来，外壳工作集从
  原版 397.7 MB 降到 117.9 MB，内存占用比原版少约 180 MB。
- 代价是这段时间商店应用打不开，所以**不做成常驻**：放进 v0.10 的游戏会话，进游戏时结束这三个进程，退出游戏时重新
  启动 ShellAppRuntime（开始菜单和搜索会随之回来）。
- 进程总数在 CI 上反而多了，其中有 Windows 更新的 TiWorker、TrustedInstaller、MoUsoCoreWorker 等和本次无关的进程；
  虚拟机上的总数只作参考。

## 实体机检查（待做）

1. `rs-bench idle 60 --env physical --label 原版 --out a.json`
2. 安装外壳替换，**注销再登录**（虚拟机做不到这一步，是关键），等 1 分钟
3. `rs-bench idle 60 --env physical --label WinRust外壳 --out b.json`，`rs-bench diff a.json b.json`
4. 看 `shell` 一栏：StartMenuExperienceHost、SearchHost 重新登录后还在不在
5. 打一局 Valorant，确认 Vanguard 正常；Alt+Tab、截图、开始菜单、文件窗口都能用
6. `rollback --yes`，确认任务栏和桌面回到原样
