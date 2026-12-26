# 《青墨行》（SwordMan）Agent 开发规范

本项目是基于 Rust 2024、Bevy 0.20.1 与 Avian3D 0.8 的东方武侠动作游戏，支持离线单机与联网多人。文档、界面文案、提交摘要与正文、PR 说明统一使用简体中文。

## 1. 按需查阅索引

动手修改前，按任务涉及范围先读对应权威文档（完整总览见 [开发手册](docs/README.md)）：

- **编译、预览、采样与排障**：[开发指南](docs/development.md) · [联网与自建部署](docs/online.md)
- **核心玩法、门派架构与权威边界**：[游戏设计](docs/design/game-design.md) · [门派与联机扩展架构](docs/design/gameplay-architecture.md) · [双端权威边界](docs/design/gameplay-architecture.md#boundary) · [SM05 网络同步](docs/design/network-sm05.md)
- **门派职业与数值基线**：[八大门派总纲](docs/classes/roadmap.md) · [弓手逐月](docs/classes/archer/design.md) 及 `docs/classes/` 下各职业方案
- **角色、武器、怪物、特效与建筑**：[SwordMan 美术规范](docs/art/style-guide.md) · [环境模型库](docs/art/environment/README.md) · [Sculta 技能](.agents/skills/sculta/SKILL.md)

## 2. 工作区与双目标编译约束

- **必须显式指定 `--workspace`**：根 `Cargo.toml` 设置了 `default-members = ["apps/client"]`，裸跑 `cargo check` / `clippy` / `test` 只会编译桌面客户端，漏掉 `apps/server` 与无界面模拟库。
- **`crates/simulation` 双重编译**：`crates/simulation/src/modules.rs` 通过 `include!` 同时被桌面客户端 `apps/client/src/main.rs` 和无界面库 `crates/simulation/src/lib.rs`（`build.rs` 注入 `cfg(headless)`）编译。修改 `crates/simulation/` 后，必须确认桌面端与 `headless` 端（`-p swordman-simulation -p server`）均无编译和 Clippy 告警；仅桌面依赖的逻辑或测试分别用 `#[cfg(not(headless))]`、`#[cfg(all(test, not(headless)))]` 隔离。
- **保护编译期嵌入与外部引用路径**：`assets/**`、`docs/ui/qingmo-dawn.png`、`docs/world/m17/routes.csv`、`apps/server/admin/index.html` 等文件通过 `include_bytes!` / `include_str!` 在编译期嵌入，`website/` 与 `tools/publish-pages.sh` 也引用了特定 `docs/` 图片；移动或重命名前必须全局检索。

## 3. Rust 测试组织

- **测试与实现分文件**：不要在业务模块内写内联 `mod tests { ... }`（避免触发 Clippy `items_after_test_module`）。统一在模块**末尾**声明 `#[cfg(test)] mod tests;`，测试代码放入同级 `tests.rs`（辅助函数放入该测试文件或 `test_support.rs`）。
- **区分客户端双入口**：`apps/client` 同时包含库（`lib.rs`）和可执行程序（`main.rs`），库测试使用 `src/lib_tests.rs`，二进制测试使用 `src/tests.rs`。
- 拆分或重命名测试模块后，用 `cargo test --workspace --locked -- --list` 核对用例数量，防止过滤条件失效漏跑。

## 4. 门派数值、协议与数据兼容

- **数值与平衡表同步**：调整门派、成长或战斗系数时，同步复跑 `python3 tools/archer-balance.py`（更新 `docs/classes/archer/balance.csv`）与 `python3 tools/class-balance.py`（更新 `docs/classes/balance.csv`），保持设计文档参数、模拟脚本与代码一致。
- **存档与数据库迁移**：修改 `crates/simulation/src/save/profile.rs` 或 `crates/protocol` 时保持旧版单机存档向后兼容；服务端表结构变更须在 `apps/server/migrations/` 下按序号新增 `.sql` 迁移，禁止篡改已发布的旧迁移文件。

## 5. 美术资产与 Sculta 管线

- 新增或修改角色、NPC、怪物、Boss、武器、装备、建筑及其动作和特效时，**先阅读并遵循 [SwordMan 美术规范](docs/art/style-guide.md)**。按改动涉及的类别在实际游戏机位（城镇/野外 47°、演武场 39°、全景 64°）检查实机表现，优先保证战斗视距下的剪影辨识度与独立识别特征。
- 编辑 `art/*.sculta` 时遵循 [Sculta 技能](.agents/skills/sculta/SKILL.md)（Sculta 为 Z 向上、正面朝 −Y；导出至 Bevy 为 Y 向上、Z 向南）。修改模型或握姿后运行对应烘焙与校验工具（`python3 tools/bake-kestrel.py`、`python3 tools/check-grip.py`、`python3 tools/bake-bow.py`、`python3 tools/bake-environment.py --check`）。

## 6. 文档结构、验证门禁与发布安全

- **维护 `docs/` 分层**：`docs/` 顶层仅保留 `README.md`、`playing.md`、`development.md`、`online.md`、`CHANGELOG.md`；新增文档按主题归入 `art/`、`classes/`、`design/`、`performance/`、`releases/`、`ui/`、`world/`（子目录内文件不加重复目录前缀），并更新 [docs/README.md](docs/README.md)。
- **隔离预览与临时产物**：运行实机预览或采样时使用隔离参数（`--preview`、`--practice`、`tour`、`--login-preview` 等），避免改写正式存档。截图、录像与性能原始数据留在 `target/`，禁止向仓库提交临时录像、原始大表或 `.zip` 基准压缩包；构建目录超限时用 `tools/target-budget` 或 `cargo trim` 清理。
- **提交前必跑检查**：
  ```sh
  cargo fmt --all -- --check
  cargo clippy --workspace --locked --all-targets -- -D warnings
  cargo test --workspace --locked
  ```
- **[PR 合并与分支清理](docs/development.md#pr-合并与分支清理)**　从最新 `main` 创建工作分支并提交 PR，禁止直接推送 `main`。所有 PR 统一使用 **Squash Merge（压缩合并）**。确认合并成功且源分支没有新增或未推送的提交后，删除远端和本地源分支。
- **标签安全**　未经用户明确要求，严禁创建或推送 `v*.*.*` 标签（推送版本标签会直接触发多平台安装包发版与生产服务器自动滚动部署）。

## 7. Git 提交规范

所有新提交（含 Squash Merge 生成的提交）必须遵循 [约定式提交 1.0.0](https://www.conventionalcommits.org/zh-hans/v1.0.0/)。提交前核对标题，格式为 `<类型>(<范围>): <简体中文摘要>`，省略范围时写作 `<类型>: <简体中文摘要>`。

- **类型** 使用小写英文。新功能用 `feat`，修复缺陷用 `fix`，性能优化用 `perf`。其他常用类型有 `docs`（文档）、`refactor`（重构）、`test`（测试）、`style`（格式）、`build`（构建）、`ci`（持续集成）、`chore`（维护）和 `revert`（回退）。
- **范围与摘要** 范围可选，用模块名标明影响区域。英文冒号后留一个空格，摘要用动词开头，简述具体改动。需要补充原因或影响时，空一行再写正文。
- **破坏性变更** 在标题的冒号前加 `!`，或在页脚写明 `BREAKING CHANGE: <不兼容之处和迁移方式>`。

```text
fix(client): 修复队伍传送后键盘失效的问题
perf(server): 按快照频率更新跨线队友位置
docs: 补充联机传送条件
```
