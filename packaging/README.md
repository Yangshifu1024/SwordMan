# 青墨行（SwordMan）安装包

[客户端工作流](../.github/workflows/client.yml) 使用 `v1.2.3` 和 `v1.2.3-rc.1` 等版本标签，数字部分作为安装版本号，完整标签用于 GitHub Release。macOS 的构建号、DEB 包的修订号和 RPM 包的 Release 字段使用 GitHub 运行编号。

推送 `main` 或发起 PR 时，[客户端工作流](../.github/workflows/client.yml)执行完整单测与三平台 `cargo check` 快速编译检查，[服务端工作流](../.github/workflows/server.yml)执行编译与 PostgreSQL 联机回归，均不发布新版本。同一提交同时推送分支与 `v*.*.*` 标签时自动双向去重（分支跳过或被后到的标签任务取消）。推送版本标签时，前者执行三端 `--release` 安装包构建、macOS 签名公证并发布 GitHub Release，后者完成联机回归后推送同标签服务镜像到 GHCR 并自动滚动部署。桌面客户端构建时由 GitHub Actions 注入仓库变量 `SWORDMAN_SERVER_HOST` 和 `SWORDMAN_SERVER_PORT` 指定的地址与端口，运行时固定。配置、凭据与回退见[联网部署](../docs/online.md)。

在仓库根目录执行对应平台的命令。下例使用版本 `0.5.2`。打包开发版时使用工作区 [Cargo.toml](../Cargo.toml) 的版本号。打包只生成文件，不会执行安装。

## Windows x64

在带有 Windows SDK、Rust MSVC 和 NSIS 3 的 PowerShell 中执行。构建脚本将图标资源链接到游戏 EXE。安装器写入当前用户的开始菜单和卸载信息，卸载时保留存档与设置。

```powershell
./packaging/windows/build.ps1
& "${env:ProgramFiles(x86)}\NSIS\makensis.exe" /DVERSION=0.5.2 /DOUTPUT=SwordMan-windows-x86_64-setup.exe packaging/windows/installer.nsi
```

## macOS Apple Silicon

正式发布请先按[签名与公证指南](macos/README.md)配置 GitHub 的 `macos-release` 环境。macOS 任务在同一台机器上编译、签名、公证并验证 DMG。证书和 Apple 凭据仅在签名公证步骤注入。工作流在票据装订和验证通过后发布。

以下命令供本地测试，使用临时签名，不向 Apple 提交公证。脚本使用 `iconutil` 生成图标，组装 `SwordMan.app` 并校验 arm64 架构。镜像内包含应用和指向 `/Applications` 的快捷方式。脚本优先用 `diskutil` 创建压缩只读 DMG，旧系统使用 `hdiutil`。

```sh
cargo +stable build --release --locked --bin swordman
PACKAGE_VERSION=0.5.2 bash packaging/macos/build.sh target/SwordMan-macos-arm64.dmg
hdiutil verify target/SwordMan-macos-arm64.dmg
```

验收时打开 DMG，确认可以将应用拖到“应用程序”文件夹。推出映像后从复制出的应用启动，验证图标、版本号和启动预热。

## Linux x86_64 · DEB 和 RPM

[客户端工作流](../.github/workflows/client.yml) 的 `linux` 任务在 Ubuntu 24.04 上编译一次，使用同一份可执行文件构建 DEB 和 RPM。推送 `main` 或从 Actions 手动触发该工作流时，无需 Apple 凭据，只执行客户端测试、macOS 编译检查并向 Actions 上传 Linux DEB/RPM 与 Windows EXE 构建产物，不创建 GitHub Release。

两个包都包含 `/usr/bin/swordman`、应用菜单入口和图标。DEB 面向 Ubuntu 24.04，RPM 面向 Fedora。安装 RPM 时，DNF 会按依赖安装 Noto Sans CJK 和 Noto Serif CJK 字体。编译依赖见 Linux 工作流。打包和检查还需安装 `desktop-file-utils`、`rpm`、`rpm2cpio`、`cpio` 和 `binutils`。

```sh
cargo +stable build --release --locked --bin swordman
desktop-file-validate packaging/linux/swordman.desktop
PACKAGE_VERSION=0.5.2 bash packaging/linux/build.sh target/SwordMan-linux-amd64.deb
PACKAGE_VERSION=0.5.2 bash packaging/linux/build.sh target/SwordMan-linux-x86_64.rpm
dpkg-deb --contents target/SwordMan-linux-amd64.deb
rpm -qpl target/SwordMan-linux-x86_64.rpm
rpm -qpR target/SwordMan-linux-x86_64.rpm
```
