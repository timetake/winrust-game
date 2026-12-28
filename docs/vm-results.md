# 虚拟机测试结果（不是实体机性能）

GitHub 的 Linux 运行器上用 QEMU/KVM 跑的 Windows 11 企业评估版（微软评估中心，你注册后给的下载地址；版本 10.0.26300）。
4 核、8 GB、基本显示适配器、没有显卡、没有网络。数字只说明“在一台干净的 Windows 11 上装上、真实登录、还原”这件事
能不能做、大概省多少；游戏帧时间、Alt+Tab、显示器这些都要实体机。脚本：.github/vm/run.ps1、.github/ci/vm-install.sh。

## 2026-12-28，alpha.261（vm-test 运行 52268259222）

每段登录后等 2 分钟再量 60 秒（rs-bench idle）。“装上后”是 rs-env install 之后重启、真实登录；“还原后”是 rs-env restore
之后重启。原版是第一次登录后量的，那时 Windows 还在做首次登录的后台工作，所以和“还原后”比更公平。

| 项 | 原版（第一次登录） | 装上后 | 还原后 | 装上后对还原后 |
|---|---|---|---|---|
| 进程 | 137 | 91 | 119 | -24% |
| 线程 | 1379 | 1123 | 1251 | -10% |
| svchost | 76 | 37 | 67 | -45% |
| 正在运行的服务 | 93 | 84 | 83 | 差不多 |
| 已用内存 | 2394 MB | 1915 MB | 1930 MB | 差不多 |
| 提交内存 | 1982 MB | 1549 MB | 1561 MB | 差不多 |
| 外壳进程占用 | 606 MB | 355 MB | — | — |

- 空闲内存 1915 MB，低于 METRICS 第 0 节的 2.5 GB（虚拟机，没有显卡驱动和常用软件）。
- 装上后 explorer 不在了，WinRust 的外壳（reshell 4 MB、rs-shell 5 MB、rust-explorer 11 MB、topbar 19 MB）在；
  但开始菜单和搜索的进程（StartMenuExperienceHost 137 MB、SearchHost 111 MB、ShellHost 40 MB）真实登录后仍在：
  路线图第 6 项“两个外壳同时驻留”属实。
- 还原后回到 explorer，安全启动、TPM 2.0 前后没变（rs-tune check）。这台虚拟机没有嵌套虚拟化，所以 VBS/HVCI 本来就是关的。
- 找到的真问题：alpha.260 以前的程序在全新 Windows 11 上全部启动不了（缺 Visual C++ 运行库），alpha.261 已修。
- 最小镜像（rs-vhd create --minimal）这次没做成：Windows 11 自动给 C 盘开了 BitLocker，rs-vhd 不往加密的卷上放 VHDX
  （也不会去关 BitLocker）。下一次从 C 盘切出一个不加密的分区再做。
- 评估版显示“许可证已过期”（桌面右下角）。
