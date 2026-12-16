# 最小化系统（M1、M2）：Windows 11 镜像由什么组成、从哪里开始删

路线和可行性见 [ROADMAP.md](../ROADMAP.md) 的“从 NT 起步的最小化系统”。这一页说怎么用工具，**只读，不改任何系统**。

## M1：组件清单和依赖图（alpha.109）

管理员终端：

```
rs-vhd inventory --out this-windows.json
```

读当前这个 Windows。要读 Windows 11 官方镜像（不安装、不启动）：

```
md C:\wr-mount
dism /Mount-Image /ImageFile:D:\sources\install.wim /Index:<专业版的序号> /MountDir:C:\wr-mount
rs-vhd inventory C:\wr-mount --out win11.json
dism /Unmount-Image /MountDir:C:\wr-mount /Discard
```

`/Discard` 表示卸载时不保存任何改动，镜像文件原样不变。序号用 `dism /Get-WimInfo /WimFile:D:\sources\install.wim` 查。

结果里有：全部包、功能（开没开）、能力、预装应用；每个服务和驱动的启动方式（0 启动时、1 系统、2 自动、3 手动、4 禁用）、
依赖谁（`depends`）、被谁依赖（`needed_by`）；以及指向不存在的服务或组的依赖（`missing`，删过东西后用它查有没有删断）。

## M2：从哪里开始（alpha.110）

同一个结果里还有起点：

- `must_keep_list`：一定保留的，每项写原因。来源只有三种：启动时或系统启动的驱动（Start 0 或 1，由启动加载器或内核加载，
  微软的 Services 注册表文档）；rs-tune 的保留清单（反作弊、音频、输入、网络、安全、更新、核心系统，原因见 src/tune.rs 的 KEEP）；
  以及它们依赖的一切（原因写 `needed by <谁>`）。
- `candidate_list`：其余的服务和驱动。**这不是删除清单**，只是下一步一组一组测试的对象：每组先在镜像里关掉，进系统测开机、登录、
  游戏、Vanguard、睡眠、更新，没问题才算可以去掉；有问题用二分法找出是哪一个，再把它加进保留清单并写明原因。

CI 只能证明读取完整、数字对得上（虚拟机是 Windows Server）；Windows 11 上的结果和每组能不能去掉都要在实体机上确认。
