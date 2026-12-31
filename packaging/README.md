# 青墨行（SwordMan）安装包

[客户端工作流](../.github/workflows/client.yml) 使用 `v1.2.3` 和 `v1.2.3-rc.1` 等版本标签，数字部分作为基础版本号，完整标签用于 GitHub Release 和三个安装包的文件名。标签的数字部分须与工作区版本一致。正式版通道为 `win-x64`、`osx-arm64`、`linux-x64`，候选版（含 `-`）通道追加 `-rc` 后缀。

推送 `main` 或提交相关 PR 会执行检查。主分支还会[预热三端发布依赖](../docs/development.md#ci-缓存)，PR 与标签只读共享缓存。只有推送版本标签才会从标签源码构建安装包、签名公证 macOS 应用并发布 GitHub Release。最新正式版的三个安装包就绪后自动[发布官网](../docs/development.md#官网发布)并生成静态 `version.json`，候选版不会更新下载页。

桌面客户端构建时由 GitHub Actions 注入仓库变量 `SWORDMAN_SERVER_HOST` 和 `SWORDMAN_SERVER_PORT` 指定的地址与端口，运行时固定。配置、凭据与回退见[联网部署](../docs/online.md)。

三端统一采用 **Velopack（`1.2.161`）** 打包与增量更新。以 `v0.9.1` 为例，Actions 和 GitHub Release 会同时产出主安装包、`releases.<channel>.json` 索引及对应的 `*-full.nupkg`（存在上一版基线时附带 `*-delta.nupkg`）。候选版保留完整后缀，如 `SwordMan-v0.9.1-rc.1-macos-arm64.dmg`。

| 平台 | 文件名 | 更新通道（正式 / 候选） |
| --- | --- | --- |
| Windows x64 | `SwordMan-v0.9.1-windows-x86_64-setup.exe` | `win-x64` / `win-x64-rc` |
| macOS Apple Silicon | `SwordMan-v0.9.1-macos-arm64.dmg` | `osx-arm64` / `osx-arm64-rc` |
| Linux x86_64 AppImage | `SwordMan-v0.9.1-linux-x86_64.AppImage` | `linux-x64` / `linux-x64-rc` |

> `<= v0.8.1` 的历史安装包不包含 Velopack 更新器，用户手动下载安装一次新版本后即可启用应用内自动更新。

在仓库根目录执行对应平台的命令。本地打包需先安装 **.NET 8 SDK** 与 Velopack CLI：

```sh
dotnet tool install -g vpk --version 1.2.161
```

## Windows x64

在带有 Windows SDK、Rust MSVC、.NET 8 和 `vpk 1.2.161` 的 PowerShell 中执行。`build.ps1` 将图标资源链接到游戏 EXE，随后由 `vpk pack` 生成安装器、完整包与（如有基线）差分包。卸载时保留 `%APPDATA%\SwordMan` 下的存档与设置。

```powershell
./packaging/windows/build.ps1
$version = (Select-String -Path Cargo.toml -Pattern '^version = "([0-9]+\.[0-9]+\.[0-9]+)"$').Matches[0].Groups[1].Value
New-Item -ItemType Directory -Force target\pack-win, target\velopack | Out-Null
Copy-Item target\release\swordman.exe target\pack-win\swordman.exe -Force
vpk pack --packId SwordMan --packVersion $version --packDir target\pack-win --mainExe swordman.exe `
  --channel win-x64 --outputDir target\velopack --packTitle "SwordMan" --icon packaging/windows/SwordMan.ico
```

## macOS Apple Silicon

正式发布请先按[签名与公证指南](macos/README.md)配置 GitHub 的 `macos-release` 环境。macOS 任务在同一台机器上编译、组装 `SwordMan.app`（`packaging/macos/build.sh --app-only`）、调用 `vpk pack --noInst --signAppIdentity ...` 注入 `UpdateMac` 并由内而外签名、公证 `*-Portable.zip`（确保自动更新 `.nupkg` 内的应用同样经过公证）、解包生成压缩只读 DMG 并再次签名、公证、装订与验证。证书和 Apple 凭据仅在 `release.sh` 步骤注入。

以下命令供本地测试，使用临时签名，不向 Apple 提交公证。脚本优先用 `diskutil` 创建压缩只读 DMG，旧系统使用 `hdiutil`。

```sh
cargo +stable build --release --locked --bin swordman
export PACKAGE_VERSION=$(awk -F'"' '/^version = "/ {print $2; exit}' Cargo.toml)
image="target/SwordMan-v$PACKAGE_VERSION-macos-arm64.dmg"
bash packaging/macos/build.sh "$image"
hdiutil verify "$image"
```

验收时打开 DMG，确认可以将应用拖到“应用程序”文件夹。推出映像后从复制出的应用启动，验证图标、版本号、启动器与启动预热（直接从只读 `/Volumes/` 映像运行时会自动降级为手动下载提示）。

## Linux x86_64 · AppImage

[客户端工作流](../.github/workflows/client.yml) 的 `linux` 任务在 Ubuntu 24.04 上编译一次，使用 `squashfs-tools`、`desktop-file-utils`、`binutils` 与 `vpk 1.2.161` 打包生成单个 `.AppImage` 及对应 `releases.linux-x64.json` / `*.nupkg`。

为控制包体积，AppImage **不内置中文字体**；客户端运行时按系统路径与 `fc-match :lang=zh-cn` 动态查找 Noto / 文泉驿等中文字体。极简纯英文环境可按需安装 `fonts-noto-cjk`。

```sh
cargo +stable build --release --locked --bin swordman
desktop-file-validate packaging/linux/swordman.desktop
export PACK_VERSION=$(awk -F'"' '/^version = "/ {print $2; exit}' Cargo.toml)
appimage="target/dist/SwordMan-v$PACK_VERSION-linux-x86_64.AppImage"
VELOPACK_CHANNEL=linux-x64 VELOPACK_DIR=target/velopack bash packaging/linux/build.sh "$appimage"
chmod +x "$appimage"
```


## 仅发布管理中心

将 `apps/admin/Cargo.toml` 中的独立版本号和 `Cargo.lock` 中的 `swordman-admin` 条目同步更新，无需修改工作区版本。PR 合并后，经授权在当前主干提交上推送 `vadmin-X.Y.Z` 标签。该命名符合 macOS 签名环境的版本标签限制。

[管理端发布工作流](../.github/workflows/admin.yml) 只构建管理端。三个安装包全部就绪后才发布 GitHub Release，保留玩家版的 Latest 标记和自动更新源。管理端下载请打开 [Releases 列表](https://github.com/Yangshifu1024/SwordMan/releases)。此流程不会发布官网或部署服务器。
