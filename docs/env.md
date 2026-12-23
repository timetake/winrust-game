# 整套环境：一条命令装上，一条命令还原（rs-env，v0.14）

`rs-env` 本身不改系统，只按顺序调用两个已经验证过的工具，并记下自己做了哪几步：
精简用 `rs-tune`，外壳、任务管理器、设置用 WinRust 的安装程序（`plugin-launcher.exe`，也就是 `WinRust.exe`）。
每个工具自己记改动日志；`rs-env restore` 按相反顺序让它们各自还原。**已实现；CI 验证装上和还原；收益待实体机。**

## 用法（管理员终端）

把 `rs-env.exe`、`rs-tune.exe`（Actions 的 `rs-game` artifact）和 `plugin-launcher.exe` 放在同一个文件夹。

```
rs-env install                     只打印计划，不改任何东西
rs-env install recommended --yes   精简 recommended 档 + 外壳（topbar、rust-explorer）+ rtaskmgr + rust-settings
rs-env install safe --yes          精简换成 safe 档；none = 不精简，只换组件
rs-env install --search --yes      另外用 rust-search 换掉 Windows 搜索（实体机上谁更省还没测，所以默认不装）
rs-env status                      现在装了什么
rs-env restore --yes               全部还原（只还原 rs-env 自己装的）
```

装完**注销再登录一次**（外壳在登录时启动）。黑屏救急：Ctrl+Alt+Del → 任务管理器 → 运行 `explorer.exe`，再 `rs-env restore --yes`。
还原后如果任务栏没回来，`rs-env restore` 会提示：**注销再登录一次**（Winlogon 的值已还原，登录时 Explorer 回来）。

## 做什么、按什么顺序

| 步骤 | 工具 | 还原 |
|---|---|---|
| 1. 精简（服务、计划任务、后台策略） | `rs-tune apply <档> --yes` | 最后一步：`rs-tune restore` |
| 2. rust-search（只在 `--search` 时） | `plugin-launcher install` | 倒数第二 |
| 3. rtaskmgr-win32（任务管理器） | 同上 | |
| 4. topbar（任务栏、开始菜单） | 同上 | |
| 5. rust-explorer（文件管理、桌面，结束 Explorer） | 同上 | |
| 6. rust-settings（设置） | 同上 | 第一步：先卸它 |
| 最后 | `rs-tune check` 前后各跑一次 | 反作弊前提（安全启动、HVCI、TPM 等）装之前正常、装之后不正常就报出来，退出码 1 |

- 第 2–6 步是**一次**安装程序运行（`plugin-launcher install <插件…> --yes`），和 WinRust 自己的安装一样：它按插件表排序，最后才结束 Explorer。分开装时 CI 上 Explorer 没有结束。
- 插件顺序和 WinRust 自己的插件表一致，还原时反过来（rust-explorer 必须在 topbar 之前卸，否则会没有任务栏也没有外壳）。
- 精简和插件可能改到同一批服务（PcaSvc 等），每边日志记的是自己改之前的值，所以必须先还原插件、再还原精简。
- 每步**执行前**先写进 `%ProgramFiles%\WinRust Game\journal\game-env.txt`（只有管理员能改；rs-tune 的日志也在这里），中途失败也能被 `restore` 撤掉。
- **之前就装好的插件、之前就做过的 `rs-tune` 改动都不碰**，也不会被 `rs-env restore` 撤掉，谁装的谁还原。
- 日志不能放在 WinRust 的文件夹里：卸掉最后一个插件时 WinRust 会删掉整个 `Program Files\WinRust`。v0.14.0 之前 rs-tune 的日志在那里，
  先卸插件再 `rs-tune restore` 会找不到日志、什么都没还原（CI 上发现的）。现在 rs-tune 启动时会把旧位置的日志挪过来。
- 不用 WinRust 的 `rollback`：它会卸掉所有插件，包括你自己另外装的。
- 不用 `--lang`：WinRust 的这个参数会顺便改掉你的界面语言。
- 永远不碰：VBS、内存完整性、安全启动、TPM、Defender、WinRust `purge`、rtaskmgr 的“速度”页精简。

## CI 结果

见下一次 Actions 运行的摘要（shell 任务里的 “Whole environment” 一步）。只证明能装、能还原、还原后一致，不是性能结论。

## 实体机检查（待做）

1. `rs-bench idle 60 --env physical --label 原版 --out a.json`
2. `rs-env install recommended --yes`，重启（服务改动重启后才生效），登录后等 1 分钟
3. `rs-bench idle 60 --env physical --label 整套 --out b.json`，`rs-bench diff a.json b.json`
4. 正常用一会儿桌面：开始菜单、文件夹、Ctrl+Shift+Esc、Win+I；再进一局 Valorant 看 Vanguard
5. `rs-env restore --yes`，重启，`rs-bench idle 60 --env physical --label 还原后 --out c.json`，应回到接近 a.json

## alpha.156：装上就自动测量

`rs-env install` 的最后一步是登记计划任务 `\WinRust Game\session auto`：每次登录以最高权限启动 `rs-session auto`，只测量（帧时间、切屏、空闲排序），不改任何设置。想看结论：`rs-session history`。`rs-env restore` 第一步删掉它；不要这一步：`rs-env install --no-measure`。

## alpha.158：给自动会话加选项

`rs-env install --session "--display VALORANT-Win64-Shipping.exe=1280x960 --replay 2m" --yes`：登录后打开 Valorant 就自动 4:3 拉伸、开回放（Ctrl+Alt+F10 保存）、记切屏和帧时间，关游戏自动还原。
