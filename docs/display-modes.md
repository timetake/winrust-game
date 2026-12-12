# 独占全屏、4:3 拉伸和 Alt+Tab：可行性

目标：游戏用 4:3 分辨率（如 1280×960、1440×1080）**独占全屏**运行时画面拉伸铺满 16:9 屏幕；Alt+Tab 切出切回不黑屏、
不来回切显示模式。强制无边框不算达成，因为它绕开了独占全屏，4:3 也只能加黑边或靠游戏内渲染缩放。

## 现象从哪来

- 游戏独占全屏时自己设置显示模式（DXGI `SetFullscreenState` / `ResizeTarget`，或旧游戏 `ChangeDisplaySettings`）。
  Alt+Tab 时 Windows 把显示模式切回桌面分辨率，切回游戏再切一次。每次切换都要重新训练显示链路，所以黑屏 1–3 秒。
- 如果**桌面本身就是游戏用的分辨率和刷新率**，切换前后模式相同，就没有重新训练这一步。这是 4:3 玩家手动改桌面分辨率的原因。
- 拉伸还是黑边由“缩放方式”决定：显示器缩放，或显卡缩放 + 全屏/保持比例。Windows 的 CCD 接口每条显示路径都有
  `scaling` 字段：`DISPLAYCONFIG_SCALING_IDENTITY / CENTERED / STRETCHED / ASPECTRATIOCENTEREDMAX`，
  设置时可写入 Windows 的显示数据库（`SDC_SAVE_TO_DATABASE`），按“显示器 + 模式”保存。

## 副屏不能闪

Alt+Tab 或切分辨率时副屏闪烁、卡顿，是因为模式切换时整个显示拓扑被重新设置。v0.8 的做法：显示器信号（目标模式）一律不动，
只改主屏的源模式（桌面大小）和缩放方式，其他屏只挪桌面位置。`rs-display set` 改完后逐块屏比较信号，变了就报 `SIGNAL CHANGED`。
不写显示数据库（不带 `SDC_SAVE_TO_DATABASE`），出问题时重启或重新插拔即恢复。

## 方案（全部用原生 API，不注入游戏）

1. 开游戏前：`QueryDisplayConfig` 记下当前路径和模式；`SetDisplayConfig` 把源模式改成游戏的 4:3 分辨率、目标保持原生分辨率和刷新率，
   `scaling = STRETCHED`（v0.8 实现，不写数据库）。
2. 游戏用同一分辨率进入独占全屏：模式不变，沿用数据库里的拉伸设置（**待验证：各家驱动是否沿用**）。
3. Alt+Tab：桌面和游戏模式一致，**预期不再切模式**（待验证）。
4. 游戏退出（v0.3 已有进程跟踪）：恢复第 1 步记下的配置。
5. 备选：`ChangeDisplaySettingsExW` 的 `dmDisplayFixedOutput = DMDFO_STRETCH`（老接口，部分驱动支持）。
   厂商接口（NVAPI、AMD ADLX）只在 CCD 对某家显卡无效时再考虑，因为要多带一个 SDK。

## 不确定的地方（只有实体机能回答）

| 问题 | 怎么验证 |
|---|---|
| NVIDIA / AMD / Intel 驱动是否沿用 CCD 设置的拉伸，还是被驱动自己的“缩放模式”覆盖 | 每家一台，截屏量比例 |
| 游戏进入独占全屏时是否仍触发一次模式切换（刷新率不同、HDR、10 bit） | rs-bench 计时 + 显示器 OSD |
| Win11 的“全屏优化”把独占全屏改成独立翻转后，以上是否还成立 | 按游戏开关全屏优化对比，PresentMon 的 PresentMode 列 |
| Valorant 等反作弊游戏：只改系统显示设置、不碰游戏进程，预期无影响 | 实机进游戏 |

## 计划

v0.8.0 已做 `rs-display`：`status`、`modes`、`set 1280x960`、`restore`，先手动用；按 [display-test.md](display-test.md) 在实体机上验证上表后，
再接到游戏启动流程里自动切换和恢复。
CI 虚拟机只有基本显示适配器，只能验证接口调用和还原，**拉伸效果和 Alt+Tab 必须实体机测**。
