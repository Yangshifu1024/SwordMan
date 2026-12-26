# SwordMan 开发交接

> 本文记录早期计划与验收。当前采用原生客户端、自建服务及独立 GitHub Pages 官网。Web 游戏和 Cloudflare 发布已退役。请先阅读[最新交接](m18/handoff.md)及[部署说明](../online.md)。

**[v0.5.0](../releases/v0.5.0.md)**　已接入 [M18.0 与 M18.1](m18/report.md)。满级后在城内按 V 打开[问鼎江湖](../playing.md#问鼎江湖)。[M18.2-A 与 M18.2-B](m18/web-2.md) 已接入 Web 流式加载、离线缓存和独立服务器。[M18.2-C1/C2](../online.md) 已接入账号、管理后台、角色持久化和跨端接管。[M18.2-D1～D3](../online.md) 已在原版青墨镇接入双端同图、服务器战斗与成长存档。[M18.3 共享世界](../online.md) 已接入分线、组队、贡献归属和聊天，已完成 F～G 本机发布版百人同图对照、四城十七野和 28 项委托回归。Web 与 Linux 原生端用各章城门存档验证进出城、出招与返回选角。[M18.4 A～F](../online.md) 已接入在线单人挑战、四人秘境、分线世界首领、好友和公会。下阶段为 M18.5 经济与托管，Cloudflare 首次实部署单独跟踪。完整网络版验收后，下线两端单机入口并移除离线玩法代码，保留用户已有存档文件。

**[v0.4.0](../releases/v0.4.0.md)**　离线单角色剑客。四城十七野、四座演武场、二十八项委托、十七位野外首领与四位章末首领。[M15](m15-report.md) 增加舆图、路标和据点传送。[M16](m16-report.md) 开放北溟关。[M17](m17-report.md) 开放天阙城与五处野外，Lv.150 可乘车。普通等级上限为 Lv.200，随后转入巅峰。其他门派与联网仍在预研。

<a id="field-expansion"></a>
### 十二野区扩容与独立野外 Boss · P0～P7

[交付报告](../world/field-report.md)汇总分阶段提交、前台性能、平台验证和收益变化。[数量与八只编制](../world/field-expansion.md#counts)从 1,074 个存活点扩至 3,431 个。布点、身份与单次生命分别见[实地热图](../world/survey.md)、[固定营地](../../crates/simulation/src/wild/sites.rs)和[地图实例约定](../design/gameplay-architecture.md#field-population)。巡览模式 `cargo run --release --locked -- tour` 开放所有现有路标与领地，不写正式角色。

- **存档**　升级前备份角色与设置。旧档已到访的野外不代开路标或领地。野外首领重生等待保留剩余模拟时间，离线不推进。章末挑战独立重开。
- **复测**　优先看[同级决斗与收支](../world/p6/README.md)。复查茶马古道早期升级速度和沉砚峡旧挂机点，增加锚点时保留原点对照。[实机图鉴](../world/field-art.md)用于模型、动作和预热回归。
- **性能**　[前台基线](m15-p0.md)与[百倍容量目标](m16-performance.md)独立跟踪。十二图满编合计只表示地图出生点。新一轮同机应用和实际上屏结果见[扩容复测](../world/field-report.md#performance)。

### 历史版本与验收

**双城版本**　[游戏 v0.2.0](../releases/v0.2.0.md) 以[玩法设计 v1.3](../design/game-design.md)为基线。该版本可玩内容是离线单角色剑客、双城、两地演武场和七张野外地图，含十二项委托、两位章末首领和主动挂机。成长规则覆盖普通等级 1～200 及巅峰。地图和委托按 1～100 级制作。第三、四章、其他门派、账号与联网服务仍属扩展方向。

**双城交付与性能**　[交付报告](m14-report.md)列出各里程碑版本、实测路线和已知限制。[同屏实战容量专项](../performance/capacity.md)提供测试入口与逐帧记录。[前台实战基准与优化](../performance/foreground-capacity.md)记录了真实上屏时间、运行命令和压测数据。[Metal 呈现与前台容量复测](../performance/metal-timing.md)对齐 GPU 完工、呈现请求和上屏时间。100 倍容量尚未达成。原始玩法版空场未稳定达标，事务呈现版本连续重绘时空场和 246 只均连续三轮通过。247～926 只为额外加密诊断。升级 Bevy 或增加透明渲染前的中间效果时，需复核 [macOS 主世界绘制](../../apps/client/src/world_pass.rs) 的适用条件。

**M14 验收**　见[赤霞城、两条百级路线和挂机测试](../world/chixia.md)。Lv.50 后找书吏乘驿车，赤霞城由驿丞负责返程。H 或左上角开启挂机。场景、客栈和最后安全点独立保存。退出后不恢复挂机。切后台只放行主动挂机，暂停菜单与地图照常冻结战斗。压测均使用独立预览进程，避免启动正式档。

**M13 验收**　[分阶段记录](../world/chapter-route.md)包含两条新档路线、区域经济、外观对照、剧情、音量和重启验证。[后续计划](roadmap-m14.md)包含第二章与挂机规则。以下早期记录保留为历史对照，涉及版本数量与测试结果时以分阶段记录为准。

## 1. 启动与试玩

工程使用 Rust 2024、Bevy 0.20.1 和 Avian3D 0.8。XZ 为地面，Y 为高度。启动不需要美术编辑器。初次构建需能获取锁定的依赖。

```sh
cargo build --release --locked
./target/release/swordman
```

- **登录和预热**　输入或随机生成 1～8 字名号，回车进入。输入法选字期间先处理候选字。预热从启动开始，提前确认时显示章节加载页。角色档案和场景均就绪才接受游戏输入。正式角色档案与设置文件并存，目录见[运行说明](../../README.md)。
- **Web 版**　按[打包说明](../../packaging/README.md)（原 WebAssembly 章节已随 Web 版退役移除）通过 HTTP 加载 `SwordMan-web.zip` 的解压内容。桌面浏览器需支持 WebGL 2。默认低画质，首次按键或点击后启动音频。浏览器存储（历史 Web 端文件，已退役移除）和原生版共用 JSON 格式，档案与设置按站点存入当前浏览器的 `localStorage`，不会自动同步到桌面。清除站点数据会删除进度。避免多个标签页同时写入同一角色。
- **键盘退出**　登录页按 Esc、Enter。游戏内先收起面板和地图，按 Esc、↑ 选中退出游戏，回车打开确认，再按回车退出。Esc 取消确认。Ctrl+Q 等快捷键也可从面板直接打开退出确认。
- **初战**　按 M 查看地图。从南门按 E 进入茶马古道。断辕坡击杀十只灰脊狼，拾取物品，按 R 站定 5 秒回听雨客栈。靠近顾三娘按 E 交付。方向键选择，Enter 查看或确认，Esc 逐层返回。委托自动接取。按 T 打开委托簿，可直接按 Enter 轮换追踪，也可点选任务或按上下键查阅后单独追踪或取消。
- **补给与成长**　B 行囊，Q 快捷药，按 C 查看人物，按住鼠标左键左右拖动旋转模型，Enter 切换武功。P 可直接查看三门七阶，点选或用方向键查阅每一式。按 G 查阅十六门气功，点选或用方向键预览属性变化，再确认投点。到鸣铁铺强化，百草集买药，青岚庭找教头洗点。强化与换装相互独立。常用服务与任务交付分开选择。
- **追查线索**　茶田货签从狐类掉落后需要拾取。落铃驿击败铁辕后找马夫。松烟岭、白芦渡两条线索可自由排序，分别交付后开放北闸。沉砚妖王被击败后可以回城，也可在距战场中心 4～8 米处按 E 再战。
- **演武**　庭门 E 挑战、F 练习，Tab 离场，Esc 菜单重新演武。按住 J 挑飞，第三次空斩命中后按 K 震地，再用方向键接 L。R 在演武场禁用。直接运行 `--practice` 或 `--battle` 可跳过登录，不会写入正式角色档案。

## 2. 里程碑与代码入口

| 阶段 | 已接入的功能 | 回归时注意 |
| --- | --- | --- |
| P0 · `f1044ee` | [输入命令](../../crates/simulation/src/input.rs)、[角色身份](../../crates/simulation/src/character.rs)、[场景实例](../../crates/simulation/src/scene.rs)、[挥击](../../crates/simulation/src/combat.rs) | 固定模拟 60 Hz。每条怪物生命使用新 MobId，单段攻击跨有效帧去重。两名测试角色同场不重复推进，分场不互相伤害 |
| A · `951d662` | [登录](../../apps/client/src/login.rs)、[启动预热](../../apps/client/src/loading/mod.rs)、[角色档案](../../crates/simulation/src/save.rs)、[文件存储](../../crates/simulation/src/storage.rs) | 名号不作存档键。写入检查角色 ID 和预期修订号，原生版先写临时文件再替换。未知版本、损坏或冲突保留原档。客栈失效时进入后回退并提示 |
| B · `f496a72` | [归燕诀](../../crates/simulation/src/recall.rs)、[七档武功](../../crates/simulation/src/skills.rs)、[行囊](../../apps/client/src/satchel.rs)、[库存和掉落](../../crates/simulation/src/inventory.rs) | 归燕诀第 300 帧先判伤害再传送。三槽各冷却 30 帧。满包保留地面余量，金币独立。手动与自动服药共享一次消耗和冷却 |
| C · `aa21591` | [野外地形](../../crates/simulation/src/terrain.rs)、[分群与重生](../../crates/simulation/src/wild.rs)、[敌人模型](../../apps/client/src/demon/field.rs)、[城门与演武切换](../../crates/simulation/src/town/mod.rs) | 地图使用局部坐标。茶马古道 90 个普通点和 3 个精英点。离图保留重生计时，复活后的怪物不会继承上次命中 |
| D · `1e1ddf1` | [成长](../../crates/simulation/src/progression.rs)、[装备](../../apps/client/src/outfit.rs)、[居民](../../crates/simulation/src/residents.rs)、[委托](../../crates/simulation/src/quests.rs)、[服务](../../crates/simulation/src/services.rs)、[面板](../../apps/client/src/panels.rs)、[小地图](../../apps/client/src/compass.rs) | 交易校验距离、前置、库存、费用与整单容量，再保存完整角色快照，成功后更新场上组件。修订冲突时不能提前扣钱或发奖 |
| E · 经验校准 | [实测与推算](../world/field-balance.md#经验曲线校准与高等级推算)、[成长曲线](../../crates/simulation/src/progression.rs) | 保留前 15 级门槛和旧档经验。Lv.16 升 17 开始调整需求。委托与战斗共用升级及武功进阶提示 |
| 探索镜头 · `810cbc0` | [镜头模式](../../apps/client/src/view.rs) | 青墨镇和四处野外共用 47° 俯角，最小纵向视野 16.2 m。过门、归燕诀和开关地图后复核。演武与全景独立 |
| macOS 呈现 | [Metal 事务呈现](../../apps/client/src/metal_present.rs) | 单屏、至少 120 Hz、垂直同步开启且窗口可见并聚焦时启用。失焦时保留当前路径，恢复焦点后重读刷新率。多屏或刷新率未知时沿用原路径 |
| 三段跳 | [移动与碰撞](../../crates/simulation/src/movement.rs)、[实机前翻](../world/screens/triple-jump.mp4) | 二段跳后再按 Space，沿按键瞬间的方向或当前朝向前翻。松键后按二段跳速率减速，碰墙保留沿墙分量。前翻没有伤害或无敌时间 |
| 姓名等级 | [随动名牌](../../apps/client/src/nameplates.rs) | 怪物等级取自战斗实例。服务人物和普通居民的等级只作显示。名牌底边中点始终跟随头顶，怪物名牌在血条正上方。相邻名牌可重叠，首领、服务人物、精英优先绘制在上层。屏幕边缘按视口裁切 |
| 前景遮挡 · `f3f365b` | [透明材质与深度处理](../../crates/simulation/src/town/occlusion.rs) | 预热时绘制表层深度和半透明材质。遮挡时 140 ms 降到 36% 不透明度，离开后 220 ms 恢复投影与原材质。开地图与切场景时重算 |
| 动作条与武功 | [图标](../../apps/client/src/hud/icons.rs)、[武功总览](../../apps/client/src/panels/manual.rs)、[改键](../../apps/client/src/settings/mod.rs) | 启动时缓存 43 张图标，包含 21 式、14 个空中变招、跳跃、归燕诀和 6 种药品。详情保留当前气功加成，查阅其他阶位不改变实战招式。旧设置保留原绑定 |
| 角色模型 | [预览场景](../../apps/client/src/panels/model.rs)、[拖动](../../apps/client/src/panels/spin.rs)、[装备](../../apps/client/src/outfit.rs) | 复用剑客模型、装备与剑光，独立播放待机。离屏相机仅在场景预热和人物页启用。[Lv.50 +15](../world/screens/seals.png) · [Lv.200 +100 背面](../world/screens/character-back.png) |
| 游戏界面 | [常驻 HUD](../../apps/client/src/hud/bar.rs)、[人物与委托](../../apps/client/src/panels/sheets.rs)、[对话](../../apps/client/src/panels/dialogue.rs)、[报价](../../crates/simulation/src/services/quote.rs) | 鼠标和键盘共用交易与修炼校验。改数量重新报价，确认后才扣费。预热和登录共用原有启动流程。名号、属性与追踪按本地角色状态更新 |

[门派和联机扩展设计](../design/gameplay-architecture.md)说明后续权威模拟边界。目前双角色只用于本进程回归，交易尚未接入网络操作 ID 和跨客户端重试。

## 3. 验证记录

**v0.2.0 历史回归**　Apple M4 上通过 311 项原生常规测试和 18 项专项与长时测试。原生与 `wasm32-unknown-unknown` 的开发版、发布版全目标 Clippy 均通过。Web 测试使用 `cargo +stable test --locked --release --target wasm32-unknown-unknown --no-run` 编译并链接，未在浏览器内执行 Rust 测试套件。临时文件、文件锁和原子替换在原生平台验证，设置迁移测试共用[编解码逻辑](../../apps/client/src/settings/mod.rs)。

**桌面升级**　用 v0.1.0 发布的 macOS 便携版运行 `--service-preview` 生成隔离存档，再用 v0.2.0 以 `--login-preview --resume-test=<旧预览进程号>` 连续读档并用键盘退出两次。角色资料的 13 个顶层字段均通过比对，安全点坐标容差为 0.001 米。

**Linux 安装包**　[独立构建 51409675152](https://github.com/Yangshifu1024/SwordMan/actions/runs/51409675152) 为 `54815cf` 生成 DEB 和 RPM。下载后分别校验 Actions 摘要，解包比对程序、桌面入口和图标。用 v0.1.0 的 Linux 程序制作两个升级测试包，在 Ubuntu 24.04 和 Fedora 44 的 x86_64 容器中分别用 APT 和 DNF 升级到 `0.2.0-1`，验证启动预热、青墨镇中文界面与卸载。测试使用 Xvfb 和 Vulkan 软件渲染，帧时间不用于性能评估。

**浏览器实测**　Chrome 159 运行解压后的发布包，验证取名、预热后入城、移动、存档、修改帧率和刷新后继续游戏。另测旧设置迁移、损坏存档保护、读取原生测试档和[角色预览照明](../world/screens/web-character.png)。复测时使用临时浏览器配置，进入城镇移动后等待至少 3 秒再刷新。尚未在 Safari、Firefox 上复测。

在 Apple M4 的 macOS 上使用 Release 构建。名牌调整后通过 310 项常规测试、18 项专项与长时测试。检查 1、1.25、1.5、2 倍显示缩放，以及重叠、进出画面、死亡、切图和开关地图。

三段跳验收通过 826 项握剑检查。30、60、90、120 Hz 的单帧点按在 24 个逻辑帧内均前进 3 米，随后 0.1 秒的滑行距离也一致。前翻中途松键后，第 25～30 帧的水平速度与二段跳松键后前 6 帧一致。未使用前翻的既有战斗回放与基线逐步一致。离线复测需要本地缓存依赖。

```sh
cargo fmt --check
cargo clippy --locked --offline --all-targets --all-features -- -D warnings
cargo test --release --locked --offline
cargo test --release --locked --offline -- --ignored
python3 tools/check-grip.py
python3 tools/bake-environment.py --check
```

M1 验收覆盖 169 项常规与 8 项长时回归。[六项委托联测](../../crates/simulation/src/quests.rs)用分批经验模拟中间狩猎，按两种线索顺序分别完成全章，各经过四次文件写入和重载。[两条新档路线及四图半小时巡猎](../world/chapter-route.md)另以实际击杀升至 Lv.50，详见分段收支和计时范围。握剑检查 776 项通过，11 个烘焙环境模型与源文件一致。以下参数逐项传给 `./target/release/swordman`。预览和压测自动退出，截图及统计留在 `target/`。

| 实机入口 | 本轮检查内容 |
| --- | --- |
| `--login-preview`、`--loading-preview` | 隔离档案、取名、取消退出、进入城镇后键盘退出、启动插画、预热后入场。另测 `--login-preview --quit-at-login` 从登录页直接确认退出，不创建角色 |
| `--settings-preview --battle`、`--town-preview` | 暂停、改键、帧率与阴影变更、镇内巡览与演武往返 |
| `--battle-demo`、`--demo` | [战斗 210 帧](../world/screens/nameplates.mp4)，观察守卫接近主角、挑飞与落地时的名牌。移动演示 270 帧 |
| `--flip-demo` | 青岚庭八向三段跳。每组 60 帧，在第 7、16、25 帧（从 0 起算）点按跳跃，方向键只在第 25 帧按下。对照 `target/flip-demo/` 内的 `037.png` 和 `046.png`，观察翻完后角色相对地面圆环继续前进的距离 |
| `--journey-preview`、`--field-preview` | 行囊、服药、武功、归燕诀、四张野外地图、怪物预警与高等级战斗。对照 `field-187.png` 与 `field-199.png` 的茶棚材质和投影 |
| `--character-preview` | 鼠标拖动四组实装角色各一圈，覆盖 Lv.1 +0、Lv.50 +15、Lv.200 +0 与 +100。检查八向、场景角色朝向和相机停用 |
| `--service-preview` | 隔离角色在鸣铁铺从 +14 升至 +15，修炼一点、查看任务、买药、读回存档、检查名帖、当前与未解锁的武功对比，复测 P 独立开关 |
| `--residents-preview`、`--wardrobe-preview` | 12 处人物站位与八向合影共 20 张。四组角色装备、动作及低画质归燕诀共 68 张 |
| `--profile`、`--field-profile` | 前者配合 `python3 tools/perf-report.py` 复测五个原场景。后者记录真实分布、自然战斗、36 怪围攻及 93 怪震地 |

[续航与帧时间报告](../world/field-balance.md)保留每组条件与指标。三组半小时无窗口巡猎分别击杀 986、971、927 只，均到 Lv.12。另两组从新角色升到 Lv.15。前台实机六次震地各在单次结算内击杀 93 只，四场景应用更新间隔 P95 为 19.37～19.73 毫秒，仍有长帧。CPU 分段时间不能代表 GPU 实际呈现间隔。继续沿用 [Metal 预热与呈现复测方法](../performance/metal-performance.md)。

## 4. 美术证据和边界

遵循 [AGENTS.md](../../AGENTS.md) 和[美术规范](../art/style-guide.md)。[角色](../../art/kestrel.sculta)与[重剑](../../art/daybreak.sculta)造型源文件与原 13 段动画保持不变。[运行时 GLB](../../assets/kestrel.glb) 新增 `Flip`，骨架负责收腿抱剑，渲染时整模绕胶囊中心前翻，位移走原有碰撞检测。甲片、加长的剑体、强化光效和居民由程序分件生成。更改模型源文件时按 [Sculta 制作步骤](../development.md#sculta)重建。

| 观察位置 | 实机画面与检查 |
| --- | --- |
| 青岚庭 · 前滚翻 | [八方向实机录像](../world/screens/triple-jump.mp4) 以 30 帧每秒采样。Lv.1 +0 朝右、右下、下、左下，Lv.200 +100 朝左、左上、上、右上。检查双手握剑、斗笠、强化光效与落地恢复，未逐档录制中间装备 |
| 青岚庭 · 朝南待机 | [Lv.200 +100](../world/screens/hero-200.png) 保留青色斗笠、金边、红巾与重剑。另测 Lv.1 +0、Lv.50 +15、Lv.200 +0 的八向待机、跑动、连斩、举剑、重劈、突进、震地 |
| 茶马古道 · 朝南施法 | [Lv.200 +100 低画质](../world/screens/recall-low.png) 青燕与剑光错开。[一级归燕诀](../world/screens/recall.png)与[行囊](../world/screens/satchel.png)可对照 |
| 探索与遮挡 | [客栈前的名牌](../world/screens/arrival.png)、[客栈背后的半透明屋檐](../world/screens/cover.png) |
| 野外敌人 | [断辕坡灰脊狼](../world/screens/wolves.png)、[响石桥弓手](../world/screens/archer.png)、[沉砚妖王](../world/screens/gorge.png) 保留兵种轮廓与地面预警 |
| 人物与服务 | [十位常驻人物与两处野外站位合影](../world/screens/residents.png)、[鸣铁铺报价](../world/screens/forge.png)、[气功](../world/screens/training.png)、[双印名帖](../world/screens/seals.png) |
| 交互与进阶 | [人物对话](../world/screens/dialogue.png)、[委托详情](../world/screens/quests.png)、[武功总览](../world/screens/skills.png)、[空中动作条](../art/air-chain.png) |

四组装备采样的双手与护手误差小于 1 毫米，震地接触帧剑尖高于脚底 4 毫米。没有逐一截图全部 41 × 21 种搭配。未在 Windows 和 Linux 上复测输入法、系统字体、淬锋砂提示音和渲染表现。

## 5. 首轮数值与取舍

首轮经验校准不变更角色等级、已有经验值和气功点，Lv.16～199 旧档的经验条百分比可能下降。三种校准情景按当前门槛推算普通满级约需 210～273 小时。若每分钟仅击杀 20 只普通怪且不获取其他经验，估算约需 390 小时，详见[经验曲线校准](../world/field-balance.md#经验曲线校准与高等级推算)。

普通怪暂不按等级差衰减，普通掉砂均参与保底。药品按敌人等级分档。任务目标、奖励、价格及经验仍是首轮参数。巅峰每阶 30,000 经验。未拾取物品在原场景保留 120 秒，退出清除。野外败北后 E 回客栈复活，不扣金币。存档记录所在区域及上次城内安全点，重新登录在安全点恢复，离线不推进怪物刷新。以上取舍与角色登记的回城客栈相互独立。
