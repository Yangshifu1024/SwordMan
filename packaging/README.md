# SwordMan 安装包

[标签工作流](../.github/workflows/build-tag.yml) 使用 `v1.2.3` 和 `v1.2.3-rc.1` 等版本标签，数字部分作为安装版本号，完整标签用于 GitHub Release。macOS 的构建号、DEB 包的修订号和 RPM 包的 Release 字段使用 GitHub 运行编号。

标签发布会先以临时 PostgreSQL 跑联机回归，发布 GitHub Release 后再部署 Cloudflare。桌面客户端构建时由 GitHub Actions 注入仓库变量 `SWORDMAN_SERVER_HOST` 和 `SWORDMAN_SERVER_PORT` 指定的地址与端口，运行时固定。配置、凭据与回退见[联网部署](../docs/online.md)。

在仓库根目录执行对应平台的命令。下例沿用已发布版本 `0.4.0`。打包开发版时使用工作区 [Cargo.toml](../Cargo.toml) 的版本号。打包只生成文件，不会执行安装。

## Windows x64

在带有 Windows SDK、Rust MSVC 和 NSIS 3 的 PowerShell 中执行。构建脚本将图标资源链接到游戏 EXE。安装器写入当前用户的开始菜单和卸载信息，卸载时保留存档与设置。

```powershell
./packaging/windows/build.ps1
& "${env:ProgramFiles(x86)}\NSIS\makensis.exe" /DVERSION=0.4.0 /DOUTPUT=SwordMan-windows-x86_64-setup.exe packaging/windows/installer.nsi
```

## macOS Apple Silicon

正式发布请先按[签名与公证指南](macos/README.md)配置 GitHub 的 `macos-release` 环境。macOS 任务在同一台机器上编译、签名、公证并验证 DMG。证书和 Apple 凭据仅在签名公证步骤注入。工作流在票据装订和验证通过后发布。

以下命令供本地测试，使用临时签名，不向 Apple 提交公证。脚本使用 `iconutil` 生成图标，组装 `SwordMan.app` 并校验 arm64 架构。镜像内包含应用和指向 `/Applications` 的快捷方式。脚本优先用 `diskutil` 创建压缩只读 DMG，旧系统使用 `hdiutil`。

```sh
cargo +stable build --release --locked --bin swordman
PACKAGE_VERSION=0.4.0 bash packaging/macos/build.sh target/SwordMan-macos-arm64.dmg
hdiutil verify target/SwordMan-macos-arm64.dmg
```

验收时打开 DMG，确认可以将应用拖到“应用程序”文件夹。推出映像后从复制出的应用启动，验证图标、版本号和启动预热。

## Linux x86_64 · DEB 和 RPM

[Linux 工作流](../.github/workflows/linux.yml)在 Ubuntu 24.04 上编译一次，使用同一份可执行文件构建 DEB 和 RPM。也可以从 Actions 单独触发该工作流，无需 Apple 凭据，只向 Actions 上传这两个安装包，不创建 GitHub Release。

两个包都包含 `/usr/bin/swordman`、应用菜单入口和图标。DEB 面向 Ubuntu 24.04，RPM 面向 Fedora。安装 RPM 时，DNF 会按依赖安装 Noto Sans CJK 和 Noto Serif CJK 字体。编译依赖见 Linux 工作流。打包和检查还需安装 `desktop-file-utils`、`rpm`、`rpm2cpio`、`cpio` 和 `binutils`。

```sh
cargo +stable build --release --locked --bin swordman
desktop-file-validate packaging/linux/swordman.desktop
PACKAGE_VERSION=0.4.0 bash packaging/linux/build.sh target/SwordMan-linux-amd64.deb
PACKAGE_VERSION=0.4.0 bash packaging/linux/build.sh target/SwordMan-linux-x86_64.rpm
dpkg-deb --contents target/SwordMan-linux-amd64.deb
rpm -qpl target/SwordMan-linux-x86_64.rpm
rpm -qpR target/SwordMan-linux-x86_64.rpm
```

## WebAssembly

在 macOS 或 Linux 上使用 Rust stable、与 Cargo.lock 匹配的 wasm-bindgen CLI 和 Python 3.10 以上版本。运行以下命令后访问 [本地游戏](http://127.0.0.1:8000/)。部署时解压 `target/SwordMan-web.zip`，将整个目录部署到同一路径。过渡期单机主体压缩后按 16 MiB 分片为 `.wasm.pack`，静态服务器应按普通二进制文件发送，勿手动标注 `Content-Encoding: gzip`。页面在支持 WebGL 2 和 DecompressionStream 的现代浏览器上流式解压和编译。带内容指纹的文件可以长期缓存，`index.html` 与 `sw.js` 应每次重新验证。

```sh
rustup target add --toolchain stable wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
bash packaging/web/build.sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory target/web
```

打包脚本分别编译单机与联机入口。纯静态站点仅能玩单机，联网需要同源服务端。改动平台相关代码时，可用以下命令同时检查 Web 游戏和测试代码。第二条命令会编译并链接测试用的 WASM 文件，跳过执行。

```sh
cargo +stable clippy --locked --target wasm32-unknown-unknown --all-targets --all-features -- -D warnings
cargo +stable test --locked --release --target wasm32-unknown-unknown --no-run
```

HTTPS 或本机回环地址允许 Service Worker。首次成功启动并完成缓存后，断网刷新仍可游玩。更新先启动新版再切换离线入口，缓存仅包含游戏文件。站点存储被清理或空间不足时需要联网重载。

浏览器回归时，使用临时浏览器配置创建角色。进入青墨镇后移动几步，等至少 3 秒让角色存档，再修改帧率上限并应用。刷新页面后继续游戏，核对角色名、位置和帧率设置。登录页出现时后台仍可能在预热。

按 C 打开角色面板，拖动模型转一圈，检查斗笠、飘带、甲片和剑刃的明暗。Bevy 的 WebGL 2 渲染器每个视图只支持一盏方向光，预览相机所在的图层用两盏远距离点光源保留主光和轮廓光。可对照 [Chrome 低画质实机截图](../docs/world/screens/web-character.png)，画面为 Lv.200 剑客持破晓 +100 的待机姿势。

[Web 工作流](../.github/workflows/web.yml) 也可从 Actions 单独触发，仅上传构建产物。升级 wasm-bindgen 时同步更新工作流中的 CLI 版本和 Linux 归档的 SHA-256。

Web 字体取自 [Noto Sans SC](https://github.com/google/fonts/tree/main/ofl/notosanssc)，使用 FontTools 固定字重 400，保留汉字、拉丁字母和常用标点符号。字体嵌入 WASM，压缩包附带 [SIL Open Font License](web/OFL.txt)。

## 图标

[1024 像素 PNG 主图](../assets/icon.png) 采用[美术规范](../docs/art-style-guide.md)中隼的斗笠、红巾与破晓的冰蓝刃口。macOS 打包时直接读取主图。修改主图后，可在装有 Node.js 的 macOS 上重新生成 Windows 多尺寸图标和 Linux 桌面图标。

```sh
npx --yes png-to-ico@3.0.2 assets/icon.png > packaging/windows/SwordMan.ico
sips -Z 512 assets/icon.png --out packaging/linux/swordman.png
```

<details>
<summary>内置 ImageGen 的原始提示词</summary>

Design the single finished square desktop game icon for SwordMan, an original Chinese wuxia game. No lettering. A striking close-up emblem of its masked wandering swordsman facing right in 3/4 view. His VERY wide angular upturned Chinese conical reed hat in dark peacock teal with a brilliant warm gold rim casts a deep ink shadow over a black half-mask. A single narrow light eye visible. A bold vermilion red scarf billows to the left in one sharp sweeping ribbon, teal overlapping shoulder plates, a broad diagonal shard of icy blue steel greatsword with a dark spine and near-white bevel rises in the lower right foreground. Golden round rising sun behind the hat on a deep midnight indigo background. Hero fills the square. Readable silhouette even at 32px. Crisp stylized low-poly faceted game key art, large graphic planes of flat color, strong directional light, minimal details, graphic negative shapes, intentional hard corners and clean edges. Palette #1D1D36 #0D5263 #098F94 #FF371C #FFAB33 #DDFFFF. Keep an elegant focal point and clear separation. Full bleed edge to edge square artwork, no border, no text, no watermark, no mockup, no badge frame, no margins, no rounded corners, no backdrop outside the artwork.

</details>
