# 青墨行（SwordMan）开发指南

[下载与游玩](../README.md) · [开发手册](README.md) · [游戏设计](design/game-design.md) · [变更记录](CHANGELOG.md)

[源码启动](#从源码启动) · [测试与截图](#测试与截图) · [性能采样](#性能采样) · [代码导览](#代码导览) · [PR 合并与分支清理](#pr-合并与分支清理) · [构建与发布](#推送标签构建) · [官网发布](#官网发布) · [CI 缓存](#ci-缓存) · [构建空间](#管理构建空间) · [Sculta](#sculta)

## 桌面联网版

工作区使用 [玩家端](../apps/client/)、[服务端](../apps/server/) 和 [GPUI 管理中心](../apps/admin/) 三个应用，通用规则与协议放在 [crates](../crates/)。联网账号、管理中心、桌面连接与自建部署见[联网指南](online.md)。容量验收见[百人联机压测基线](performance/README.md#server-scale)。默认 Cargo 命令只处理客户端，全量检查使用 `cargo test --workspace --locked`。管理中心使用系统 OpenSSH，安装包单独发布到 GitHub Releases。

## 本地异常诊断

单机、联网、演武和地图巡览启动时，桌面客户端同时启动一个同程序的轻量诊断进程。游戏只向专用管道发送结构化事件。出现 Rust panic 时立即保存报告，遇到 `AppExit::Error` 或管道意外关闭时显示软件绘制的诊断窗口。正常退出发送成功标记，不弹窗。正常断线回到角色列表只记录阶段。

- 记录最近 40 条事件。警告与错误只保留级别、模块和行号。异常文本仅用于匹配已知类别，调用栈仅提取指定模块的符号。请勿记录账号、密码、票据、角色名、聊天、原始网络报文、命令行或完整路径。
- [各平台日志目录](../README.md#异常退出与反馈)不可写时尝试系统临时目录下的 `SwordMan/logs`。诊断进程不可用时，主进程仍会尝试保存 panic 和显式错误退出报告。整机断电、两个进程同时终止或没有可用桌面时，不能保证写入或显示界面。
- 调试构建可运行 `cargo run --locked --bin swordman -- --diagnostics-preview`。这会主动触发一次测试 panic，预期退出码为 `101`，报告写到 `target/diagnostics-preview/`。按回车或点击按钮复制，核对文件内容，按 Esc 关闭。预览不访问账号或存档。
- 回归联网选角时，在独立测试服分别使用 4 级弓手、5 级四职业及 200 级弓手。进入场景后打开角色面板，对照场上模型和预览。职业切换时，两个模型的旧挂点都必须先移除，再查询并更新装备。

## 从源码启动

项目使用 Rust 2024、Bevy 0.20.1 和 Avian3D 0.8。安装 Rust stable，在仓库根目录运行下列命令。Linux 系统依赖可参考 [客户端构建工作流](../.github/workflows/client.yml)。编译 GPUI 管理中心或运行全工作区测试时，需要同时安装 XKB 与 X11 的开发包，Ubuntu 可安装 `libxkbcommon-dev`、`libxkbcommon-x11-dev`、`libxcb-xkb-dev`、`libxcb-xinput-dev` 和 `libx11-xcb-dev`。

```sh
cargo run --release --locked
```

编译完成后可直接运行 `./target/release/swordman`。[单机与联网建角](playing.md#逐月试玩)默认开放弓手。下表的 `--archer` 用于指定演武角色。游戏入口为 [apps/client/src/main.rs](../apps/client/src/main.rs)。[隼的 GLB](../assets/kestrel.glb) 在编译时嵌入程序，包含角色、双手重剑和 14 段动画。日常开发可使用已导出的模型。

| 启动目标 | 命令 |
| --- | --- |
| [管理中心](online.md#管理中心) | `cargo run --release --locked -p swordman-admin` |
| 轻量启动器（默认无参启动） | `cargo run --release --locked -- --launcher` |
| 跳过启动器直入单机 / 联网 | `cargo run --release --locked -- --offline` / `--online` |
| 临时满级剑客，开放所有传送点 | `cargo run --release --locked -- tour` |
| 直达无怪演武场 | `cargo run --release --locked -- --practice` |
| 直接挑战四名守卫 | `cargo run --release --locked -- --battle` |
| 一级伞客挑战守卫，追加 `--umbrella-peak` 试满级 | `cargo run --release --locked -- --battle --umbrella` |
| 一级弓手自由练习 | `cargo run --release --locked -- --practice --archer` |
| 200 级弓手挑战守卫，武器强化 +100 | `cargo run --release --locked -- --battle --archer --archer-peak` |
| 使用隔离角色检查登录 | `cargo run --release --locked -- --login-preview` |

常规启动会进入轻量启动器（读写 `launcher-state.json`，随后按所选模式启动 `--offline` 或 `--online` 并读写正式存档）。地图巡览、直达演武、录制、性能采样与预览入口不写正式角色文件。巡览沿用本机设置，操作和临时角色规则见[地图巡览](playing.md#地图巡览)。

## Rust 测试文件

[《Rust 程序设计语言》](https://doc.rust-lang.org/book/ch11-03-test-organization.html)允许单元测试和实现同文件。为避免在测试模块之后追加业务代码触发 Clippy 的 `items_after_test_module`，本项目将测试放在独立文件中。

- **单元测试**在所属模块末尾声明 `#[cfg(test)] mod tests;`。按 [Rust 模块路径规则](https://doc.rust-lang.org/reference/items/modules.html#module-source-filenames)，`src/foo.rs` 和 `src/foo/mod.rs` 两种布局都对应 `src/foo/tests.rs`。测试可用 `use super::*;` 访问父模块的私有实现。示例见[箭矢碰撞](../crates/simulation/src/archery/tests.rs)。
- **包内有多个入口**时要避免共用同一个文件。一般 `src/lib.rs` 或 `src/main.rs` 对应 `src/tests.rs`。客户端同时有两者，因此库入口使用 `mod lib_tests;` 加载 `src/lib_tests.rs`，可执行程序使用 `src/tests.rs`。
- **共享模拟**由桌面和无界面目标分别编译。只依赖桌面的测试用 `#[cfg(all(test, not(headless)))]`，两端共用的测试保留 `#[cfg(test)]`。由 `include!` 拼入的代码在所属模块声明测试，测试辅助函数统一放入对应的测试文件或 `test_support.rs`。
- **集成测试**放在各包根目录的 `tests/`，通过公开接口验证行为。Cargo 将每个顶层测试文件编译成独立的测试程序。示例见[服务端连接测试](../apps/server/tests/socket.rs)。

拆分或重命名后，用 `cargo test --workspace --locked -- --list` 按编译目标比对用例，另加 `--ignored` 核对忽略项。同步更新带模块名的测试命令和 CI 过滤条件，避免筛选到零项仍显示成功。

## 测试与截图

```sh
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked --no-fail-fast
```

常用预览入口覆盖登录、场景预热、城内交易、居民、装备和野外测试，满级与巡猎复测命令见[一、二章续航基线](world/chapters-1-2.md#auto-hunt)及[野区扩容](world/field-expansion.md#tuning)。运行预览时可使用 `cargo run --release --locked -- --preview`，或在构建后将下列参数传给 `target/release/swordman`。

| 参数 | 验证内容或输出位置 |
| --- | --- |
| `--launcher-preview`（可配 `--update-manual` / `--update-downloading` / `--update-mandatory`） | 轻量启动器与更新态预览，写入 `target/preview.png` |
| `--preview` / `--battle --preview` | 单张预览，写入 `target/preview.png` |
| `--town-preview` | 九处地标、桥梁、遮挡和演武往返，写入 `target/qingmo/` |
| `--loading-preview` | 启动插画与实景，写入 `target/loading.png`、`target/after-loading.png` |
| `--settings-preview --battle` | 暂停、改键、画质、声音和上线通知，截图和隔离配置写入 `target/settings-preview/` |
| `--preview --social-preview --presence-preview` | 使用本地名册模拟[好友上线](design/ui-upgrade.md#上线通知)，写入 `target/preview.png` |
| `--character-preview` | 旋转角色模型，四组装备的八向截图写入 `target/character/` |
| `--service-preview` | 强化、修炼、购买与读档 |
| `--sale-preview` | 1920×1080 行商按量出售药品与淬锋砂，核对跨堆扣除、余额和读档 |
| `--field-preview` | 青墨镇周边四地遭遇与高等级战斗 |
| `--journey-preview` | 行囊、服药、武功和归燕诀 |
| `--sky-preview` | 天阙城、五处野外和章末首领 |
| `--demo` / `--battle-demo` | 移动 270 帧、战斗 210 帧，分别写入 `target/demo/`、`target/battle-demo/` |
| `--flip-demo` | 八方向三段跳各 60 帧，写入 `target/flip-demo/` |

启动时先在登录页预热，角色骨骼与模型就绪后在插画下绘制实际场景。可见网格和渲染管线连续多帧稳定后才开放操作。进入新阶段或增加渲染管线时重新计时，详见[客户端性能与启动预热基线](performance/README.md#client)。

### 绣娘实机与验收

```sh
cargo run --locked -p client --bin swordman -- --battle-demo --embroiderer --embroiderer-peak
cargo run --locked -p client --bin swordman -- --embroiderer-review
cargo run --locked -p client --bin swordman -- --embroiderer-review --poses
python3 tools/bake-silk.py
```

第一条输出 210 帧青岚庭演示至 `target/battle-demo`。后两种检查图仅调试构建可用，输出在 `target/embroiderer`。模型与挂点在 [embroidery.rs](../apps/client/src/longbow/embroidery.rs)，生成几何和技能特效共享同一次姿势计算规则。音效脚本仅需 NumPy。联机、数值、巡猎与压力复现见[千丝引报告](classes/embroiderer/report.md)。

## 性能采样

```sh
cargo run --release --locked -- --profile
python3 tools/perf-report.py
cargo run --release --locked -- --field-profile
```

`--profile` 自动跑五个场景，加 `--continuous` 可暂时取消更新频率限制。`--field-profile` 依次采集分散、交战、聚集和密集震地，写入 `target/perf/field-frames.csv`。加 `--field-quick` 进行短测，单独写入 `target/perf/field-quick.csv`。桌面默认高画质，可加 `--field-low` 或 `--field-medium`。每次换档前保留上一份 CSV。

[客户端、Metal 呈现与同屏容量基线](performance/README.md#client) · [百人联机压测基线](performance/README.md#server-scale) · [群战续航与经验曲线](world/chapters-1-2.md#auto-hunt)

## 代码导览

- [固定模拟入口](../crates/simulation/src/simulation.rs) 与 [双端协议边界](design/gameplay-architecture.md#boundary) 明确本地操作、服务端权威范围与角色隔离。角色数据结构在 [save/profile.rs](../crates/simulation/src/save/profile.rs)，本机存储通过 Store 提交。
- [问鼎江湖](../crates/simulation/src/endgame/) 使用独立场景和每次挑战的临时状态。只有材料、巅峰、通关与穿戴记录进入原版角色存档。操作见[满级挑战](playing.md#问鼎江湖)。用 `cargo test --release --locked endgame` 复测单人输入、满包、暂停、写入冲突和重试，用 `cargo test --release --locked protocol::tests` 复测协议。

- [本地输入](../crates/simulation/src/input.rs) 把按键和演示脚本转换成带角色 ID 与序号的操作命令。角色的三槽由[门派和武器](../crates/simulation/src/character.rs)解析。[场景](../crates/simulation/src/scene.rs)分别管理守卫。当前只开放离线单人剑客，双角色模拟用于验证命令、战斗与切图互不干扰。
- [移动](../crates/simulation/src/movement.rs) 使用 60 Hz 固定步长和 Avian3D 胶囊体扫掠。XZ 为地面，Y 为高度。直跑和斜跑的地面最高速均为 5.4 米每秒，离台宽限 5 帧，跳跃输入缓冲 7 帧。
- [角色与镜头](../apps/client/src/view.rs) 沿用剑客原型「隼」与重剑「破晓」的基础外观和原有 13 段动画，新增一段收腿抱剑的前滚翻。跑步按实际移动距离采样，朝镜头纵向移动时略侧身持剑。镇内从水平向下俯视 47°，大地图为 64°，演武场为 39°。镜头随台面高度变化，空中只跟随跳跃高度的 20%。
- [青墨镇](../crates/simulation/src/town/mod.rs) 使用固定布局的三维网格。地形、河道和通行碰撞见 [landscape.rs](../crates/simulation/src/town/landscape.rs)，民居与普通门楼见 [buildings.rs](../crates/simulation/src/town/buildings.rs)，独立地标及锻造道具见 [models.rs](../crates/simulation/src/town/models.rs)，布景与居民见 [streets.rs](../crates/simulation/src/town/streets.rs)，特色道具见 [props.rs](../crates/simulation/src/town/props.rs)。[全镇地图](../crates/simulation/src/town/atlas.rs) 使用同一场景的正交远景。
- [青岚庭](../crates/simulation/src/court.rs) 使用分面顶点色网格建立石台、门楼、红枫与围栏。美术基准见[项目美术规范](art/style-guide.md)。
- [战斗](../crates/simulation/src/combat.rs) 定义各招式的伤害、动作帧、衔接窗口和命中停顿。[怪物](../crates/simulation/src/enemy.rs) 使用同一套地形碰撞。[守卫模型](../apps/client/src/demon.rs) 分部位驱动腿、躯干和持刀手臂。[战斗特效](../apps/client/src/feedback.rs) 沿双手握点的实际动画轨迹绘制剑光。[弓手战斗](../crates/simulation/src/archery.rs)处理蓄力与飞箭碰撞，[长弓与衣装](../apps/client/src/longbow.rs)负责角色外观和弓光。
- [测试](../apps/client/src/tests.rs) 覆盖移动与跳跃、八方向群攻、93 个目标的命中去重、追击登台、跳跃躲刀、连段衔接和重开。另有[输入时序](../apps/client/src/tests/input.rs)和[双角色与切图](../apps/client/src/tests/instances.rs)回归。[演示](../apps/client/src/demo.rs) 将模拟按键送入实际输入系统，使用每秒 30 帧的固定采样。战斗路线检查九种剑招均有命中且成功清场。

[一、二章与挂机基线](world/chapters-1-2.md) · [十二野区扩容与首领](world/field-expansion.md) · [北溟关与天阙城](world/chapters-3-4.md) · [历史版本记录](CHANGELOG.md)

## PR 合并与分支清理

从最新 `main` 创建工作分支，通过 PR 提交改动，禁止直接推送 `main`。所有 PR 统一使用 **Squash Merge（压缩合并）**，每个 PR 在目标分支上保留一个提交。

1. 处理审查意见，等本次改动触发的 CI 检查全部通过后，在 GitHub 选择 **Squash and merge**。
2. 确认 PR 状态为 **Merged**。若远端源分支仍存在，确认它仍指向该 PR 合并时的最后一次提交，再点击 **Delete branch** 删除它。
3. 切回并更新 `main`。确认本地源分支没有未推送的提交后，删除本地源分支。后续改动从最新 `main` 另开分支。

使用 GitHub CLI 时，确认本地与远端源分支均指向已通过检查的提交后，可运行 `gh pr merge <PR编号> --squash --delete-branch` 完成合并和清理。

压缩合并会生成新的提交哈希。源分支若仍显示领先，请核对 PR 的 **Merged** 状态和合并提交，避免重复合并。

## 推送标签构建

推送到 `main` 会触发[客户端工作流](../.github/workflows/client.yml)和[服务端工作流](../.github/workflows/server.yml)。PR 则按各工作流配置的文件路径分别触发检查。客户端执行格式与 Clippy 检查、共享库及客户端库测试、选定的主程序测试和 Windows、macOS 编译检查（PR/主干 macOS 检查固定使用 `macos-15`，避开拥挤的 `macos-latest` 机池；[rerun-unstarted.yml](../.github/workflows/rerun-unstarted.yml) 会在检测到托管运行器 0 步分配超时取消时自动执行 `--failed` 重试，上限 5 次尝试）。服务端执行编译、原子存档测试与 MySQL 8.0 联机回归。要跑完整工作区，请用[本地测试命令](#测试与截图)。

生产只读预检使用保留的 `vX.Y.Z-preflight.N` 标签，N 从 1 开始。创建标签前仍须单独获得授权。只将其指向已审查并合并到当前 `main` 的提交，且该提交必须包含预检标签排除规则。推送预检标签不会打包、发布、部署或取消主干检查。通过 GitHub Actions 选择「生产环境只读预检」，在对应标签上手动运行。环境保护保持生效，标签与当前主干不一致时拒绝连接。检查成功仅代表预检已执行，仍需核对报告中的缺项和未验证项。

其他 `v*.*.*` 标签会启动发布。标签的数字版本须与工作区 [Cargo.toml](../Cargo.toml) 一致。同一提交同时触发主干和标签构建时，主干检测到版本标签就跳过构建。如果主干已启动，标签任务使用工作流 ID 和提交 SHA 取消同一工作流仍在排队或运行的主干推送任务。查询或取消失败时保留构建并打印警告。删除标签不会执行构建。

- **客户端**并行构建 Windows x86_64、Linux x86_64 和 macOS arm64 安装包。首次发布需配置 [macOS 签名与公证](../packaging/macos/README.md)。DMG 验证失败会阻止客户端 Release 发布。
- **管理中心**独立生成以 `SwordManAdmin-<完整标签>-` 开头的 Windows 安装程序、Linux AppImage 和 macOS DMG。仅在 GitHub Releases 提供三份安装包。打包目录与玩家端分开，官网、玩家更新索引和增量包都不含管理端。
- **服务端**完成联机回归后，推送同标签 GHCR 镜像。等待三平台玩家包与官网更新清单匹配本次标签后，再部署至生产服务器（连接独立云 MySQL 8.0）。从旧 PostgreSQL 版本升级或迁至新服务器时请核对[独立云 MySQL 8.0 部署说明](online.md#自建生产环境)。

三个玩家安装包及对应 Velopack 更新文件的文件名都包含完整标签或基础版本。以 [v0.9.1](releases/v0.9.1.md) 为例，发布后在 **Releases → Assets** 下应看到以下主安装包（同时附带各通道 `releases.<channel>.json` 与 `SwordMan-<version>-<channel>-full.nupkg`，有上一版基线时另附 `*-delta.nupkg`）。

| 平台 | 安装包 | 更新通道 |
| --- | --- | --- |
| Windows x64 | `SwordMan-v0.9.1-windows-x86_64-setup.exe` | `win-x64` / `win-x64-rc` |
| macOS Apple 芯片 | `SwordMan-v0.9.1-macos-arm64.dmg` | `osx-arm64` / `osx-arm64-rc` |
| Linux x86_64 AppImage | `SwordMan-v0.9.1-linux-x86_64.AppImage` | `linux-x64` / `linux-x64-rc` |

三平台玩家和管理中心的安装包、各玩家通道的 Velopack 索引与完整包全部就绪后，工作流以 `docs/releases/<完整标签>.md` 生成 GitHub Release。首行采用 `# 青墨行 · 千丝引 v0.9.1` 这样的格式，标题末尾须与完整标签一致，整个文件作为发布说明。缺少对应文件时由 GitHub 自动生成说明。重跑会替换同名附件，保留已有的标题和说明。如果对应版本仍是草稿，上传成功后会发布该草稿。候选版标签（含 `-`）会自动标记为 prerelease。

也可以在 **Actions → Build SwordMan client** 的运行记录中从 **Artifacts** 下载各平台的构建产物。打包命令、安装版本号和图标源文件见[安装包维护说明](../packaging/README.md)。

### 官网发布

仓库 **Settings → Pages** 保持从 `gh-pages` 根目录发布，自定义域名为 `swordman.io`。GitHub 原生的 Pages 部署只允许来自 `gh-pages`。同步任务使用内置 `GITHUB_TOKEN` 写入静态文件并显式请求 Pages 构建，避免自动提交未触发部署。无需个人令牌。

- **PR 检查**　涉及官网、资源、版本或相关工作流的 PR 会组装静态站点（含静态 `version.json`），核对版本、下载链接和引用资源，不上传或部署。
- **正式发布**　客户端发布 GitHub Release 后调用 [Pages 工作流](../.github/workflows/pages.yml)。仅接受最新正式版 `vX.Y.Z`，拒绝回滚。工作流从该标签的提交读取 `website/`，补齐 HTML 和 CSS 引用的图片，生成 `https://swordman.io/version.json` 供启动器检查版本与获取手动下载兜底地址，并保留 `CNAME` 和 `.nojekyll`。部署前再次核对标签提交和三个已上传的非空安装包，逐一检查下载链接可访问后再发布。等待新构建对应的提交与 `gh-pages` 一致，部署后比对[线上首页](https://swordman.io/)与构建产物的 SHA-256。
- **手动重发**　在 `main` 运行 `gh workflow run pages.yml --ref main`。任务从最新正式标签重新组装官网，未发布的主分支页面不会上线，也无需重新打包或部署游戏服务器。

### CI 缓存

客户端、服务端和 CI 配置检查各自按 PR 编号或 Git 引用分组，官网预览按 PR 编号分组。同组有新提交时取消尚未完成的旧检查，不影响其他 PR。缓存预热按分支保留最新任务。构建取消后仍会留下运行记录。版本标签构建、官网正式部署和生产服务部署不会被新提交中断。

只有 `main` 上的构建可写入共享依赖缓存。PR 和版本标签只读，正式发布仍从标签源码构建。保存前清理工作区自身产物，签名凭据和安装包不进入缓存。[缓存键](../.github/scripts/cache-key.py)区分系统、架构、构建用途和 Rust 编译器，并按依赖及构建配置计算指纹。只改工作区版本号可复用原缓存。在 Actions 运行摘要中查看精确命中（`exact`）、兼容回退（`fallback`）或未命中（`miss`），以及缓存大小、恢复耗时、编译数量和各阶段耗时。

| 操作 | 自动运行 | 在 `main` 手动运行 |
| --- | --- | --- |
| [预热三端发布依赖](../.github/workflows/warm-release-cache.yml) | 主分支依赖、工具链或相关构建配置变更时，以及每周二、五 02:17 UTC。精确命中则跳过重复编译。预热不打包、不签名、不发布 | `gh workflow run warm-release-cache.yml --ref main -f verify=true`。连续构建两轮，第二轮使用三台新执行器，须精确命中并重编客户端。省略 `-f verify=true` 则只预热 |
| [清理历史缓存](../.github/workflows/cache-cleanup.yml) | 每日 05:23 UTC，以及主分支客户端、服务端或预热工作流成功后 | `gh workflow run cache-cleanup.yml --ref main` 默认只预览。查看运行摘要中的候选项后，加 `-f apply=true` 才会执行删除 |

清理任务只使用 `main` 的脚本。仓库缓存总量超过 **8 GiB** 时才处理可识别的旧 Rust 缓存，包括过时的主分支副本、已关闭 PR 和历史标签缓存。各平台和用途都保留一份优先级最高的主分支缓存，开放 PR 的缓存与未知键不受影响。最新标签的缓存仅在主分支已有对应的新格式缓存且编译器版本不低于它时才可清理。

## 管理构建空间

开发配置关闭调试符号，保留增量编译。项目使用 [tools/target-budget](../tools/target-budget) 统计磁盘占用并调用 Cargo 清理。所有操作限定到本项目 target。

| 命令 | 行为 |
| --- | --- |
| `tools/target-budget` | 显示占用，超过 5120 MiB 时预览清理范围。可用 TARGET_MIB 修改阈值 |
| `tools/target-budget --apply` | 仅超限时清理工作区自身构建产物，保留第三方依赖。之后用 cargo run 重建 |
| `tools/target-budget --full` | 仅超限时删除整个本地 target，包括依赖和预览截图，需要全量重编 |
| `cargo space` | 无条件预览整个 target 清理范围 |
| `cargo trim` | 无条件清理工作区自身产物，保留依赖 |

这是手动触发的软预算。未添加后台任务，也不会在正常构建时自动删除文件。Cargo 的清理预览可能重复统计硬链接，以 du 实测为准。

## Sculta

[环境模型资源库](art/environment/README.md) 包含听雨客栈、望水楼、鸣铁铺和 8 个可复用部件。使用 `python3 tools/bake-environment.py --preview` 重建模型和预览，使用 `python3 tools/bake-environment.py --check` 验证导出文件。运行游戏只需要已导出的模型。

角色的造型与动作应遵循 [SwordMan 美术规范](art/style-guide.md)。Sculta 接入配置见 [项目技能](../.agents/skills/sculta/SKILL.md)。

编辑 [角色源文件](../art/kestrel.sculta) 或 [重剑源文件](../art/daybreak.sculta) 后，执行以下命令。工具调用 Sculta 严格检查并生成几何，随后组装关节、求解双臂并写入十四段动画。可用环境变量 SCULTA 指定 CLI 路径。

```sh
python3 tools/bake-kestrel.py
python3 tools/check-grip.py
cargo run --release --locked
```

如需单独导出重剑，可运行以下命令。

```sh
~/.local/share/sculta-0.4.6/node_modules/.bin/sculta eval --strict --scene --out assets/daybreak.glb < art/daybreak.sculta
```
