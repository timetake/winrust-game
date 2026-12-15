# 架构 / Architecture

目标：在保留 Windows NT 内核、原生驱动、DirectX 和反作弊（Riot Vanguard 等）兼容性的前提下，基于 WinRust 做一个
**超轻量、为 PC 游戏调优** 的 Windows 环境；正常桌面照常可用；能和现有 Windows 11 共存，并能完整恢复。

游戏库 `rs-game`（v0.1–v0.5）保留为附属功能，暂停新开发。

## 1. 硬约束（任何版本都不能违反）

| 约束 | 原因 | 做法 |
|---|---|---|
| 不改内核、不打补丁、不注入游戏进程、不挂钩 | 反作弊会封禁；DirectX/驱动兼容 | 只用公开 API、注册表、服务管理器；录制不用注入式“游戏捕获” |
| **不关闭** 内存完整性（HVCI）/ 基于虚拟化的安全（VBS）、Secure Boot、TPM、IOMMU | Riot 官方：Vanguard 可能要求 TPM 2.0、Secure Boot、内存完整性（HVCI/VBS）、IOMMU；Vanguard 按需模式（Win11 25H2）要求全部打开 | 精简清单里永远不出现这些项；WinRust 自带的“关闭 VBS”开关不在本项目的配置里，`rs-check` 检查它们仍是打开的 |
| 不开测试签名、不开内核调试、不关驱动签名强制 | 反作弊直接拒绝运行 | 同上，列入检查项 |
| 不碰反作弊、显卡、音频、输入（HID）、网络栈的服务和驱动 | 游戏能跑起来的前提 | 精简清单有“永不触碰”名单（vgc/vgk、EasyAntiCheat、BEService、FACEIT 等） |
| 每一项改动可还原 | 和 Win11 共存、可回退 | 先记旧值再改（WinRust `journal` 格式），`restore` 按相反顺序回放；不可逆的操作（如删除应用包）不进默认配置 |
| 不自动应用到任何真机 | 用户决定 | 默认只做 `--dry-run` 列清单；应用要显式命令 |

## 2. 分层

```
┌──────────────────────────────────────────────────────────────┐
│ 附属：rs-game 游戏库（暂停）                                    │
├──────────────────────────────────────────────────────────────┤
│ L4 游戏路径   rs-display：4:3 拉伸、桌面先切到游戏分辨率（独占全屏）  │
│              rs-tune session：调度、电源、后台压制；rs-replay 回放   │
├──────────────────────────────────────────────────────────────┤
│ L3 组件替换   WinRust 已有：topbar / rust-explorer / rust-search / │
│              rtaskmgr（外壳内存 366 MB → 46 MB，WinRust 自测）      │
│              新增：只替换测量后仍然偏重、且能安全替换的组件            │
├──────────────────────────────────────────────────────────────┤
│ L2 精简配置   rs-tune profile：服务、计划任务、后台应用、遥测分级精简；│
│              每项带理由、风险、反作弊安全标记；journal 可还原          │
├──────────────────────────────────────────────────────────────┤
│ L1 测量       rs-bench：空闲快照（进程/线程/句柄/提交内存/CPU/DPC）、│
│              帧时间统计（读 PresentMon CSV）、Alt+Tab 与切分辨率计时  │
│              rs-session 每局报告：后台 CPU、DPC/中断、计时器、进程数 │
│              rs-display watch：信号、HDR 开关、Alt+Tab 计时         │
├──────────────────────────────────────────────────────────────┤
│ L0 不动       NT 内核、驱动、DirectX、反作弊、VBS/HVCI/Secure Boot    │
└──────────────────────────────────────────────────────────────┘
```

先测量，再改；每个优化都要能用 L1 的工具在实体机上做 A/B 对比。
L2（配置）和 L3（组件替换）同时推进：长期目标是完整的轻量系统环境，不是一组优化开关。

## 3. 和 Windows 11 共存

- **方式 A（默认）：在现有系统上套配置。** 所有改动写 journal，`rs-tune restore` 一条命令回到原样；应用前建议创建还原点。
  优点：不用重装、游戏和账号都在。缺点：和日常系统是同一个系统。
- **方式 B（后续评估）：第二个启动项。** 用官方镜像把 Windows 11 装进 VHDX，原生 VHD 启动（不是虚拟机，硬件直通），
  在那个系统里套精简配置；原系统一点不动，删掉启动项和 VHDX 就彻底消失。
  待验证：VHDX 原生启动下 Secure Boot/TPM/HVCI 是否正常、Vanguard 能否通过（只能在实体机上验证）。

## 4. 指标和结果分级

见 [METRICS.md](METRICS.md)。三条规则：

1. **CI 结果** 只说明“能编译、测试通过、在 GitHub 的 Windows Server 虚拟机（无显卡）上能运行”，**不是性能结果**。
2. **实体机结果** 才算性能结果：标明机器配置、Windows 版本、驱动版本、每项至少 3 次；
   两边平均值的差不大于任一边组内的波动（最大减最小）记为“无差别”，`rs-bench ab` 自动判（METRICS.md 第 2 节，alpha.35 起）。
3. 每个版本在路线图里写清验证程度：`tests` / `CI` / `实体机`。

## 5. 代码结构

- `src/lib.rs`：与平台无关的逻辑（解析、统计、规则表），在 Linux 上单元测试。
- 一个 crate、多个可执行文件：`rs-game`（附属）、`rs-bench`、`rs-tune`、`rs-display`、`rs-session`、`rs-replay`、`rs-env`、`rs-vhd`。
  依赖只有 `windows-sys` 和 `winrust-common`（固定到 WinRust 的某个提交）。
- 能复用 WinRust 的就复用：`journal`（改动日志）、`svc`（服务管理）、`eco`（后台进程效率模式）、
  `mem`（清理备用内存）、`proc`（进程列表）。

## 6. 构建来源（v2.0）

- 同一个提交构建出的程序逐字节相同（`.cargo/config.toml` 的 `/Brepro`、`/PDBALTPATH`，固定的 `CARGO_HOME=C:\wr-cargo`，
  `rust-toolchain.toml` 固定 Rust 版本）。CI 的 `repro` 任务每次在两个文件夹各构建一次比对。
- `build.rs` 把 git 提交和 `rustc -V` 写进程序：每个 `--version`、镜像的 build.txt 和 `rs-vhd verify` 都能指回确切的源码和编译器。
- 套件 KIT.txt 记每个程序的 SHA-256、是否和干净重建相同、用的 Rust；`baseline.cmd` 先按它核对套件。
- 打包的 WIM 旁边有 `.sha256`，在别的电脑部署前先核对。详见 [docs/reproducible.md](docs/reproducible.md)。
