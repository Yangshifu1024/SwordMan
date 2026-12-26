# 青墨行（SwordMan）开发手册

[源码启动与测试](development.md) · [预览与录制](development.md#测试与截图) · [性能采样](development.md#性能采样) · [PR 合并与分支清理](development.md#pr-合并与分支清理) · [发布流程](development.md#推送标签构建)

玩家请从[下载与安装](../README.md#安装)或[游玩指南](playing.md)开始。

## 玩家与上手

| 要做的事 | 从这里开始 |
| --- | --- |
| 游玩、按键、练招、满级挑战与巡览 | [游玩指南](playing.md) · [动作音效与来源](../assets/foley/README.md) · [八方向三段跳](world/screens/triple-jump.mp4) · [战斗名牌](world/screens/nameplates.mp4) |
| 源码构建、预览截图、发版与安装包 | [开发指南](development.md) · [各平台打包](../packaging/README.md) · [macOS 签名与公证](../packaging/macos/README.md) |
| 账号、选角、交易托管与自建服务器 | [联网指南](online.md) |

## 核心设计与联机架构

| 主题 | 文档入口 |
| --- | --- |
| 玩法、成长、经济、武功进阶与登录取名 | [游戏设计文档 v1.3](design/game-design.md) · [武功进阶](design/game-design.md#skill-progression) · [分阶段验收](design/game-design.md#delivery) · [登录原型](ui/login.html) |
| 门派配置、单机与联机权威边界 | [门派与联机扩展设计](design/gameplay-architecture.md) · [门派配置](design/gameplay-architecture.md#schools) · [权威边界](design/gameplay-architecture.md#authority) |
| 网络同步优化与百人首领短测 | [SM05 网络同步优化方案](design/network-sm05.md) · [SM05 百人首领短测与回放](design/network-sm05-benchmark.md) |
| 战斗界面与客户端增量更新 | [战斗界面、动作条与聊天验收](design/ui-upgrade.md) · [联网原生客户端增量更新调研](design/incremental-updates.md) |

## 门派职业与数值平衡

| 门派 / 专题 | 设计与数据入口 |
| --- | --- |
| 八大门派总纲与演进路线 | [八大门派总纲](classes/roadmap.md) · [八职业统一数值表](classes/balance.csv)（由 `tools/class-balance.py` 生成） |
| 弓手 ·《逐月》（已正式开放） | [设计方案](classes/archer/design.md) · [开发与验收记录](classes/archer/report.md) · [数值模拟](classes/archer/balance.md) · [平衡表](classes/archer/balance.csv) · [建角与试玩](playing.md#逐月试玩) · [联网升级](online.md#逐月升级与建角) |
| 伞客 · 听雨 | [设计](classes/umbrella.md) · [开发计划](classes/umbrella/plan.md) · [实装记录](classes/umbrella/report.md) · [百人复测与开放](classes/umbrella/acceptance.md) |
| 后续五大新职业（按序规划） | [枪客·惊澜](classes/spear.md) · [刀盾·霜刃](classes/shieldblade.md) · [医侠·青囊](classes/physician.md) · [拳宗·撼山](classes/pugilist.md) · [琴客·清商](classes/zither.md) |

## 美术规范与世界场景

| 主题 | 文档入口 |
| --- | --- |
| 角色、兵器、怪物、特效与建筑资产 | [美术规范与验收基准](art/style-guide.md) · [色卡](art/palette.svg) · [Sculta 建筑与道具库](art/environment/README.md) |
| 第一、二章城镇、路线与经济基线 | [青墨镇](world/qingmo.md) · [人物与商铺](world/qingmo-services.md#people) · [茶马古道](world/chama.md) · [第一章路线与经济](world/chapter-route.md) · [茶马续航实测](world/field-balance.md) · [赤霞城与挂机](world/chixia.md) |
| 第三、四章与十二野区扩容 | [北溟关与天阙城草案](world/chapters-3-4.md) · [逐图数量与布点](world/field-expansion.md#counts) · [十二位首领](world/field-expansion.md#leaders) · [热图](world/survey.md) · [实机图鉴](world/field-art.md) · [交付报告](world/field-report.md) |

## 性能、版本与历史归档

| 主题 | 文档入口 |
| --- | --- |
| 联网巡猎和托管时的角色、怪物跳动 | [定位、位移对照与回归方法](performance/online-motion.md) |
| 十二野区地形生成基准（v0.3.0） | [切图耗时与网格内存](performance/field-performance.md) |
| 性能、渲染、Metal 呈现与同屏容量 | [性能专题导览](performance/README.md) · [第一轮帧时间](performance/overview.md) · [同屏容量](performance/capacity.md) · [前台容量](performance/foreground-capacity.md) · [Metal 预热](performance/metal-performance.md) · [Metal 时序](performance/metal-timing.md) · [上屏采样工具](../tools/metal/README.md) |
| 正式版本说明 | [v0.7.0](releases/v0.7.0.md) · [v0.6.2](releases/v0.6.2.md) · [v0.6.1](releases/v0.6.1.md) · [v0.6.0](releases/v0.6.0.md) · [v0.5.3](releases/v0.5.3.md) · [v0.5.2](releases/v0.5.2.md) · [v0.5.1](releases/v0.5.1.md) · [v0.5.0](releases/v0.5.0.md) · [v0.4.0](releases/v0.4.0.md) · [v0.3.0](releases/v0.3.0.md) · [v0.2.0](releases/v0.2.0.md) |
| 历史里程碑归档（M14～M18） | [里程碑归档索引](milestones/README.md) · [早期交接](milestones/handoff.md) · [M18.6 百人性能验收](milestones/m18/perf-i2-hij.md) · [M18.4～18.6 交接](milestones/m18/handoff.md) |

后续开发以[游戏设计文档](design/game-design.md)中的已确认决策为依据。查当前可玩行为时看项目说明，查模型、武器和特效时看[美术规范](art/style-guide.md)。调整平衡数值时同步更新设计文档中的首轮参数和对应验收案例。

## 已验证的制作经验

### 保持镜头里的识别度

先在实际视距确认地标能否只靠轮廓辨认。听雨客栈靠双层朱檐和五盏灯，望水楼靠三层青檐和前悬铜钟，鸣铁铺靠交叉锤徽与烟囱。朝向比细节数量更重要。最初的水轮从镇内镜头只能看到侧边，转过轮轴后才看清轮辐。青墨镇和野外用 47° 俯角，青岚庭用 39°，最后用 64° 全景核对大轮廓。

城镇前景有多层构件。透明面重叠会累积颜色，单独调低一片瓦的透明度仍可能遮死人影。[遮挡系统](../crates/simulation/src/town/occlusion.rs)在实体绘制后先写入遮挡物最外层的深度，再只混合前景表面的颜色。遮挡期间临时关闭该物件投影，离开后恢复。打开地图或传送时立即按新视角重算。复核[客栈背后的角色](world/screens/cover.png)和[演武场的落点](world/screens/practice.jpg)。检查河湾、翘檐和布幡时还要从游戏相机确认三角形绕序，避免单面剔除形成缺口。

### 区分美术、交互和通行边界

重复铺设的道路、墙段、水岸交给 Rust。独特建筑和可重复放置的道具保留 Sculta 源稿与 GLB。灯笼、立柱与栏杆适合在导出时组合，炉火、烟气和水轮保留独立变换。合并范围要考虑可见性，跨越整张地图的网格即使只露出一角也可能提交整件几何。

Sculta 用米、Z 向上、正面朝 −Y，导出后 Bevy 的 Y 向上、Z 向南。建筑原点取地面中心。屋檐外挑只影响遮挡范围，移动碰撞仍取地基。望水楼沿用北墙，重复添加门楼碰撞会改变通行。替换地标时先留存旧位置和碰撞清单，再比较同机位截图和角色实际通行结果。第一批替换核对了 182 个静态碰撞体。

### 让试玩与复查可以重现

- 角色移动和战斗按 60 Hz 固定步长运行。显示帧按物理余量插值，脚步按真实位移采样。位置和步态要用同一个插值比例，否则在高刷新率屏幕上，角色会在两次物理更新之间滑行，脚步却停在上一帧。切换场景和退出全景时同时重置角色插值或镜头位置，避免跨地图拖影。
- [自动化测试](../apps/client/src/tests.rs) 用实际按键路径验证移动、桥面、码头、演武模式切换和完整连招。修改双手握姿还要跑 [握剑检查](../tools/check-grip.py)。空中连击与震地同时核对动作和命中帧。
- 用 Release 构建验收。左上角的 FPS 取约 0.33 秒窗口，不能代表最慢的一帧。查卡顿时区分帧间隔、应用逻辑、渲染提交和 GPU 执行，分别记录稳定场景与进出地图的尖峰。群怪战斗、镇内跑动和全景不能互相替代。
- 演示使用固定时间步，截图包含回读开销。它们适合核对动作和画面。性能对照应关闭录制，在同一设备、分辨率和路线下交替运行，保留长帧统计。

## 文档与产物

长期保留设计依据、可编辑地图、当前资产目录、验收图与可重现步骤。性能原始采样写入 `target/perf/`，长期结论写入[性能专题](performance/README.md)。每次巡览输出到 `target/qingmo/`，移动和战斗帧分别在 `target/demo/`、`target/battle-demo/`。更新文档时只替换需要对照的代表帧。临时截图、旧版本对比、完整录像与原始测量数据留在构建目录。
