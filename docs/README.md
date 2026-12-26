# 青墨行（SwordMan）开发手册

[源码启动与测试](development.md) · [预览与录制](development.md#测试与截图) · [性能采样](development.md#性能采样) · [发布流程](development.md#推送标签构建)

玩家请从[下载与安装](../README.md#安装)或[游玩指南](playing.md)开始。

| 要做的事 | 从这里开始 |
| --- | --- |
| 接手开发、核对性能与上线条件 | [同区域 100 人性能验收](m18-6-i2-hij.md) · [I2-E～G](m18-6-i2-efg.md) · [I2-A～D](m18-6-i2.md) · [M18.4～18.6 交接](m18-6-handoff.md) |
| 管理账号、选角、部署自建服务器 | [联网指南](online.md) |
| 评审百人同屏带宽、同步精度与弱网优化 | [SM05 网络同步优化方案](network-sm05.md) · [历史百人验收](m18-6-i2-hij.md) |
| 查看 v0.6.0 变化、平台支持和升级提示 | [《逐月》版本说明](releases/v0.6.0.md) · [v0.5.3](releases/v0.5.3.md) · [v0.5.2](releases/v0.5.2.md) · [v0.5.1](releases/v0.5.1.md) · [v0.5.0](releases/v0.5.0.md) · [v0.4.0](releases/v0.4.0.md) · [开发交接](handoff.md) |
| 创建与体验弓手 | [建角与演武](playing.md#逐月试玩) · [联网升级](online.md#逐月升级与建角) · [逐阶段记录与录像](archer-report.md) · [《青墨行·逐月》开发范围](archer.md#review) · [分阶段交付与验收](archer.md#milestones) · [数值模拟](archer-balance.md) |
| 验收战斗界面与聊天 | [布局、动作条、交互、弹框与聊天截图](ui-upgrade.md) |
| 设计后续职业、外观成长与开发验收 | [八大门派总纲](classes-roadmap.md) · [弓手·逐月](archer.md)（[模拟](archer-balance.md)） · [枪客·惊澜](spear.md) · [刀盾·霜刃](shieldblade.md) · [伞客·听雨](umbrella.md) · [医侠·青囊](physician.md) · [拳宗·撼山](pugilist.md) · [琴客·清商](zither.md) · [八职业数值表](class-balance.csv) |
| 构建桌面安装包 | [各平台打包](../packaging/README.md) · [macOS 签名与 Apple 公证](../packaging/macos/README.md) |
| 查看第四章、四章升级路线与行囊改动 | [M17 天阙城与满级回归](m17-report.md) |
| 核对 M15、M16 完成情况与性能缺口 | [开发总结与北溟收益对照](m15-m16-summary.md) |
| 核对十二野区扩容和独立首领 | [逐图数量与布点](world/field-expansion.md#counts) · [十二位首领](world/field-expansion.md#leaders) · [热图](world/survey.md) · [实机图鉴](world/field-art.md) · [交付报告](world/field-report.md) |
| 查看动作音效、来源和剪辑方法 | [CC0 剑客音效与界面反馈](../assets/foley/README.md) |
| 查看世界地图、路标和北溟关 | [M15 舆图](m15-report.md) · [M16 北溟关](m16-report.md) · [长枪预研](m16-spear.md) |
| 试玩赤霞城、配置挂机、查看七图区间收益 | [第二章与挂机](chixia.md) |
| 查看交付范围和复现方法 | [双城版本交付报告](m14-report.md) |
| 核对同屏实战测法、逐帧数据与性能瓶颈 | [容量规则](capacity.md) · [前台基准](foreground-capacity.md) · [Metal 呈现与复测](metal-timing.md) · [M16 后性能专项](m16-performance.md) |
| 查看前十项、M8～M14、自动挂机与承载量专项 | [实施顺序、已确认规则和验收](roadmap-m14.md) |
| 评审 M15～M18 范围、顺序与验收 | [里程碑与 17 项决策](roadmap-m15-m18.md) · [预研与测算](research-m15-m18.md) |
| 查看后两章、满级内容和联网封测设计 | [北溟关与天阙城草案](world/chapters-3-4.md) · [单机与 MMORPG 双模式](m18-mmorpg.md) |
| 确认游戏玩法、成长与经济规则 | [游戏设计文档 v1.3](game-design.md) · [武功进阶](game-design.md#skill-progression) · [分阶段验收案例](game-design.md#delivery) |
| 查询 NPC、商品价格与回城规则 | [青墨镇人物](world/qingmo-services.md#people) · [商品与费用](world/qingmo-services.md#goods) · [R 归燕诀](world/qingmo-services.md#recall) |
| 扩展武器、门派和联网能力 | [门派配置](gameplay-architecture.md#schools) · [单机与联机架构](gameplay-architecture.md#authority) · [代码迁移与验收](gameplay-architecture.md#migration) |
| 查看登录页和角色命名流程 | [登录与取名](game-design.md#login) · [离线交互原型](ui/login.html) |
| 启动、试玩、对照实机录像 | [项目入口与按键](../README.md) · [八方向三段跳](world/screens/triple-jump.mp4) · [战斗名牌](world/screens/nameplates.mp4) |
| 设计角色、武器、敌人和特效 | [美术规范与验收基准](art-style-guide.md) |
| 检查启动预热和画面呈现 | [Metal System Trace 与加载界面](metal-performance.md) · [上屏时序采样](../tools/metal/README.md) |
| 查阅第一轮优化和复测方法 | [五场景帧时间分析和复测步骤](performance.md) |
| 调整青墨镇和规划章节 | [当前开放范围、地标和章节设想](world/qingmo.md) |
| 查看第一章两条路线及四图收支 | [新档至 Lv.50 和四图半小时巡猎](chapter-route.md) |
| 查看续航、掉落与 93 怪实测 | [茶马古道实测与复现](field-balance.md) |
| 维护首张野外地图 | [茶马古道地形与场景稿](world/chama.md) · [分群与重生参数](game-design.md#spawns) |
| 增加建筑、制作通用部件 | [Sculta 资源库、源文件、导出与放置](environment/README.md) |

后续开发以[游戏设计文档](game-design.md)中的已确认决策为依据。查当前可玩行为时看项目说明，查模型、武器和特效时看美术规范。调整平衡数值时同步更新设计文档中的首轮参数和对应验收案例。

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

长期保留设计依据、可编辑地图、当前资产目录、验收图与可重现步骤。性能原始采样写入 `target/perf/`，长期结论写入[性能报告](metal-performance.md)。每次巡览输出到 `target/qingmo/`，移动和战斗帧分别在 `target/demo/`、`target/battle-demo/`。更新文档时只替换需要对照的代表帧。临时截图、旧版本对比、完整录像与原始测量数据留在构建目录。
