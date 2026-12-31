# 历史版本变更记录

最新正式版 [v0.9.1《千丝引》](releases/v0.9.1.md)

- 玩家端改用 TLS 端口 12306，管理中心默认通过本机端口 12345 连接。

[v0.9.0《千丝引》](releases/v0.9.0.md)

- 联网江湖切换至原生 TCP。旧版客户端需要更新才能进入新服。名册新增「江湖来信」，按角色查看公告、活动和领取奖励。
- 意外断线后客户端最多自动重试 30 秒，服务端保留 60 秒恢复窗口。恢复 v0.8.4 镜头跟随，优化多人同屏快照和存档写入。
- 新增独立 GPUI 管理中心，支持本机与 SSH 登录、运营发奖、审计和维护。移除游戏服务的网页管理、HTTP 和 WebSocket 接口。

[v0.8.5《千丝引》](releases/v0.8.5.md)

- 第一章青墨镇与第二章赤霞城各扩充至 24 项纯正武侠主支线委托（全游戏共 64 项），新增 42 处城内与野外勘验点、分类筛选与跨章查阅面板，统一前两章写实武侠称谓。
- 新增完整手柄支持、下坡贴地吸附、土狼时间地面招式、短按转身、冲刺镜头前视与关面板即刻恢复移动；支持普攻挥空接重击、墙体遮挡与震地高差限制，统一单机与联机自身命中反馈。
- 首领免疫前摇打断与挑飞悬停，细化野怪追击移速梯度、翻越台地、脱战回血返航与仇恨迟滞，重构 Lv.15 以上怪物经验单调增长曲线。
- 上线异常断线 60 秒场景内无感自动重连（保留分线、队伍、托管与挂机）及休眠抑制；服务端新增独立续期连接池、12 小时滑动续期、双令牌桶限流与慢存档 20Hz 运动帧解耦。
- 优化快捷药轮换、问鼎 `1～4` 快捷键与组队二次确认、联网开面板受击红框预警、行囊二级 `Esc` 返回与单机存档失败常驻警示。

[v0.8.4《千丝引》](releases/v0.8.4.md)

- 野外组队击杀后，同线同图、存活且距怪物 60 米以内的队友可按个人等级获得完整经验和独立掉落。击杀委托和任务专属掉落仍需本人有效参战。
- 怪物气血调至原来的 3 倍。比角色低 5 级及以上的野怪不再提供经验、金币或常规掉落，挂机会跳过这些怪物。单机野外首领阵亡和重生时立即存档。
- 任务物品直接记入任务进度，满包也能拾取。自动拾取按类别和品质筛选。各城行商可按件收购药品和淬锋砂。读档时移除青玉护腕和单品拾取规则。
- 统一战斗界面，支持右键改键和后台静音。聊天栏默认显示两行，好友与公会成员上线时分别按设置提醒，同一人只提醒一次。
- 优化多人同屏同步、服务端存档、碰撞检测、怪物避让和野外地图生成，减少画面外角色与特效的计算量。

[v0.8.3《千丝引》](releases/v0.8.3.md)

- 重绘「左墨右画」水墨启动器界面，修复八角牌匾主按钮边框与文字排版瑕疵，并优化 Windows / Linux 标题宋体回退。
- 补齐联机二次确认弹窗、托管、首领、交易、组队、好友、公会、单机挂机中断与角色删除的全键盘 `Enter` / `NumpadEnter` 确认机制。
- 区分剑客、弓手、伞客与绣娘四职业出招及命中反馈音效，优化提前松弦淡出、连击分层与滑步混音。
- 修复启动器 `ui::draw` ECS 查询冲突（`B0001`），清理跨平台 `cargo clippy` 告警并在 CI 中补充 Windows 与非测试目标检查。
- `v0.8.2` 玩家可直接在启动器内自动增量更新；`<= v0.8.1` 旧版需手动下载安装一次 `v0.8.3`，存档与数据库无需迁移。

[v0.8.2《千丝引》](releases/v0.8.2.md)

- 新增内置轻量 2D 启动器，可直接选择「单机江湖」或「联网江湖」，避免模式切换重复预热三维场景。
- 接入 Velopack 三端统一自动更新（Windows `setup.exe`、macOS 签名公证 `dmg` 与 Linux `x86_64.AppImage`），支持跳过可选更新与手动下载兜底。
- 服务端 `/api/mode` 返回协议兼容信息，协议不兼容时仅阻断联网入口；Linux AppImage 不内置中文字体，改为系统路径与 `fc-match` 动态回退。
- `<= v0.8.1` 旧版需手动下载安装一次 `v0.8.2` 以启用应用内自动更新，存档与数据库无需迁移。

[v0.8.1《千丝引》](releases/v0.8.1.md)

- 新增 [37 首场景与战斗配乐](../assets/music/README.md)，覆盖登录、四城十七野、演武场、问鼎和首领战。切图时新旧曲目平滑过渡。
- 修复联网选择角色进入游戏时可能发生的闪退。绣娘左上角头像改用官网立绘，保留原有快捷键图标。
- 新增[本地崩溃诊断](../README.md#异常退出与反馈)，可复制反馈信息或打开日志目录。报告不会自动上传。
- 从 v0.8.0 升级无需迁移存档或数据库，联网协议不变。

[v0.8.0《千丝引》](releases/v0.8.0.md) 开放第四职业绣娘，更新弓手与伞客动作，改善联网巡猎和多人战斗。

此前版本见 [v0.7.1 队友指引与组队传送](releases/v0.7.1.md) 和 [v0.7.0《听雨》](releases/v0.7.0.md)。`v0.6.1` 因旧服务器停机及 macOS 排队超时未正式发包，其改动已并入 `v0.6.2`。

以下归档 `v0.6.2` 至 `v0.2.0` 的已发布版本说明（文中指向早期标签 `blob/v0.x.y/...` 的链接均指向对应 Git 历史快照；Web 客户端与 Cloudflare 部署已在后续版本退役）。

<a id="v062"></a>
## 青墨行 · 逐月 v0.6.2

**弓手周身多目标齐射、18 米远距磁吸拾取与全新 MySQL 8.0 云数据库架构上线。** 本版本整合了此前未发包的 `v0.6.1` 全部改动，并新增第三职业伞客「听雨」的底层实装（默认保持关闭）与独立云 MySQL 8.0 部署支持。

### 弓手战斗与远距拾取优化

- **周身 360° 自动索敌多目标齐射**　三门武功（**J** 连珠箭、**K** 贯云箭、**L** 退燕射）全部升级为周身 360° 自动索敌多目标齐射，走位躲怪时无需反复回头。初始最多锁定 **5** 个目标，每 30 级（Lv.30 / 60 / 90 / 120 / 150 / 180）额外 +1，满阶（Lv.180 起）最多锁定 **11** 个目标；单目标（如首领）仅射一箭不叠加。
- **多目标伤害系数与蓄力标记**　连珠箭与退燕射副目标系数为 **55%**；贯云箭满弦副目标系数随阶次提升（Lv.1 起 **80%**，Lv.60 起 **85%**，Lv.120 起前 3 个目标 **100%** 全伤、第 4 个起 **85%**）。蓄力期间新增多目标瞄准线与标记环，退燕射沿背离最近主目标的方向顺势后撤。
- **联机紧凑齐射快照**　多人场景通过紧凑 `Salvo` 快照同步多目标齐射箭矢，兼顾同屏带宽预算。
- **18 米远距磁吸拾取**　野外击杀后，**18 米**水平范围内符合自动拾取规则且行囊放得下的掉落物（含金币、玄沙、材料、任务物与装备）会自动磁吸飞向角色；按 **F** 也可将 18 米内被自动过滤的掉落物拉回拾取。行囊已满时保留原地，不会吞掉道具。

### 服务端 MySQL 8.0 与独立云数据库架构

- **全面切换至 MySQL 8.0**　服务端数据库驱动升级为 MySQL 8.0（InnoDB、`utf8mb4`、`utf8mb4_0900_ai_ci`、`DATETIME(6)` UTC 时间戳与 `READ-COMMITTED` 隔离级别），新基线迁移 [0001_initial.sql](https://github.com/Yangshifu1024/SwordMan/blob/v0.6.2/apps/server/migrations/0001_initial.sql) 合并全部表结构、六栏位与职业约束。
- **解耦同机数据库容器**　生产编排（`--profile production`）仅启动 `server` 与 `proxy`（Caddy），通过 `DATABASE_URL` 连接独立云 MySQL 8.0（支持同地域 VPC 内网明文或按 URL 参数开启 TLS）。

### 第三职业伞客「听雨」引擎预埋（默认关闭）

- 新增伞客「听雨」的战斗、旋伞、外观、巡猎与 Join v3 协议协商支持；默认设置 `SWORDMAN_UMBRELLA=0` 保持关闭，不影响现有剑客与弓手体验。在未开放且无存量伞客时，服务端仍兼容旧版 Join v2 握手。

### 文档整理与发布工程改进

- 按主题重构 `docs/` 分层目录并清理历史基准 `.zip` 压缩包，统一 PR 使用 Squash Merge。
- 优化三端 Rust CI 发布依赖缓存，正式版发版后自动校验并部署官网 [swordman.io](https://swordman.io/)。

### 下载与升级

[Windows x64 安装程序](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.6.2/SwordMan-v0.6.2-windows-x86_64-setup.exe) · [macOS Apple 芯片 DMG](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.6.2/SwordMan-v0.6.2-macos-arm64.dmg) · [Linux DEB](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.6.2/SwordMan-v0.6.2-linux-amd64.deb) · [Linux RPM](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.6.2/SwordMan-v0.6.2-linux-x86_64.rpm)

Windows 安装程序尚未签名，系统可能提示无法验证发布者。

1. 升级前退出游戏，备份[单机存档与设置](https://github.com/Yangshifu1024/SwordMan/tree/v0.6.2#存档与备份)。单机存档格式不变（剑客 v2、弓手 v3），可无缝沿用。
2. **新服务器与云 MySQL 8.0 部署**：请按[独立云 MySQL 8.0 部署指南](https://github.com/Yangshifu1024/SwordMan/blob/v0.6.2/docs/online.md#自建生产环境)配置 `/opt/swordman/.env`（`GAME_HOST` 与 `DATABASE_URL`）。首次启动服务端会自动执行建表迁移，上线后执行一次 `bootstrap-admin keeper` 初始化管理员。
3. 推荐双端同步升级至 `v0.6.2` 以完整体验弓手多目标齐射、蓄力标记环与新服务端协议握手。

[自 v0.6.0 以来的全部改动](https://github.com/Yangshifu1024/SwordMan/compare/v0.6.0...v0.6.2)

---

<a id="v060"></a>
## 青墨行 · 逐月 v0.6.0

**弓手正式开放。** 从青墨镇出发，你可以背起重剑「破晓」，也可以挽起长弓「逐月」。已有剑客保留在原来的栏位，选择空栏就能新建弓手。

### 创建你的第一位弓手

- **单机**　登录页按 **F2** 切换两个本机栏位，在空栏按 **F3** 切到弓手，取名后按 Enter。
- **联网**　登录「联网江湖」，在六个栏位中选择空栏，按 **Tab** 或点击职业栏选择弓手。剑客与弓手可共用同一账号。
- 建角无须额外启动参数。已有角色不能直接转职，单机与联网进度分别保存。

### 弓手的三门武功

| 默认键 | 武功 | 用法 |
| --- | --- | --- |
| J | 连珠箭 | 点按单射，按住连发三箭。横移时也能射击，一次离地最多射三箭。 |
| K | 贯云箭 | 按住蓄力，等追兵排成一线再松手。满弦最多贯穿三人，墙壁会挡住箭。 |
| L | 退燕射 | 先射箭再后撤，可取消尚未完成的蓄力。留意身后的墙和敌人，后撤时仍会受伤。 |

三门武功各有七阶，配套十六项气功。弓手可参与巡猎、托管、组队与问鼎挑战。联机由服务端判定命中与伤害。

从初始装束到 200 级共有 **41 档外观**，每五级轮换头冠、护臂、箭囊或衣摆，并改变长弓造型。强化从 +0 到 +100 有 **21 档弓光**。满级时，连珠箭展开羽翼，贯云箭留下双月星轨，退燕射带出后撤飘带。

[逐档外观录像](https://github.com/Yangshifu1024/SwordMan/blob/v0.6.0/docs/archer/gallery.mp4) · [满级演武录像](https://github.com/Yangshifu1024/SwordMan/blob/v0.6.0/docs/archer/peak.mp4) · [游玩指南](https://github.com/Yangshifu1024/SwordMan/blob/v0.6.0/docs/playing.md#逐月试玩)

### 战斗界面与聊天

- **布局**　在「Esc → 画面设置 → 战斗界面」选择标准、紧凑或专注。窄屏下聊天框会移到动作条上方。
- **动作条**　左键施展武功，按住贯云箭图标蓄力。图标显示冷却和蓄力进度，悬停可看射程及动作不可用的原因。
- **交互**　右键动作可直接改键，已有键位会互换，应用设置后生效。走近居民或传送口时，可直接点击交互提示。
- **面板**　角色、武功、气功和任务改为页签切换。转交和交易有独立确认窗，关闭时防止点击穿透。
- **聊天**　各频道分别保留当前会话的草稿和最近 100 条消息。支持折叠、未读提醒和回到最新。回看时新消息不会打断阅读，中文输入法选词时按回车也不会误发。

[界面截图与操作说明](https://github.com/Yangshifu1024/SwordMan/blob/v0.6.0/docs/ui-upgrade.md)

### 下载与升级

[Windows x64 安装程序](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.6.0/SwordMan-v0.6.0-windows-x86_64-setup.exe) · [macOS Apple 芯片 DMG](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.6.0/SwordMan-v0.6.0-macos-arm64.dmg) · [Linux DEB](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.6.0/SwordMan-v0.6.0-linux-amd64.deb) · [Linux RPM](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.6.0/SwordMan-v0.6.0-linux-x86_64.rpm)

本次起四个安装包的文件名均包含版本号。Windows 安装程序尚未签名，系统可能提示无法验证发布者。

1. 升级前退出游戏，备份[单机存档与设置](https://github.com/Yangshifu1024/SwordMan/tree/v0.6.0#存档与备份)。旧剑客继续使用 v2 存档，弓手使用 v3 存档。请勿用旧版客户端写入弓手存档。
2. **联网协议升级至 v2。** 使用 v0.5.3 或更早版本的玩家需更新客户端才能连接新版服务器。
3. 自建服务器请先备份数据库，确认可恢复后再升级，核对迁移 `0007_archer.sql` 已执行。默认允许新建弓手，必要时可设置 `SWORDMAN_ARCHER=0` 并重启服务端，已有弓手仍可游玩。详见[升级与建角说明](https://github.com/Yangshifu1024/SwordMan/blob/v0.6.0/docs/online.md#逐月升级与建角)。

[自 v0.5.3 以来的全部改动](https://github.com/Yangshifu1024/SwordMan/compare/v0.5.3...v0.6.0)

---

<a id="v053"></a>
## 青墨行 · 破晓 v0.5.3 · 联网交互重构、战斗流畅度与实时世界修复

### 游玩变化

- 正式启用中文名称 **《青墨行》**、当前版本 **《破晓》**，同步更新客户端窗口标题、登录与联机大厅、设置菜单、管理后台、官网及文档（保留原有 `SwordMan` 存档目录与安装包命名兼容）。
- 重构联网六大交互面板（队伍、好友、公会、首领、交易、托管），支持聊天框拖拽缩放与不同窗口尺寸下的自适应布局。
- 修复联网模式下打开设置、背包、武功、大地图等面板或切出窗口时误暂停虚拟时钟与输入队列的问题：联网世界与自动挂机保持实时演进，打开面板时仅屏蔽手动玩法按键并优雅松键停步（单机模式保持原有暂停行为）。
- 优化高延迟与跨国抖动下的联机手感：放宽服务端断流松手阈值（250 ms → 750 ms）、修正上行抖动下的保活重放对齐、放宽平滑纠偏与远端/怪物抖动缓冲。
- 修复战斗期掉落倒计时、药水冷却与非致死扣血高频触发服务端落盘屏障的问题，优化战斗帧差分编码与 `Pong` 优先响应，显著减少多怪混战与挂机时的画面停顿。
- 生产部署支持通过 `ADMIN_PATH`（及可选 `ADMIN_ALLOW`）自定义管理后台路径，默认 `/admin` 在公网继续保持屏蔽。

### 下载与升级

[Windows x64](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.3/SwordMan-windows-x86_64-setup.exe) · [macOS Apple 芯片](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.3/SwordMan-macos-arm64.dmg) · [Linux DEB](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.3/SwordMan-linux-amd64.deb) · [Linux RPM](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.3/SwordMan-linux-x86_64.rpm)

请退出游戏并[备份单机存档](https://github.com/Yangshifu1024/SwordMan/tree/v0.5.3#存档与备份)，再安装新版。联网角色进度保存在服务器。Windows 安装包尚未签名，系统可能提示无法验证发布者。

### 验证方法

1. 在仓库根目录运行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings` 与工作区核心测试，覆盖 267 ms RTT + 367 ms 上行重传抖动预测、掉落/扣血落盘合并、尾部数组差分与联网非暂停回归用例。
2. 登录联网模式测试打开设置（Esc）、背包（B）、大地图（M）及切出窗口：确认背景世界、动画、怪物与挂机持续运行，手动按键不穿透到角色操作；切回单机确认打开设置仍正常暂停。
3. 在野外多怪战斗与挂机中观察延迟显示、怪物血量与技能动画同步，并验证新版六大联网交互面板和聊天框拖拽缩放。

未改变存档格式、联网协议或服务端模拟频率，兼容 v0.5.2 客户端连接。

---

<a id="v052"></a>
## SwordMan v0.5.2 · 联网移动与江湖交互

### 游玩变化

- 联网时左上角显示当前分线和实测往返延迟，悬停查看服务器、实时值、平滑均值、抖动和快照到达情况。单机仅显示 FPS。
- 角色正常移动时逐帧消除中等预测误差。切图、换线、重新定位、死亡和大幅偏移仍立即接受服务器结果。
- 每只怪物的移动、转身和步态都在客户端逐帧平滑显示。血条、影子与伤害数字跟随模型。攻击提示、碰撞、伤害和掉落继续以服务器为准。
- 左下角聊天区提供附近、世界、队伍、私聊、公会、信息六个频道。按 Enter 输入并发送，Esc 收起。滚轮翻阅，中键拖动，Ctrl 加滚轮调整行数，右键标题切换透明度。
- 从右下角打开队伍、好友、公会、首领、交易、托管。右键其他玩家名牌或聊天消息可以私聊、组队、加好友、面交或切换屏蔽。屏蔽会解除好友关系。
- 队伍邀请和秘境准备可直接接受或拒绝。同场可见队友显示等级和血量，其他队友标为远处。点击交易行货品可填入单号，提交前仍需确认。

### 下载与升级

[Windows x64](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.2/SwordMan-windows-x86_64-setup.exe) · [macOS Apple 芯片](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.2/SwordMan-macos-arm64.dmg) · [Linux DEB](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.2/SwordMan-linux-amd64.deb) · [Linux RPM](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.2/SwordMan-linux-x86_64.rpm)

请退出游戏并[备份单机存档](https://github.com/Yangshifu1024/SwordMan/tree/v0.5.2#存档与备份)，再安装新版。联网角色进度保存在服务器。Windows 安装包尚未签名，系统可能提示无法验证发布者。

### 验证方法

1. 在仓库根目录运行 `cargo test --locked --workspace`。客户端同步测试覆盖不同往返时延、部分输入确认、位置校正和断流后有限外推。
2. 调试构建运行 `cargo run --locked --bin swordman -- --preview --social-preview` 可用本地样例生成 `target/preview.png`。该图只检查布局，不代表真实网络状态。
3. 按[联网说明](online.md)绑定测试服，使用两个账号同线登录。分别在 30、80、150 ms 往返时延和 80 ms 加 30 ms 抖动下连续跑图十分钟，记录位置跳变、怪物追击和出手时刻。可追加 `--measure-online`，每五秒查看硬纠偏次数、最大位置误差、最大快照间隔、服务器输入确认距当前快照的步数和怪物缓冲时间。另测重生、换线、远距离重定位与断线重登。
4. 双方互发私聊、组队并确认秘境准备，检查中文输入、交易取消、待确认申请和离队清理。切回单机确认聊天、联网入口栏和延迟均隐藏。

未改变存档格式、联网协议或服务端模拟频率。首领倒计时按本机时钟估算，实际刷新和报名资格以服务器为准。

---

<a id="v051"></a>
## SwordMan v0.5.1 · 联网注册与中文输入修复

SwordMan v0.5.1 是针对 v0.5.0 桌面客户端的紧急修复版本，重点解决「联网江湖」注册账号表单重叠错乱，以及创建角色和游戏内聊天无法输入或粘贴中文的问题。服务端功能与协议保持不变。

### 修复内容

- **联网注册与登录表单重排**：
  - 修复注册页面将多余角色栏位误渲染为多个「确认」框、导致表单与主按钮及返回链接严重重叠的问题；严格按模式显示栏位（登录 2 栏、注册 3 栏、创角 3 栏、名册 6 槽）。
  - 重构为「标签 + 输入内容 + 预编辑拼音 + 光标 + 空框占位符 + 校验角标」结构，补齐「账号 / 密码 / 确认密码」清晰占位提示、实时字数与一致性提示。
  - 支持 `Tab` / `Shift+Tab` 双向切换输入框与长按 `Backspace` 连发删字；将错误提示统一移至主按钮上方，注册报错保留注册模式及已填密码，创角报错保留创角页及已输名号。
  - 右上角新增「`‹ 单机江湖`」切换入口，创角页新增「`◇ 随机取名`」按钮；单机登录页同步清理粘贴带入的换行与控制字符。
- **中文输入法（IME）与系统剪贴板粘贴**：
  - 修复 `native_online` 与联机聊天面板未排在 `TextInputPlugin` 的 `ImeSystems::HandleEvents` 之后、导致每帧 `window.ime_enabled` 被覆写回 `false` 而无法唤起系统中文输入法的问题。
  - 支持在创角与聊天输入框内实时显示拼音预编辑（Preedit）与动态候选框定位；组合与提交期间拦截同帧 `Enter`、`Escape` 等按键，避免误提交或重复输入；进入战斗场景时自动关闭输入法，防止拦截 `WASD` / `JKL` 操作。
  - 接入系统剪贴板，支持 `Ctrl+V`（Windows / Linux）、`Cmd+V`（macOS）、`Shift+Insert`、`Key::Paste` 粘贴中文名号、账号密码与聊天消息，以及 `Ctrl`/`Cmd+Backspace` 清空当前输入框；修复 `ButtonInput<KeyCode>::reset_all()` 跨帧清零修饰键导致快捷键失效的问题。

### 安装和旧档

退出旧版游戏，将[存档目录](https://github.com/Yangshifu1024/SwordMan/blob/v0.5.1/README.md#存档与备份)中的 `character-1.json` 和 `settings-v1.json` 复制备份后再安装新版：

- [Windows x64 安装包（EXE）](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.1/SwordMan-windows-x86_64-setup.exe)（尚未签名，系统可能提示无法验证发布者）
- [macOS Apple Silicon（DMG）](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.1/SwordMan-macos-arm64.dmg)
- [Linux x86_64 · Ubuntu 24.04（DEB）](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.1/SwordMan-linux-amd64.deb)
- [Linux x86_64 · Fedora（RPM）](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.1/SwordMan-linux-x86_64.rpm)

[v0.5.0 完整更新说明](https://github.com/Yangshifu1024/SwordMan/blob/v0.5.1/docs/releases/v0.5.0.md) · [游玩指南](https://github.com/Yangshifu1024/SwordMan/blob/v0.5.1/docs/playing.md) · [联网指南](https://github.com/Yangshifu1024/SwordMan/blob/v0.5.1/docs/online.md) · [完整改动](https://github.com/Yangshifu1024/SwordMan/compare/v0.5.0...v0.5.1)

---

<a id="v050"></a>
## SwordMan v0.5.0 · 问鼎与联网江湖

SwordMan v0.5.0 同时带来 **Lv.200 满级「问鼎江湖」挑战**、**自建服务「联网江湖」共享世界**，以及画面设置**窗口化 / 无边框全屏**切换。登录页默认仍为离线单机模式，点击右上角「联网江湖」（或使用 `--online` 启动）即可连入 `game.swordman.io`。

**升级前请备份单机存档。** 单机模式可直接沿用 v0.4.0 的 `character-1.json` 和 `settings-v1.json`。若要回退至 v0.4.0，请恢复升级前的备份，旧版无法识别新增的问鼎挑战记录与显示模式字段。联网角色进度保存在服务器，与本机单机存档互不影响。

### 问鼎江湖 · 满级挑战与首通装扮

达到 **Lv.200** 后，在任意城镇的平地上按 **V**（或点击屏幕顶部「问鼎」）即可启程：

| 挑战 | 内容与规则 | 常规奖励（巅峰经验 / 淬锋砂） | 首通纪念 |
| --- | --- | --- | --- |
| 墨潮回廊 | 拆灯渡桥，击败北岸守敌 | 1,800 / 4 | 踏墨渡潮、墨纹剑穗 |
| 逆流闸宫 | 依次开启三闸，避线反击闸主 | 2,200 / 5 | 分川引流、赤铜腰饰 |
| 雪夜烽台 | 守旗保火，击退夺旗者 | 2,600 / 6 | 雪夜执炬、雪羽肩饰 |
| 归剑天衡 | 随扇区破阵三次，迎战掌阵人 | 3,200 / 8 | 天衡剑心、云纹剑鞘 |
| 试炼塔（20 层） | 每五层留存进度与首领战 | 每层 500 / 1 | 登阶、凌霄、破云、独步绝顶，金翎背饰 |
| 风雷原 | 三路清剿巡哨与精英，15 秒刷新 | 每营 320 / 1（北路双倍） | 风雷行者 |

首通解锁的称号与外观跟随角色保存，可在问鼎面板按 **C** 轮换称号、按 **B** 轮换外观。

### 联网江湖 · 共享世界与多人协作

- **账号与角色**：支持注册与登录，青墨镇一区每账号开放 **6 个角色栏位**，支持跨设备在线顶号接管。
- **分线共享世界**：四城十七野共享最多 **20 条分线（每线 100 人）**，支持最多 **4 人组队**按有效伤害贡献结算奖励与个人掉落。
- **多人挑战与首领**：支持 2～4 人**组队秘境**（断线 60 秒内可重入未结束房间）及每刻钟一轮的百人**世界首领**，跨线每轮限领一次。
- **社交与聊天**：按 **Enter** 展开聊天面板，支持世界、队伍、附近、私聊、公会与只读信息频道；内置双向好友、屏蔽名单与跨线公会（申请审批、公告与管理任免）。
- **城内交易与在线托管**：城内支持拍卖竞价、一口价及同城 5 米内面交（资金与货物托管结算、待领队列）；野外支持在线自动托管（每账号同时 1 名角色，滚动 24 小时上限 12 小时）。
- **实时同步与手感**：服务端 60 Hz 权威模拟，客户端启用本地 60 Hz 移动与出招起手预测重放，以及远端角色自适应缓冲插值与短时外推。

### 画面设置与自建服务

- **显示模式**：「画面设置」新增「显示模式」，默认「窗口化」，应用「全屏」后可在当前显示器切换无边框全屏并保存。
- **自建服务镜像**：同步发布同标签服务端容器镜像 `ghcr.io/yangshifu1024/swordman/server:v0.5.0` 与管理后台 `/admin`（默认仅限回环/白名单访问），支持 `SIGTERM` 优雅停机排空与升级前自动备份。部署与运维见[联网指南](https://github.com/Yangshifu1024/SwordMan/blob/v0.5.0/docs/online.md)。

### 安装和旧档

退出旧版游戏，将[存档目录](https://github.com/Yangshifu1024/SwordMan/blob/v0.5.0/README.md#存档与备份)中的 `character-1.json` 和 `settings-v1.json` 复制备份后再安装新版：

- [Windows x64 安装包（EXE）](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.0/SwordMan-windows-x86_64-setup.exe)（尚未签名，系统可能提示无法验证发布者）
- [macOS Apple Silicon（DMG）](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.0/SwordMan-macos-arm64.dmg)
- [Linux x86_64 · Ubuntu 24.04（DEB）](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.0/SwordMan-linux-amd64.deb)
- [Linux x86_64 · Fedora（RPM）](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.5.0/SwordMan-linux-x86_64.rpm)

[游玩指南](https://github.com/Yangshifu1024/SwordMan/blob/v0.5.0/docs/playing.md) · [联网指南](https://github.com/Yangshifu1024/SwordMan/blob/v0.5.0/docs/online.md) · [完整改动](https://github.com/Yangshifu1024/SwordMan/compare/v0.4.0...v0.5.0)

---

<a id="v040"></a>
## SwordMan v0.4.0 · 天阙城

北溟关的封关令有了新线索。迎云驿收到了一份上月签发的回执，落款的长老却已故去十年。达到 **Lv.150** 后，在任一驿站乘车去天阙城，向驿正苏澄问明原委。乘车只看等级，想先练剑也可以直接出城。

**升级前请备份存档。** v0.4.0 可继续使用 v0.3.0 角色。若要回退到旧版，请恢复升级前的备份。旧版无法识别天阙城的新地点和委托。

### 第四章 · 八项新委托

- 从「迟到的回执」开始，在迎云驿西侧比对旧回执和账页。先去云栈古道追查遗书，或先到悬星群岛查验七星盘，两条线索都能接回主线。
- 在万剑冢拓碑，去九霄禁庭核对名册。提前查验的线索和章末首胜会保留，击杀数量从接取委托后累计。按 **T** 查看当前目标。
- 从北天门进入天外秘境，挑战天衡执令使。留意剑锋和地面预警，外环与内圈会先后受击。天外秘境也能巡猎、补药，另有独立野外首领负日玄鹤。
- 新城设有问剑坪和栖霞客栈。若想让归燕诀带你回天阙城，记得在客栈重新登记。

[查看迎云驿](https://github.com/Yangshifu1024/SwordMan/blob/v0.4.0/docs/world/m17/sky-town.png) · [查看五张新地图与首领预警](https://github.com/Yangshifu1024/SwordMan/blob/v0.4.0/docs/m17-report.md#实机巡览)

### 四章旅途

| 城镇 | 乘车等级 | 野外地图 | 委托 |
| --- | ---: | ---: | ---: |
| 青墨镇 | 起点 | 4 | 6 |
| 赤霞城 | 50 | 3 | 6 |
| 北溟关 | 100 | 5 | 8 |
| 天阙城 | 150 | 5 | 8 |

四城合计 **17 张野外地图、28 项委托**，另有四座演武场、17 位野外首领和四位章末首领。普通等级到 Lv.200，满级后多出的经验计入巅峰。按 **M** 打开区域图，按 **Tab** 切到山河舆图。新地图的路标和首领领地需要实地发现。

### 行囊和快捷栏

- 「拾取」移到动作条上，紧挨「归燕诀」左侧。经验条位于动作条和快捷栏之间。城内和野外的八个快捷按钮顺序一致，键位显示在名称上方。
- 行囊剩余 10 格或更少时，快捷栏提示「将满」，用完 100 格后提示「已满」。按 **B** 查看占格最多的三种物品，选中任一物品可查看其总量和占用格数。金币不占格。
- 在行囊中选中物品，按 **F** 或点「拾取规则」直接定位该物品，再按 **Enter** 切换。过滤只影响自动拾取，已有物品仍在行囊里。野外按 **F** 仍可手动拾取。以上均为默认键位。

### 安装和旧档

- **桌面版**　退出游戏，将[设置目录](https://github.com/Yangshifu1024/SwordMan/blob/v0.4.0/README.md#暂停和设置)中的 `character-1.json` 和 `settings-v1.json` 复制到其他目录，再安装对应版本。可选 [Windows x64](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-windows-x86_64-setup.exe)、[macOS Apple Silicon](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-macos-arm64.dmg)、[Linux x86_64 DEB](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-linux-amd64.deb) 或 [RPM](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-linux-x86_64.rpm)。Windows 安装程序未签名，系统可能提示无法验证发布者。
- **Web 版**　将 [SwordMan-web.zip](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-web.zip) 解压到静态站点，用支持 WebGL 2 的桌面浏览器访问。继续旧档时请使用原浏览器配置、协议、主机名和端口。请保留站点数据，避免同时打开多个游戏标签页。桌面版和 Web 版各自存档。

本版为离线单角色剑客。[查看四章实测与已知限制](https://github.com/Yangshifu1024/SwordMan/blob/v0.4.0/docs/m17-report.md) · [完整改动](https://github.com/Yangshifu1024/SwordMan/compare/v0.3.0...v0.4.0)

---

<a id="v030"></a>
## SwordMan v0.3.0

北溟关开了。达到 Lv.100 后，从青墨镇或赤霞城乘驿车前往归雁驿，查验三封空袋，追查一纸来历不明的封关令。想先去打猎，也可以直接出城。十二张野外地图现在各有一位独立首领，从茶马古道的啸月苍狼到玄冰地宫的玄霜剑傀，都可以单独挑战。

**升级前请备份角色存档。** v0.3.0 可以读取 v0.2.0 的角色。角色用新版保存后，v0.2.0 无法读取新格式。备份方法见下方「安装与存档」。

### 第三章 · 北溟关

- **一城五野**　北溟关新增鸣雪校场、松灯客栈和炉边药堂等去处。寒松林、冰镜湖、断剑矿窟、伏龙雪岭和玄冰地宫分别有独立入口。乘车只看等级，无需先交付前两章委托。[看看归雁驿](https://github.com/Yangshifu1024/SwordMan/blob/v0.3.0/docs/world/screens/north-relay.png)
- **八项新委托**　从「空袋来信」开始，寒松林的车辙和冰镜湖的铜印可以按任意顺序调查。按 **T** 查看接取条件及当前目标。北溟委托只计算接取后的调查和击杀，提前探索获得的物品和地图发现仍会保留。三章合计二十项委托，每章分别记住追踪选择。
- **雪岭与地宫的新对手**　当心断旗校尉的连续冲锋、玄甲卫的盾推和悬铃使锁定脚下的落击。想先提升等级，可以在玄冰地宫外环狩猎。
- **三阶段章末战**　玄冰地宫深处的守关偃师会举旗、交替锁定铃线，最后接连施展轮扫和外令。躲开轮扫后，记得回到内圈。[查看末段预警](https://github.com/Yangshifu1024/SwordMan/blob/v0.3.0/docs/world/screens/north-outside.png)
- **补药与回城**　到达北溟关即可在炉边药堂购买九转还魂丹，每颗 300 金，恢复最大气血的 60%。Lv.120 是推荐等级。挂机补药沿用你选定的快捷药。跨城和传送都会保留归燕诀原有的客栈绑定，想回北溟关可到松灯客栈重新登记。

### 山河舆图与免费传送

- 按 **M** 打开区域图，再按 **Tab** 切到山河舆图。用方向键选点，按两次 **Enter** 确认传送。按 **Backspace** 取消确认，**Esc** 关图。也可以点击小地图和图中的站点。
- 三座城镇和十二张野外地图共有 **15 个传送点**。到访城镇即可开通驿站。进入野外后，亲自走到入口附近的路标 3 米内即可开通。挂机经过不会代开。
- 起点和目的地都要开通。停止挂机，靠近起点并连续脱战 5 秒后即可免费传送。打开地图时战斗暂停，脱战计时也会暂停。沉砚峡仍需先解开北闸。

### 十二野区与独立首领

- **每座营地八只怪**　十二野区重新布置了 427 座营地。精英营地由一名精英和七名护卫组成，各自独立重生。新增披甲钩匪、赤甲刀卫、霜背巨狼和铁网渔卫等对手。全图满编合计 **3,431 只**，含 12 位野外首领和 3 位章末首领。这个数字统计所有地图的出生点，同屏交战容量另计。
- **发现领地**　走到领地中心 16 米内且视线畅通后，可在地图上查看首领名称、等级、存活状态或重生倒计时。交战时留意血条中点。半血后首领会改变外形与招式，已出现的攻击预警仍然有效。[查看十二位首领的两种形态](https://github.com/Yangshifu1024/SwordMan/blob/v0.3.0/docs/world/field-art.md)
- **独立挑战**　野外首领可以跳过，不影响主线。击败后会自然重生，换图和回城保留倒计时，退出游戏后计时停止，下次读档继续。沉砚妖王、日轮闸主和守关偃师仍可在各自的战场主动再战。
- **挂机选怪**　挂机会避开精英及其护卫、野外首领和章末首领，补给往返也会绕开危险区。当前营地缺少适级目标时，面板会提示可手动前往的练级地点。手动战斗仍按招式的实际范围命中。

还修正了角色站定时远处地图的轻微画面抖动、部分精英没有显示模型，以及挂机补给经过流沙古道西绿洲时可能卡在棚屋边缘的问题。

### 脚步、轻功与剑招

石地、土路和雪地各有三段轮换的脚步声，跟随落脚节奏播放。起跳、二段跳、空中前翻和落地各有声音。**J** 连斩能听到三次不同的剑风，**K** 空中震地加入碎石和余震，**L** 突进的剑风集中在起步时。挥剑、命中与受击分开反馈。

桌面版和 Web 版共用这套音效。脚步声以原录音 30% 的增益混入，跳跃和招式保持各自的音量。可在设置里分别调整游戏音效与界面音效。[查看音效来源与 CC0 授权](https://github.com/Yangshifu1024/SwordMan/blob/v0.3.0/assets/foley/README.md)

### 桌面版地图巡览

启动游戏程序时附加 `tour` 或 `--tour`。预热完成后，临时剑客「隼」从青墨镇砚心坪出发，Lv.200、巅峰 0，装备与气功为初始配置。所有已开放地图的传送点和野外首领领地都已点亮。

巡览时可以在任意位置开图传送，战斗中或空中也能切换地图。演武场内按 **M** 直接打开山河舆图。巡览不读取或改写正式角色，沿用当前画质、音量与键位，巡览期间的设置改动仅本次有效。退出后正常启动即可继续原角色。[查看启动示例](https://github.com/Yangshifu1024/SwordMan/blob/v0.3.0/README.md#地图巡览)

### 安装与存档

- **桌面版**　按平台下载 [Windows x64 安装程序](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.3.0/SwordMan-windows-x86_64-setup.exe)、[macOS Apple Silicon DMG](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.3.0/SwordMan-macos-arm64.dmg)、[Linux x86_64 DEB](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.3.0/SwordMan-linux-amd64.deb) 或 [RPM](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.3.0/SwordMan-linux-x86_64.rpm)。升级前退出游戏，将[设置目录](https://github.com/Yangshifu1024/SwordMan/blob/v0.3.0/README.md#暂停和设置)中的 `character-1.json` 和 `settings-v1.json` 复制到其他目录。
- **平台提示**　macOS 版使用 Developer ID 签名，发布前通过 Apple 公证并附上票据。Windows 安装程序暂未签名，系统可能提示无法验证发布者。
- **旧档探索记录**　根据角色位置、登记客栈和已有委托进度恢复可确认的到访记录。有记录的野外地图会标为已到访，路标和首领领地仍需亲自发现。角色等级不会自动开通传送点。
- **Web 版**　解压 [SwordMan-web.zip](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.3.0/SwordMan-web.zip) 后通过 HTTP 在支持 WebGL 2 的桌面浏览器中打开。继续旧档请使用原浏览器、协议、主机名和端口，保留站点数据。Web 版和桌面版的存档各自独立。

本版仍为离线单角色剑客。地图与委托开放至第三章，天阙城尚未开放。角色可继续升至 Lv.200 并修炼巅峰。

[查看野区实测与已知限制](https://github.com/Yangshifu1024/SwordMan/blob/v0.3.0/docs/world/field-report.md) · [查看从 v0.2.0 到 v0.3.0 的完整改动](https://github.com/Yangshifu1024/SwordMan/compare/v0.2.0...v0.3.0)

---

<a id="v020"></a>
## SwordMan v0.2.0

二段跳后再按一次空格，剑客就会收腿抱剑，在空中向前翻滚。v0.2.0 也首次提供 Web 版，可以在桌面浏览器里游历青墨镇和赤霞城。

### 三段跳与名牌

- **八方向前滚翻**　起跳和二段跳后，动作条会显示「前翻 1/3」。用移动键（默认 W、A、S、D）选择方向，再按一次跳跃键。按下跳跃键时如果没有方向输入，剑客会沿当前朝向翻出。长按跳跃键只触发一段。
- **空中惯性**　前翻在空旷处用 0.4 秒前进 3 米。中途松开方向键，翻完仍会像二段跳一样滑行减速，可以反向修正落点。前翻不造成伤害，也没有无敌时间，震地下劈一旦发动就不能用前翻取消。[查看八方向演示](https://github.com/Yangshifu1024/SwordMan/blob/v0.2.0/docs/world/screens/triple-jump.mp4)
- **头顶名牌**　修复 NPC 和怪物的名字、等级在移动、挑飞和缩放时跳位或闪烁的问题。怪物名牌固定在血条上方。人群密集时名牌可能重叠，首领、服务人物和精英优先显示。

### 在浏览器里游玩

下载 [SwordMan-web.zip](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.2.0/SwordMan-web.zip)，解压到静态网站目录。也可以在解压目录运行 `python3 -m http.server 8000 --bind 127.0.0.1`，用支持 WebGL 2 的桌面浏览器打开 [本地游戏](http://127.0.0.1:8000/)。直接双击 HTML 文件可能无法加载游戏。

Web 版默认使用低画质，首次按键或点击后启用音频。按 **C** 可拖动查看实装角色，[角色预览](https://github.com/Yangshifu1024/SwordMan/blob/v0.2.0/docs/world/screens/web-character.png)已针对 WebGL 2 调整照明。

**存档提醒**　角色和设置保存在当前浏览器的站点数据中。下次请使用同一浏览器和相同网址打开游戏。清除站点数据会删除进度，桌面版与 Web 版之间没有自动同步。

### 桌面版升级

从 v0.2.0 起，桌面版统一提供安装包，只有 Web 版保留 ZIP 压缩包。请按平台选择对应文件。

- **Linux x86_64 新增 [RPM 安装包](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.2.0/SwordMan-linux-x86_64.rpm)**。Fedora 用户可在下载目录运行 `sudo dnf install ./SwordMan-linux-x86_64.rpm`。Ubuntu 用户请下载 [DEB 安装包](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.2.0/SwordMan-linux-amd64.deb)，运行 `sudo apt install ./SwordMan-linux-amd64.deb`。
- **macOS Apple Silicon 改用 [DMG 安装](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.2.0/SwordMan-macos-arm64.dmg)**。退出旧版，打开磁盘映像，将 `SwordMan.app` 拖到同一窗口中的“应用程序”文件夹。复制完成后推出映像，从“应用程序”启动游戏。发布前会对应用和 DMG 进行 Developer ID Application 签名，DMG 须通过 Apple 公证并装订票据。
- **Windows x64**　运行 [EXE 安装程序](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.2.0/SwordMan-windows-x86_64-setup.exe)。安装包尚未配置发行签名，系统可能提示无法验证发布者。

桌面版沿用 v0.1.0 的角色存档和设置目录。升级前可备份 `character-1.json` 和 `settings-v1.json`。[查看安装说明与存档位置](https://github.com/Yangshifu1024/SwordMan/blob/v0.2.0/README.md#暂停和设置)

在单屏、刷新率至少 120 Hz 且开启垂直同步的 Mac 上，调整了 Metal 画面呈现时机，改善空场和密集战斗的帧时间。游戏也会在切回窗口或显示模式变化后重新检查刷新率。[查看测试条件与实测记录](https://github.com/Yangshifu1024/SwordMan/blob/v0.2.0/docs/metal-timing.md)

[查看从 v0.1.0 到 v0.2.0 的完整改动](https://github.com/Yangshifu1024/SwordMan/compare/v0.1.0...v0.2.0)
