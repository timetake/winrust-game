# 方式 B 评估：第二个 Windows 11 装在 VHDX 里原生启动

结论：**可行，作为可选的第二条路；方式 A（rs-env）仍是主线。** 方式 B 的价值不是“更多精简”，而是一个**干净的新系统**：
没有你这几年装的软件、后台程序和驱动残留，同时现有 Windows 11 一点不动，删掉一个文件和一条启动项就回到原样。

## 两种方式对比

| | 方式 A：rs-env（当前系统） | 方式 B：VHDX 原生启动 |
|---|---|---|
| 是什么 | 在现有 Windows 11 上精简 + 替换组件 | 同一块盘上的一个 `.vhdx` 文件里装第二个 Windows 11，开机菜单选择 |
| 内核、驱动、DirectX | 原样 | 原样：原生启动不是虚拟机，直接跑在硬件上（不经过 Hyper-V） |
| 恢复 | `rs-env restore --yes`（CI 验证逐项一致） | 删启动项 + 删文件；现有系统从没被改过 |
| 后台程序 | 你已装的软件都还在 | 只有新系统自带的，加上你选择装的 |
| 磁盘 | 不额外占 | 固定大小 VHDX，建议 ≥ 128 GB，另加页面文件空间 |
| 已实现 | 是（v0.14） | 是（v0.15 `rs-vhd`，CI 验证创建和删除；启动待实体机） |

## 硬限制（来自微软文档）

- **只支持 VHDX 格式**（Windows 10 及以后）。来源：Microsoft Learn《Boot to a virtual hard disk》。
- **放 VHDX 的分区不能开 BitLocker**，VHDX 里面的分区也不能开 BitLocker。Windows 11 常默认开了设备加密，
  所以要放到一个**没加密的分区**（比如第二块盘）。**rs-vhd 不会替你关 BitLocker**，加密的分区直接拒绝。
  来源：《Understanding Virtual Hard Disks with Native Boot》。
- **不支持休眠**（睡眠可以），所以“快速启动”在 VHDX 系统里不可用。对游戏机影响不大。
- **页面文件在 VHDX 外面**，放在宿主分区上；宿主分区要留出这部分空间。动态 VHDX 开机会撑到最大尺寸，所以直接用固定大小。
- 不能嵌套、不能放在网络共享上、宿主分区不能是动态磁盘。
- 大版本升级：2022 年之后可以在 VHDX 系统里直接升级（社区报告）；24H2 新版安装程序装进 VHDX 有问题，
  rs-vhd 不走安装程序，而是用 DISM 把你自己下载的官方镜像（install.wim/esd）直接写进 VHDX，绕开这个问题。

## 启动项怎么加（只加一条，不改现有的）

不用 `bcdboot`：它默认会把新系统设为默认、调整 UEFI 启动顺序，还会把新镜像的启动文件复制到 EFI 分区
（和 Secure Boot 吊销列表有关，混用有风险）。改用：

```
bcdedit /copy {current} /d "WinRust Game"          → 得到新 {id}
bcdedit /set {id} device   vhd=[D:]\WinRustGame\game.vhdx
bcdedit /set {id} osdevice vhd=[D:]\WinRustGame\game.vhdx
bcdedit /displayorder {id} /addlast
```

现有启动管理器文件、默认系统、UEFI 启动顺序都不动。还原：`bcdedit /delete {id}`，再删文件。

## v1.1：第一次开机前离线删预装应用（`--trim`）

在 `create` 后面加 `--trim`。DISM 离线删下面 21 个，**全部来自微软自己的清单**：
[Policy-Based Removal of Pre-installed Microsoft Store Apps](https://support.microsoft.com/en-us/servicing/os/windows/docs/2025/08/policy-based-removal-of-pre-installed-microsoft-store-apps)
（Windows 11 25H2 的组策略可以删的 25 个应用）。

| 删 | 理由 |
|---|---|
| 资讯、天气、纸牌、便笺、To Do、录音机 | 和游戏无关的小应用 |
| 反馈中心、Microsoft 365 入口、新版 Outlook、Teams、Copilot、Clipchamp | 会自启或常驻后台的应用 |
| 快速助手 | 远程协助工具，不用就少一个远程入口 |
| 地图、提示、Cortana、3D 查看器（2.0.0-alpha.17） | 微软弃用清单上的应用（Deprecated features：地图 2025 年 4 月、提示 2023 年 11 月、Cortana 2023 年 6 月弃用；3D 查看器 2026 年 7 月从商店下架）；新镜像里可能本来就没有 |
| 家庭安全、混合现实门户（2.0.0-alpha.115） | 微软弃用清单：家庭安全 2026 年 11 月宣布计划移除；混合现实 24H2 已移除，只有旧镜像带着 |
| 画图 3D（2.0.0-alpha.122） | 微软弃用清单：2024 年 8 月弃用，2024 年 11 月从商店下架；新版画图（Microsoft.Paint）保留 |
| 3D Builder（2.0.0-alpha.252） | 微软已移除清单：2024 年 7 月起不再支持、从商店下架；只有旧镜像带着 |

**保留**（同一清单上也能删，但游戏或日常要用）：Xbox 应用、Xbox 身份提供程序、游戏栏相关、照片、画图、记事本、计算器、终端、
截图、相机、媒体播放器；商店本身不在清单上，也保留。删掉的写在 VHDX 根目录 `WinRustGame-removed-apps.txt`，都能从商店装回。

**第二步（2.0.0-alpha.4）：旧的可选组件。** 只收微软自己列为“已弃用/已移除”的：

| 处理 | 组件 | 微软的说法 |
|---|---|---|
| 关掉（可再打开） | Windows PowerShell 2.0 引擎 | 1709 起弃用；2025 年 8 月起 Windows 11 24H2 不再带 |
| 删（可从可选功能装回） | 步骤记录器 | 2023 年 11 月弃用，将来移除 |
| 删（可从可选功能装回） | 写字板 | 24H2 起移除（只有旧镜像里有） |
| 关掉（可再打开，2.0.0-alpha.115） | Telnet 客户端 | 2026 年 11 月弃用；默认本来就关，只在镜像里开着时关掉 |
| 删（2.0.0-alpha.115） | WMIC | 已弃用，24H2 起不再提供（只有旧镜像里有） |
| 关掉（可再打开，2.0.0-alpha.122） | Microsoft Defender 应用程序防护 | 24H2 起不再提供；只在旧镜像里开着时关掉 |
| 关掉（可再打开，2.0.0-alpha.252） | LPD 打印服务、LPR 端口监视器 | 弃用（2025 年 2 月再次提醒）；默认本来就关，只在镜像里开着时关掉 |
| **不删** | VBScript | 已弃用，但旧游戏安装包还在用，删了可能装不上游戏 |

数学输入面板、工作文件夹、XPS 打印机找不到弃用说明，保留。来源：Deprecated features / Removed features in the Windows client（learn.microsoft.com）。

## v1.2：服务和策略也在第一次开机前写好

`--trim` 删完应用后，再把 rs-tune“推荐”一档离线写进镜像的注册表：6 个服务的启动方式和 3 条后台策略，每项理由见
[docs/trim2.md](docs/trim2.md)。原理：`reg load` 镜像里的 `Windows\System32\config\SYSTEM` 和 `SOFTWARE`，用备份/还原权限写，
写完立刻 `reg unload`。当前系统不受影响。单独使用：`rs-vhd tune-image X: --yes`（X: 是已挂载的镜像，先不加 `--yes` 看清单）。

驱动不动：先在实体机上用 `rs-bench boot` 看 Windows 自己记录的慢驱动、慢服务，有数据再定。

## v2.0 第一步：把程序也放进镜像（`--tools`）

`create` 加 `--tools`：把和 rs-vhd 放在同一个文件夹里的 rs-*.exe 复制进镜像的 `\WinRustGame`，并写 `build.txt` 记下这个镜像是用什么做的。
同一个 ISO、同样的参数、同一版程序，每次得到的镜像一样。进去以后在 `C:\WinRustGame` 里运行 `rs-env install`。

## v2.0 第二步：打包成 WIM（`capture`）

`create --trim --tools` 做好、**还没开机**时：`rs-vhd capture --out D:\winrust-game.wim --yes`。之后在任何电脑上
`rs-vhd create --wim D:\winrust-game.wim --index 1 --on D: --yes` 得到一样的系统。开过机、登录过的不能打包（要 sysprep，这里不做）。

alpha.77 起：打包时用 DISM 自带的 `/Verify`（打包时检查错误）和 `/CheckIntegrity`（给 WIM 加完整性表），并在旁边写一个
`winrust-game.wim.sha256`。两个文件一起拷到别的电脑；`create --wim` 看到旁边有 .sha256 就先核对，拷坏了直接停下，什么都不改。

## v2.0 第三步：第一次登录自动装好（`--setup`）

`create` 加 `--setup recommended`（或 safe / aggressive / none，是 rs-tune 的档；加 `--search` 也装 rust-search）：
WinRust 的 plugin-launcher.exe（放在 rs-vhd 旁边，或 `--winrust <路径>`）也复制进镜像。第一次开机做完初始设置后 Windows 注册一个计划任务，
第一个管理员第一次登录 1 分钟后，它运行 `rs-env firstlogon recommended`：先删除自己，再装好整套环境，记录在 `C:\WinRustGame\first-logon.log`。
装完注销再登录一次，WinRust 外壳就在了。还原：`rs-env restore --yes`。`capture` 打包的 WIM 也带着这一步。

## v2.0 第五步：驱动（`--host-drivers` / `--drivers <文件夹>`）

`rs-vhd create ... --host-drivers`：用 `dism /Online /Export-Driver` 导出这台电脑的第三方驱动到临时文件夹，
`dism /Image:<VHDX> /Add-Driver /Recurse` 离线加进镜像，删掉临时文件夹。`--drivers <文件夹>` 加指定文件夹里的驱动包（.inf）。
两个只能选一个。`build.txt` 记 `drivers host` 或 `drivers folder`。来源：微软 DISM 驱动服务命令文档（Export-Driver、Add-Driver）。
CI：只验证计划行和缺文件夹时拒绝；第一次开机驱动是否生效，待实体机。

## v2.0 第七步：照旧的 build.txt 再做一个（`create --like`）

`rs-vhd create --wim <install.wim> --on <分区> --like <build.txt> --yes`：从 build.txt 带上 index、`--trim`、`--setup` 档位、
`--host-drivers`（命令行给了的优先），先核对 install.wim 和 build.txt 的 source 行一致。
alpha.75 起：原来带了程序（build.txt 有 `tool` 行）就也带上 `--tools`；如果原来的程序来自别的提交或别的 Rust 版本，
会提示新镜像里的程序 SHA-256 会不一样，要完全一样就用原来那份套件里的 rs-vhd。

## v2.0 第六步：同一个源镜像（`verify --wim`）

`build.txt` 记 `source <大小> <SHA-256>`（install.wim 本身）。`rs-vhd verify --wim <install.wim>` 核对 VHDX 是用这个文件做的。

## v2.0 装到另一台电脑：安装 U 盘（`usb`，alpha.272）

`capture` 打出的 WIM 可以用 Windows 自己的安装程序装到另一台电脑：

1. 准备一个空 U 盘，在资源管理器里格式化成 FAT32（UEFI 只从 FAT32 启动；rs-vhd 不会格式化或删除 U 盘上的任何东西）。
2. 双击你自己的 Windows 11 ISO，资源管理器会把它打开成一个盘（比如 F:）。
3. 管理员：`rs-vhd usb --wim D:\winrust-game.wim --media F:\ --on E: --yes`。它把 ISO 里的文件复制到 U 盘，用捕获的 WIM 代替原来的安装镜像；
   WIM 超过 FAT32 的 4 GB 上限时，用 DISM 拆成 `install*.swm`（Windows 安装程序认这种拆分文件）。
4. 另一台电脑从这个 U 盘启动，安装程序装的就是精简镜像，第一次登录时 WinRust 自己装好。装完用 `rs-vhd verify --here` 核对。

虚拟机里已经验证过同样的流程（安装盘是 Linux 上用同样方法做的，见 docs/vm-results.md）；`usb` 命令本身在 CI 上用虚拟 U 盘验证（复制、拆分、DISM 读回、拒绝非空 U 盘），实体 U 盘启动待实体机。

## v2.0 第四步：校验（`verify`）

`rs-vhd verify`：只读挂上做好的 VHDX，按 `\WinRustGame\build.txt` 核对每个程序的大小和 SHA-256、精简记录、首次登录任务。
全对返回 0；有改动或缺失就逐条列出、返回 1。做好后、`capture` 前可以跑；在别的电脑上从 WIM 装好后，用 `rs-vhd verify --here` 核对正在运行的这个 Windows（alpha.271 起；之前只能核对本机 rs-vhd 做的 VHDX）。

## 待实体机验证

1. Secure Boot、TPM 下能否从 VHDX 正常启动（同一台机器、同一套固件，预期可以）。
2. **Vanguard / Valorant 在 VHDX 系统里能否正常运行**：没找到公开的说法，必须实测。
3. 磁盘读写开销：VHDX 有一层文件映射，游戏加载时间可能略慢，帧时间预期无差别。用 rs-bench 和游戏加载时间对比。
4. 激活：同一台机器的数字许可证一般会自动激活同版本，需确认。
5. 开机用时（12-30/31 虚拟机）：加了第二个系统后每次开机多约 30 秒，原因是 Windows 的图形启动菜单（有两个系统时由先起来的
   Windows 在 Wininit 里显示），和菜单等待时间无关。`rs-vhd create --text-menu` 改用启动管理器的文字菜单后，最小镜像 + WinRust
   开机 28 秒，原版 32 秒。`--menu 3` 再把文字菜单的等待改成 3 秒。两项 `remove` 都改回原值。实体机上用事件 100 再对比一次。
6. 恢复：12-30 虚拟机里从最小镜像切回原系统、`rs-vhd remove` 后原系统和做镜像前基本一样；alpha.265 起连 VHDX 里登记的恢复环境启动项也删掉。

## 用法（v0.15）

```
rs-vhd check --on D:                                        看能不能放（只读）
rs-vhd create --wim E:\sources\install.wim --on D:          列出镜像里的版本
rs-vhd create --wim E:\sources\install.wim --on D: --index 6 --size 128 --trim --yes   （管理员）
rs-vhd remove --yes                                          删掉启动项和文件
```

镜像用你自己从微软官网下载的 Windows 11 ISO（双击挂载，`sources\install.wim` 或 `install.esd`）。重启时在启动菜单选
“WinRust Game”，第一次启动会走一遍 Windows 初始设置。进去之后可以再跑 `rs-env install`，两种方式叠加。
不想每次开机等菜单：在原来的系统里管理员跑 `rs-vhd next --yes --restart`，只有这一次重启进游戏系统，
玩完重启自动回到原来的 Windows（alpha.24；默认项不改）。

CI 能验证：检查、干跑不改、创建固定 VHDX、DISM 写入、只加一条启动项且默认不变、删除后启动配置和之前完全一样。
CI 虚拟机不能重启进去，所以**能否启动、Vanguard、磁盘开销只能你在实体机上验证**（docs/physical-tests.md 第 8 项）。
