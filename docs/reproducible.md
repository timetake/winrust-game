# 可重复构建（v2.0，alpha.65 起）

目的：同一个提交构建出来的程序逐字节相同，所以套件 `KIT.txt` 和镜像里 `build.txt` 记的 SHA-256 可以靠重新构建来核对，
不用只信 CI。

## 做了什么

- `.cargo/config.toml`：链接时加 `/Brepro`（不写链接时间，PDB 编号改成内容的哈希）和 `/PDBALTPATH:%_PDB%`
  （只写 PDB 文件名，不写构建所在文件夹）。release 配置本来就是 `codegen-units = 1`、`lto = true`、`strip = true`。
- CI 的 `repro` 任务：把仓库放在两个不同文件夹，各自不带缓存构建一次，8 个程序要求逐字节相同，不同就写出第一处不同的偏移。
- alpha.67 起，打包任务拿套件里的程序（带缓存的那次构建）和 `repro` 的干净构建比，结果写在 KIT.txt 最后一行。
  alpha.67 那次：8 个都相同。

alpha.72 起程序记下自己的源码提交号：`rs-vhd --version` 显示，镜像的 build.txt 里有 `commit <提交号>` 一行，
`rs-vhd verify` 也会打印该从哪个提交重建。

alpha.73 起再记下编译器：build.txt 多一行 `compiler rustc 1.x.y (…)`，`rs-vhd --version` 和 verify 都会显示，
KIT.txt 最后多一行“Built with rustc …”。同一个提交换个 Rust 版本，字节就会不同，所以核对时要用这一行写的版本。

## 自己核对（可选）

在一台装了 rustup 和 VS 生成工具的电脑上（alpha.74 起仓库里的 `rust-toolchain.toml` 固定了 Rust 版本，rustup 会自动装上并使用；
更早的提交要手动用 KIT.txt 或 build.txt 里写的版本，在 cargo 后加 `+1.x.y`）：

```
git clone https://github.com/timetake/winrust-game
cd winrust-game
git checkout <KIT.txt 第一行括号里的提交>
set CARGO_HOME=C:\wr-cargo
cargo build --release --locked
certutil -hashfile target\release\rs-bench.exe SHA256
```

和 KIT.txt 里同名那行比。

`CARGO_HOME=C:\wr-cargo` 要设：alpha.68 发现 rs-replay 和 rs-tune 里带着依赖源码的路径（出错位置信息），
默认 Cargo 目录在用户文件夹下，用户名不同程序就不同（换目录重建 8 个里只有 6 个相同）。alpha.69 起 CI 全部用
`C:\wr-cargo`，并检查程序里没有 `C:\Users\` 开头的路径。

## 还没验证的

- 只在 CI 机器上验证过。换机器或 VS 版本可能不同；Rust 版本现在写在 KIT.txt 和 build.txt 里，并由 `rust-toolchain.toml` 固定。
