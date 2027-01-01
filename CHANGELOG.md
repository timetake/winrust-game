# 版本记录 / Changelog

## 2.0.0-alpha.272 — 2026-12-31

- `rs-vhd usb --wim <捕获的 WIM> --media <打开的 ISO 盘> --on <U 盘>`：做一个安装 U 盘，把 `capture` 打出的精简镜像装到另一台电脑。
  复制微软安装介质的文件，用捕获的 WIM 代替原来的安装镜像，超过 4 GB 时用 DISM 拆成 `.swm`。U 盘必须已经是 FAT32 且为空，
  不格式化、不删任何东西；有 `.sha256` 时先核对 WIM。CI 上用虚拟 U 盘验证过（小 WIM 整个复制，6 MB 的拆成 4 个 .swm、DISM 能读回，非空 U 盘拒绝）；实体 U 盘启动待实体机。说明在 docs/mode-b.md。

## 2.0.0-alpha.271 — 2026-12-31

- 虚拟机里第一次跑通 v2.0“打包后装到另一台”：alpha.270 的 `rs-vhd capture --fast` 打出 7.8 GB 的 WIM，Windows 安装程序把它装到
  一台全新虚拟机，自动登录，WinRust 随镜像装好；那台 83 进程、36 个 svchost、1548 MB（虚拟机数字）。详见 docs/vm-results.md。
- `rs-vhd verify --here`：核对正在运行的这个 Windows（从 WIM 装好的机器上用）。之前 verify 只会核对本机 rs-vhd 做的 VHDX，
  在第二台上报“没有可核对的 VHDX”。虚拟机复跑验证：第二台上 `verify --here` 返回 0，9 个程序全部一致（run 53038505326）。

## 2.0.0-alpha.270 — 2026-12-31

- `rs-vhd capture --fast`：DISM 用快速压缩、不做 /Verify 校验，WIM 大一些、快很多；不加时和以前一样（最大压缩加校验）。
- 虚拟机里“打包后用安装程序装到另一台”一直失败的原因：打包（最大压缩加校验）超过 35 分钟，而评估版 Windows 大约每小时自己关机一次，
  打包被打断，WIM 只有 208 字节；安装程序的 0x8007000D 是这个残缺文件引起的。测试改成在单独一次开机里用 `--fast` 打包。

## 2.0.0-alpha.269 — 2026-12-31

- `rs-vhd capture` 给 WIM 加上描述（`/Description`）。微软《Deploy a custom image》写明 Windows 安装程序需要镜像的名称和描述，
  缺了就装不好；虚拟机里第一次试“打包后用安装程序装到另一台”时，安装程序报 0x8007000D 停下，当时的 WIM 只有名称。（后来查明那次的原因不在这里：WIM 根本没打包完，只有 208 字节，见 alpha.270。）

## 2.0.0-alpha.268 — 2026-12-31

- `rs-session auto`（开机后一直在后台等游戏）：每 2 秒一轮只拍一次进程快照。之前每个已知游戏名一次，再给“前台是不是全屏游戏”另拍一次，
  而且不管有没有全屏程序都拍；现在先问 Windows 有没有全屏程序，有才在同一份快照里找前台程序。行为不变。
  虚拟机里空闲 60 秒 rs-session 用的 CPU：alpha.267 62 ms，这一版 46 ms（run 52918496350，各一次，差别在测量波动范围内，不算已证实的收益）。

## 2.0.0-alpha.267（12-31）

- `rs-vhd create --text-menu`：两条启动项（原来的 Windows 和新加的）都改用启动管理器的文字菜单（bootmenupolicy Legacy），
  改之前记下原来那条的设置，`rs-vhd remove` 改回去。不加就不改。
- 原因（虚拟机里量的）：有两个系统时，Windows 8 以后的图形启动菜单由先起来的那个 Windows 在 Wininit 里显示，
  每次开机停约 31 秒，和菜单等待时间（`--menu`）无关；改用文字菜单后 Wininit 只停 0.1 秒，
  最小镜像 + WinRust 开机 28 秒（事件 100），原版 32 秒。已实现；单元测试，虚拟机验证要看下一轮。

## 2.0.0-alpha.266（12-30）

- `rs-vhd create --menu <秒>`：加第二个系统后，Windows 的启动菜单每次开机都会等（默认 30 秒）。虚拟机里量到的
  “最小镜像开机慢一倍”其实就是这 30 秒：原来的 Windows 11 在有两个系统时开机也一样多了约 30 秒。
  `--menu` 把等待改短，改之前先记下原值，`rs-vhd remove` 改回去。不加就不改。已实现；单元测试，虚拟机里验证要看下一轮。

## 2.0.0-alpha.265（12-30）

- `rs-vhd remove` 也删掉 VHDX 里的 Windows 第一次开机时给自己登记的恢复环境启动项（一个“Windows Recovery Environment”
  加载项和一个“Windows Recovery”设备项，都指向 VHDX 文件）。虚拟机里删完镜像后这两项还在，指向已经不存在的文件。
  只删指向这个 VHDX 的项。已实现；单元测试用虚拟机里的 bcdedit 输出，删干净要看下一轮虚拟机。

## 2.0.0-alpha.264（12-30）

- `rs-session auto` 由登录任务启动时，关掉它自己的控制台窗口：虚拟机画面上它整天开着一个黑色窗口。
  从终端里运行（控制台还有别的进程）时照常输出。已实现；CI 编译和单元测试，窗口消失要看下一轮虚拟机画面。

## 12-30 测试机（没有新版本号；只改虚拟机测试和文档）

- 虚拟机安装盘改成 FAT32 的 NVMe 盘（make-iso.sh --disk），整轮从 2.5 小时以上降到约 50 分钟；卡住检测改成允许 0.5% 像素不同。
- 找到最小镜像“无法完成安装”的原因（应答文件带着光盘的只读属性），已修；最小镜像开机、自动登录、重启都正常。
- 测了完整成品（rs-vhd create --minimal --setup recommended --search，第一次登录自己装上 WinRust）：
  88 进程、36 个 svchost、1589 MB（原版第一次登录 138、74、2517 MB）。虚拟机数字，见 docs/vm-results.md。
- 测了游戏期间（rs-session --lean-shell --eco，替身游戏）：外壳内存 300→145 MB，结束后外壳回来。

## 2.0.0-alpha.263 (2026-12-29)

- `rs-env install --search`: SearchHost is handled our way, not WinRust's. WinRust (12-28) blocks SearchHost with an image-file debugger, which Windows ignores for packaged apps like SearchHost, and then ends it whenever it starts; in the 12-29 VM run SearchHost (112 MB) still ran next to WinRust's search (23 MB). rs-env now sets Windows' own Group Policy "Fully disable Search UI" (Search.admx, `DisableSearch`, Windows 11 22H2+, Microsoft's Policy CSP page) and WinRust's own "keep Windows Search" switch before the plugins install, so nothing ends SearchHost in a loop; the WSearch indexer is turned off too (rs-tune does that only at aggressive), its start mode kept for restore. Only when neither value is there; `rs-env restore` deletes both and puts WSearch back. Implemented, CI-checked; whether the policy also keeps the SearchHost process from starting is measured in the VM next (Microsoft's page names the UI only).
- what-changes.md: the policy and WSearch are listed (106 items).
- VM (12-29, run 52600070590, alpha.263 kit, after a real sign-in): SearchHost no longer runs; 89 processes (91 without rust-search, 96 with WinRust's own SearchHost block), shell processes' memory 312 MB (381 with WinRust's block). VM numbers, not a physical PC; that run had WSearch still on (fixed above).

## 2.0.0-alpha.262 (2026-12-29)

- WinRust upstream moved from c46def6e (12-08) to 86ff4590 (12-29), 2316 upstream changes. It brings their fixes for running without Explorer (Win key chords, AppBar space, opening programs), lower idle CPU in rust-explorer and topbar, and fullscreen games in Alt+Tab. Our code needed no change; tests and both clippy runs pass. Implemented, CI-checked; their effect on a real PC needs a physical-machine check.
- winrust-common now pulls in more crates (zip, serde_json, quick-xml, sha2); the kit job lists every program's size to compare with alpha.261.
- THIRD-PARTY.md: the WinRust MIT OR Apache-2.0 notice, in the repo and in the kit.

## 2.0.0-alpha.261 (2026-12-28)

- **虚拟机测试找到的真问题**：在全新的 Windows 11（微软企业评估版，虚拟机里自动装）上，工具包里每个程序都启动不了（0xC0000135，缺 DLL）：全新的 Windows 11 没有 Visual C++ 运行库（VCRUNTIME140.dll），CI 的运行器装了，所以以前的 CI 一直没发现。现在 C 运行库静态链接进程序（crt-static），WinRust 的 plugin-launcher 也一样；工具包检查里加了一条：任何程序都不能依赖 Visual C++ 运行库。
- 虚拟机测试（vm-test）第一次从头跑通：装 Windows 11、自动登录、三段（原版 → rs-env 装 → 重启 → 还原 → 重启）、把结果读出来，约 20 分钟。修了一路的问题：从光盘重装、开机设置页、蓝屏（不给嵌套虚拟化）、C 盘被 Windows 自动加密（结果改写到 EFI 分区，不关 BitLocker）、截屏后 QEMU 崩溃、TPM 模拟器。

## 2.0.0-alpha.260 (2026-12-27)

- `rs-vhd features --services`（路线图第 3 项第三步）：每个可选功能装了哪些服务。链条全是 Windows 自己的服务数据：功能的服务清单（.mum）里列的部署 → 组件库（COMPONENTS 注册表文件）里这些部署的组件和文件 → 服务的 ImagePath 或 ServiceDll 是不是其中一个文件。要管理员（加载注册表文件），只读。CI 在运行器（Windows Server）上检查至少能连上 3 个功能；Windows 11 镜像上的结果等虚拟机。

## 2.0.0-alpha.259 (2026-12-26)

- （CI 脚本，不改程序）`.github/ci/make-iso.sh`（路线图第 4 项）：从微软 ISO 做自己的安装 ISO：根目录放应答文件，可换精简后的 install.wim（超过 4 GB 拆成 .swm），UEFI 用 efisys_noprompt.bin 免按键启动。vm-test 在替身目录上检查；虚拟机安装改用它。另外 vm-test 最后一段：在装好的 Windows 里用 `rs-vhd create --minimal` 做最小镜像并开机进去量（路线图第 1 项）。两者都要等下载地址才能真跑。

- switchtest.cmd 加第 4 段 D：桌面保持原来大小，游戏的 4:3 由显卡拉伸（`rs-display prepare`，段末自动 `unprepare`，中途停下也会撤销）；报告里多一节 == D。一次录屏就能对比 4 种做法。`watch --picture` 没放进这个验收测试，因为开着桌面复制会不会改变游戏的呈现方式还没在实体机上确认。

## 2.0.0-alpha.258 (2026-12-26)

- `rs-vhd features` 加上包这一层（路线图第 3 项第二步）：每个功能在哪个服务包里、那个包挂在哪些包下面；第一行后面多一行“多少个包、多少个挂在别的包下”。同样只读，来源是服务清单里 `<package>` 下的 `<parent>`。功能和服务之间的依赖还没做（要读 WinSxS 里的组件清单）。

## 2.0.0-alpha.257 (2026-12-26)

- `rs-vhd features [<镜像目录>] [--feature 名字 | --all]`（路线图第 3 项第一步）：从 Windows 自己的服务清单（Windows\servicing\Packages\*.mum）读出可选功能之间的上下级：哪个功能挂在哪个下面、关掉一个会连带关掉哪些。只读，不要管理员。默认只列 rs-vhd --trim 会关的那几个。CI 在运行器（Windows Server，不是 Windows 11）上检查能读出上百个功能；Windows 11 镜像上的结果等虚拟机或你的镜像。包和包、服务和功能之间的依赖还没做。

## 2.0.0-alpha.256 (2026-12-26)

- 路线图第 9 项：游戏 4:3、桌面保持原生分辨率。`rs-display try 1280x960` 像游戏那样（ChangeDisplaySettingsEx、CDS_FULLSCREEN、不指定缩放、同刷新率）切过去一秒再回来，报告游戏拿到的缩放和信号变没变。`rs-display prepare 1280x960 [--keep-aspect]` 把“这个分辨率由显卡拉伸”存进 Windows 的显示数据库（SDC_SAVE_TO_DATABASE），再把桌面按原样存回去；`unprepare` 放回原来的缩放。依据：微软“Scaling the desktop image”页面，游戏不指定缩放时 Windows 用数据库里这组显示器的值。CI 只检查命令能跑、桌面复原（虚拟机的基本显卡会改信号）；显卡驱动是否照做需实体机检查（physical-tests.md 新增一节）。

## 2.0.0-alpha.255 (2026-12-26)

- `rs-env changes`（路线图第 7 项）：WinRust Game 能做的每一处改动，按四类列出：禁用（服务、计划任务、策略，东西还在）、卸载（镜像里的预装应用，商店能装回）、关闭（可选功能，文件留着）、彻底移除（按需功能，加回要重新下载），每项写由谁改、怎么恢复。docs/what-changes.md 是同一张表，测试和 CI 检查两者一致，也放进了工具包。只打印，不改任何东西。

## 2.0.0-alpha.254 (2026-12-26)

- `rs-display watch --picture`（路线图第 10 项）：Alt+Tab 量到主屏真正出现新画面，不只到程序到前台。用桌面复制（Desktop Duplication）只记每帧新画面的时间（LastPresentTime），不拿画面数据，不碰游戏；模式切换中断复制时每 20 ms 重开。每次 Alt+Tab 一行“picture back after N ms”，最后一行对照 METRICS 第 0 节的 ≤100 ms 写“met / not met”。默认不开：开着复制会不会改变全屏游戏的呈现方式，需实体机检查。CI 只检查它能记到画面（功能检查）。
- CI：服务数量改成紧挨着 Windows 自己的计数再读一次；rs-tune 还原检查只要求 rs-tune 自己关过的计划任务恢复，Windows 运行中自己开关的任务（12-26 是打印清理任务）只列出来。

## 2.0.0-alpha.253 (2026-12-26)

- rs-replay `--res 720|1080|1440|native`（路线图第 11 项）：回放按这个高度录，形状不变（4:3 拉伸的 1280x960 桌面录成 960x720），不放大；缩放交给编码前的颜色转换器在 GPU 上做，帧不经过内存。启动时打印“capture: 屏幕大小, recorded at 录制大小”。CI 检查录出来的文件就是这个大小、能保存（功能检查，不是性能）；GPU 缩放的实际开销需实体机检查。
- CI：两次运行同时推截图分支会撞车（12-25 那次失败的原因），改成自动重试。
- vm-test：Windows 11 无人值守安装和 rs-env 装/还原的整个流程写好（.github/vm、.github/ci/vm-install.sh），给了镜像下载地址才跑。

## 2.0.0-alpha.252

- `rs-vhd --trim`：再对了一遍微软《Deprecated features in the Windows client》（2026-12-14 更新），2025–2026 年列入的应用和可选功能都已在 --trim 里，只差行式打印机协议（LPD Print Service、LPR Port Monitor，2025 年 2 月再次提醒弃用）。现在加上，镜像里开着才关（Windows 11 默认就是关的，所以通常什么都不改）。《Features and functionality removed》（2026-08-25 更新）里还有 3D Builder（2024 年 7 月下架），只有旧镜像带着，也加进要删的预装应用。标注：已实现，CI 验证（单元测试）；镜像效果需实体机。

## 2.0.0-alpha.251

- `rs-session history` 的“since rs-env install”每一行带上 METRICS.md 的目标和达到没有：进程 ≤ 装前 60%，线程、运行中的服务、已提交内存、已用内存 ≤ 70%，计划任务只要变少。装前装后各测一次，只是初步看，不是结论。标注：已实现，CI 验证；数字要实体机（重启后）。

## 2.0.0-alpha.250

- 接着 249：PLA（性能日志和警报）的任务跟着 pla 服务，微软 IoT 文档把 pla 标成“不要禁用”，所以是 kept；Application Experience 里的 PcaPatchDbTask 跟着程序兼容性助手 PcaSvc（rs-tune 推荐档改成手动）。服务归属现在也认 rs-tune 自己的服务档和 IoT 文档的“不要禁用”列。只读。标注：已实现，CI 验证。

## 2.0.0-alpha.249

- `rs-tune tasks`：文件夹以某个服务的功能命名的计划任务（Work Folders、Printing、Ras、UPnP、Windows Media Sharing、PushToInstall），归到那个服务名下：服务在 rs-vhd 的组里（来源是微软 IoT 文档的“OK to disable”）就写“follows Spooler (rs-vhd group printing)”，服务是故意留着的就写 kept 和理由。这些任务靠那个服务干活，跟着服务的决定走，不再算没人看过。只读，不改任何任务。另外又对了一遍微软 IoT《Guidance on configuring system services》整张“OK to disable”表，每个服务都已在组、rs-tune 档或“故意留着”里有归属。标注：已实现，CI 验证。

## 2.0.0-alpha.248

- 输出接到中途不再读的地方（`| more` 提前关掉、`| Select-Object -First 5`）时，程序安静地以 0 结束，不再打印一段 panic、看起来像崩溃。CI 输出里 `rs-display status | Select-Object -First 1` 就出现过这段。只认这一种 panic，别的照旧报。标注：已实现，CI 验证。

## 2.0.0-alpha.247

- 代码简化：`rs-session` 里 history 和 bundle 调用其他 WinRust 程序的四处重复写法合成一个小函数，行为不变。CI 汇总里“驱动数”那行一直是空的（变量被后面的步骤覆盖），已修；CI 装卸任务写出装上前后的外壳进程名单，并说明 CI 不能注销再登录，所以“装上以后”那一行还有 Explorer 的任务栏、开始菜单和搜索，进程数不代表重启后的电脑。标注：简化和 CI 修正，CI 验证。

## 2.0.0-alpha.246

- 修正：刷新率读成 0 或 1 Hz 时（微软文档里 DEVMODE 的 dmDisplayFrequency 用 0 和 1 表示“硬件默认”；CI 虚拟机报 1 Hz）不再说“这块屏只跑 1 Hz，去设置里改成 64 Hz”；局中切模式时一瞬间读到 0 Hz 也不再算成“主屏刷新率掉了”。之前 CI 的 history 因此多出一条假的“要看的”。标注：已实现，CI 验证（单元测试）。

## 2.0.0-alpha.245

- 新文档 bundle.md：zip 里每个文件是什么、从哪来、拿来决定什么，有没有隐私内容（没有文档、密码、浏览记录；有程序名、命令行和带用户名的路径）。放进下载套件，START-HERE 指向它。标注：文档，CI 验证套件里有这个文件。

## 2.0.0-alpha.244

- `rs-session bundle` 的 zip 里加 inventory.json：这台 Windows 由什么组成（包、功能、预装应用、服务、驱动和它们之间的依赖；就是 `rs-vhd inventory` 的输出，只读）。最小系统那条路以后可以从你的电脑出发，而不只是 CI 的镜像。要在管理员终端里运行，多花约一分钟；不是管理员时不放这个文件。标注：已实现，CI 验证。

## 2.0.0-alpha.243

- `rs-session history` 加一行：没有来源、会自己启动、最近 7 天在这台电脑上跑过的计划任务（最多列 8 个），“要看的”一行也算上它们。下一步给哪些任务找来源，就从这里挑。只读。标注：已实现，CI 验证（单元测试）。

## 2.0.0-alpha.242

- `rs-tune tasks` 每行多一列：这个任务上次是什么时候跑的（today / N d ago / never，任务计划程序自己记的 LastRunTime），第二行加上“会自己启动的没归类任务里，最近 7 天跑过几个”。在你电脑上 bundle 的 tasks.txt 就能看出哪些真的在跑，先看那些。只读。标注：已实现，CI 验证；关不关、省多少需实体机和来源。

## 2.0.0-alpha.241

- 回放保存没回应时，除了写出 worker 卡在哪，再写出录制循环本身卡在哪一步（等画面、交给编码器、加声音、开新片段……）和上一次转完一圈是几秒前。alpha.239 的 CI 回放任务又卡了一次，这次 worker 一直在“等片段”151 秒，说明保存请求根本没到 worker，卡在录制循环里；234 的标记看不到那一段。代价：多一个每 5 秒写一次小文件的线程。标注：只加诊断，CI 验证；不改录制做法。

## 2.0.0-alpha.240

- `rs-session history` 最后的“to look at”行：最近一局记下游戏有兼容性设置时，提一句“游戏有兼容性设置（rs-display game 会列出来）”。这些框可能改变游戏怎么进全屏，跟 Alt+Tab 和副屏闪有关，所以放进要看的那一行。标注：已实现，CI 验证（单元测试）；影响需实体机。

## 2.0.0-alpha.239

- 每局选项行加 `compat-settings none|set`：游戏有没有“属性 > 兼容性”里的设置（alpha.237 读的同一处）。`rs-session history` 按选项比较帧时间和 Alt+Tab 时就能分开有没有勾这些框的局。只读。标注：已实现，CI 验证；有没有差别要实体机攒够局数才知道。

## 2.0.0-alpha.238

- `rs-session bundle` 的 zip 里加 game-settings.txt：Valorant 自己的显示设置和桌面对不对得上，以及 alpha.237 的兼容性设置。没有 Valorant 设置文件时不放这个文件。标注：已实现，CI 验证。

## 2.0.0-alpha.237

- `rs-display game` 在游戏设置文件的检查后面，再写出 Windows 给 Valorant 记的“兼容性”设置（右键属性 > 兼容性里勾的框，存在 AppCompatFlags\Layers，当前用户和整机两处），原样照抄，不解读、不改。勾了会改变游戏怎么进全屏的框（比如“禁用全屏优化”）就不会被漏掉。不算设置不符，退出码不变。标注：已实现（只读），CI 验证；那些框对 Alt+Tab 和帧时间的影响需实体机检查。

## 2.0.0-alpha.236

- 修正：微软 VDI 表里 rs-tune 看过、故意留着的 19 个任务（理由在 `NOT_TAKEN_TASKS`，例如 DiskFootprint\Diagnostics、Location\WindowsActionDialog）在 `rs-tune tasks` 里被算成 untested，现在显示 kept 和理由。名字可能撞车的两个（Diagnostics、Scheduled）还要在 VDI 表指的文件夹里才算。只读，不改任何任务。标注：已实现，CI 验证。

## 2.0.0-alpha.235

- `rs-tune tasks` 把没归类的计划任务再分两类：会自己按时间、开机、登录、空闲启动的，和只在某个事件发生或有程序请求时才跑的。前一类才可能在没人用的时候占资源，先看它们；`rs-tune tasks --untested --own` 只列这一类。只读，不改任何任务。标注：已实现，CI 验证；哪些值得关、关了省多少，需实体机检查。

## 2.0.0-alpha.234

- 回放保存卡住时说清卡在哪一步：打开第几个片段、读第几个片段、建输出文件还是收尾。12-25 CI 上 alpha.233 的回放任务连着两次保存 120 秒没回应（这一版没改回放代码，229–232 都过了），卡的位置都在等最新片段之前，这次补上标记好定位。标注：只加诊断，CI 验证；不改保存的做法。

## 2.0.0-alpha.233

- `rs-session bundle` 做完 zip 后写明里面有什么：程序、服务、计划任务的名字，登录启动程序和它们的命令行，显示设置和测出来的数字；没有文档、密码或浏览记录。发之前心里有数。START-HERE 开头加“最省事的用法”三条命令，并说明还没发布时从 Actions 的 winrust-game-kit 下载。标注：已实现，CI 验证。

## 2.0.0-alpha.232

- `rs-display status` 也写出“窗口化游戏优化”和游戏模式两个开关（和每局选项行里记的一样，只读），一次 status 就能看全和游戏画面呈现有关的设置。标注：已实现，CI 验证。

## 2.0.0-alpha.231

- `rs-session bundle` 的 zip 里再放 `rs-display status`（每块屏的分辨率、刷新率、HDR、MPO）和 `rs-tune check`（反作弊前提）的输出，查 4:3 拉伸和副屏问题时不用另外跑命令。只读。CI 检查 zip 里有 displays.txt。标注：已实现，CI 验证。

## 2.0.0-alpha.230

- `rs-replay tidy --keep 20g`：回放文件夹超过这个大小时，从最旧的回放和截图开始列出要删的；加 `--yes` 才真删，只动 WinRust 自己的 replay-*.mp4 和 shot-*.png，别的文件不碰。每段回放几百 MB，攒多了很占盘。CI 验证先列不删、加 --yes 才删、其他文件留着。标注：已实现，CI 验证。

## 2.0.0-alpha.229

- 回放和截图的文件名带上保存时前台程序的名字，比如 replay-20261225-203000-VALORANT.mp4（去掉 -Win64-Shipping；桌面和 WinRust 自己的程序不加）。名字从进程列表按窗口的进程号查，不打开游戏进程。标注：已实现，单元测试 + CI（虚拟机上没有游戏，文件名照旧）。

## 2.0.0-alpha.228

- `rs-replay run` 开始时查空间：回放文件夹所在的盘和录制缓冲所在的盘，剩下的空间存不下 3 段回放（按设定的码率和长度算），就提示还能存几段、每段多大，让你清空间或用 `--dir` 换盘。以前空间不够要到保存失败才知道。标注：已实现，单元测试。

## 2.0.0-alpha.227

- `rs-display game` 在游戏设置文件里有帧数上限（Unreal 的 FrameRateLimit，0 是不限）时写出来：上限低于屏幕刷新率时帧数上不去，不是系统慢。只读。标注：已实现，单元测试。

## 2.0.0-alpha.226

- `rs-session history` 最后一行“to look at”也算上游戏里的两件事：游戏把主屏切到了更低的刷新率、副屏在某局里黑过。都没有才写 nothing。标注：已实现，CI 验证。

## 2.0.0-alpha.225

- `rs-session history` 汇总多局的主屏刷新率：有几局被游戏切到了更低的刷新率，最新一次是多少。标注：已实现，单元测试；要你的电脑。

## 2.0.0-alpha.224

- `rs-display watch`（每局自动跑的那个）结束时多一行主屏刷新率：游戏有没有把主屏切到更低的刷新率（比如独占全屏设成 60 Hz，在 240 Hz 屏上就只有 60 Hz，每切一次还要黑一下）。会写进每局报告。只读。标注：已实现，单元测试；要你的电脑。

## 2.0.0-alpha.223

- `rs-tune tasks` 第三批“留着”：网络（网页缓存、Wi-Fi、移动宽带、联网状态）、存储（存储空间、分层存储）、任务管理器、数据保护、BitLocker 用的 TPM 测量、设备设置。rs-tune 从不关这些。标注：已实现，CI 验证。

## 2.0.0-alpha.222

- `rs-tune tasks --untested` 只列还没归类的计划任务，`--apps` 只列软件自己放的；不带参数照旧全列。CI 检查过滤只留下该留的。标注：已实现，CI 验证。

## 2.0.0-alpha.221

- `rs-session history` 也查刷新率：哪块屏没跑在它能到的最高刷新率，就列出来，并算进最后一行“to look at”。只读。标注：已实现，CI 验证（虚拟机上应为没有）。

## 2.0.0-alpha.220

- `rs-display status` 查每块屏的刷新率：同一分辨率下屏幕能到更高刷新率、现在却跑得更低（比如 240 Hz 的屏只跑 60 Hz），就多写一行，告诉你在 设置 > 系统 > 屏幕 > 高级显示 里选哪个。只读，不改。这是游戏“感觉慢”的常见原因。标注：已实现，单元测试；你的屏要你的电脑。

## 2.0.0-alpha.219

- 每次空闲测量也数开着的计划任务（包括隐藏的），`rs-session history` 的“装前和现在”多一行计划任务数，关掉的任务和服务一样能在数字里看到。计划任务的读取挪到共用的模块里，rs-tune 和 rs-bench 用同一份。CI 检查装完以后有这一行。标注：已实现，CI 验证；数字要你的电脑。

## 2.0.0-alpha.218

- `rs-session bundle` 的 zip 里再放 `rs-tune tasks`（所有开着的计划任务和分类）和 `rs-tune startup`（登录时启动的程序）的输出。你发这一个 zip，我就能照你电脑上实际在跑的东西挑下一步精简。只读。CI 检查 zip 里有 tasks.txt。标注：已实现，CI 验证。

## 2.0.0-alpha.217

- `rs-tune tasks` 第二批：照 CI 虚拟机上实际列出的任务，把 DirectX（显卡缓存和游戏着色器库）、输入法和输入设置、Windows 激活、商店应用许可、恢复环境、防火墙、安全、时区、语言等标成“留着”（rs-tune 从不关）；不在 \Microsoft\ 下面的任务是装的软件自己放的（各家更新程序、启动器），单独归为“不是 Windows”，由那个软件自己的设置或卸载决定。剩下的 untested 才是以后有依据再考虑的。标注：已实现，单元测试 + CI。

## 2.0.0-alpha.216

- `rs-tune tasks` 把更多 Windows 必需的任务标成“留着”（BitLocker、证书、磁盘检查、系统组件更新、更新修复、新设备驱动、注册表备份、显示器颜色配置、蓝牙），untested 只剩真正值得看的。这些任务 rs-tune 从来不关。CI 日志列出虚拟机上剩下的 untested。标注：已实现，CI 验证。

## 2.0.0-alpha.215

- `rs-tune tasks`：列出这台电脑上所有开着的计划任务（包括隐藏的）、它们靠什么触发（开机、登录、空闲、定时、事件……），以及 rs-tune 怎么处理：哪一档会关、为什么故意留（更新、TPM、整理磁盘等）、还是 untested。只读。15 个有微软来源的任务之后，下一步精简从你电脑上 untested 的那些里挑，有依据才加。CI 检查列表和分类。标注：已实现，CI 验证；你电脑上的列表要你跑。

## 2.0.0-alpha.214

- 选项行再记 Windows 11 的“窗口化游戏优化”开关（设置 > 系统 > 屏幕 > 显示卡；让窗口化和窗口化全屏的 DirectX 10/11 游戏改用翻转模型呈现），只读不改；Valorant 用窗口化全屏时它影响延迟，history 按选项比的时候也比它。标注：已实现，单元测试 + CI；结论要你的电脑。

## 2.0.0-alpha.213

- 每局的选项行多记 Windows 自己的“游戏模式”开关（设置 > 游戏 > 游戏模式；从没动过记 default），只读不改；`rs-session history` 按选项比帧时间时也会比它，开和关各 3 局就有结论。标注：已实现，CI 验证；结论要你的电脑。

## 2.0.0-alpha.212

- `rs-session history` 第一行写记了几局、最新和最早一局是什么时候，并提醒每个选项两边各 3 局才下结论，一眼看出数据够不够。README 补上 `rs-session bundle`。标注：已实现，单元测试 + CI。

## 2.0.0-alpha.211

- `--display <游戏>=game:1280x960`：按游戏自己的设置文件取分辨率，设置文件里没有（Valorant 窗口化全屏时就是这样）就用后面给的 1280x960。以前窗口化全屏时 `=game` 什么都不做，桌面不拉伸，画面也就不是 4:3 拉伸。START-HERE 和 README 里的推荐命令改成这个写法。CI 在窗口化全屏的设置文件上验证桌面被拉伸到给定大小、结束后还原。标注：已实现，CI 验证；画面和副屏要你的电脑和录屏。

## 2.0.0-alpha.210

- session-history.txt 留最近 60 局（原来 20 局）：history 每个选项要两边各 3 局才下结论，自动记录时游戏、选项一多，20 局很快就不够了。每局一段文字，60 局也只有几百 KB。“哪些程序在后台常忙”仍只看最新 20 局，几周前卸掉的程序不会还留在 --eco-list 里。标注：已实现，单元测试。

## 2.0.0-alpha.209

- `rs-session bundle [文件.zip]`：把 `rs-session history` 的输出和它读的那些文件（每局报告、空闲快照和趋势、装前测量、被要过的服务、DPC、开机时间）打成一个 zip，默认 rs-session-data.zip。平时攒的数据一个文件发我就行。只收 WinRust 自己写的这几个文件，别的不碰。CI 检查 zip 里有这些文件。标注：已实现，CI 验证。

## 2.0.0-alpha.208

- `rs-display game` 也查显示模式有没有确认：Unreal 的设置文件把上次确认过的模式（LastConfirmedFullscreenMode）单独存着，改了没确认会退回去；和 FullscreenMode 对不上就提示在游戏菜单里确认一次。和 alpha.167 的分辨率确认一样，只读。
- physical-tests.md 加一节“不专门测也行”：`rs-session history` 每一行是什么、怎么看。标注：已实现，单元测试；你的设置文件要你的电脑。

## 2.0.0-alpha.207

- `rs-session history` 里“多局都在后台忙的程序”每一行后面写明它是什么（和空闲排名同一套分类）：Windows 本身要留的（比如 audiodg 音频）、厂商程序（比如 NVIDIA app 的即时回放，和 rs-replay 是两套录制）、WinRust 已有办法处理的。没分类的不写。标注：已实现，单元测试；哪些程序在忙要你的电脑。

## 2.0.0-alpha.206

- 每次空闲快照（大约每 20 小时一次，没人用电脑时）往 idle-history.txt 记一行进程、线程、运行中的服务、提交内存和内存占用，最多留 60 行。`rs-session history` 列出最早和最新的对比和间隔天数：后来装的软件让后台变多，不用测也看得出来。CI 检查这一行和趋势输出。标注：已实现，CI 验证；数字要你的电脑。

## 2.0.0-alpha.205

- `rs-bench diff` 比两次空闲测量（原版 Windows 对 WinRust，或改动前后）时，多列出内存变化最大的 8 个程序（从两边各自最大的 15 个里算，同名加在一起；一边不在前 15 就写明）。这样能直接看到省下的内存来自哪个程序，比如 explorer 换成 topbar。CI 检查同一份结果比自己时这一段写“none”。标注：已实现，单元测试 + CI；数字要你的电脑。

## 2.0.0-alpha.204

- 空闲排名（rs-bench rank、history 的 M5 那一行）认得游戏电脑上常见的显卡和声卡厂商程序：NVIDIA app / GeForce Experience、NVIDIA 叠加层、AMD Software 和它的录制助手、Realtek 声卡助手，归为“不是 Windows”，不再算替换候选；NVIDIA 和 AMD 的那几行写明它们的即时回放和 rs-replay 是两套录制，要不要关由你定。另外认得 Game Bar 的 GameBarFTServer 和 Windows 设置（SystemSettings，WinRust 用 rust-settings）。
- 让商店应用不在后台运行的策略：微软的隐私连接文档（MDM 版）写了 Privacy/LetAppsRunInBackground 设成 2，但组策略对应的注册表位置在我能读到的微软原文里没有找到，所以还是没加。标注：已实现（分类），单元测试；排名要你的电脑。

## 2.0.0-alpha.203

- `rs-session history` 最后一行写“to look at:”：有几条反作弊问题、几个被关掉但有程序要用的服务；都没有就写 nothing。长列表不用从头看到尾。CI 检查这一行存在。标注：已实现，CI 验证。

## 2.0.0-alpha.202

- DPC/ISR 结果（`rs-bench dpc`、`rs-session history` 的空闲快照那一行）在“最长一次”的驱动后面写明它是什么、该往哪里查：显卡、网卡、存储、USB、声卡、ACPI、驱动框架和内核本身，共 16 个常见驱动。只是说明，WinRust 不删也不改任何驱动。标注：已实现，单元测试；哪个驱动最慢要你的电脑。

## 2.0.0-alpha.201

- `rs-session history` 多一行反作弊前提的现状（读 `rs-tune check`：内存完整性、安全启动、TPM 和 Vanguard 服务），有 PROBLEM 也一起列出；平时看一眼就知道精简没有碰到 Valorant 需要的东西。只读，什么都不改。CI 检查这一行存在。标注：已实现，CI 验证；你电脑上的状态要你自己看。

## 2.0.0-alpha.200

- 每次空闲测量（rs-bench idle）都记下 WinRust 自己常驻的工具（rs-session、rs-replay）占几个进程、多少内存；`rs-session history` 的“装前和现在”里单独列一行，省下来的数是扣掉它们之后的净值，WinRust 本身的开销看得见。CI 检查这一行存在。标注：已实现，单元测试 + CI；数字要你的电脑。

## 2.0.0-alpha.199

- CI 端到端检查“装前和现在”：虚拟机上 `rs-env install` 之后再测一次空闲，跑 `rs-session history`，必须出现进程、线程和服务变化那几行（数字是虚拟机的，只证明链路通，不是性能结果）。标注：CI 验证。

## 2.0.0-alpha.198

- 替换 Xbox Game Bar 的录制和截图：`rs-tune` 推荐档（也就是 `rs-env install`）多设一个微软自己的组策略 `AllowGameDVR=0`（GameDVR.admx，微软 Policy CSP 文档有写），关掉 Game Bar 的后台录制、Win+Alt+R 和 Win+Alt+PrtSc；录制和截图由 rs-replay 做。Game Bar 的其他小部件、游戏模式、反作弊都不受影响；还原时删掉这个值。来源写进 docs/trim2.md。标注：配置（有文档依据），CI 验证应用和还原；省多少要你的电脑。

## 2.0.0-alpha.197

- `rs-bench asked` 和 `rs-vhd asked` 每一行都写出两种加回办法：这个 Windows 上是 rs-tune 关的，用 `rs-tune restore <服务>`；第二系统的，在原来的 Windows 里用 `rs-vhd group vhd on <服务> --yes`。标注：已实现，单元测试 + CI。

## 2.0.0-alpha.196

- 按需加回在现在这个 Windows 上也能做了：`rs-tune restore <服务> ...` 只恢复这几个服务，日志里其余的改动照旧保留，`rs-tune restore` 不带参数仍然全部恢复。`rs-session history` 列出“被要过的已关服务”时，同时给出这个命令（第二系统仍用 `rs-vhd group vhd on`）。CI 在虚拟机上单独恢复一个服务，检查只有它回去、其余不变。标注：已实现，CI 验证。

## 2.0.0-alpha.195

- `rs-session history` 的“装前和现在”对比里多两行：哪些服务装完以后不跑了、哪些服务是装完以后才跑的（按名字，最多列 12 个），这样省下来的数能对到具体是哪一组服务，新出来的也能看到（比如后来装的软件）。ROADMAP 补到 alpha.195。标注：已实现，单元测试；数字要你的电脑。

## 2.0.0-alpha.194

- 修 `rs-display game` 的一个漏判：窗口化全屏时，桌面不是 4:3（比如原生 2560x1440）也被判成 ok，其实那样根本没有拉伸。现在只有桌面是 4:3 才算 ok，否则提示先拉伸桌面。README 补上 `rs-vhd asked`。标注：已实现，单元测试。

## 2.0.0-alpha.193

- `rs-session auto` 按名字认出 Valorant（VALORANT-Win64-Shipping.exe）：窗口化全屏时 Windows 不把它报成“全屏游戏”，以前不加 `--display` 就记不到这一局；现在每局都有数据。标注：已实现，编译和单元测试；实机待用。

## 2.0.0-alpha.192

- 第二系统第一次登录时的自动安装不做“装前”测量：镜像在第一次开机前已经离线精简过，测出来不是原版 Windows，拿来比会误导。START-HERE 和 ROADMAP 同步。

## 2.0.0-alpha.191

- 装了以后到底省了多少，不用专门测也能看：`rs-env install --yes` 改任何东西之前先测 30 秒系统空闲状态（rs-bench idle，`--baseline-secs 0` 可跳过），存成 idle-before-install.json；之后每 20 小时的空闲快照出来，`rs-session history` 就列出装之前和现在的进程数、线程数、运行中的服务、提交内存、内存占用和变化百分比。标注：已实现，CI 验证测量和计算；数字要你的电脑。两次各测一次，只是参考，不是严格的 A/B。

## 2.0.0-alpha.190

- 切屏数据不只来自拉伸的局：每局都在后台记 Alt+Tab 和副屏（rs-display watch，只收显示变化的通知），`rs-session history` 把拉伸的局和不拉伸的局分开写：切回多少毫秒、几局换了显示模式、副屏黑没黑。这样拉伸是不是让 Alt+Tab 变快、副屏不再闪，能直接比。标注：已实现，单元测试和 CI；结论要实机和你的录屏。

## 2.0.0-alpha.189

- 结论来得更快：`rs-session history` 除了按整套选项比，还一次只看一个选项（回放、显示模式、eco 等），其他选项混在一起不管，两边各至少 3 局就比。每边的局数多得快，差别能更早看出来；行里写明“其他选项混在一起”，以及碰巧的机会。标注：已实现，单元测试验证；结论要实机数据。

## 2.0.0-alpha.188

- 最小起步到底少了多少，做镜像时就写出来：`rs-vhd create --groups/--minimal` 在关组前后各数一次镜像里的服务（自动启动、按需、关闭），打印出来并写进 build.txt，`rs-vhd verify` 也能看到。CI 镜像上同样的计数是自动 70 → 66（那是 CI 脚本数的；CI 的小镜像里没有 Windows，这段代码在 CI 上只编译、没跑过）。标注：已实现；你的 Windows 11 镜像上的数字要实机做镜像时才有。

## 2.0.0-alpha.187

- 精简后开机快没快，也从正常使用里看：空闲快照顺带读 Windows 自己记的开机时间（Diagnostics-Performance 日志，只读），`rs-session history` 列出最近一次和之前几次的开机毫秒数、最拖慢开机的程序或驱动。标注：已实现，CI 验证；数字要实机。

## 2.0.0-alpha.186

- `rs-vhd verify` 的服务组那一行也列出后来加回的服务（重建时 `--like` 会保留它们）。标注：已实现，单元测试。

## 2.0.0-alpha.185

- 按需加回的闭环：加回服务的命令要在原来的 Windows 里运行，现在名单也能在这里看。`rs-vhd asked vhd`（或镜像文件夹）只读挂上第二系统，读它自己的系统日志，列出被关掉、但有程序要用的服务，后面跟着在这里就能运行的加回命令。标注：已实现，CI 用导出的日志副本验证；读你的第二系统要实机。

## 2.0.0-alpha.184

- 独占全屏和窗口化全屏哪个更好，让数据说话：每局的选项行记下游戏自己的显示模式（读 Valorant 设置，`game-mode exclusive / windowed-fullscreen`），报告里加“DWM 这局用了多少 CPU”（显示合成，窗口化时可能更忙）。`rs-session history` 会按这个模式分开比 1% Low，并列出每种模式下 DWM 的典型开销。不改游戏、不碰游戏进程。标注：已实现，CI 验证；结论要实机数据。

## 2.0.0-alpha.183

- DPC/ISR 的来源也从正常使用里攒：每 20 小时没人用电脑时做空闲快照，顺带跑最多 30 秒 `rs-bench dpc`（内核自己的跟踪，登录任务本来就有管理员权限），写进 dpc-auto.json；`rs-session history` 打印最长的 DPC/ISR、超没超微软的上限、是哪个驱动。标注：已实现，CI 验证；数字要实机。

## 2.0.0-alpha.182

- 按需加回的结果能留下来：在第二系统里用 `rs-vhd group vhd on <服务> --yes` 加回的服务，会记进镜像里的 build.txt（`back <服务>`）。以后用 `--like build.txt` 重建，会自动加上 `--keep`，这些服务保持开着，不会被所在的组再关掉。`--keep a,b` 也能直接写，要和 `--groups`/`--minimal` 一起用。标注：已实现，CI 验证记录、计划和检查；重建要实机。

## 2.0.0-alpha.181

- CI 运行器的准备程序名字后面带一串数字（provjobd.exe1442077152），以前被当成候选；现在认得出。CI 上剩下的 Windows 替换候选应为 0。

## 2.0.0-alpha.180

- 按需加回的名单分清“谁要的”：有启动触发器的服务（插设备、网络变化、策略事件时 Windows 自己去启动它，微软文档的 QueryServiceConfig2 / SERVICE_CONFIG_TRIGGER_INFO），被关掉后 Windows 自己也会去要它；`rs-bench asked` 现在在这种服务后面注明“可能是 Windows 自己要的，不一定是你用的程序”，免得为了日志里的记录把不需要的服务加回来。标注：已实现，单元测试和 CI 验证；你那边的名单要实机。

## 2.0.0-alpha.179

- M5 分类补齐：Windows 11 24H2 的快速设置面板宿主 ShellHost.exe 归到“外壳”（WinRust 外壳不启动它；微软 KB5072911 把它和开始菜单宿主并列）；CI 空闲名单里的 WMIADAP.exe（性能计数器变化后短暂运行就退出）和 rs-bench 自己不再算候选。这样 CI 上“剩下的候选”是空的：在 CI 镜像能看到的东西里，没有还该用 Rust 替换、又没处理的 Windows 进程。标注：已实现，单元测试；你的空闲名单要实机。

## 2.0.0-alpha.178

- 修 `rs-bench asked` 的一个错：日志里只剩显示名、这台 Windows 上已经没有这个服务时，以前照样给出带空格的加回命令（不能用），现在写明“这里已经没有这个服务”。CI 第二次读日志时发现的。标注：已实现，单元测试验证。

## 2.0.0-alpha.177

- 每局开头对照的游戏设置（分辨率、全屏方式、黑边）也写进报告，`rs-session history` 汇总有几局对不上。标注：已实现，单元测试验证。

## 2.0.0-alpha.176

- “需要什么再加”多一种来源：程序要用的 COM 组件，它的服务被关掉时，系统日志里 DCOM 会记 10005（错误 1058，服务已禁用）。`rs-bench asked`（以及每 20 小时的空闲快照、history）现在也读这一种，写出是哪个服务、哪个 COM 类要它，和加回命令。以前只读服务控制管理器的 7000/7001，一个程序直接要 COM 服务时会漏掉。CI 上把 BITS 临时禁用、请求它的 COM 类：运行器上 Windows 直接返回“服务已禁用”而不记 10005，所以 CI 只证明能读日志，10005 的解析靠单元测试。标注：已实现；DCOM 这条路要实机。

## 2.0.0-alpha.175

- 最小系统的依赖分析在 CI 镜像上跑一遍：把 VM 自己的注册表复制一份，关掉全部 19 组服务后，数每种启动方式的服务（这台 VM：自动启动 70 → 66，禁用 26 → 72），再查有没有自动启动的服务依赖被关掉的服务（会每次开机都启动失败）：没有。这一项现在是 CI 的固定检查，以后加组时出问题会直接报错。标注：已实现；你的 Windows 11 上的数字要实机。

## 2.0.0-alpha.174

- 没在录的时候 `rs-replay shot` 也能用：自己截一帧主屏、存 PNG、马上退出，代替截图工具的全屏截图，不常驻。标注：已实现，CI 验证 PNG 和没有残留进程；实机待测。

## 2.0.0-alpha.173

- Rust 替换：截图不再需要 Xbox Game Bar。`rs-replay` 录着的时候，`rs-replay shot` 或 Ctrl+Alt+F11（`--shot-hotkey` 可改）直接从已经采集到的那一帧存 PNG（Windows 自带的 WIC 编码器，在单独的线程里写，不打断录制），不多开进程。为什么挑这个：CI 镜像空闲时排前面的是外壳（WinRust 外壳已替换）、安全、显示合成和输入法，都不该换；游戏时会被叫起来的就是 Game Bar（Win+G、Win+Alt+PrtScn）。标注：已实现，CI 验证 PNG 文件头、尺寸和录制进程内存；排名和省多少要实机。

## 2.0.0-alpha.172

- 修正 `--display game` 的一个漏洞：游戏是窗口化全屏时，设置文件里的分辨率不起作用（常常是显示器原生分辨率），以前会照着它设桌面，等于没拉伸。现在这种情况不动桌面，写明要直接给尺寸（`--display VALORANT-Win64-Shipping.exe=1280x960`）。START-HERE 同步。标注：已实现，单元测试验证。

## 2.0.0-alpha.171

- 对比结论更老实：两组 1% Low 范围不重叠，也可能只是碰巧（各 2 局时碰巧的机会是 1/3，各 3 局 1/10，各 4 局 1/35）。现在直接写出碰巧的机会，小于 1/20 才说“真差别”，否则写“各多玩几局”。alpha.161 那版各 2 局就下结论，是错的。标注：已实现，单元测试验证。

## 2.0.0-alpha.170

- history 的对比行只写不同的那几项，例如“replay 30s against replay off: average -0.9%, 1% low …”，一眼看出比的是什么。标注：已实现，单元测试验证。

## 2.0.0-alpha.169

- 自己更省：`rs-session` 自己用效率模式运行（EcoQoS，微软文档里的 SetProcessInformation / ProcessPowerThrottling），每 2 秒的检查和事件读取跑得慢、在 13900K 上会去能效核，离游戏远一点；优先级不降，所以它启动的回放录制不受影响。帧事件如果因此丢了，报告里会写“trace lost N events”。窗口化全屏的说明同步到 START-HERE。标注：已实现，CI 验证效率模式打开且没有丢事件；对游戏的影响要实机。

## 2.0.0-alpha.168

- 修正 `rs-display game` 对“窗口化全屏”的判断：窗口化全屏总是用桌面的分辨率，桌面已经是 1280x960 拉伸时，它也是拉伸、没有黑边，而且 Alt+Tab 根本不换模式（比独占全屏更不会让副屏闪）。以前把它判成“要改成全屏”，是错的；现在独占全屏和窗口化全屏都算 ok，只有“窗口化”才提示改。哪种在你机器上帧时间更好，history 会按局记下（选项行里有显示设置）。标注：已实现，单元测试验证；效果要实机。

## 2.0.0-alpha.167

- `rs-display game` 再查一项：Unreal 把玩家最后确认过的分辨率（LastUserConfirmedResolutionSizeX/Y）单独存，和当前分辨率不一样时，游戏可能退回去，提示在游戏菜单里确认一次。标注：已实现，单元测试验证；效果要实机。

## 2.0.0-alpha.166

- 第二系统也能一次带上自动测量的选项：`rs-vhd create ... --setup recommended --session "--display VALORANT-Win64-Shipping.exe=game --replay 2m"`。选项先检查（写错就不建镜像），写进镜像的 \WinRustGame\session.txt，第一次登录时 `rs-env firstlogon` 照样传给 install。修正 START-HERE 和 alpha.162 说明里 `--session` 多写的 `auto`（rs-env 自己会加）。标注：已实现，CI 验证文件和检查；第一次登录要实机。

## 2.0.0-alpha.165

- `rs-session history` 加一行 Alt+Tab 汇总：拉伸的局里，切回程序一般多少毫秒，有几局的 Alt+Tab 换了显示模式（换模式就是副屏黑、卡顿的原因，提示用 `rs-display game` 查游戏设置）。START-HERE 加上“不用专门测”的用法、`--minimal` 和 `--display game`。标注：已实现，CI 验证计算；数字要实机。

## 2.0.0-alpha.164

- “需要什么再加”也从正常使用里自动来：`rs-session auto` 每 20 小时做空闲快照时，同时运行 `rs-bench asked`（只读系统日志），写进 asked.txt；`rs-session history` 列出被关掉、但有程序想启动的服务和加回命令。标注：已实现，CI 验证能写能读；名单要实机。

## 2.0.0-alpha.163

- 调度：每局的选项行记下“硬件加速 GPU 计划”开没开（`gpu-scheduling on/off/unsupported`），`rs-display status` 也逐块显卡列出。读法是微软文档里的图形内核接口 D3DKMTQueryAdapterInfo（WDDM 2.7 能力位 HwSchSupported / HwSchEnabled），不读也不写注册表；开关仍在“设置 > 显示 > 图形”里由你决定。这样 `rs-session history` 会把开和不开的局分开比，能看出它对你的 1% Low 有没有用。标注：已实现，CI 验证能读；效果要实机数据。

## 2.0.0-alpha.162

- `--display game`：拉伸桌面的尺寸直接取 Valorant 设置文件里的分辨率（游戏启动时读），桌面和游戏一定一样大，Alt+Tab 不用换模式。`rs-env install --session "--display VALORANT-Win64-Shipping.exe=game"` 也能用。读不到就不动桌面并写明。标注：已实现，CI 验证解析；效果要实机。

## 2.0.0-alpha.161

- `rs-session history` 直接下结论：同一个游戏里，每种选项组合（各至少 2 局）和局数最多的那种比，写出平均 FPS、1% Low 的变化百分比；两组的 1% Low 范围不重叠才写“outside the spread: a real difference”，重叠就写“还看不出差别”。避免把一两局的波动当成提升。标注：已实现，CI 验证计算；结论要实机数据。

## 2.0.0-alpha.160

- 最小系统一条命令：`rs-vhd create ... --minimal` 等于 `--trim --groups all`：第一次开机前删掉有依据的预装应用、关掉全部 19 组服务（都出自微软指南，先关不删）。进去用一段时间后，`rs-bench asked` 列出被关掉、但有程序要用的服务，回原系统用 `rs-vhd group vhd on <服务> --yes` 加回。这就是“先从最小开始，需要什么再加”。CI 验证计划；实机要你用。
- M5 排序把 WinRust 自己的 rs-session、rs-replay 标成“不是 Windows”，不再算进候选。CI：alpha.159 的 rs-display game 检查最后一次故意退出 1，被当成整步失败，已改。

## 2.0.0-alpha.159

- 切屏修复的另一半：桌面已经被 rs-display 设成 1280x960 拉伸、信号保持原生，Alt+Tab 不换模式的前提是游戏自己也要 1280x960、独占全屏、不加黑边。`rs-display game`（只读）读 Valorant 最新的 GameUserSettings.ini（也可以指定别的 Unreal 游戏的文件），逐项对照：分辨率、全屏方式（FullscreenMode）、黑边（bShouldLetterbox），对不上的写明该在游戏菜单里改什么。`rs-session --display` 开局时也打印这几行。不改游戏文件，不碰游戏进程。标注：已实现；CI 用样例文件验证，真实效果要实机。

## 2.0.0-alpha.158

- `rs-env install --session "..."`：给装上的 `rs-session auto` 加选项，例如 `--session "--display VALORANT-Win64-Shipping.exe=1280x960 --replay 2m"`：登录后每次打开 Valorant 自动设好 4:3 拉伸、开回放、记切屏和帧时间，关游戏自动还原。选项先用 rs-session 自己的检查过一遍，写错就不装。标注：已实现；效果要实机。

## 2.0.0-alpha.157

- 回放跟着游戏走：`rs-session ... --replay [2m]`（30 秒到 5 分钟）在游戏开始时启动 rs-replay，游戏结束时停掉，中间用热键 Ctrl+Alt+F10 保存。每局的 `options:` 行记下 replay 开没开，`rs-session history` 就会把开回放和不开的局分开比较平均 FPS、1% Low：回放的性能损耗从正常玩里直接得出，不用专门测（你 12-16 列的第 4 项）。标注：已实现；CI 验证启动、停止和记录，损耗数字要实机。

## 2.0.0-alpha.156

- 装上就开始攒数据：`rs-env install` 最后一步登记一个登录时运行的计划任务（`\WinRust Game\session auto`，最高权限），跑 `rs-session auto`，只测量、不改设置：每局的帧时间、拉伸时的切屏记录、没人用电脑时的空闲排序都自动记下，`rs-session history` 一条命令看结论。`rs-env restore` 第一步就删掉这个任务；不想要就加 `--no-measure`。CI 验证：装上后任务在、rs-session 在跑，还原后都没了，其他服务、任务、策略和装之前一样。标注：已实现；数据要你在自己电脑上正常用才会有。

## 2.0.0-alpha.155

- `rs-session history` 一次给出正常玩攒下的全部结论：按选项分组的帧时间（alpha.151）、拉伸会话里副屏黑过几局（alpha.152）、最近一次空闲快照的 M5 候选（alpha.153）。M5 的“不是 Windows”名单加 dockerd、provjobd（CI 镜像才有）。标注：已实现，CI 验证汇总；结论要你电脑上的数据。
- CI：alpha.154 的 frames.cmd 检查还按“没有 PresentMon 就退出”在测，改成测新的退路：替身程序在跑时 frames.cmd 用 DXGI 事件写出结果。

## 2.0.0-alpha.154

- 测试包不再需要下载 PresentMon：frames.cmd（abtest 也经它）找不到 PresentMon 时改用 `rs-bench present`，结果是同样的 JSON，baseline.cmd 和 `rs-bench ab` 照常比较；`present` 也支持 `--plan-now`（把电源计划写进结果）。找得到 PresentMon 时仍用它（多显示模式和显示延迟两列）。标注：已实现；CI 验证 present 本身，脚本路径要实机跑。

## 2.0.0-alpha.153

- Rust 替换要的数据也自动攒：`rs-session auto` 在等游戏时，如果 10 分钟没人碰电脑，每 20 小时测一次 60 秒空闲（rs-bench idle），写 idle-auto.json，并把 M5 排序写进 idle-rank.txt（就是 `rs-bench rank` 的结果，末尾“candidates left”就是值得换掉的程序）。只读。`--idle-after` 和 `--idle-secs` 可以改这两个时间。CI 验证：没人碰的虚拟机上 auto 自己测了一次并排了序。标注：已实现；你电脑上的名单要实机数据。

## 2.0.0-alpha.152

- 切屏数据也跟着正常玩攒下来：游戏会话用了 `--display`（4:3 拉伸）时，rs-session 在整局里顺便跑 `rs-display watch`，结束时报告多几行 `display:`：显示器变化几次、有没有屏幕黑过（信号变化）、副屏黑没黑过、每次 Alt+Tab 多少毫秒。不用专门录屏测；录屏仍是最终验收。`rs-display watch` 加 `--until-file`，让 rs-session 结束它。标注：已实现，CI 只有一块虚拟显示器；副屏和 Alt+Tab 的结果要实机。

## 2.0.0-alpha.151

- 正常玩就是 A/B：每局报告多一行 `options:`（这局开了哪些选项），`rs-session history` 按游戏、按选项分组，给出每组几局、平均 FPS、1% Low（和最低到最高）、0.1% Low 的中位数。差别小于同一组里 1% Low 的波动就不算提升。标注：已实现，CI 验证分组和中位数；你电脑上的结论要实机数据。

## 2.0.0-alpha.150

- 每局游戏自动记帧时间：`rs-session` 开着时（`rs-session auto` 也一样）顺便读游戏自己的 DXGI Present 事件，结束时在 session-report.txt 和 session-history.txt 里多一行：帧数、平均 FPS、1% Low、0.1% Low、P99、卡顿次数。你正常玩就会攒下数据，不用专门测；开不同选项的几局可以在 history 里直接比。需要管理员权限，没有时这一行写 not measured。只读事件，不碰游戏进程和反作弊。ETW 部分移进 src/present.rs，`rs-bench present` 共用。标注：已实现；你电脑上的数字要实机确认。

## 2.0.0-alpha.149

- 不用 PresentMon 也能测帧时间：`rs-bench present [秒] [--app 游戏.exe]`（管理员）直接读 DXGI 自己的 Present 事件（ETW，Microsoft-Windows-DXGI 事件 42），算出和 PresentMon 的 MsBetweenPresents 同一个量：平均 FPS、1% Low、0.1% Low、P99、卡顿次数，输出和 `rs-bench frames` 一样的 JSON，可以直接给 `rs-bench ab` 比。只算 DXGI（Direct3D 10/11/12 经 DXGI 交换链）的程序；没有 PresentMon 的显示模式和显示延迟列。CI 验证：一个每约 10 ms 出一帧的替身程序，帧数和 FPS 落在合理范围。标注：已实现；在你电脑上的数字要实机确认，CI 上的不是性能结果。

## 2.0.0-alpha.148

- 按需加回（最小起步的另一半）：`rs-bench asked`（只读）从系统日志里找出“有程序要用、但已被关掉”的服务（服务控制管理器事件 7000、7001，原因是“已禁用”），列出属于哪一组、被要了几次、谁要的，以及加回去的那条命令。在 `group off all` 之后的镜像里用一段时间再跑一次，就知道该加回什么。CI 验证：建一个禁用的测试服务和一个依赖它的服务，启动后者，`asked` 认出前者。标注：已实现；在你电脑上用的结果要实机确认。

## 2.0.0-alpha.147

- 回放保存不再被卡住：保存时最新一段最多等 15 秒；关不上就先存前面的部分（少最后几秒），终端写明原因，那一段关好后照常回到环形缓存。起因：alpha.145 的 CI 上软件编码器有一次关这一段卡了 117 秒，保存一直没有回应（以前大约七次里出现一次，alpha.126 加的诊断显示卡在关最新一段）。显卡编码在实体机上关一段远不到 1 秒，正常不会碰到这个上限。CI 验证；实体机未验证。

## 2.0.0-alpha.146

- rs-tune 计划任务：微软 VDI 优化指南计划任务表里的 29 个任务每个都有交代：10 个 rs-tune 关（不变），19 个不动，各写一句原因（新常量 `NOT_TAKEN_TASKS`：磁盘维护、还原点、内存诊断、TPM/安全启动、Xbox 存档、语音模型等）。测试要求表里每个任务恰好有一个归宿。没有改动任何行为。

## 2.0.0-alpha.145

- 微软服务指南“可以关”一栏的 119 个服务现在每一个都有归宿：进了哪一组、rs-tune 关掉、故意保留（KEPT_ON_PURPOSE），或者不收（新常量 NOT_TAKEN，38 个，逐个写原因：网络、声音、登录、Store、更新、存储，以及 SharedAccess、DeviceAssociationService 等要实体机确认的）。测试要求每一项恰好有一个归宿。
- 新组 family-safety（WpcMonSvc，家长控制；Family 应用本身已在 --trim 里）；enterprise 组加 AxInstSV（ActiveX 安装，公司网络用）。共 19 组。
- `group why` 多一行 WinRust 为什么保留它；不收的服务也不再出现在“未测”名单里。CI 验证；实体机未验证。

## 2.0.0-alpha.144

- 每个用户各一份的服务（per-user services）跟着它所属的系统服务一起关：bluetooth 组加 BluetoothUserService，printing 组加 PrintWorkflowUserSvc，fax-phone 组加 MessagingService。依据是微软“Per-user services in Windows”：关模板服务的方法是把 Start 改成 4，登录时仍会创建但处于停用状态。测试要求这类模板只能和它所属的系统服务在同一组。CI 验证；实体机未验证。

## 2.0.0-alpha.143

- 依赖分析：`rs-vhd group <镜像> why <服务>`（只读）：一个服务的启动方式、最小启动集合留不留它和原因、在哪一组、微软指南的哪一栏、它需要什么、关掉它还会连带停掉什么。按需加回之前先查。CI 对 SharedAccess、DeviceAssociationService（这两个因为要实测没放进组）和 RpcSs 各跑一次。

## 2.0.0-alpha.142

- 做镜像时也能最小起步：`rs-vhd create ... --groups all` 在第一次开机前关掉全部 18 组，build.txt 逐个记下组名，`--like` 照样重做。CI 验证计划；实体机未验证。

## 2.0.0-alpha.141

- 最小起步、按需添加：`rs-vhd group <镜像> off all` 一次关掉全部 18 组（计划里逐组写代价和连带停掉的服务），之后用 `on <组或服务>` 把真用得上的加回来；`on all` 全部放回。只改镜像里的启动方式，不删文件。CI 验证：关掉全部再放回，镜像里每个服务的启动方式和原来一样。实体机未验证。
- CI：alpha.140 的逐组计划在“这一组在 CI 镜像里没什么可改”时退出码是 0，不算失败。

## 2.0.0-alpha.140

- 最小系统依赖分析：`rs-vhd group <镜像> off <组>` 的计划里多写 `also stops: X (needs Y)`：镜像里还开着、直接或间接依赖这一组某个服务的服务和驱动，关之前就知道还会连带停掉什么。CI 在运行器镜像上把 18 组的计划都跑一遍并打印连带项。实体机未验证。

## 2.0.0-alpha.139

- 套件加 FIRST-TEST.txt：第一次实体机测试，约 30 分钟，只测量、不安装：空闲读数和 M5 排序、双屏 4:3 拉伸 Alt+Tab、回放 30 秒和 5 分钟，写明要发回的文件和怎么还原。START-HERE.txt 和 physical-tests.md 指向它。

## 2.0.0-alpha.138

- M5：`rs-bench rank` 再认出 Windows 11 空闲时常见的 10 个程序：用户态驱动、Defender 的两个、System Guard、Vanguard 托盘、WMI 回调、锁屏标为保留；Store 应用的窗口框架标为宿主；Windows 搜索的两个索引进程标为已有办法（rs-tune 关 WSearch）。这样你机器上的 idle.json 排出来的“剩下的候选”更短，只剩真正要看的。CI 验证；实体机名单仍要你的 idle.json。
- docs/minimal.md：M4 的两个微软来源（弃用功能表、预装应用移除策略表）里能去掉的都已收进 --trim，剩下的写明为什么留下。

## 2.0.0-alpha.137

- M3：加 bluetooth、wifi-direct 两组（共 18 组），出自同一指南的 OK to disable 一栏，只给全用有线外设的机器；默认不关。CI 验证列表；实体机未验证。

## 2.0.0-alpha.136

- M3：加 4 组服务（共 16 组）：mixed-reality、mobile-broadband、hotspot-media、backup-sync，全部出自微软 IoT Enterprise 服务指南的 OK to disable 一栏，每组写明代价。CI 验证列表和开关；实体机未验证。
- 新常量 `OK_TO_DISABLE_ALL`（这一栏全文）；测试：每个组和 rs-tune 关的服务都要在这一栏里，两栏不重叠。

## 2.0.0-alpha.135
- Fix: rs-tune no longer turns off ProgramDataUpdater, UsbCeip, the two Feedback Siuf tasks or MapsUpdateTask. They are not in the scheduled-task table of Microsoft's VDI optimization guide (the 2004 page docs/trim2.md cites, nor the current one), so they had no source. The 10 tasks left are all in it. `rs-tune restore` undoes earlier runs. Implemented; CI only.

## 2.0.0-alpha.134
- Fix: rs-tune no longer touches dmwappushservice or TroubleshootingSvc ("No guidance" in Microsoft's IoT Enterprise services guidance) or InventorySvc (not on that page). Every service rs-tune still changes is "OK to disable" there (`OK_TO_DISABLE`, checked by a test), apart from WerSvc, which only goes back to Manual, its default. `rs-tune restore` undoes earlier runs. Implemented; CI only.

## 2.0.0-alpha.133
- Fix: `DONT_DISABLE` now holds the whole "Don't disable" column of Microsoft's IoT Enterprise services guidance, 91 services; alpha.124 had taken only 16.
- Fix: rs-tune no longer turns off RemoteRegistry, edgeupdate, edgeupdatem (Recommended) or SysMain (Aggressive). The same page marks all four "Don't disable", so those changes had no source. A test keeps rs-tune from disabling anything on that list, and the offline image test checks the three it would have touched stay as the image had them. Anyone who ran rs-tune before: `rs-tune restore` puts them back. Implemented; CI only.

## 2.0.0-alpha.132
- M1/M3: `KEPT_ON_PURPOSE` in src/inventory.rs lists the services Microsoft's guidance allows turning off that WinRust keeps on purpose (AppXSvc, camsvc, Wcmsvc, IP Helper, clipboard history, connected devices, Defender), each with why. They leave `untested_automatic_list`, which now holds only services nobody has decided about. Implemented; CI only.

## 2.0.0-alpha.131
- M3: group 12 `autoplay` (ShellHWDetection, "OK to disable" in Microsoft's IoT Enterprise services guidance). docs/minimal.md now says what happens to the rest of alpha.127's 31 untested automatic services: three more the guidance allows are kept on purpose (Store installs, microphone and camera permissions, network choice), Defender stays, a dozen are only on the Windows Server CI VM, and eight have no Microsoft source yet. Implemented; CI only.

## 2.0.0-alpha.130
- M5: classes for programs common on a game PC but not on CI: SmartScreen, Windows Security's tray icon, Windows Update's worker and NVIDIA's driver container stay; dllhost, conhost, backgroundTaskHost and WebView2 are hosts (what runs inside decides); Phone Link goes with its background app permission (Microsoft support: Windows background apps and your privacy); Game Bar runs only when opened. Implemented; CI only, the real list still needs the physical machine.

## 2.0.0-alpha.129
- M5: programs that are not Windows (GitHub runner, Azure VM agent, Visual Studio telemetry, a PowerShell or terminal the user opened) get the class `not Windows` and leave "candidates left". On the CI VM all 7 left after alpha.128 were these, so every Windows program CI can see is classed; the real replacement list needs the physical machine's idle.json. Implemented; CI only.

## 2.0.0-alpha.128
- M5: `rs-bench rank` ends with "candidates left": the programs in its lists that are not part of NT, the shell, a service host or already handled. CI prints the whole ranking so the list on the CI VM can be read. Implemented; CI only.

## v2.0.0-alpha.127（2026-12-16）

- `rs-vhd verify`：镜像是用 `--groups` 做的时，多一行写出做镜像时关掉的每一组、现在镜像里还记着关掉几个服务
  （之后用 `group vhd on` 放回的会显示 none）。只读。类型：**已实现，CI 验证**（CI 只测这一行的生成，镜像里真关服务要实机）。

## v2.0.0-alpha.126（2026-12-16）

- 回放：CI 今天 3 次出现 `rs-replay save` 等了 120 秒没有回应（都在软件编码的虚拟机上、录 5 分钟那一步，大约七次里一次；
  同样的代码其余各次都在 2 到 15 秒存好）。先查清卡在哪里：录制程序的后台线程现在随时记下自己在做什么（关闭第几段、合并、
  等最新一段关闭），保存没有回应时 `rs-replay save` 把这一行连同已经卡了几秒一起打出来。类型：**诊断，CI 验证**；
  真正的修复要等下一次卡住时看到这一行。实体机（硬件编码）还没测过。

## v2.0.0-alpha.125（2026-12-16）

- M3 第 11 组 `file-sharing`：LanmanServer 和 TrkWks，微软 IoT Enterprise 服务指南都写 OK to disable，来自 alpha.123 的待查名单。
  代价写在组里。名单上 IP Helper 也可以关，但 Xbox 联机要用 Teredo，不收（原因见 docs/minimal.md）。类型：**已实现，CI 验证**；
  关掉后正不正常只能实机。

## v2.0.0-alpha.124（2026-12-16）

- M2 最小集合修正：alpha.123 的名单在 CI 虚拟机上列出了事件日志、加密服务、组策略、本地会话管理器等系统服务，说明保留清单漏了。
  现在把微软 IoT Enterprise 服务指南里标 “Don't disable” 的 16 个服务加进保留清单，原因写明出处；每个用户一份的服务实例按原名算。
  只读分析，不改系统。类型：**已实现，CI 验证**。

## v2.0.0-alpha.123（2026-12-16）

- M1/M2 依赖分析往前一步：`rs-vhd inventory` 多出 `untested_automatic_list`，列出每次开机都自动启动、不在最小集合里、
  也还不在任何 M3 组里的服务，也就是下一批要找依据、再分组实测的对象。只读。类型：**已实现，CI 验证**。

## v2.0.0-alpha.122（2026-12-16）

- M4 第二步：`--trim` 再收两项，都在微软“已弃用的功能”页面上：Paint 3D（2024 年 8 月弃用、11 月从商店下架；新版画图保留）、
  Microsoft Defender Application Guard（24H2 起不再提供，只在旧镜像开着时关掉）。同页上看过但不收的 DirectAccess、Remote Mailslots、
  NTLM、旧版控制台，原因写在 docs/minimal.md。类型：**已实现，CI 验证**。

## v2.0.0-alpha.121（2026-12-16）

- M3 接进镜像构建：`rs-vhd create --groups printing,fax-phone`，在镜像第一次开机前关掉这些服务组（和 `rs-vhd group off` 同一套，
  只改启动方式，原值记在镜像的 `Windows\WinRust\groups.txt`）。计划第 2g 步逐组写原因和代价；组名先核对，错一个什么都不做。
  build.txt 记 `groups ...`，`--like` 重复。类型：**已实现，CI 验证**（CI 只跑计划和 --like，真关服务要实机镜像）。

## v2.0.0-alpha.120（2026-12-16）

- M5 排名更好用：已经有办法去掉的程序直接写怎么去（Edge 用 rs-tune 推荐档的策略、打印后台用 `rs-vhd group off printing`、
  OneDrive 和 Teams 用启动应用开关），不再算作要写替代品的 candidate；sihost、ctfmon、RuntimeBroker、taskhostw、WmiPrvSE、
  Windows 安全中心标为不换并写原因。剩下的 candidate 才是真正要考虑用 Rust 替换的。类型：**已实现，CI 验证**。

## v2.0.0-alpha.119（2026-12-16）

- 13900K 大小核研究：`rs-bench idle`（`all`、abtest、baseline 都用它）记下当前电源计划里“异构线程调度策略”的两项：长时间运行的线程
  （SCHEDPOLICY）和短线程（SHORTSCHEDPOLICY），取值按微软 “Configuration for hetero power scheduling” 页面
  （全部核心、性能核、优先性能核、能效核、优先能效核、自动）。两边不同时，`targets` 和 A/B 报告第 1 段开头直接说两边的帧时间不可比。
  只读，不改这两项。类型：**已实现，CI 验证**（CI 同时用 `powercfg /qh` 核对 GUID 和读出的值）。

## v2.0.0-alpha.118（2026-12-16）

- A/B 报告第 8 段“游戏中目标”：新命令 `rs-bench game-targets <A 边> <B 边>`，读两边游戏中的 memory 和 dwm 记录，
  按 METRICS 第 2 节写每项 met / not met：硬缺页读盘秒数、读入 MB、DWM CPU、DWM 显卡 3D 占用（两边显卡都报时）不高于原版。
  类型：**已实现，CI 验证**；结论只能来自实体机，且要重复几次。

## v2.0.0-alpha.117（2026-12-16）

- M3 实机流程：`rs-vhd group vhd ...` 直接作用在 `rs-vhd create` 做的那个 VHDX 上：这一条命令里挂上、改完、卸下，只列出或只看计划时
  只读挂载。实机测试清单加第 9 项：一次关一组、进镜像验证、有问题再逐个放回。类型：**已实现，CI 验证**；每组关掉后正不正常只能实机。
- CI：会话报告检查不再要求测试用的占 CPU 程序排第一，排前三、占一个核一半以上即可（虚拟机上 Windows 自己的 svchost 有时更忙，
  alpha.116 那次就是因此失败，与新代码无关）。

## v2.0.0-alpha.116（2026-12-16）

- 性能研究“DWM 合成开销”：新命令 `rs-bench dwm [秒] [--out]`，每秒记一次桌面合成 dwm.exe 的 CPU（占一个核的百分比）和它在显卡
  3D 引擎上的占用（微软 PDH 的 GPU Engine 计数器；显卡不报这项时写明）。`rs-bench all` 多写 dwm.json，abtest 在 DPC 那次游戏运行里
  同时测，报告第 7 段并排比较两边。只读，不需要管理员，不碰游戏进程。类型：**已实现，CI 验证**；有意义的数字只能来自实体机。

## v2.0.0-alpha.115（2026-12-16）

- M4 第一步（深度离线精简）：`rs-vhd --trim` 的清单按同一条规则扩充，只收微软“已弃用的功能”页面写明弃用或移除的项：
  预装应用加 Family Safety（2026 年 11 月宣布计划移除）和 Mixed Reality Portal（24H2 已移除，只有旧镜像带着）；
  可选功能加 Telnet Client（2026 年 11 月弃用；默认就是关的，只在镜像里开着时关掉）；按需功能加 WMIC（24H2 起不再提供）。
  **不收** VBScript：虽然已弃用，但旧游戏安装包的 MSI 里还在用 VBScript 自定义动作，删了可能装不上游戏，微软自己目前也默认保留。
  类型：**已实现，CI 验证**；镜像里不存在的项自动跳过。

## v2.0.0-alpha.114（2026-12-16）

- M5 第一步（先量再换）：`rs-bench idle`（和 `all`、abtest）的 idle.json 多 `top_cpu`：空闲期间每个程序用了多少 CPU 毫秒，
  同名进程合计。新命令 `rs-bench rank <idle.json>` 按内存和空闲 CPU 排出程序，每个标明：**stays**（NT 内核、启动、安全、DWM、
  音频、Vanguard 等，不换，写原因）、**shell**（WinRust 的 shell 已经替代）、**service host**（按服务精简，用 M3 的 `rs-vhd group`）、
  **candidate**（值得量和考虑用 Rust 替换）。只在排在前面的 candidate 里挑替换对象。类型：**已实现，CI 验证**；排名要用你电脑上的 idle.json。
- `rs-bench memory` 修正：每秒只要有一次硬缺页读盘就算一秒（之前不足 1 次/秒的不算）。

## v2.0.0-alpha.113（2026-12-16）

- 13900K 大小核（路线图性能研究一项）：`rs-session --ecores`，和 `--eco` / `--eco-list` 一起用。在大小核 CPU 上，被降为效率模式的
  后台程序同时用微软的 CPU Sets 接口（SetProcessDefaultCpuSets）限定只在能效核上跑，切回前台、游戏结束或 `rs-session restore`
  时解除。游戏进程、反作弊、声音和语音照旧不碰。不在 `--all` 里，等实测有用再加。非大小核 CPU 上只打印一行说明。
  类型：**已实现，CI 验证**（CI 虚拟机不是大小核，只验证开关和提示）；对 1% Low 有没有帮助要在你的 13900K 上 A/B。

## v2.0.0-alpha.112（2026-12-16）

- 内存和换页（路线图性能研究一项）：`rs-bench memory [秒] [--out 文件]` 每秒读一次微软 Memory 计数器（硬缺页读盘次数和页数、
  写出页数、可用内存、待机缓存、已修改页、已提交内存），不需要管理员；`rs-bench memory <文件>` 打印两行摘要。`rs-bench all`
  多一个 memory.json；`abtest` 在测 DPC 的那一次游戏里同时测，报告多第 6 段并对比两边。类型：**已实现，CI 验证**；结论要实体机。

## v2.0.0-alpha.111（2026-12-16）

- M3（按组关、逐组验证）：`rs-vhd group <镜像文件夹>` 列出 10 组服务；`group <文件夹> off <组> --yes` 在离线镜像里把这组设成禁用，
  原来的启动方式记在镜像的 `Windows\WinRust\groups.txt`；`on <组>` 全部放回，`on <服务名>` 只放回一个（开机或游戏出问题时用二分法
  找出是哪一个）。每组里的每个服务都在微软《Guidance on disabling system services on Windows IoT Enterprise》的“OK to disable”
  一栏，并写明关了以后什么不能用；最小启动集合（M2）里的一律不动，rs-tune 保留清单（反作弊、音频、网络、安全、更新）由测试保证不在任何组里。
  是关（Start=4），不是删，随时能放回。类型：**已实现，CI 验证**；每组关掉后能不能正常开机、进游戏、过 Vanguard 要实体机。

## v2.0.0-alpha.110（2026-12-16）

- M2（最小启动集合的起点）：`rs-vhd inventory` 的结果多了 `must_keep_list`（一定保留的服务和驱动，每项写原因：启动时或系统启动的驱动、
  rs-tune 保留清单、它们依赖的一切）和 `candidate_list`（其余的，作为下一步逐组测试的对象，不是删除清单）。说明见 docs/minimal.md，
  包括怎样只读地挂载 Windows 11 官方镜像来跑。类型：**已实现，CI 验证**；每组能否去掉待实体机。

## v2.0.0-alpha.109（2026-12-16）

- M1（最小化系统的第一步）：`rs-vhd inventory [镜像文件夹] [--out 文件]`（管理员，只读）列出一个 Windows 由什么组成：DISM 的全部包、
  功能、能力、预装应用，以及注册表里每个服务和驱动的启动方式、依赖谁、被谁依赖，还有指向不存在的服务或组的依赖（删过东西之后
  用来查有没有删断）。不给文件夹时读当前这个 Windows；给挂载好的镜像时离线加载它的 SYSTEM 配置单元，读完卸下。
  类型：**已实现，CI 验证**（CI 虚拟机是 Windows Server，只验证读取完整、和 Windows 自己的服务数对得上、RpcSs 的依赖正确）；
  对 Windows 11 官方镜像的结果要在你的电脑上挂载镜像跑一次。

## v2.0.0-alpha.108（2026-12-16）

- Release（你 12-16 列的第 5 项）：套件里加 START-HERE.txt，按顺序写下载、测原版、安装（方式 A 或 B）、测 WinRust、卸载，
  每步一条命令。CI 在推送 `v<版本>` 标签时把套件打成 WinRust-Game-<版本>.zip，放进**草稿**预发布，不公开；打标签和公开发布等你同意。
  类型：**已实现，CI 验证**（普通推送只检查套件里有这个文件，草稿发布这一步要等第一次打标签才会跑）。
- ROADMAP 加“从 NT 起步的最小化系统”一节：能做到哪一步和依据、M1–M5、性能研究各项，标出 CI 能验证和只能实机的部分。

## v2.0.0-alpha.107（2026-12-16）

- 双屏 4:3 切屏测试（你 12-16 列的第 3 项）：套件里新增 `switchtest.cmd`，一条命令按顺序做三段：A 对照（桌面不动）、
  B `rs-display set`（拉伸铺满）、C 新的 `rs-display set --keep-aspect`（保持 4:3、两侧黑边）。每段你进游戏 Alt+Tab 5 次，
  `rs-display watch` 同时记下每块屏有没有黑、每次 Alt+Tab 多少毫秒；结束自动还原并核对显示配置和开始时一样，写
  switch-report.txt 和 switch-report.zip。手机录屏仍是验收标准，日志说明原因。
- `rs-display set <宽>x<高> --keep-aspect`：和拉伸一样让显示器信号保持原生分辨率（Alt+Tab 不换模式），只是 GPU 保持比例、两侧留黑边。
  回应“支持保持比例和全屏拉伸两种模式”。类型：**已实现，CI 验证**（虚拟机的基础显卡可能不执行缩放方式，CI 只验证能设能还原）；
  黑边和拉伸的画面、副屏闪不闪待实体机。

## v2.0.0-alpha.106（2026-12-16）

- DPC/ISR 延迟（你 12-16 列的第 2 项）：新命令 `rs-bench dpc [秒]`（管理员），开一个自己的内核跟踪会话（ETW，不用系统唯一的
  NT Kernel Logger，不影响别的工具），记下每个 DPC 和 ISR 跑了多少微秒（事件时间减 DPC 进入时间，QPC 时钟），写出个数、每秒次数、
  最长、99%、99.9%、超过微软上限的次数，以及单次最长的 10 个驱动。上限来自微软文档：DPC 不超过 100 µs、ISR 不超过 25 µs
  （《Guidelines for Writing DPC Routines》《Example 15: Measuring DPC/ISR Time》）。`rs-bench all` 在空闲测量之后加测
  最多 30 秒写 dpc.json（不和空闲 CPU 同时测）；`abtest` 每边多一次只测 DPC 的游戏运行（不和帧时间同时测），报告第 5 节两边对比。
  只读。类型：**已实现，CI 验证**（CI 虚拟机上要测到 DPC、并能对上驱动文件）；你电脑上的数字和哪个驱动慢待实体机。
  （第一次 CI：采集正常，虚拟机 5 秒空闲测到 286 个 DPC、最长 152.5 µs、最慢的是 sacdrv.sys；但 dpc.json 的“最慢驱动”列表少了逗号、
  不是合法 JSON，alpha.108 修正。）

## v2.0.0-alpha.105（2026-12-16）

- 实体机 A/B（你 12-16 列的第 1、4 项）：套件里新增 `abtest.cmd`，原版 Win11 对 WinRust 三条命令：`abtest stock`、`abtest winrust`、
  `abtest compare stock winrust`。每一边测空闲（开机、占用、DPC/中断、驱动、服务、自启、电源计划）、反作弊前提、显示器，
  再录 3 次不开回放和 3 次开着 rs-replay 的 PresentMon 帧时间（每次按任意键开始，同一路线）。compare 写 ab-report.txt：
  空闲目标、两边帧时间（平均 FPS、1% Low、0.1% Low、P99、卡顿）、开回放的损耗和 METRICS 第 4 节目标，并打包 ab-report.zip。
  只测量，不改系统。类型：**已实现，CI 验证**（CI 跑两边的空闲部分和用样例帧数据的报告）；真实数字待实体机。

## v2.0.0-alpha.104（2026-12-16）

- v1.3：frames.cmd 每录完一次 PresentMon 就把当时的电源计划写进那次的 JSON（`rs-bench frames --plan-now`）；`rs-bench ab`
  （以及 baseline.cmd 生成的 ab.txt、ab-replay.txt）发现 A、B 两组里电源计划不一样时，第一行直接说不可比。电源计划不同本身
  就会改变 FPS 和 1% Low，不提示的话会把计划的差别当成优化的效果。只读。类型：**已实现，CI 验证**。

## v2.0.0-alpha.103（2026-12-16）

- v1.4：`rs-display status` 末尾加一行系统是否允许撕裂（IDXGIFactory5::CheckFeatureSupport 的 DXGI_FEATURE_PRESENT_ALLOW_TEARING；
  微软“可变刷新率显示器”文档把它作为窗口化和无边框游戏用可变刷新的前提）。只读，不改任何设置。类型：**已实现，CI 验证**；
  你的电脑上是 yes 还是 no、对延迟的影响待实体机。

## v2.0.0-alpha.102（2026-12-16）

- v1.2：`rs-bench targets` 按 METRICS 判空闲目标时，如果两份 idle.json 的电源计划不同，第一行直接说明两边不可比、要设成同一计划重测。
  电源计划本身就会改变 CPU 占用和空闲数字，不说明的话“目标达成”可能只是换了计划。只读。类型：**已实现，CI 验证**。

## v2.0.0-alpha.101（2026-12-15）

- v1.2：`rs-bench idle`（和 `all`）的 idle.json 记当前电源计划名称；`rs-bench diff` 两个结果文件夹时写两边的电源计划，
  原系统和镜像空闲对比时，先确认两边电源计划一样再比数字。只读。类型：**已实现，CI 验证**。

## v2.0.0-alpha.100（2026-12-15）

- v1.3：`rs-session history` 汇总多局开局时的电源计划，按次数排，例如 `power plan at the start of 5 game(s): Balanced 3, High performance 2`，
  好和这几局的 1% Low 对照。只读。类型：**已实现，CI 验证**。

## v2.0.0-alpha.99（2026-12-15）

- v1.3：rs-session 的报告加一行游戏开始和结束时的电源计划名称（PowerGetActiveScheme + PowerReadFriendlyName，微软文档的电源管理 API）。
  “平衡”或厂商自带的计划可能让 CPU 停在较低频率，影响 1% Low；这里只记录，不改（改电源计划只在 rs-game 的游戏模式里做，结束还原）。
  类型：**已实现，CI 验证**；对帧时间的影响待实体机。

## v2.0.0-alpha.98（2026-12-15）

- v1.2：`rs-bench diff` 比较两边 startup.json 时，除了只在一边出现的自启项，再写一行两边都有、但任务管理器里一边开一边关的项
  （例如原系统开着、镜像里关了），这样关掉的自启项也能在对比里看到。只读。类型：**已实现，CI 验证**。

## v2.0.0-alpha.97（2026-12-15）

- v1.2：`rs-bench all` 的 not-microsoft.txt 在驱动、服务之后，也列出任务管理器里开着、不是微软的自启程序和开机/登录计划任务，
  这样“先看哪些”只需读一个文件。只读。类型：**已实现，CI 验证**（CI 核对条数和 startup.json 的 on_not_microsoft 一致）。

## v2.0.0-alpha.96（2026-12-15）

- v1.2：startup.json 也列出开机或登录时触发的计划任务（通过任务计划程序的 COM 接口从根目录逐层读，包括隐藏任务），
  每项写任务路径、触发时机、要运行的程序、厂商和是否启用。这是任务管理器“启动应用”看不到的那部分启动链。只读，
  不改任何任务（改计划任务仍只走 `rs-tune` 有来源的那几项）。类型：**已实现，CI 验证**（CI 临时注册一个登录任务检查能列出；CI 机上有 57 个开机/登录触发的计划任务）。

## v2.0.0-alpha.95（2026-12-15）

- v1.2：startup.json 每项加 `on`（任务管理器“启动应用”里的开/关，读法和已有的 `rs-tune startup` 相同），计数改成
  listed、on、on_not_microsoft，开着的排前面。这样 `rs-bench all` 文件夹里就是 `rs-tune startup` 的完整版（多了厂商和
  RunOnce），两者不再各说各的。只读。类型：**已实现，CI 验证**。

## v2.0.0-alpha.94（2026-12-15）

- v1.2：`rs-bench diff <文件夹A> <文件夹B>` 也比较 startup.json：除了数量表，再按名字列出只在一边自启的程序（和驱动、服务
  的比较一样）。原系统和游戏系统镜像、改动前后，一次看出启动项少了哪些。只读。类型：**已实现，CI 验证**。

## v2.0.0-alpha.93（2026-12-15）

- v1.2 启动链：`rs-bench startup`（`rs-bench all` 和 baseline.cmd 也写 startup.json）只读列出登录时自启的程序：微软文档
  《Run and RunOnce Registry Keys》里的四个键、32 位程序在 WOW6432Node 下的同名键，以及“启动”文件夹（本用户和所有用户），
  每项写来源、文件和厂商，非微软的排前面。启动文件夹里的快捷方式只列快捷方式本身。只读，不改任何启动项。
  类型：**已实现，CI 验证**（CI 临时加一个测试项检查能读出、删掉后消失）。

## v2.0.0-alpha.92（2026-12-15）

- v1.3：`rs-session history` 汇总各局的硬页面读取（平均、最差一局）。v1.4：`rs-display watch` 开头每块屏也写 `MPO yes/no`，
  和 status 一致，录屏时一份输出就够。都只是读数。类型：**已实现，CI 验证**。

## v2.0.0-alpha.91（2026-12-15）

- v1.3：会话报告加一行游戏期间的硬页面读取（Windows 性能计数器 \Memory\Pages Input/sec，计数器自带说明：为解决硬页错误
  从磁盘读入的页数/秒），每 5 秒读一次，写平均和最高。和 alpha.88 的最低可用内存一起看：可用内存低、这一行又持续不为 0，
  卡顿多半来自换页。只写数，不设阈值，不改任何设置。类型：**已实现，CI 验证**（虚拟机测试局平均 734 页/秒：也包括读程序文件，要和最低可用内存一起看）。

## v2.0.0-alpha.90（2026-12-15）

- v1.5：`rs-replay` 停录时多写一行录制程序自己最多用了多少显存（IDXGIAdapter3::QueryVideoMemoryInfo，本地显存段，
  只算本进程），每个片段中间读一次取最高。这就是路线图里“开/关录制的显存”那一项；METRICS 第 4 节还没有显存目标，
  等实体机数据再定。类型：**已实现，CI 验证**（虚拟机显卡没有独立显存，报 0 MB）。

## v2.0.0-alpha.89（2026-12-15）

- v1.4：`rs-display status` 每块屏末尾加 `MPO yes/no`，读显卡驱动是否支持多平面叠加（IDXGIOutput2::SupportsOverlays，
  微软文档写明只对主显卡的输出返回是）。只读，用来在你的录屏里对照副屏闪烁和驱动能力；不改任何设置、不写注册表。
  HDR 和 MPO 共用一段枚举输出的代码。类型：**已实现，CI 验证**（虚拟机 MPO no）（虚拟机只验证格式）。

## v2.0.0-alpha.88（2026-12-15）

- v1.3：会话报告加一行游戏运行期间最低的可用内存（GetPerformanceInfo 的 PhysicalAvailable，和总内存的比例），
  `rs-session history` 汇总各局的最低值。可用内存见底时 Windows 开始换页，表现为卡顿，这行用来分辨卡顿是不是内存不够。
  不读游戏进程本身（不对游戏开句柄）。类型：**已实现，CI 验证**（虚拟机最低 13563 MB / 16378 MB）。

## v2.0.0-alpha.87（2026-12-15）

- v1.3：`rs-session history` 在 DPC 那行后面再加两行：多局里系统计时器精度的范围，和平均每局开始到结束进程数、线程数
  增减多少（取自 alpha.81、85 报告里的行）。用来看出哪局有程序把计时器调细、或一局下来后台越开越多。只读历史文件。
  类型：**已实现，CI 验证**。

## v2.0.0-alpha.86（2026-12-15）

- v1.4：`rs-display set`（rs-session `--display` 也走它）设好拉伸后，如果主屏开着 HDR，多打一行提示：SDR 游戏独占全屏
  可能让它在 HDR 和 SDR 之间切换而黑屏，还黑的话可以关 HDR 测一次对照。只提示，不改 HDR。ARCHITECTURE 的“无差别”判法
  改成和 METRICS、`rs-bench ab` 一致（组内波动，不是 2 倍标准差）。类型：**已实现，CI 验证**（虚拟机没有 HDR，只验证不误报）。

## v2.0.0-alpha.85（2026-12-15）

- v1.3：会话报告加一行游戏开始和结束时整个系统的进程数、线程数、已提交内存（GetPerformanceInfo，METRICS 第 1 节同样的指标），
  看一局下来后台有没有越开越多。只在开局和结束各读一次。类型：**已实现，CI 验证**（148 / 148 个进程）。

## v2.0.0-alpha.84（2026-12-15）

- v1.4：`rs-display watch` 开头每块屏也写 HDR 开没开；每次显示配置变化后再读一次，哪块屏 HDR 开关变了就记一行
  `<屏>: HDR on -> off`，和信号变化、Alt+Tab 计时在同一条时间线上。只读。类型：**已实现，CI 验证**（虚拟机没有 HDR，
  只能验证“都写 off、没有误报”；切换那一行要实体机）。

## v2.0.0-alpha.83（2026-12-15）

- v1.4：`rs-display status` 每块屏末尾写 `HDR on/off`（IDXGIOutput6::GetDesc1 的颜色空间，微软《Use DirectX with Advanced Color
  on high/standard dynamic range displays》给的判断方法）。SDR 游戏独占全屏时 HDR 屏可能切换模式黑屏，这是查 Alt+Tab
  闪屏时要先排除的一项。baseline.cmd 的 displays.txt 也就带上了它。只读。类型：**已实现，CI 验证**（虚拟机写 HDR off）；有没有关系要看你的录屏。

## v2.0.0-alpha.82（2026-12-15）

- v1.2：`rs-bench idle`（也就是 baseline.cmd）的 idle.json 多一个 `timer_ms`：空闲采样结束时的系统计时器精度。低于 Windows 默认
  约 15.6 ms，说明后台有程序用 timeBeginPeriod 要了更细的计时器（依据同 alpha.81 的微软文档）。只读，`rs-bench diff` 自动对比两次。
  METRICS.md 第 2 节注明 alpha.79/81 那两行只用来排查、不算成败。ROADMAP 的 v2.0 行补上 alpha.78。类型：**已实现，CI 验证**（虚拟机 15.625 ms）。

## v2.0.0-alpha.81（2026-12-15）

- v1.3：会话报告再加一行系统计时器精度：游戏运行时每 5 秒读一次（NtQueryTimerResolution），写出最细和最粗，以及硬件最细、
  Windows 默认（约 15.6 ms）。依据：微软 timeBeginPeriod 文档——计时器按程序请求的最细值运行；Windows 10 2004 起只有请求过的程序
  才保证拿到，Windows 11 起最小化或被完全遮住的程序也不保证。所以这一行是“游戏运行时系统计时器实际在什么精度”，只测量，
  会话不改计时器（不做网上流传的“强制 0.5 ms”那类调整）。类型：**已实现，CI 验证**（虚拟机上 15.62 ms，没有程序要求更细）。

## v2.0.0-alpha.80（2026-12-15）

- v1.3：`rs-session history` 把最近各局的 DPC + 中断那一行也汇总：平均、最高，以及单个核最高到多少。一局偶尔高可能是巧合，
  多局都高才值得去查驱动。类型：**已实现，CI 验证**。

## v2.0.0-alpha.79（2026-12-15）

- v1.3：rs-session 的会话报告（session-report.txt，也进 session-history.txt）多一行“DPC + interrupts during the game”：整局游戏里
  CPU 花在 DPC 和中断处理上的比例，以及最忙的那个核。计法和 `rs-bench idle` 的 `dpc_pct` + `isr_pct` 一样（每核的
  SystemProcessorPerformanceInformation 计数），只在开局和结束各读一次，游戏中不多花开销。驱动在这里运行时会抢在所有线程前面，
  比空闲时高很多就说明卡顿可能来自某个驱动（网卡、声卡、存储、显卡），不是后台程序。类型：**已实现，CI 验证**（CI 虚拟机上 0.46%）；数值要在实体机上看。

## v2.0.0-alpha.78（2026-12-15）

- v2.0：rs-session 和 rs-replay 也有 `--version`，8 个程序格式一样（版本、提交、Rust）；CI 逐个核对。ARCHITECTURE.md 加第 6 节
  “构建来源”，把可重复构建、提交和编译器记录、WIM 校验放在一起说明。类型：**已实现，CI 验证**（8 个程序都输出同一提交和 Rust；套件 KIT.txt 写明用哪个 Rust 重建）。

## v2.0.0-alpha.77（2026-12-15）

- v2.0：`rs-vhd capture` 打包时加上 DISM 自带的 `/Verify` 和 `/CheckIntegrity`（微软 DISM 镜像管理选项文档），打包后在 WIM
  旁边写 `<名字>.wim.sha256`。在别的电脑上 `create --wim` 部署前，如果旁边有这个文件就先核对，拷坏的 WIM 会被拒绝，什么都不改。
  类型：**已实现，CI 验证**（CI 打包、核对通过；故意改坏一个字节的副本被拒绝）。

## v2.0.0-alpha.76（2026-12-15）

- v2.0：rs-game、rs-bench、rs-display、rs-env、rs-tune、rs-vhd 的 `--version` 都写成同一种格式：版本、git 提交和 Rust 版本。
  `baseline.cmd` 结果包里的 version.txt 因此能指出你测的是哪一次构建。replay.md 的 FPS 目标改成和 METRICS.md 一致
  （平均 FPS ≤ 3%、1% Low ≤ 5%）。类型：**已实现，CI 验证**。

## v2.0.0-alpha.75（2026-12-15）

- v2.0：`rs-vhd create --like <build.txt>` 原来漏了 `--tools`（只带程序、不带 `--setup` 的镜像重做时程序不会放进去），现在补上。
  另外，原来那次的程序如果来自别的提交或别的 Rust 版本，会提示“新镜像里的程序 SHA-256 会不一样，要一样就用那次套件里的
  rs-vhd”，免得以为重做出来的镜像和原来完全相同。类型：**已实现，CI 验证**（CI 试运行）。

## v2.0.0-alpha.74（2026-12-15）

- v2.0：`rust-toolchain.toml` 固定 Rust 1.100.1（就是 CI 机器现在的版本）。以后 GitHub 的机器换了新 Rust，构建仍用这个版本，
  同一个提交出来的程序还是同样的字节；你自己重建时 rustup 也会自动用它，不用手动选版本。类型：**已实现，CI 验证**（固定版本后重建仍 8 个都相同）。

## v2.0.0-alpha.73（2026-12-15）

- v2.0：程序再记下自己是用哪个 Rust 编译的（`rustc -V`）。镜像的 build.txt 多一行 `compiler rustc …`，`rs-vhd --version`
  和 `rs-vhd verify` 显示它，KIT.txt 最后多一行“Built with rustc …”。同一个提交换 Rust 版本，程序就不逐字节相同，
  所以核对时要知道这个版本。类型：**已实现，CI 验证**（CI 上是 rustc 1.100.1，build.txt、verify、`--version` 三处都核对过）。

## v2.0.0-alpha.72（2026-12-15）

- v2.0：程序记下自己是从哪个 git 提交构建的（构建时读取，`build.rs`）。`rs-vhd --version` 显示它，镜像里的 build.txt 多一行
  `commit <提交号>`，`rs-vhd verify` 会说“从这个提交、用 CARGO_HOME=C:\wr-cargo 重建，SHA-256 应该一样”。这样一份镜像能指回
  确切的源码。类型：**已实现，CI 验证**。

## v2.0.0-alpha.71（2026-12-15）

- v1.5：`rs-bench ab --replay` 在对比表后面加两行 METRICS 第 4 节的判定：开录制后平均 FPS 降了多少（目标 ≤ 3%）、
  1% Low 降了多少（目标 ≤ 5%）。baseline.cmd 比较 `frames\replay` 时自动加上，结果在 ab-replay.txt。类型：**已实现，CI 验证格式**（两行判定都出现了）；
  真实数字待实体机（第 4 项）。

## v2.0.0-alpha.70（2026-12-15）

- v1.4：`rs-display watch` 给每次 Alt+Tab 计时：从松开 Alt 到别的程序到前台、到各块屏不再变化的毫秒，每次一行，最后一行写
  典型值和最慢值。用原始键盘输入只读地看 Alt 和 Tab 两个键，不发送、不拦截，别的键不记。METRICS 第 3 节的测法从“脚本发送
  Alt+Tab”改成这样，因为不往游戏里发按键更稳妥（反作弊）。类型：**已实现，CI 验证格式和计时逻辑（单元测试）**；
  CI 里模拟了一次 Alt+Tab，但虚拟机上它没生效（前台程序也没变），所以计时只由单元测试验证；真实耗时待实体机。

## v2.0.0-alpha.69（2026-12-15）

- v2.0：所有构建固定用 `C:\wr-cargo` 作 Cargo 目录（不在用户文件夹下），程序里的依赖路径就和用户名无关。`repro` 任务改为
  检查每个程序里没有任何 `C:\Users\` 开头的路径，有就失败。重新构建核对时也设 `CARGO_HOME=C:\wr-cargo`（见
  docs/reproducible.md）。类型：**已实现，CI 验证**（repro 任务此后一直通过）。

## v2.0.0-alpha.68（2026-12-15）

- v2.0：查“换个用户名目录重建还一样吗”。`repro` 任务多做第三次构建，换一个 Cargo 目录（依赖的源码放在这里，默认在用户
  文件夹下），只报告不判失败：有几个程序相同，以及程序里含多少条这个目录下的路径。类型：**测量**。结果：8 个里 6 个相同；
  rs-replay 和 rs-tune 里各有 2–3 条依赖源码的路径（`C:\Users\runneradmin\.cargo\...`，出错位置信息），所以用户名不同就不同。

## v2.0.0-alpha.67（2026-12-15）

- v2.0：alpha.65 的 CI 结果：两个文件夹、不带缓存各构建一次，8 个程序逐字节相同。现在套件也核对：`repro` 任务把干净重建的
  SHA-256 交给打包任务，KIT.txt 最后一行写明套件里的 rs-* 程序有几个和干净重建逐字节相同（套件用的是带缓存的构建）。
  类型：**已实现，CI 验证**：KIT.txt 写着 8 个程序都相同。

## v2.0.0-alpha.66（2026-12-15）

- v1.5：修正 alpha.64。CI 上保存总耗时仍等于收尾加拼接（5 分钟：4043 + 19613 ≈ 23670 毫秒），因为拼接一开始就把每段
  “能不能读”都问了一遍，于是先等最新一段收尾完。现在改成读到哪段才问哪段，最新一段排在最后。类型：**已实现，CI 验证**：5 分钟保存 4178 毫秒（收尾 4021、拼接 4136，以前要相加约 8.2 秒），2 分钟 1924 毫秒（以前约 2.9 秒）。

## v2.0.0-alpha.65（2026-12-15）

- v2.0：可重复构建的第一步。`.cargo/config.toml` 让 MSVC 链接器不写链接时间和随机的 PDB 编号（`/Brepro`），也不写构建所在的
  文件夹（`/PDBALTPATH`）。新的 CI 任务 `repro` 从两个不同文件夹、各自不带缓存地构建两次，要求每个程序逐字节相同，
  不同就写出第一处不同的位置。这样 KIT.txt 和镜像里 build.txt 的 SHA-256 以后可以靠重新构建来核对。类型：**已实现，CI 验证**
  （只验证同一台 CI 机器上换文件夹重建；换机器、换用户名目录还没验证）。

## v2.0.0-alpha.64（2026-12-15）

- v1.5：保存时，正在录的最新一段交给另一个线程收尾，同时先拼接前面已经收好的段，拼到最新一段才等它。保存耗时从
  “收尾 + 拼接”变成大约两者中较长的那个（CI 上 5 分钟回放的收尾约 4 秒、拼接 2–7 秒）。`rs-replay save` 的输出格式不变，
  收尾毫秒改为工作线程直接量出；CI 的检查从“两部分相加等于总数”改成“总数不小于较长的、不大于两者之和”，表里加了
  “side by side ms”（两者重叠省下的毫秒）。类型：**已实现，CI 验证**；实体机上收尾应该短得多，省下的也会少。

## v2.0.0-alpha.63（2026-12-15）

- v1.5：撤回 alpha.62。编码器接受了低延迟模式（`on`），但每段结束时仍落后约 2 秒（开声音）/ 1 秒（关声音），收尾时间不变，
  CPU 反而从约 50% 升到 67% 单核。四次试验（写入器低延迟、不限速、降帧、编码器低延迟）都没让 CI 上的收尾变快，
  而编码器每秒能编约 50 帧、只收进约 19 帧，算力是够的。先把它当作 CI 虚拟机（没有显卡，软件颜色转换 + 软件编码）的现象，
  等实体机停录那两行（落后毫秒、收进/编出帧数）再决定。类型：**撤回**。

## v2.0.0-alpha.62（2026-12-15）

- v1.5：alpha.61 的 CI 结果：虚拟机每秒只收进约 19 帧，编码器每秒能编 49–58 帧，跟得上；所以每段结束时落后的 1–2 秒
  是编码器固定压着的一批帧（延迟），不是算力不够。试验：直接在编码器上打开它自己的低延迟模式（微软文档里的
  CODECAPI_AVLowLatencyMode，开始写之前通过编码器接口设），开头打印 `encoder low-latency mode: on|not taken`。
  alpha.52 的写入器属性 MF_LOW_LATENCY 没起作用，这次直接设在编码器上。类型：**试验**；没收益就撤回。

## v2.0.0-alpha.61（2026-12-15）

- v1.5：撤回 alpha.60 的自动降帧。CI 结果：降到 30 帧后视频编码仍落后约 2 秒（开声音）/ 1 秒（关声音），每段收尾仍约 4 秒 / 1.6 秒，
  只省了约 10 个百分点 CPU（52% → 40% 单核）。落后的时间和帧率无关，所以“落后多就降帧”判断不了编码器跟不跟得上，
  在显卡编码的电脑上可能白白降到 30 帧。改为停录时打印写入器自己统计的“每秒收进多少帧、编出多少帧”
  （`video frames per second: X taken, Y encoded`），Y 明显低于 X 才是真跟不上。类型：**撤回 + 测量**。

## v2.0.0-alpha.60（2026-12-15）

- v1.5：回放按编码器跟不跟得上自动调帧率。每段结束时视频编码器落后超过 0.5 秒，下一段帧率降四分之一（60→45→33→30，
  最低 30，或你设的更低值）；落后不到 0.1 秒再往回升，最高到你设的帧率。降和升都打印一行。原因：alpha.55–57 查到编码器跟不上时
  写入器会把录制拖住、每段收尾要等 2–4 秒，帧少了收尾就快，也少占 CPU。显卡编码器跟得上时帧率不会动。
  类型：**已实现**；CI 虚拟机（软件编码）上应看到降帧和收尾变快，实体机看停录那一行落后是否接近 0、帧率有没有被降。

## v2.0.0-alpha.59（2026-12-15）

- v1.5：停录时的 `closing a segment` 一行改成写视频编码器在段结束时落后多少毫秒（典型值和最大值，跟得上时接近 0）。
  alpha.56 写的“没编码的帧数”在 CI 上一直是 0，没用；落后的毫秒数才看得出编码器跟不跟得上。实体机清单第 4 项看这一行。
  类型：**测量**。

## v2.0.0-alpha.58（2026-12-15）

- v1.5：撤回 alpha.57。不限速后 CI 虚拟机的软件编码器完全跟不上：段结束时积压到约 150 帧，内存从约 160 MB 涨到 800 MB，
  收尾一段要 40 秒，回放测试失败。结论：原来每段结束时视频落后 1–2 秒、收尾 2–4 秒，是软件编码器跟不上实时、
  写入器限速把录制拖慢后剩下的积压，不是程序的等待。开声音时积压多约 1 秒，原因还没查清。显卡编码器跟得上实时时这项应接近 0，
  实体机看停录时 `closing a segment` 那一行。类型：**撤回**；测量行（alpha.55–56）保留。

## v2.0.0-alpha.57（2026-12-15）

- v1.5：alpha.56 的 CI 结果：每段结束时视频编码器落后约 2 秒（开声音）或约 1 秒（关声音），声音那一路只落后约 0.1 秒；
  收尾时间约是落后时间的 2 倍。试验：关掉写入器的限速（微软文档里的 MF_SINK_WRITER_DISABLE_THROTTLING），看落后和收尾时间是否变小，
  同时看内存有没有因此上涨。类型：**试验**；没收益就撤回。

## v2.0.0-alpha.56（2026-12-15）

- v1.5：alpha.55 的 CI 结果：多出的约 2 秒在每段收尾（Finalize）本身，开声音每段 3.7–4.3 秒、关声音约 1.8 秒，每 10 秒都这样，
  不只保存时。这一版在收尾前读写入器的统计（微软 IMFSinkWriter::GetStatistics），停录时打印每段结束时视频还有几帧没编码、
  落后多少毫秒，看是不是软件编码器跟不上实时、带声音时积压更多。类型：**测量**；不改录制行为。

## v2.0.0-alpha.55（2026-12-15）

- v1.5：`rs-replay stop` 时多打一行：每段收尾（Finalize）通常多少毫秒、最多多少，以及为保存收尾的那几段各多少毫秒。
  用来查开声音时保存多等约 2 秒到底花在编码器收尾上还是别处。类型：**测量**；不改录制行为。

## v2.0.0-alpha.54（2026-12-14）

- v1.5：`rs-replay save` 那一行在拼接耗时后面写出拼接速度（`B ms joining at C MB/s`，文件大小 ÷ 拼接时间）。拼接只是原样抄片段，
  速度就是磁盘的速度：CI 虚拟机在 37–143 MB/s 间跳，所以拼接耗时忽快忽慢；实体机上 C 明显偏低就是回放文件夹所在的盘慢。
  类型：**已实现**；CI 验证打印的速度和文件大小、耗时对得上。

## v2.0.0-alpha.53（2026-12-14）

- v1.5：撤回 alpha.52 的低延迟模式。CI 前后对比，收尾最新片段的时间没有变短（30 秒回放 4.1 → 4.5 秒，5 分钟 4.05 → 4.08 秒，
  2 分钟 1.8 → 2.0 秒），CPU 也没变（约 46–48% 单核）。没有收益就不留。类型：**撤回**；保存慢在虚拟机软件编码器本身，要看实体机显卡编码。

## v2.0.0-alpha.52（2026-12-14）

- v1.5：回放编码打开 Media Foundation 的低延迟模式（MF_LOW_LATENCY，微软文档里的写入器属性，会传给编码器）：编码器不再为重排留帧，
  保存时收尾最新片段要等的更少，压缩率略低。CI 前后对比收尾耗时（alpha.51 起单独写出）。类型：**已实现**；效果以 CI 数字和实体机为准。

## v2.0.0-alpha.51（2026-12-14）

- v1.5：`rs-replay save` 的耗时拆成两段：收尾正在录的片段（等编码器写完）和拼接片段。CI 上 30 秒回放的 4.6 秒里只有 0.5 秒是拼接，
  所以慢在软件编码器收尾，不在拼接；实体机用显卡编码时看第一段是否降下来。类型：**已实现**；CI 验证（两段相加等于总数）。

## v2.0.0-alpha.50（2026-12-14）

- v1.5：`rs-replay save` 的输出写上存了多少秒画面和 METRICS.md 第 4 节的保存耗时目标（30 秒 ≤ 2 秒，5 分钟 ≤ 10 秒，中间按比例），
  达到写 met。类型：**已实现**；CI 验证（结论和数字一致）；实体机的数字以你的电脑为准。

## v2.0.0-alpha.49（2026-12-14）

- v1.4：`rs-display watch` 的切换结论行写上 METRICS.md 第 3 节的目标：桌面已是游戏分辨率时，Alt+Tab 不应改动任何显示器
  （没改写 met，改了写 not met 和最慢多久稳定）。METRICS.md 的“超过噪声”改成和 `rs-bench ab` 一样的判法（差大于组内最大减最小）。
  类型：**已实现**；CI 验证格式，实际结论待实体机。

## v2.0.0-alpha.48（2026-12-14）

- `frames.cmd` 的结果放进 frames 文件夹；`baseline.cmd` 把它们一起打包，并且 a 开头（不开）和 b 开头（开）的都在时，
  自动跑 `rs-bench ab` 写出 ab.txt。会话、回放开/关的 A/B 只要按 a1–a3、b1–b3 起名，最后发一个 zip。类型：**已实现**；CI 验证。
- 第二组测试放子文件夹：`frames replay\a1` 存到 frames\replay，baseline 对它单独比较，写 ab-replay.txt（会话和回放两组 A/B 不混）。CI 验证。

## v2.0.0-alpha.47（2026-12-14）

- v1.3：`rs-session run 游戏.exe --eco-list history`（`auto` 也可以）直接用 `rs-session history` 给出的名单，开局时打印用了哪些。
  类型：**已实现**；CI 验证（第二局从历史里拿到 CPU 占用程序并在整局降级、结束后还原）；帧时间收益待实体机。

## v2.0.0-alpha.46（2026-12-14）

- v1.4：`rs-display watch` 结束时多一行 `second screen: ...`，直接按你的验收写副屏（主屏以外的屏）有没有黑过：
  没黑过写 target met（只代表信号没断，不黑只卡要看录屏），黑过写是哪块、几次、not met；只接一块屏时写这次查不了。
  类型：**已实现**；CI 验证（单屏的提示）；双屏结论待实体机。

## v2.0.0-alpha.45（2026-12-14）

- v1.5：`rs-replay stop` 的自身开销那一行末尾直接写 METRICS.md 第 4 节两项目标达到没有（CPU ≤ 一个核的 5%，内存最高 ≤ 150 MB）。
  FPS 损失仍要用 frames.cmd 做开/关录制的 A/B。类型：**已实现**；CI 验证（结论和数字一致；CI 上开声音的 5 分钟内存超 150 MB，会写 not met）。

## v2.0.0-alpha.44（2026-12-14）

- 套件加 `frames.cmd`：`frames a1` 用 PresentMon（2.x 命令行版，放在套件文件夹或 PATH 里）录 Valorant 60 秒，存 a1.csv 和帧时间 a1.json；
  `frames b1 游戏.exe 90` 换游戏和时长。游戏没开、找不到 PresentMon 会直接说。A/B 6 次不用每次敲长命令。只读。
  类型：**已实现**；CI 只验证用法和没有 PresentMon 时的提示，真实录制待实体机。

- 修正：baseline.cmd 的套件校验改用 .NET 直接算 SHA-256。从 PowerShell 7 窗口里运行时，旧写法的 Get-FileHash 可能加载不了
  （CI 日志里出现过），会把好文件报成不匹配。CI 加了检查：baseline.cmd 输出里不能有“is not recognized”。

## v2.0.0-alpha.43（2026-12-14）

- `rs-bench targets <原版文件夹> <新文件夹>`：按 METRICS.md 第 1 节逐项写出空闲目标达到没有（进程数 ≤ 60%，线程、句柄、已提交、
  已用内存、运行服务 ≤ 70%，空闲 CPU ≤ 0.5% 且不升，DPC+中断不升，开机不慢），最后一行写达到几项。
  第二次 `baseline.cmd` 会把它附在 diff-vs-baseline.txt 末尾。一对快照只是参考，要重复 3 次。类型：**已实现**；CI 验证（输出格式；数值待实体机）。

## v2.0.0-alpha.42（2026-12-14）

- `baseline.cmd 改后` 这类第二次快照：如果旁边已有第一次的 baseline 文件夹，自动跑 `rs-bench diff baseline 改后`，
  结果 diff-vs-baseline.txt 放进同一个 zip。改前改后的对比不用自己敲命令。类型：**已实现**；CI 验证（第一次不生成，第二次生成并含 4 行运行差异）。

## v2.0.0-alpha.41（2026-12-14）

- v1.2：`rs-bench all`（也就是 `baseline.cmd`）多写一个 not-microsoft.txt：正在运行、不是微软的驱动和服务，每行写厂商和文件。
  精简前先看这张短表，比翻 drivers.json / services.json 快。只读，不改任何东西。类型：**已实现**；CI 验证（数量和 JSON 一致，不含微软项）。

## v2.0.0-alpha.40（2026-12-14）

- v1.4：`rs-display watch` 打印的每一行同时写进 `%LOCALAPPDATA%\WinRust\display-watch.txt`（每次运行重新开始，按 Ctrl+C 结束也保留），
  `baseline.cmd` 会把它一起打包。Alt+Tab 测试完不用复制终端输出。类型：**已实现**；CI 验证。

## v2.0.0-alpha.39（2026-12-14）

- `baseline.cmd` 先用 KIT.txt 里的 SHA-256 核对套件里每个程序，结果写进 zip 的 kit-check.txt 并显示在屏幕上：
  下载坏了或被改过会直接写出是哪个文件。类型：**已实现**；CI 验证。

## v2.0.0-alpha.38（2026-12-14）

- `rs-bench ab` 直接吃 PresentMon 的 csv：`rs-bench ab a1.csv a2.csv a3.csv vs b1.csv b2.csv b3.csv --app 游戏.exe`，
  不用先一个个转成 json。类型：**已实现**；CI 验证（10 ms 一帧对 8 ms 一帧，判为大于波动）。

## v2.0.0-alpha.37（2026-12-14）

- v1.5：`rs-replay save 30s` 只存缓冲里最后 30 秒（30 秒到录制时设的 `--len` 之间都行）。可以一直留 5 分钟，
  平时只存一段短的，不用重启录制。热键照旧存满 `--len`。类型：**已实现**；CI 验证（5 分钟和 2 分钟缓冲里各存一次 30 秒）。

## v2.0.0-alpha.36（2026-12-14）

- `rs-bench diff <文件夹A> <文件夹B>` 比较驱动和服务时，除了数量，还按名字列出“只在 A 里运行”和“只在 B 里运行”的
  （各最多 40 个）。方式 B 比较原系统和镜像、或者 rs-tune 前后，能直接看到少了哪些服务和驱动。类型：**已实现**；CI 验证。

## v2.0.0-alpha.35（2026-12-14）

- 新命令 `rs-bench ab a1.json a2.json a3.json vs b1.json b2.json b3.json`：每边跑几次（比如 PresentMon 3 次不开、3 次开），
  每一项给出两边平均、变化百分比和每边自己的波动（最大减最小），变化比波动大才写 `bigger than the spread`。
  实体机第 3、4 项“开/不开”的判断不用手算。类型：**已实现**；CI 验证。

## v2.0.0-alpha.34（2026-12-14）

- `baseline.cmd` 的 zip 里多了：`rs-session history` 的汇总，以及已有的 session-report.txt、session-history.txt、
  上一次回放保存的结果（有就带上，没有就跳过）。做完实体机测试再跑一次 `baseline.cmd 改后`，一个 zip 就把要发我的都带上了。
  类型：**已实现**；CI 验证。

## v2.0.0-alpha.33（2026-12-14）

- v1.3：新命令 `rs-session history`（只读）。看 session-history.txt 里最近 20 局，列出在至少一半的局里后台占用
  一个核 1% 以上的程序、出现几局、平均多少，并给出 `--eco-list` 建议名单（反作弊、声音、语音、显卡程序不会出现在名单里）。
  比只看最后一局更可靠。类型：**已实现**；CI 验证。

## v2.0.0-alpha.32（2026-12-14）

- v1.5：内存走势那一行末尾加上“涨得最多的一次：+X MB，大约第 N 秒”，录 5 分钟时能看出是慢慢涨还是某一刻跳一下。
  alpha.31 的改动没有消除 CI 上带声音 5 分钟录制约 3.5 分钟处的上跳（+57 MB），不录声音时没有；这一行用来定位。
  类型：**已实现**；CI 验证。

## v2.0.0-alpha.31（2026-12-14）

- v1.5：rs-replay 的声音回环整次录制只建一个设备枚举器。没有声音设备时（拔了耳机、CI）每 2 秒重试一次，
  以前每次重试都新建一个。CI 上：带回环重试的 5 分钟录制，私有内存约 3.5 分钟处上跳约 60 MB 不回落；
  不录声音的 5 分钟录制没有（alpha.30）。这次改完 CI 再跑带回环的 5 分钟看是否还跳；原因未确认。
  类型：**已实现**；CI 验证。

## v2.0.0-alpha.30（2026-12-14）

- v1.5：内存走势改在每个片段的一半处取样。alpha.28 在新片段开头取，那时旧片段还在收尾，两个编码器同时在内存里，
  数偏高（CI 上首分钟 185–196 MB，中段只有约 160 MB）。CI 的 5 分钟录制改成不录声音、2 分钟录制走真实声音回环，
  用来分清 CI 上约 3.5 分钟处内存上跳约 60 MB 是声音回环反复重试造成的，还是视频路径。类型：**已实现**；CI 验证。

## v2.0.0-alpha.29（2026-12-14）

- v1.5：rs-replay 开头的 `encoder:` 行不再是 `? (software) -> ? (software)`。微软自带的转换器没有名字，现在按类别写
  `colour converter` / `video encoder`；显卡编码器照旧显示厂商名和 `(hardware)`。实体机第 4 项一眼能看出是不是显卡在编码。
  类型：**已实现**；CI 验证这一行里有编码器。

## v2.0.0-alpha.28（2026-12-14）

- v1.5：rs-replay 每开一个新的 10 秒片段记一次自己的内存，停止时多打印一行
  `memory while recording …: 第一分钟 A MB，最后一分钟 B MB，+/-差值；最高 H MB`，直接回答“录 5 分钟内存是不是一直涨”。
  原来那行的 “MB now” 改成 “MB at stop”：那个数是停下、编码器关掉之后量的，不代表录制时的占用。
  起因：CI 上 5 分钟那次录制时私有内存在约 3.5 分钟处从约 168 MB 跳到约 235 MB 后不再变（软件编码器）；实体机上用这一行看是不是也这样。
  类型：**已实现**；CI 验证这一行和样本数。

## v2.0.0-alpha.27（2026-12-14）

- 套件多一个 `baseline.cmd`：以管理员运行，只读，一次拍下这台电脑的开机时间、空闲占用、驱动、服务、反作弊前提
  （rs-tune check）、显示器（rs-display status）、rs-vhd 状态，打包成一个 zip 发我。`baseline.cmd 改后` 再拍一份，
  `rs-bench diff baseline 改后` 对比。类型：**已实现**；CI 在 Windows 上跑一遍并检查 zip 里的文件。

## v2.0.0-alpha.26（2026-12-14）

- v1.3：每局的后台 CPU 报告同时追加到 `%LOCALAPPDATA%\WinRust\session-history.txt`，保留最近 20 局，最新的在最上面，
  每局一行 `== 日期 时间 游戏`。决定 `--eco-list` 时可以看多局，不只看最后一局。类型：**已实现**；CI 验证。

## v2.0.0-alpha.25（2026-12-14）

- `rs-bench frames` 多给 `input_latency_ms`：PresentMon 2.x 的 AllInputToPhotonLatency（或 ClickToPhotonLatency）平均，
  只算带输入的帧；CSV 里没有这一列就是 null。METRICS 的“输入延迟”从此有数。类型：**已实现**；CI 用已知 CSV 验证。
- `rs-vhd status` 会写出“下一次重启会进游戏系统”（`next` 设了还没用掉时；要管理员才能看到）。CI 验证。

## v2.0.0-alpha.24（2026-12-14）

- v2.0 和现有 Windows 11 共存：`rs-vhd next --yes`（管理员）让**只有下一次重启**进 WinRust 游戏系统，再重启就回到原来的默认系统；
  开机菜单的默认项、顺序都不变。加 `--restart` 直接重启。`rs-vhd remove` 会顺带清掉还没用掉的这次设置。
  类型：**已实现**；CI 验证设置、默认项不变、remove 后启动配置和原来完全一样，真的重启进去待实体机。

## v2.0.0-alpha.23（2026-12-14）

- v1.4：`rs-bench frames` 多给三项：每种 PresentMode 的帧占比（`present_modes`）、经桌面合成器（Composed）的帧占比
  （`composed_pct`），和平均显示延迟（`display_latency_ms`）。你要的独占全屏 4:3 拉伸是否真的没走 DWM，看 composed_pct 是否接近 0。
  类型：**已实现**；CI 用已知 CSV 验证，真实游戏数据待实体机。
- 修：`rs-bench` 读注册表展开后的字符串时可能带出多余字符（CI 上 RpcSs 的 DLL 路径），现在截到第一个空字符。

## v2.0.0-alpha.22（2026-12-14）

- v1.5：`rs-replay` 停止时多打一行它自己的开销：整段录制用了多少 CPU 时间（占一个核心的百分比）、现在和最高的内存。
  和游戏帧时间（PresentMon）一起，就是“开/关录制”对比要的数。类型：**已实现**；CI 验证有这一行，真实显卡编码器的数待实体机。

## v2.0.0-alpha.21（2026-12-14）

- v1.2：`rs-bench services`，和 drivers 一样只读：列出开机启动或正在运行的服务、启动类型、程序文件和厂商，
  跑在 svchost 里的服务记它真正的 DLL（Parameters\\ServiceDll），不是 svchost.exe；非微软的排前面。
  `rs-bench all` 多出 services.json，`rs-bench diff` 也比较它。精简服务之前先用它在你的电脑上拿到数据。
  类型：**已实现**（只读）；CI 验证运行数和 Windows 自己的一致、RpcSs 记到 rpcss.dll。

## v2.0.0-alpha.20（2026-12-14）

- `rs-bench diff <文件夹A> <文件夹B>`：两次 `rs-bench all` 的结果文件夹直接对比（idle、boot、drivers 三个文件逐项给前后和变化百分比），
  比如同一台电脑上原版 Windows 和 WinRust 镜像各跑一次 `rs-bench all`，一条命令出对比表。类型：**已实现**；CI 验证。

## v2.0.0-alpha.19（2026-12-14）

- v1.3：session-report.txt 最后一行直接给下一局可用的 `--eco-list`：本局占一个核心 1% 以上、又不在保留名单
  （反作弊、声音、语音、显卡驱动、系统进程）里的程序，最多 5 个。只是建议，要不要加由你定。类型：**已实现**；CI 验证（模拟的占 CPU 程序被列出）。

## v2.0.0-alpha.18（2026-12-14）

- v1.4：`rs-display watch` 结束时直接给结论。每块屏一行：`never went black`，或 `went black N time(s)`（信号变了几次，
  就是黑/闪了几次）；再一行：几次程序切换动了显示配置，最慢的一次切换后多少毫秒才稳定（只算切换后 3 秒内、下一次切换之前的变化）。
  你验收副屏不闪时，看副屏那一行就行，不用自己数 SIGNAL 行。类型：**已实现**；CI 验证有结论行，真实 Alt+Tab 待你的录屏。

## v2.0.0-alpha.17（2026-12-14）

- v1.1 第三步：`--trim` 多删 4 个微软自己列为弃用的预装应用：地图（2025 年 4 月弃用）、提示（2023 年 11 月）、
  Cortana（2023 年 6 月）、3D 查看器（2026 年 7 月从商店下架）。来源：learn.microsoft.com 的 Deprecated features。
  新一点的镜像里可能本来就没有，没有就跳过。VBScript、Telnet 等也在弃用清单上，但可能有老安装程序要用，先不动；
  家长控制（Family Safety）也在清单上，不替你决定，保留。类型：**配置/离线**；CI 验证名单解析，真实镜像待实体机第 8 项。

## v2.0.0-alpha.16（2026-12-14）

- 实体机测量一条命令：`rs-bench all [秒数] [--out 文件夹] [--label 名字]` 把驱动清单、开机时间（管理员终端才有，
  否则跳过并说明）和空闲 60 秒的快照写进同一个文件夹，测完把文件夹发我就行。只读。类型：**已实现**。CI 验证三个文件都在、能解析。

## v2.0.0-alpha.15（2026-12-14）

- v1.3 第三步，按报告动手：`rs-session ... --eco-list a.exe,b.exe` 让你点名的程序在整局游戏里都进效率模式
  （EcoQoS + 最低优先级），不管它当时忙不忙；名单从 alpha.9 的 session-report.txt 里挑。切到前台的会立刻恢复，
  游戏结束全部还原。反作弊、声音、语音（Discord 等）、显卡程序即使写了也不动，并打印出来。类型：**已实现**。
  CI 验证：点名的安静程序游戏中是 Idle、结束后还原，audiodg.exe 被拒绝。帧时间收益待实体机第 3 项。

## v2.0.0-alpha.14（2026-12-14）

- v2.0 “可重复部署”：`rs-vhd create --wim <install.wim> --on <分区> --like <旧的 build.txt>` 照着之前那次的
  build.txt 再做一遍：版本号（index）、`--trim`、`--setup` 档位、`--host-drivers` 自动带上（命令行写了的以命令行为准），
  而且先核对 install.wim 的 SHA-256 和 build.txt 的 source 行一样，不一样就拒绝。换电脑或删掉重做都能得到同样的镜像。
  用驱动文件夹做的会提示再给一次 `--drivers <文件夹>`（build.txt 不记路径）。类型：**已实现**。CI 验证：选项带上、
  换一个镜像被拒绝（都是试运行，不加 --yes）。
- rs-replay 每帧耗时一行：p99 超过 20 ms 时写“over 20”，不再显示成 20.05。

## v2.0.0-alpha.13（2026-12-14）

- v1.4：`rs-display watch` 同时记下每次切到前台的程序，以及它的窗口是不是盖满整块屏（`covers \\.\DISPLAY1` 就是全屏游戏）。
  这样每次 Alt+Tab 和哪块屏信号变了排在同一条时间线上，能直接看出副屏黑一下是不是 Alt+Tab 引起的。
  用系统的前台切换通知（SetWinEventHook），不轮询。类型：**已实现**（诊断）。CI：显示变化照旧必须记到；
  前台程序那几行 CI 虚拟机不一定给，只打印不强制，**待实体机第 1 项**。

## v2.0.0-alpha.12（2026-12-14）

- v2.0 “可重复”：`build.txt` 多记一行 `source <大小> <SHA-256>`，是做这个 VHDX 用的官方 install.wim 本身的指纹。
  `rs-vhd verify --wim <install.wim>` 额外核对镜像是不是用这个文件做的；同一个 ISO 做两次，两份 build.txt 的 source 行一样。
  计算 SHA-256 改成每次读 1 MB，几 GB 的 WIM 也不占内存。类型：**已实现**。CI 验证：source 行和 Get-FileHash 一致，
  同一个 WIM 通过，换一个文件报“made from another image”。

## v2.0.0-alpha.11（2026-12-14）

- v1.5 第二步，回放录制每帧花多少：`rs-replay` 停止时打印“每帧交给编码器用了多久”（平均、p99、最大）和捕获重开了几次
  （大于 1 次说明切分辨率、全屏切换或锁屏让它重新开始）。用固定大小的计数表，录几个小时也不多占内存。
  这是录制程序自己的开销；对游戏帧时间的影响仍然用 PresentMon 开/关录制对比。类型：**已实现**（测量）。
  CI 验证这一行出现、帧数对得上（CI 是软件编码器，数字不代表你的显卡）。

## v2.0.0-alpha.10（2026-12-14）

- v1.2 驱动部分的“先测量”：`rs-bench drivers [--out f]`，只读列出开机启动或正在运行的每个驱动：启动方式、是否在运行、
  文件、厂商（读文件自带的版本信息）。非微软的排前面（显卡、反作弊、RGB、VPN 这类）。之前路线图写“驱动按实测数据再定”，
  这就是那份数据。不改任何东西。类型：**已实现**（测量）。CI 验证：运行中驱动数和 Windows 自己的统计一致、ACPI 认对。
- 实体机：管理员跑一次 `rs-bench drivers --out drivers.json` 发我，再决定镜像里哪些驱动不装（Vanguard 的 vgk 一律不动）。

## v2.0.0-alpha.9（2026-12-14）

- v1.3 第二步，“按实测决定游戏时暂停什么”的数据来源：每次 rs-session 会话结束，打印并写进
  `%LOCALAPPDATA%\WinRust\session-report.txt`：游戏期间后台一共用了多少 CPU、最忙的 10 个程序各用多少、
  哪些是游戏开始后才启动的（比如更新程序）。只在开始和结束各取一次快照，游戏进行中不多占资源；
  中途启动又退出的程序看不到。类型：**已实现**（测量）。CI 验证：占满一核的测试程序排第一。
- 实体机第 3 项做完把这个文件一起发我，下一步暂停/降级哪些后台就按它来定。

## v2.0.0-alpha.8（2026-12-14）

- v2.0 第五步，第二个系统第一次开机就有显卡、网卡驱动：`rs-vhd create --host-drivers` 用 DISM 把这台电脑装的第三方驱动
  （`/Online /Export-Driver`）导出到临时文件夹，离线加进镜像（`/Image /Add-Driver /Recurse`），然后删掉临时文件夹；
  `--drivers <文件夹>` 加你自己下的驱动包。`build.txt` 记一行 `drivers host|folder`。只用微软自己的 DISM 命令，不改驱动本身。
  类型：**已实现**；CI 只验证计划里有这一步、文件夹不存在会拒绝（CI 的测试镜像不是真 Windows，加不了驱动）。**加进去的驱动能不能用，待实体机第 8 项。**

## v2.0.0-alpha.7（2026-12-14）

- v1.4 第二步，查副屏闪的原因：`rs-display watch [--secs N]`。开着它去游戏里 Alt+Tab，每次显示配置变化打一行：时间、哪块屏、变了什么
  （信号、桌面大小、位置、缩放）。**信号变了就是那块显示器黑一下**；只有桌面或位置变不会黑屏。这样副屏闪不闪、为什么闪，
  有了录屏之外的客观记录：有信号变化说明 Windows 在切换时动了整个显示配置；没有信号变化但录屏里还闪，就是合成器（DWM）的问题，走另一条路查。
  用一个隐藏窗口收 `WM_DISPLAYCHANGE`，没有变化时不占 CPU。类型：**已实现**（诊断工具）。
- CI 验证：watch 开着时 set 4:3 再 restore，两次变化都记下，20 秒内 CPU 不到 1 秒。**你的屏幕上的结果，待实体机第 1 项。**

## v2.0.0-alpha.6（2026-12-14）

- 实体机测试一次下载：CI 多出一个 **`winrust-game-kit`** 包，只在构建和外壳测试都通过后生成。里面是全部 rs-* 程序、
  CI 测过的 WinRust plugin-launcher.exe（固定版本，插件都内嵌）、实体机测试清单，和写着版本与每个文件 SHA-256 的 `KIT.txt`。
  以前要自己按 shell-swap.md 构建 WinRust 才能做第 2、5、7、8 项，现在解压就能做。类型：**已实现**（打包）。

## v2.0.0-alpha.5（2026-12-14）

- v2.0 “可校验”：`build.txt` 里每个程序除了大小，还记 SHA-256（用 Windows 自己的 BCrypt 算，不加依赖），
  启动器 plugin-launcher.exe 也记。新命令 `rs-vhd verify`：**只读**挂上做好的 VHDX，逐个核对程序的大小和 SHA-256，
  精简过的要有精简记录，`--setup` 的要有首次登录任务和 SetupComplete.cmd 那一行；全对返回 0，否则逐条列出问题、返回 1。类型：**已实现**。
- 用法：做好镜像后、打包前、或者在另一台电脑上从 WIM 部署后，各跑一次 `rs-vhd verify`，确认镜像里就是 build.txt 写的那些程序。
- CI 验证：新镜像 verify 通过，SHA-256 和 PowerShell 的 Get-FileHash 一致；往镜像里的 rs-vhd.exe 加一个字节后，verify 返回 1 并点名它。

## v2.0.0-alpha.4（2026-12-14）

- v1.1 第二步，离线关掉/删掉旧组件：`--trim` 在删预装应用之后，还在镜像里关掉 **Windows PowerShell 2.0** 引擎（可选功能，
  只关不删文件，“启用或关闭 Windows 功能”里能再打开），删掉 **步骤记录器** 和 **写字板**（按需功能，“设置 > 可选功能”里能装回）。
  只收微软自己列为“已弃用/已移除”的：PowerShell 2.0（1709 起弃用，2025 年 8 月起 24H2 不再带）、步骤记录器（2023 年 11 月弃用）、
  写字板（24H2 起移除，只有旧镜像里还有）。来源：learn.microsoft.com 的 Deprecated features / Removed features 两页。
  数学输入面板、工作文件夹、XPS 打印机找不到微软的弃用说明，**不删**。镜像里没有的就跳过；关掉的写进 `WinRustGame-trim.txt`。类型：**配置（离线）**。
- 收益预期很小（少几个旧组件和一个旧的 PowerShell 引擎），主要是减少不用的旧东西；不宣称性能提升。
- CI 验证：解析 DISM 输出的单元测试；在 CI 机上只读跑一次 `dism /Online /Get-Features` 和 `/Get-Capabilities`，确认输出格式和解析的一致。
  **真实 Windows 11 镜像里的效果，待实体机第 8 项。**

## v2.0.0-alpha.3（2026-12-14）

- v2.0 第三步，第一次登录自动装好环境：`rs-vhd create ... --trim --setup recommended --yes`（`--setup` 包含 `--tools`）。
  镜像里多放 WinRust 的 plugin-launcher.exe 和一个计划任务定义；Windows 第一次开机做完初始设置时运行
  `Windows\Setup\Scripts\SetupComplete.cmd`，它注册这个任务；**第一个管理员第一次登录**后 1 分钟，任务以这个用户、提权运行
  `rs-env firstlogon recommended`：先删掉任务自己（所以只跑一次），再 `rs-env install recommended --yes`，输出写在
  `C:\WinRustGame\first-logon.log`。不用敲任何命令；还原照旧 `rs-env restore --yes`。类型：**已实现**。
- 为什么放在登录时而不是开机时：WinRust 的外壳按用户设置（HKCU），开机时还没有用户。管理员组按 SID 写，任何语言的 Windows 都对。
- CI 验证：镜像里有启动器、任务定义、SetupComplete.cmd 那一行和 build.txt 的 `setup recommended`；把镜像里的任务定义在 CI 机上注册一次，
  任务计划程序接受，读回是登录触发、管理员组、最高权限、命令对；`rs-env firstlogon` 先删任务再安装（已装时拒绝）。
  **真正的第一次开机和登录，待实体机第 8 项。**

## v2.0.0-alpha.2（2026-12-13）

- v2.0 第二步，打包成可部署的 WIM：`rs-vhd capture --out D:\winrust-game.wim --yes` 把做好的 VHDX（精简过、带程序、**还没开过机**）
  用 DISM 打包成一个 WIM。以后在任何电脑上 `rs-vhd create --wim D:\winrust-game.wim --index 1 --on D: --yes` 就得到同一个精简系统，
  不用再 `--trim`、不用原版 ISO。类型：**已实现**。
- 只打包没开过机的系统：镜像的 `\Users` 里有登录过的用户文件夹就拒绝（开过机的 Windows 绑定了第一台机器，要先 sysprep，这里不做）。
- CI 验证：打包出的 WIM 只有一个镜像、名字对、里面有测试文件和 build.txt；在镜像里放一个用户文件夹后，打包被拒绝并写明原因。

## v2.0.0-alpha.1（2026-12-13）

- v2.0 第一步，可重复部署的镜像：`rs-vhd create --wim <你的 ISO 里的 install.wim> --on D: --index <版本> --trim --tools --yes`
  一条命令得到同样的镜像：固定 VHDX → 写入官方镜像 → 离线删 13 个预装应用 → 离线写入推荐档的服务和策略 → 把 rs-* 程序复制进镜像的
  `\WinRustGame` 文件夹，并写下 `build.txt`（rs-vhd 版本、镜像文件名和版本号、是否精简、每个程序和大小）。第一次开机后在那个文件夹里
  `rs-env install` 就是完整环境。类型：**已实现**。
- CI 验证：在小测试镜像上 `--tools` 后，挂载 VHDX 能找到 rs-vhd.exe 和内容正确的 build.txt。
- 还没做（v2.0 后面几步）：第一次开机自动装好环境、把调好的系统再打包成可直接部署的 WIM。**整套镜像能否启动、Vanguard，待实体机第 8 项。**

## v1.5.0（2026-12-13）

- 回放关键帧按时间来：每 2 秒请编码器出一个关键帧（`CODECAPI_AVEncVideoForceKeyFrame`，微软 H.264 编码器和显卡厂商的编码器都支持）。
  以前用编码器自己的间隔，按帧数算，而桌面复制只在画面变化时出帧，间隔可能从 2 秒到几分钟不等；保存时从“长度之前最近的关键帧”开始，
  所以存出来最多会多出一个 10 秒片段。现在最多多约 2 秒。启动时打印 `key frames: every 2 s`，编码器不支持就照旧并写明。类型：**已实现**。
- 编码一直是 Media Foundation，有显卡编码器（NVENC / AMF / Quick Sync）时帧不离开显存；启动时打印实际用的编码器和它是硬件还是软件。
- CI 验证（软件编码器）：30 秒 / 2 分钟 / 5 分钟三档，保存长度不超过设定 +3 秒，关键帧数量符合每 2 秒一个。
  **显卡编码器的实际路径、录制时对游戏帧时间的影响，待实体机（测试清单回放那一项）。**

## v1.4.0（2026-12-13）

- 4:3 拉伸和游戏会话连起来：`rs-session run VALORANT-Win64-Shipping.exe --display 1280x960 --all` 在游戏**进程一启动、还没进全屏**
  时就把主屏桌面设成 1280x960 拉伸（rs-display 的做法：信号仍是原生分辨率和刷新率，副屏信号不动），游戏退出就还原。
  自动模式写法 `rs-session auto --all --display VALORANT-Win64-Shipping.exe=1280x960`（可以写多个游戏）。
  这样游戏进独占全屏时分辨率已经一致，不会再切一次模式，Alt+Tab 也不会。类型：**已实现**。
- 改桌面这一步先记进会话状态文件；会话被强关后 `rs-session restore` 也会把显示改回去。
- CI 验证：假游戏启动后桌面是设定的尺寸，退出后显示配置和之前完全一样，状态文件清掉。
  **拉伸是否铺满、Alt+Tab 主屏黑多久、副屏闪不闪，仍然只能看你的录屏（测试清单第 1 项）。**

## v1.3.0（2026-12-13）

- 后台进程管理改成自动：`rs-session auto --all` 不用写游戏名，常驻后台，每 2 秒问一次 Windows 前台是不是独占全屏的 Direct3D 程序
  （`SHQueryUserNotificationState`，系统勿扰模式用的同一个接口）；是就给那个程序开会话（效率模式压后台、精简外壳、内存待机列表），
  它退出就全部改回，再等下一个游戏。`--borderless` 把无边框全屏也算上（Windows 分不清它和全屏视频，所以默认不算）。
  保留名单（反作弊、语音、录屏、显卡面板、系统进程）和资源管理器永远不会被当成游戏。类型：**已实现**。
- CI 验证：判断规则的单元测试；虚拟机上没有全屏程序，`auto` 空等 20 秒不开会话、不留状态文件，CPU 和内存占用写进 CI 摘要。
  **Valorant 独占全屏能否被认出、帧时间收益，待实体机。**

## v1.2.0（2026-12-13）

- 精简服务和启动链（镜像部分）：`rs-vhd create ... --trim` 在删完预装应用后，把 rs-tune“推荐”一档的服务启动方式和后台策略
  **离线写进 VHDX 里的注册表**（加载镜像的 SYSTEM/SOFTWARE 配置单元，写完立刻卸载）。也能单独用：`rs-vhd tune-image <已挂载镜像的盘符> --yes`。
  每一项和理由同 [docs/trim2.md](docs/trim2.md)，没有新加任何没依据的注册表项。类型：**配置（离线）**，已实现。
- CI 验证：用 CI 机器自己的 SYSTEM/SOFTWARE 副本当“镜像”，干跑不改；写入后 6 个服务（dmwappushservice、wisvc、RemoteRegistry、
  edgeupdate、edgeupdatem 禁用，TrkWks 改手动）和 3 条策略都对；**运行中的系统一项没变**，配置单元没有留在加载状态。
  第一次跑有个服务的注册表项拒绝写入（权限比管理员还严），改成按备份/还原权限写之后通过。
- 新的只读测量 `rs-bench boot`：读 Windows 自己的开机诊断日志，给出上次开机总耗时、主路径、开机后阶段，以及 Windows 标记为拖慢开机的
  应用、驱动、服务（按拖慢时间排序）。CI 验证解析；CI 用的 Windows Server 没有这个日志（工具会写明 absent），真实数字要你在实体机上跑。
- **驱动没有动**：Windows 只加载硬件存在的驱动，凭推测删驱动没有收益还可能开不了机。先用 `rs-bench boot` 在你的机器上看哪些真的拖慢，
  再按数据决定。

## v1.1.0（2026-12-13）

- 离线移除不必要的组件（第一步：预装应用）：`rs-vhd create ... --trim` 在 VHDX 里、**第一次开机前**用 DISM 离线删掉 13 个预装应用：
  资讯、天气、纸牌、便笺、反馈中心、Microsoft 365 入口、Clipchamp、Copilot、Teams、To Do、新版 Outlook、快速助手、录音机。
  **每一个都在微软自己的“预装商店应用移除策略”清单上**（Windows 11 25H2）；商店、Xbox、游戏栏、照片、画图、记事本、计算器、
  终端、截图、相机、媒体播放器都保留。删掉的写进 VHDX 根目录的 `WinRustGame-removed-apps.txt`，都能从商店装回。不碰当前系统。
- 类型：**配置（离线）**，已实现。CI 验证：干跑列出清单；DISM 列表格式和解析一致；镜像里没有 Windows 时 `--trim` 失败，不加启动项，
  `rs-vhd remove` 把半成品清干净。**在真实 Windows 11 镜像上删除这一步，CI 没跑**（微软的评估版镜像要先注册才能下载），
  第一次真正执行是你在实体机上做第 8 项时。
- 可选功能、服务、驱动、启动链放在 v1.2。

## v0.15.0（2026-12-13）

- 方式 B：`rs-vhd`。第二个 Windows 11 装在固定大小的 VHDX 里**原生启动**（不是虚拟机，内核、驱动、DirectX 都是原样），
  现有系统一点不改。**已实现；CI 验证创建和删除；能否启动、Vanguard 待实体机。** 评估和限制见 [docs/mode-b.md](docs/mode-b.md)。
- `rs-vhd check --on D:`：列出版本、固件、Secure Boot、该分区的 BitLocker 状态和剩余空间；分区加密了就拒绝（**从不替你关 BitLocker**）。
- `rs-vhd create --wim <你自己的官方镜像> --on D: --index <版本> --yes`：固定大小 VHDX（默认 128 GB）→ DISM 写入镜像 →
  用 `bcdedit /copy` 只加一条启动项、放在最后；默认系统、UEFI 启动顺序、EFI 分区里的启动文件都不动（不用 bcdboot）。
- `rs-vhd remove --yes`：只删它自己记下的那条启动项和那个文件。
- CI：干跑不改；2 GB VHDX 创建、写入、加启动项约十几秒，镜像在 VHDX 里，默认启动项没变；重复创建被拒；删除后启动配置和之前完全一样。

## v0.14.0（2026-12-13）

- 整套环境一条命令：`rs-env install [档] --yes` 依次调用 `rs-tune` 和 WinRust 安装程序，装上精简、外壳、rtaskmgr、rust-settings
  （`--search` 另装 rust-search）；`rs-env restore --yes` 按相反顺序全部还原。**已实现；收益待实体机。** 见 [docs/env.md](docs/env.md)。
- 只还原自己装的：之前就有的插件和 `rs-tune` 改动不碰；不用 WinRust 的 `rollback`（会卸掉所有插件），不传 `--lang`（会改界面语言）。
- 装之前和之后各跑一次 `rs-tune check`，反作弊前提被改坏就报错。
- **修正（重要）**：rs-tune 的日志原来放在 `Program Files\WinRust\journal`，而 WinRust 卸掉最后一个插件时会删掉整个
  `Program Files\WinRust`，之后 `rs-tune restore` 找不到日志、什么都没还原。日志改到 `Program Files\WinRust Game\journal`，
  rs-tune 启动时会把旧位置的日志挪过来；没有日志时 `restore` 明说“没有可还原的”，不再说“全部还原”。
- CI：干跑不改任何东西；装上用 12 秒（6 个服务、WinRust 的 5 个计划任务、3 个策略、4 个插件、任务管理器重定向、外壳），
  还原用 50 秒，还原后 259 个服务、全部计划任务、策略、Winlogon、插件列表逐项和原来一致。
- CI 脚本修正：比较函数原名 `Diff`，在 PowerShell 里是 `Compare-Object` 的内置别名，别名优先，之前几轮的“装上改了什么 /
  还原后是否一致”其实没在比。改名后重跑才算真正验证（上一条就是改名后的结果）。
- 还原后如果任务栏还没回来（WinRust 外壳把 Explorer 关了，CI 上就是这样），`rs-env restore` 会提示注销再登录一次；
  Winlogon 的值已经还原，登录时 Explorer 就回来。

## v0.13.0（2026-12-12）

- 组件替换 2：任务管理器用 WinRust 的 **rtaskmgr-win32**，设置用 **rust-settings**。**已实现（WinRust 的插件）；游戏内和 Vanguard 待实体机。**
  见 [docs/components.md](docs/components.md)。
- CI 新增对比：系统任务管理器 117.8 MB 工作集、27 线程、3.5 秒出窗口，rtaskmgr 33.6 MB、10 线程、81 毫秒；
  系统设置 119.4 MB（不含 ApplicationFrameHost），rust-settings 26.8 MB。卸载后 Debugger 值、计划任务、文件都清干净。

## v0.12.0（2026-12-12）

- `rs-tune` 精简第二轮。**只是配置调整，可还原；收益待实体机。** 来源和每项代价见 [docs/trim2.md](docs/trim2.md)。
  - 计划任务：15 个收集或上传数据、维护上没用的任务分三档关掉（不删除），Task Scheduler COM 直接改；
    磁盘 TRIM、TPM、更新、安全、还原点、时钟、Xbox 存档等文件夹永远不碰（有测试）。
  - 后台：Edge 预启动和后台运行、小组件，3 个微软文档里的组策略值（recommended 档）。
  - 开机自启：`rs-tune startup` 只读列出 Run 注册表和启动文件夹的项及任务管理器里的开关，不替你关。
  - 日志：任务单独记在 `game-tune-tasks.txt`，策略值和服务一起记；`restore` 全部改回。
- CI：虚拟机镜像本来就关了这些任务，先打开 3 个再测；aggressive 档改了 8 个服务、3 个任务、3 个策略，还原后 259 个服务、
  210 个任务、3 个策略都和原来一致。UWP 应用逐个限制后台（要多字符串策略）这一轮没做。

## v0.11.1（2026-12-12）

- `rs-replay` 加系统声音。**已实现；真实声卡和音画同步待实体机。** 默认录默认输出设备的声音（WASAPI 环回，不碰游戏），
  48 kHz 立体声 AAC，和画面同一个时钟对齐；`--sound off` 关掉；`probe` 多报声音时长和峰值。
- CI：30 秒用 440 Hz 测试音走同一条路，声音 30.22 秒 / 画面 30.17 秒，峰值 0.54；5 分钟开声音 299.93 / 300.04 秒；
  关声音时没有声轨。开声音 5 分钟时私有内存有跳到 233–285 MB 的时候（关声音一直约 155 MB），工作集 183 MB 超目标，记为待实体机确认。

## v0.11.0（2026-12-12）

- 新：`rs-replay`，回放录制。**已实现；显卡编码和游戏内效果待实体机。** 后台录主屏幕，热键（默认 Ctrl+Alt+F10）或
  `rs-replay save` 把最近 **30 秒到 5 分钟**（`--len`，可设置）存成 MP4：
  - DXGI 桌面复制采集（不注入游戏），Media Foundation H.264 编码（有显卡编码器就用），10 秒片段写磁盘、只留够用的几段，
    内存不随长度增长；保存时不重新编码，直接拼接。
  - 切 4:3、进出独占全屏时自动重连。只有画面，声音在 v0.11.1。用法和实体机测法见 [docs/replay.md](docs/replay.md)。
- CI 新增 replay 任务：录屏后保存 30 秒和 5 分钟并检查文件。结果：存出 30.13 秒 / 300.98 秒，60 帧，
  保存 2.4 秒 / 7.7 秒，工作集约 125 MB（软件编码，不是性能结果）。

## v0.10.0（2026-12-12）

- 新：`rs-session`，游戏会话。**已实现；帧时间收益待实体机。** 等游戏启动后开始，游戏退出就全部改回：
  - `--lean-shell`：用 WinRust 外壳时，游戏期间结束 ShellAppRuntime、开始菜单宿主、搜索宿主（CI 上外壳 368 → 114 MB），
    退出后重新启动 ShellAppRuntime。v0.9 查明是 ShellAppRuntime 在不停拉起另外两个。
  - `--eco`：后台占用超过半个核的程序进入效率模式（EcoQoS + 空闲优先级），反作弊、声音、语音、录制软件永不处理。
  - `--standby`：内存紧张时清空备用列表（需要管理员）。
  - 每项改动先记进会话文件，`rs-session restore` 能在异常退出后改回。用法和实体机 A/B 测法见 [docs/session.md](docs/session.md)。
- CI：后台降速（假游戏 + 占满一个核的程序）、收起外壳、`restore` 都有自动检查。

## v0.9.0（2026-12-12）

- 新：外壳替换，用 WinRust 的 topbar、rust-explorer、rs-shell、reshell 换掉 explorer.exe，可选 rust-search 换掉
  Windows Search。**已实现（WinRust 部件）；收益待实体机。** 切换和还原用 WinRust 自带安装程序，不另写一套。
  用法和还原见 [docs/shell-swap.md](docs/shell-swap.md)。
- CI 新增 shell 任务：编译固定版本的 WinRust，原版 → 替换 → 还原，每步用 rs-bench 测，并核对还原后服务、Winlogon、
  登录任务、搜索拦截、文件夹打开方式全部一致。CI 结果：explorer 157.6 MB 换成 73.2 MB；开始菜单和搜索宿主（约 230 MB）
  结束后会被重新拉起，留到 v0.9.1。
- `rs-bench idle` 新增 `shell_procs`、`shell_ws_mb`、`shell`（外壳和搜索相关进程各自的工作集）。

## v0.8.0（2026-12-12）

- 新：`rs-display`，4:3 拉伸全屏（无黑边）和更快的 Alt+Tab。**已实现，原生代码；效果待实体机验证。**
  - 做法：用 Windows 的显示配置接口（CCD）只把**主屏的桌面分辨率**改成游戏用的 4:3 分辨率，由显卡拉伸到整块屏幕；
    显示器收到的信号（原生分辨率和刷新率）不变，其他屏幕的信号也不变，只把它们的桌面位置挪到紧挨主屏。
    游戏再以同样的分辨率和刷新率进入独占全屏时不需要切模式，Alt+Tab 也就不切模式。保留游戏自己的独占全屏，不用无边框代替。
  - `rs-display status / modes / set 1280x960 / restore`。`set` 前先保存原配置，并逐块屏报告信号是否改变
    （信号改变才会黑屏、闪屏）；不写 Windows 的显示数据库，重启或重新插拔显示器也会回到原样。
  - CI（基础显示适配器，一块虚拟屏）：切换 6 毫秒、还原后配置完全一致。这块虚拟显卡不支持显卡缩放，所以 CI 上信号跟着变了、
    拉伸没生效，这正是 `set` 会报出来的情况；真实显卡上的拉伸、主屏黑屏时长、副屏是否闪烁按
    [docs/display-test.md](docs/display-test.md) 实测。

## v0.7.0（2026-12-11）

- 新：`rs-tune`，可还原的精简配置。这一版只管服务的启动方式，重启后生效。
  - 三级：`safe`（遥测、地图、零售演示、传真、远程注册表等 10 项）、`recommended`（再加 Edge 自动更新、
    程序兼容性助手、链接跟踪、定位、兼容性清点）、`aggressive`（再加预读 SysMain、搜索索引、打印、扫描、
    跨设备、生物识别）。每项写明原因和代价，只会让服务“少启动”，不会反过来。
  - `rs-tune list <级别>`：只读，列出本机哪些会变。`rs-tune apply <级别>` 默认只打印计划；
    加 `--yes`（管理员）才改，每项改之前先把原值记进日志（WinRust 的日志格式，放在 Program Files 里，只有管理员能改）。
  - `rs-tune restore`：按日志倒序全部恢复。
  - `rs-tune check`：反作弊前提检查：安全启动、内存完整性（HVCI）、VBS、TPM 2.0、测试签名、内核调试。
    第一次应用时记下当时状态，之后只要有一项从开变关就报错。
  - 永不改动的服务写成清单并由单元测试把关：反作弊（Vanguard、EAC、BattlEye、FACEIT）、显卡驱动服务、
    音频、输入和中文输入法、Xbox/手柄、网络、防火墙、安全中心、Windows 更新。
- CI 在虚拟机上实测：不加 `--yes` 什么都不变；`aggressive` 应用后至少改了 3 个服务、反作弊检查不变；
  `restore` 后本机全部服务的启动方式和应用前逐个一致。只证明功能，不算性能结果，精简效果要实体机测。

## v0.6.0（2026-12-11）

方向调整：项目重心改为“基于 WinRust 的轻量、为游戏调优的 Windows 环境”。游戏库（v0.1–v0.5）保留，暂停开发。
新的架构、硬约束（不碰反作弊依赖的 VBS/HVCI、安全启动、TPM、IOMMU）、指标和路线图见
[ARCHITECTURE.md](ARCHITECTURE.md)、[METRICS.md](METRICS.md)、[ROADMAP.md](ROADMAP.md)。

- 新：`rs-bench`，只读的测量工具，不改系统任何设置。
  - `rs-bench idle [秒] --env ci|physical --label 说明 --out 文件`：空闲快照，写 JSON。进程、线程、句柄数，
    svchost 个数、运行中的服务数和名单、提交内存、已用内存、内核非分页池、空闲时 CPU 占用、DPC 和中断占比、
    工作集最大的 15 个进程、系统版本。不记录计算机名。
  - `rs-bench frames <PresentMon.csv> --app 游戏.exe`：帧时间统计，平均 FPS、1% Low、0.1% Low（最慢那部分帧的平均）、
    P50、P99、标准差、卡顿帧（超过中位数 2 倍）。支持 PresentMon 1.x 的 MsBetweenPresents 和 2.x 的 FrameTime。
  - `rs-bench diff 前.json 后.json`：两次结果逐项对比，给出变化百分比。
- CI 在 Windows Server 虚拟机上跑一次 `rs-bench idle`，并用已知数据校验帧统计。这只证明工具能用，
  不算性能结果；性能结果只认实体机，每种配置至少 3 次。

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
