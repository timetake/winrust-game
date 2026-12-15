# 可重复构建（v2.0，alpha.65 起）

目的：同一个提交构建出来的程序逐字节相同，所以套件 `KIT.txt` 和镜像里 `build.txt` 记的 SHA-256 可以靠重新构建来核对，
不用只信 CI。

## 做了什么

- `.cargo/config.toml`：链接时加 `/Brepro`（不写链接时间，PDB 编号改成内容的哈希）和 `/PDBALTPATH:%_PDB%`
  （只写 PDB 文件名，不写构建所在文件夹）。release 配置本来就是 `codegen-units = 1`、`lto = true`、`strip = true`。
- CI 的 `repro` 任务：把仓库放在两个不同文件夹，各自不带缓存构建一次，8 个程序要求逐字节相同，不同就写出第一处不同的偏移。
- alpha.67 起，打包任务拿套件里的程序（带缓存的那次构建）和 `repro` 的干净构建比，结果写在 KIT.txt 最后一行。
  alpha.67 那次：8 个都相同。

## 自己核对（可选）

在一台装了 Rust（版本见 CI 日志里的 `rustc -V`）和 VS 生成工具的电脑上：

```
git clone https://github.com/timetake/winrust-game
cd winrust-game
git checkout <KIT.txt 第一行括号里的提交>
cargo build --release --locked
certutil -hashfile target\release\rs-bench.exe SHA256
```

和 KIT.txt 里同名那行比。

## 还没验证的

- 只在同一台 CI 机器上换文件夹验证过。换机器、换用户名（依赖的源码路径在 `%USERPROFILE%\.cargo` 下，可能写进程序里的
  出错信息）、换 Rust 或 VS 版本都可能不同；要完全一致需要同样的 Rust 版本和同样的用户目录名，这一点还没测。
