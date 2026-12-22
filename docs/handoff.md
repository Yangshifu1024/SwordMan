# SwordMan 开发交接

**版本范围**　以[玩法设计 v1.3](game-design.md)为基线。当前可玩内容是离线单角色剑客、青墨镇、青岚庭与四张第一章野外地图。成长规则覆盖普通等级 1～200 及巅峰。地图和委托按 1～50 级制作。第二到第四章、其他门派、账号与联网服务仍属扩展方向。

**M13 验收**　[分阶段记录](chapter-route.md)包含两条新档路线、区域经济、外观对照、剧情、音量和重启验证。[后续计划](roadmap-m14.md)包含第二章与挂机规则。以下早期记录保留为历史对照，涉及版本数量与测试结果时以分阶段记录为准。

## 1. 启动与试玩

工程使用 Rust 2024、Bevy 0.20.1 和 Avian3D 0.8。XZ 为地面，Y 为高度。启动不需要美术编辑器。初次构建需能获取锁定的依赖。

```sh
cargo build --release --locked
./target/release/swordman
```

- **登录和预热**　输入或随机生成 1～8 字名号，回车进入。输入法选字期间先处理候选字。预热从启动开始，提前确认时显示章节加载页。角色档案和场景均就绪才接受游戏输入。正式角色档案与设置文件并存，目录见[运行说明](../README.md)。
- **键盘退出**　登录页按 Esc、Enter。游戏内先收起面板和地图，按 Esc、↑ 选中退出游戏，回车打开确认，再按回车退出。Esc 取消确认。Ctrl+Q 等快捷键也可从面板直接打开退出确认。
- **初战**　按 M 查看地图。从南门按 E 进入茶马古道。断辕坡击杀十只灰脊狼，拾取物品，按 R 站定 5 秒回听雨客栈。靠近顾三娘按 E 交付。方向键选择，Enter 查看或确认，Esc 逐层返回。委托自动接取。按 T 打开委托簿，可直接按 Enter 轮换追踪，也可点选任务或按上下键查阅后单独追踪或取消。
- **补给与成长**　B 行囊，Q 快捷药，按 C 查看人物，按住鼠标左键左右拖动旋转模型，Enter 切换武功。P 可直接查看三门七阶，点选或用方向键查阅每一式。按 G 查阅十六门气功，点选或用方向键预览属性变化，再确认投点。到鸣铁铺强化，百草集买药，青岚庭找教头洗点。强化与换装相互独立。常用服务与任务交付分开选择。
- **追查线索**　茶田货签从狐类掉落后需要拾取。落铃驿击败铁辕后找马夫。松烟岭、白芦渡两条线索可自由排序，分别交付后开放北闸。沉砚妖王被击败后可以回城，也可在距战场中心 4～8 米处按 E 再战。
- **演武**　庭门 E 挑战、F 练习，Tab 离场，Esc 菜单重新演武。按住 J 挑飞，第三次空斩命中后按 K 震地，再用方向键接 L。R 在演武场禁用。直接运行 `--practice` 或 `--battle` 可跳过登录，不会写入正式角色档案。

## 2. 里程碑与代码入口

| 阶段 | 已接入的功能 | 回归时注意 |
| --- | --- | --- |
| P0 · `f1044ee` | [输入命令](../src/input.rs)、[角色身份](../src/character.rs)、[场景实例](../src/scene.rs)、[挥击](../src/combat.rs) | 固定模拟 60 Hz。每条怪物生命使用新 MobId，单段攻击跨有效帧去重。两名测试角色同场不重复推进，分场不互相伤害 |
| A · `951d662` | [登录](../src/login.rs)、[启动预热](../src/loading/mod.rs)、[角色档案](../src/save.rs)、[文件存储](../src/storage.rs) | 名号不作存档键。写入检查角色 ID 和预期修订号，先写临时文件再替换。未知版本、损坏或冲突保留原文件。客栈失效时进入后回退并提示 |
| B · `f496a72` | [归燕诀](../src/recall.rs)、[七档武功](../src/skills.rs)、[行囊](../src/satchel.rs)、[库存和掉落](../src/inventory.rs) | 归燕诀第 300 帧先判伤害再传送。三槽各冷却 30 帧。满包保留地面余量，金币独立。手动与自动服药共享一次消耗和冷却 |
| C · `aa21591` | [野外地形](../src/terrain.rs)、[分群与重生](../src/wild.rs)、[敌人模型](../src/demon/field.rs)、[城门与演武切换](../src/town/mod.rs) | 地图使用局部坐标。茶马古道 90 个普通点和 3 个精英点。离图保留重生计时，复活后的怪物不会继承上次命中 |
| D · `1e1ddf1` | [成长](../src/progression.rs)、[装备](../src/outfit.rs)、[居民](../src/residents.rs)、[委托](../src/quests.rs)、[服务](../src/services.rs)、[面板](../src/panels.rs)、[小地图](../src/compass.rs) | 交易校验距离、前置、库存、费用与整单容量，再保存完整角色快照，成功后更新场上组件。修订冲突时不能提前扣钱或发奖 |
| E · 经验校准 | [实测与推算](field-balance.md#经验曲线校准与高等级推算)、[成长曲线](../src/progression.rs) | 保留前 15 级门槛和旧档经验。Lv.16 升 17 开始调整需求。委托与战斗共用升级及武功进阶提示 |
| 探索镜头 · `810cbc0` | [镜头模式](../src/view.rs) | 青墨镇和四处野外共用 47° 俯角，最小纵向视野 16.2 m。过门、归燕诀和开关地图后复核。演武与全景独立 |
| 姓名等级 · `d95948d` | [随动名牌](../src/nameplates.rs) | 怪物等级取自战斗实例。服务人物和普通居民的等级只作显示。密集重叠时优先保留血条和角色轮廓，名牌可侧移或暂隐 |
| 前景遮挡 · `f3f365b` | [透明材质与深度处理](../src/town/occlusion.rs) | 预热时绘制表层深度和半透明材质。遮挡时 140 ms 降到 36% 不透明度，离开后 220 ms 恢复投影与原材质。开地图与切场景时重算 |
| 动作条与武功 | [图标](../src/hud/icons.rs)、[武功总览](../src/panels/manual.rs)、[改键](../src/settings/mod.rs) | 启动时缓存 43 张图标，包含 21 式、14 个空中变招、跳跃、归燕诀和 6 种药品。详情保留当前气功加成，查阅其他阶位不改变实战招式。旧设置保留原绑定 |
| 角色模型 | [预览场景](../src/panels/model.rs)、[拖动](../src/panels/spin.rs)、[装备](../src/outfit.rs) | 复用剑客模型、装备与剑光，独立播放待机。离屏相机仅在场景预热和人物页启用。[Lv.50 +15](world/screens/seals.png) · [Lv.200 +100 背面](world/screens/character-back.png) |
| 游戏界面 | [常驻 HUD](../src/hud/bar.rs)、[人物与委托](../src/panels/sheets.rs)、[对话](../src/panels/dialogue.rs)、[报价](../src/services/quote.rs) | 鼠标和键盘共用交易与修炼校验。改数量重新报价，确认后才扣费。预热和登录共用原有启动流程。名号、属性与追踪按本地角色状态更新 |

[门派和联机扩展设计](gameplay-architecture.md)说明后续权威模拟边界。目前双角色只用于本进程回归，交易尚未接入网络操作 ID 和跨客户端重试。

## 3. 验证记录

本轮在 Apple M4 的 macOS 上使用 Release 构建。离线复测需要本地缓存依赖。第一章另有八项长时回归，需要显式运行。

```sh
cargo fmt --check
cargo test --release --locked --offline
cargo test --release --locked --offline endurance -- --ignored --nocapture
python3 tools/check-grip.py
python3 tools/bake-environment.py --check
```

M1 验收覆盖 169 项常规与 8 项长时回归。[六项委托联测](../src/quests.rs)用分批经验模拟中间狩猎，按两种线索顺序分别完成全章，各经过四次文件写入和重载。[两条新档路线及四图半小时巡猎](chapter-route.md)另以实际击杀升至 Lv.50，详见分段收支和计时范围。握剑检查 776 项通过，11 个烘焙环境模型与源文件一致。以下参数逐项传给 `./target/release/swordman`。预览和压测自动退出，截图及统计留在 `target/`。

| 实机入口 | 本轮检查内容 |
| --- | --- |
| `--login-preview`、`--loading-preview` | 隔离档案、取名、取消退出、进入城镇后键盘退出、启动插画、预热后入场。另测 `--login-preview --quit-at-login` 从登录页直接确认退出，不创建角色 |
| `--settings-preview --battle`、`--town-preview` | 暂停、改键、帧率与阴影变更、镇内巡览与演武往返 |
| `--battle-demo`、`--demo` | 战斗 210 帧，移动 270 帧。P0 时与原战斗基准逐帧一致，后续 HUD 已更新 |
| `--journey-preview`、`--field-preview` | 行囊、服药、武功、归燕诀、四张野外地图、怪物预警与高等级战斗。对照 `field-187.png` 与 `field-199.png` 的茶棚材质和投影 |
| `--character-preview` | 鼠标拖动四组实装角色各一圈，覆盖 Lv.1 +0、Lv.50 +15、Lv.200 +0 与 +100。检查八向、场景角色朝向和相机停用 |
| `--service-preview` | 隔离角色在鸣铁铺从 +14 升至 +15，修炼一点、查看任务、买药、读回存档、检查名帖、当前与未解锁的武功对比，复测 P 独立开关 |
| `--residents-preview`、`--wardrobe-preview` | 12 处人物站位与八向合影共 20 张。四组角色装备、动作及低画质归燕诀共 68 张 |
| `--profile`、`--field-profile` | 前者配合 `python3 tools/perf-report.py` 复测五个原场景。后者记录真实分布、自然战斗、36 怪围攻及 93 怪震地 |

[续航与帧时间报告](field-balance.md)保留每组条件与指标。三组半小时无窗口巡猎分别击杀 986、971、927 只，均到 Lv.12。另两组从新角色升到 Lv.15。前台实机六次震地各在单次结算内击杀 93 只，四场景应用更新间隔 P95 为 19.37～19.73 毫秒，仍有长帧。CPU 分段时间不能代表 GPU 实际呈现间隔。继续沿用 [Metal 预热与呈现复测方法](metal-performance.md)。

## 4. 美术证据和边界

遵循 [AGENTS.md](../AGENTS.md) 和[美术规范](art-style-guide.md)。[角色](../art/kestrel.sculta)与[重剑](../art/daybreak.sculta)源文件、原始 GLB 及 13 段动画保持不变。甲片、加长的剑体、强化光效和居民由程序分件生成。更改模型源文件时按 [Sculta 制作步骤](../README.md#sculta)重建。

| 观察位置 | 实机画面与检查 |
| --- | --- |
| 青岚庭 · 朝南待机 | [Lv.200 +100](world/screens/hero-200.png) 保留青色斗笠、金边、红巾与重剑。另测 Lv.1 +0、Lv.50 +15、Lv.200 +0 的八向待机、跑动、连斩、举剑、重劈、突进、震地 |
| 茶马古道 · 朝南施法 | [Lv.200 +100 低画质](world/screens/recall-low.png) 青燕与剑光错开。[一级归燕诀](world/screens/recall.png)与[行囊](world/screens/satchel.png)可对照 |
| 探索与遮挡 | [客栈前的名牌](world/screens/arrival.png)、[客栈背后的半透明屋檐](world/screens/cover.png) |
| 野外敌人 | [断辕坡灰脊狼](world/screens/wolves.png)、[响石桥弓手](world/screens/archer.png)、[沉砚妖王](world/screens/gorge.png) 保留兵种轮廓与地面预警 |
| 人物与服务 | [十位常驻人物与两处野外站位合影](world/screens/residents.png)、[鸣铁铺报价](world/screens/forge.png)、[气功](world/screens/training.png)、[双印名帖](world/screens/seals.png) |
| 交互与进阶 | [人物对话](world/screens/dialogue.png)、[委托详情](world/screens/quests.png)、[武功总览](world/screens/skills.png)、[空中动作条](air-chain.png) |

四组装备采样的双手与护手误差小于 1 毫米，震地接触帧剑尖高于脚底 4 毫米。没有逐一截图全部 41 × 21 种搭配。未在 Windows 和 Linux 上复测输入法、系统字体、淬锋砂提示音和渲染表现。

## 5. 首轮数值与取舍

首轮经验校准不变更角色等级、已有经验值和气功点，Lv.16～199 旧档的经验条百分比可能下降。三种校准情景按当前门槛推算普通满级约需 210～273 小时。若每分钟仅击杀 20 只普通怪且不获取其他经验，估算约需 390 小时，详见[经验曲线校准](field-balance.md#经验曲线校准与高等级推算)。

普通怪暂不按等级差衰减，普通掉砂均参与保底。药品按敌人等级分档。任务目标、奖励、价格及经验仍是首轮参数。巅峰每阶 30,000 经验。未拾取物品在原场景保留 120 秒，退出清除。野外败北后 E 回客栈复活，不扣金币。存档记录所在区域及上次城内安全点，重新登录在安全点恢复，离线不推进怪物刷新。以上取舍与角色登记的回城客栈相互独立。
