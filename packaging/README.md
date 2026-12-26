# 青墨行（SwordMan）安装包

[客户端工作流](../.github/workflows/client.yml) 使用 `v1.2.3` 和 `v1.2.3-rc.1` 等版本标签，数字部分作为安装版本号，完整标签用于 GitHub Release 和四个安装包的文件名。标签的数字部分须与工作区版本一致。macOS 的构建号、DEB 包的修订号和 RPM 包的 Release 字段使用 GitHub 运行编号。

推送 `main` 或发起 PR 时，[客户端工作流](../.github/workflows/client.yml)在 Linux 上执行代码检查和选定的回归测试，并在 Windows 和 macOS 上执行 `cargo check`，[服务端工作流](../.github/workflows/server.yml)执行编译与 PostgreSQL 联机回归，均不发布新版本。同一提交同时推送分支与 `v*.*.*` 标签时自动双向去重（分支跳过或被后到的标签任务取消）。推送版本标签时，前者执行三端 `--release` 安装包构建、macOS 签名公证并发布 GitHub Release，后者完成联机回归后推送同标签服务镜像到 GHCR 并自动滚动部署。桌面客户端构建时由 GitHub Actions 注入仓库变量 `SWORDMAN_SERVER_HOST` 和 `SWORDMAN_SERVER_PORT` 指定的地址与端口，运行时固定。配置、凭据与回退见[联网部署](../docs/online.md)。

以 `v0.6.0` 为例，Actions 和 GitHub Release 使用相同文件名。候选版保留完整后缀，如 `SwordMan-v0.6.0-rc.1-macos-arm64.dmg`。

| 平台 | 文件名 |
| --- | --- |
| Windows x64 | `SwordMan-v0.6.0-windows-x86_64-setup.exe` |
| macOS Apple Silicon | `SwordMan-v0.6.0-macos-arm64.dmg` |
| Linux DEB | `SwordMan-v0.6.0-linux-amd64.deb` |
| Linux RPM | `SwordMan-v0.6.0-linux-x86_64.rpm` |

在仓库根目录执行对应平台的命令。打包开发版时使用工作区 [Cargo.toml](../Cargo.toml) 的版本号。打包只生成文件，不会执行安装。

## Windows x64

在带有 Windows SDK、Rust MSVC 和 NSIS 3 的 PowerShell 中执行。构建脚本将图标资源链接到游戏 EXE。安装器写入当前用户的开始菜单和卸载信息，卸载时保留存档与设置。

```powershell
./packaging/windows/build.ps1
$version = (Select-String -Path Cargo.toml -Pattern '^version = "([0-9]+\.[0-9]+\.[0-9]+)"$').Matches[0].Groups[1].Value
& "${env:ProgramFiles(x86)}\NSIS\makensis.exe" "/DVERSION=$version" "/DOUTPUT=SwordMan-v$version-windows-x86_64-setup.exe" packaging/windows/installer.nsi
```

## macOS Apple Silicon

正式发布请先按[签名与公证指南](macos/README.md)配置 GitHub 的 `macos-release` 环境。macOS 任务在同一台机器上编译、签名、公证并验证 DMG。证书和 Apple 凭据仅在签名公证步骤注入。工作流在票据装订和验证通过后发布。

以下命令供本地测试，使用临时签名，不向 Apple 提交公证。脚本使用 `iconutil` 生成图标，组装 `SwordMan.app` 并校验 arm64 架构。镜像内包含应用和指向 `/Applications` 的快捷方式。脚本优先用 `diskutil` 创建压缩只读 DMG，旧系统使用 `hdiutil`。

```sh
cargo +stable build --release --locked --bin swordman
export PACKAGE_VERSION=$(awk -F'"' '/^version = "/ {print $2; exit}' Cargo.toml)
image="target/SwordMan-v$PACKAGE_VERSION-macos-arm64.dmg"
bash packaging/macos/build.sh "$image"
hdiutil verify "$image"
```

验收时打开 DMG，确认可以将应用拖到“应用程序”文件夹。推出映像后从复制出的应用启动，验证图标、版本号和启动预热。

## Linux x86_64 · DEB 和 RPM

[客户端工作流](../.github/workflows/client.yml) 的 `linux` 任务在 Ubuntu 24.04 上编译一次，使用同一份可执行文件构建 DEB 和 RPM。只有推送版本标签才会打包并上传安装文件。

两个包都包含 `/usr/bin/swordman`、应用菜单入口和图标。DEB 面向 Ubuntu 24.04，RPM 面向 Fedora。安装 RPM 时，DNF 会按依赖安装 Noto Sans CJK 和 Noto Serif CJK 字体。编译依赖见 Linux 工作流。打包和检查还需安装 `desktop-file-utils`、`rpm`、`rpm2cpio`、`cpio` 和 `binutils`。

```sh
cargo +stable build --release --locked --bin swordman
desktop-file-validate packaging/linux/swordman.desktop
export PACKAGE_VERSION=$(awk -F'"' '/^version = "/ {print $2; exit}' Cargo.toml)
deb="target/SwordMan-v$PACKAGE_VERSION-linux-amd64.deb"
rpm_file="target/SwordMan-v$PACKAGE_VERSION-linux-x86_64.rpm"
bash packaging/linux/build.sh "$deb"
bash packaging/linux/build.sh "$rpm_file"
dpkg-deb --contents "$deb"
rpm -qpl "$rpm_file"
rpm -qpR "$rpm_file"
```
