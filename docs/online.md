# 青墨行 · 桌面联网版与自建服务

v0.5.0 起桌面客户端同时包含单机与联网模式。联网进度保存在服务器，单机存档单独保留。

## 千丝引升级与建角

1. 备份 MySQL 8.0。保持建角关闭，先升级服务端。启动时执行 [0002_embroiderer.sql](../apps/server/migrations/0002_embroiderer.sql)，以单条 ALTER 扩大职业约束。原有三职业数据、武器和六栏均不改写。
2. 再升级桌面端。Join v4 支持绣娘，Welcome 与 Intent 保持 v2，共享块沿用 SM04。服务端允许新建或数据库已有任意绣娘时，Join v2、v3 均返回 Version。没有绣娘且新建关闭时，v3 可进场，v2 仍按伞客条件判断。
3. 评审后如需开放，在服务端、客户端均设置 `SWORDMAN_EMBROIDERER=1` 并重启。Compose 从部署目录的 .env 读取变量，重建 server 后生效。设置缺失或值不为 1 时默认关闭。单独启用客户端只能在本机建角，服务端会拒绝未获允许的联网新建请求。
4. 暂停新建时将开关设为 0 并重启，保留迁移和可读四职业的版本。已有绣娘按原栏位登录、存盘和托管。不要在有存量时恢复旧 CHECK 或使用只认识三职业的二进制。单机绣娘使用格式 5，其他门派沿用各自旧格式。

## 听雨升级与建角

1. 先备份，升级服务端并确认历史迁移 `0008_umbrella.sql` 约束已生效（现已并入 MySQL 8.0 基线迁移 [0001_initial.sql](../apps/server/migrations/0001_initial.sql)）。仍为六栏，剑客、弓手与原有武器标识保持不变。该版本客户端以 Join v3 声明具备伞客解码能力，Welcome、Intent 仍为 v2，场景继续使用 SM04。
2. v0.7.0 起，客户端、服务端和 Compose 均默认开放伞客新建。原先显式设为 `0` 的部署仍会关闭新建。要恢复默认，可删除部署目录 `.env` 的 `SWORDMAN_UMBRELLA` 设置或改为 `1`，再重建 server。服务端开放或已有伞客时，旧版 Join v2 会在入场前收到 Version，需配套更新客户端。
3. 要暂停新建，设为 `0` 后重启。已有伞客仍可登录、换线、托管和保存。不得收窄数据库白名单或回退到不识别伞客的二进制。仅在隔离数据库用 `python3 tools/check-archer.py 18095 --umbrella` 演练，关闭后用同一目录、同一库追加 `--closed` 复验。

<a id="逐月测试服"></a>

## 逐月升级与建角

**v0.6.0 默认开放剑客和弓手。** 玩家可从「联网江湖」或 `swordman --online` 进入，在[角色名册](#角色与聊天)的空栏选择职业。客户端和服务端都使用 v2 登录协议，旧客户端会在 `Join` 时被拒绝。请在同一维护窗口中配套升级。

1. 先备份数据库，在隔离库验证能恢复。检查旧配置。默认无需设置 `SWORDMAN_ARCHER`。若要显式开放新建，请将它设为 `1`。
2. 启动 v0.6.0 服务端，确认历史迁移 `0007_archer.sql` 成功（现已并入 MySQL 8.0 基线迁移 [0001_initial.sql](../apps/server/migrations/0001_initial.sql)）。它允许保存弓手职业，原有剑客的职业与栏位保持不变。
3. 使用绑定到该服务器的 v0.6.0 客户端，检查旧角色登录、新建弓手、换角和重连。先确认服务端已完成升级，再开放玩家登录。

**应急关闭新建**　在服务端设置 `SWORDMAN_ARCHER=0` 并重启。使用 Compose 时，修改部署目录的 `.env` 后执行 `docker compose up -d --no-deps --force-recreate server`。已有弓手仍可登录、接管、战斗和保存。恢复开放时删除该变量后重新启动或重建容器。客户端可单独设置同名变量隐藏新建弓手选项，联网创建请求由服务端校验。不要向已有弓手的数据库直接回退迁移或接入旧版服务端。

[联调脚本](../tools/check-archer.py)仅用于隔离测试服。首次运行 `python3 tools/check-archer.py 端口` 创建测试账号。保留测试库和 `target/archer-test.json`，关闭弓手新建并重启测试服务，再运行 `python3 tools/check-archer.py 端口 --closed` 检查新建被拒、已有弓手可读和双端同步。

## 运行与管理

**当前服务端已切换为 MySQL 8.0（InnoDB、`utf8mb4`、`utf8mb4_0900_ai_ci`），不再强绑同机数据库容器。** 生产环境通过 `DATABASE_URL` 连接独立的云 MySQL 8.0；本地联调可启用可选的 `local-db` Profile：

```bash
export MYSQL_PASSWORD="$(openssl rand -hex 24)"
export MYSQL_ROOT_PASSWORD="$(openssl rand -hex 24)"
export DATABASE_URL="mysql://swordman:${MYSQL_PASSWORD}@db:3306/swordman?ssl-mode=DISABLED"
docker compose --profile local-db up --build -d
curl --retry 8 --retry-all-errors -fsS http://127.0.0.1:8080/healthz
read -rsp '设置管理员密码 ' ADMIN_PASSWORD
printf '%s\n' "$ADMIN_PASSWORD" | docker compose exec -T server server bootstrap-admin keeper
unset ADMIN_PASSWORD
```

- [管理后台](http://127.0.0.1:8080/admin)使用刚创建的管理员登录。首次初始化仅允许执行一次，没有默认密码。发放封测账号后通过安全渠道交付给玩家。账号为 3～32 位英文字母、数字、短横线或下划线，按小写保存。密码为 12～128 个字符。
- 桌面登录页点击右上角「联网江湖」，或用 `swordman --online` 直接启动。点击「注册账号」并确认密码，或用已有账号登录。在「江湖名册」点选已有角色，再点击「进入江湖」。查看角色详情时可按数字 1～6 选栏，Enter 进入。点选空栏即可取名和选择职业，Tab 也可切换职业。创建成功后会选中新角色。接管时 Enter 确认，Esc 取消。游戏内按 Esc 打开设置，选择「返回角色选择」，可换角或退出账号。网络异常时重新选角或登录。原生客户端只连接打包时绑定的服务器，不能通过运行时环境变量、配置文件或地址参数更改服务器地址。未注入地址的构建会提示联网服务不可用。开发者本机联调时使用 `SWORDMAN_ORIGIN=http://127.0.0.1:8080 cargo build --locked --release --bin swordman` 编译，再启动 `target/release/swordman --online`。
- 后台可筛选账号、查看角色与在线人数、查阅最近 100 条操作记录。停用会撤销全部会话、断开在线角色并保留档案，恢复后需重新登录。后台不支持改金币、改等级或导入本机存档。

本地 `local-db` Profile 启动的 MySQL 8.0 不开放宿主机端口，数据保存在 `mysqldata`。服务端默认从源码构建，也可将同版本、同架构的 Linux 程序放到 `target/deploy/server`，用 `SERVER_TARGET=prebuilt docker compose up --build -d`。用 `docker compose --profile local-db down` 停止并保留卷。更换本地端口设置 `PORT`，测试用桌面包需重新编译。

已有独立云 MySQL 8.0 时直接设置 `DATABASE_URL`（同地域 VPC 内网明文示例：`mysql://swordman:<密码>@<内网地址>:3306/swordman?ssl-mode=DISABLED`；若启用 TLS 可改为 `REQUIRED` 或 `VERIFY_IDENTITY` 并附带 `ssl-ca`），运行 `cargo run --locked -p server -- migrate` 和 `cargo run --locked -p server -- bootstrap-admin keeper`（密码从标准输入读取），执行 `cargo run --locked -p server`。启动时自动执行[版本化迁移](../apps/server/migrations/)（新基线为 `0001_initial.sql`，包含全部表结构、弓手职业与六栏位）。服务端连接池会自动设置会话为 UTC 时区（`+00:00`）与 `READ-COMMITTED` 隔离级别。缺少数据库地址时仅允许回环监听（见[双模式权威边界](design/gameplay-architecture.md#boundary)），角色服务不可用。数据库连接或迁移失败时停止启动。

## C1 账号与 C2 角色

| 环节 | 约束 |
| --- | --- |
| 账号 | 玩家可自助注册或使用管理员发放的账号。注册成功后直接登录，不能注册管理员。Argon2id 加盐保存密码。连续五次失败冷却一分钟。玩家与管理员使用独立的 HttpOnly、Secure、SameSite=Strict Cookie，有效期 12 小时。数据库只存令牌摘要。 |
| 接口 | `GET /api/mode` 确认服务模式。玩家使用 `/api/register`、`/api/login`、`/api/logout`、`/api/me`、`/api/characters`、`/api/characters/delete` 和 `/api/play`。管理接口在 `/api/admin/` 下。写请求带 `x-swordman: 1`，同源 JSON。账号、角色和后台响应禁止缓存。 |
| 角色 | 青墨镇一区，每账号六个栏位。名字为 1～8 个汉字、英文字母或数字，区内唯一。新建仅接受名号、栏位和已开放的职业，初始等级、经验、金币、位置由服务端设置。 |
| 删除 | 选中已下线的角色，点击「删除角色」，核对名号后确认永久删除。在线或托管中请先下线并刷新名册。需先完成交易、领取待收物品，会长还需移交会长或解散公会。服务端按当前账号、角色 ID 和存档修订号校验，撤销入场票据并记录审计。删除后可重用栏位和名号，新角色不会继承原角色的进度或好友关系。 |
| 控制权 | 选角签发绑定当前会话的 30 秒一次性票据。WebSocket 首帧为 `Join`。角色在线时先确认所见的控制代次。数据库原子消费票据并推进代次，重复票据和旧代次无法接管，旧连接不能继续写入或释放新连接。 |
| 恢复 | 每 5 秒批量续租并核对会话、代次和账号状态；优雅停机时主动关闭连接、落盘并释放租约，异常中断后租期最长 20 秒。查看角色不会变更位置、经验、金币或存档修订号。 |

## D1～D3 · 原版场景、战斗与成长

- **同图同步**　角色档案连接收到 `Welcome` 后发送 `EnterMotion`（SM04）。升级时先部署服务端，再更新原生客户端。服务端进程通过[大区调度器](../apps/server/src/world.rs)调用[共享模拟库](../crates/simulation/src/authority.rs)，按 60 Hz 推进，默认每 3 步发送一次快照。服务端保留 `EnterFields`、`EnterSparse`、`EnterStream` 和旧的文本入口。位置与进行中的冷却、脱战倒计时合并写入，计时开始和结束立即保存，正常离线时提交最后快照。正常每秒提交一次非经济检查点。进程异常终止时，位置和倒计时回退至最近成功提交的检查点，数据库积压会扩大回退窗口。经济变动在发布前同步提交。详见[性能与复测](performance/README.md#server-scale)。客户端从服务器帧更新本地角色、同实例玩家和周围怪物。打开面板、地图或切出窗口不会暂停世界。
- **战斗**　客户端把键盘、改键和 HUD 输入编码成[统一意图](../crates/protocol/src/lib.rs)。服务端按 60 Hz 运行原版[固定模拟](../crates/simulation/src/simulation.rs)和碰撞，约 20 Hz 返回状态。手动操作连续 45 个模拟步（750 毫秒）没有收到输入时，服务端松开按键并取消蓄力。角色代次、序号、场景和实例隔离旧连接与重复命令。普通野怪按下方贡献规则确定归属，再按原版规则发放经验与个人掉落，自动拾取遵守行囊过滤，F 手动拾取。野外败北后 E 回城。
- **存档**　[角色记录](../crates/simulation/src/authority.rs)包含地图与落点、气血、冷却、进度、金币、行囊、未拾取掉落及剩余时间、武器、强化、任务与路标。服务端校验商店、训练和传送条件。角色记录变化时，先按控制代次与会话校验写入 MySQL 8.0，再发帧。查看档案不会创建模拟角色。临时副本重登回到安全城镇，客户端不能上传本地档案或奖励。

## M18.3 · 共享世界

[新版聊天操作与截图](design/ui-upgrade.md#聊天)

按 **Enter** 展开左侧聊天面板。私聊时点输入栏或按 Tab 在角色名和消息间切换。Enter 发言，PageUp / PageDown 翻看最近消息，Esc 收起，再按 Esc 进入原版设置。打开面板不暂停服务器。

| 功能 | 操作与规则 |
| --- | --- |
| A 地图 | 青墨镇、赤霞城、北溟关、天阙城及所辖野外共用原版城门、驿车、路标、任务和交互。敌人按场景共享。剧情、发现、行囊与客栈绑定各自保存。重登保留脱战倒计时。 |
| B 分线 | 打开「队伍 → 切换分线」，点选 1～20 线，当前分线高亮。须在城内落地、存活、脱战五秒且未出招或施展归燕诀。每线合计 100 人，首次进入或原线已满时自动选有空位的线。换线保留位置和进度，重登优先回到存档分线。 |
| C 队伍 | 从「队伍 → 附近玩家」按距离选人邀请，也可右键玩家名牌或输入角色名邀请。收到邀请后 30 秒内接受或拒绝。上限四人，接受后尝试跟随队长分线，受安全条件和容量限制。队长可转让或解散，离队或断开后由队内下一人接任，独自一人时队伍结束。 |
| D 聊天 | 附近限同线同图，世界跨线，队伍限当前队员。私聊先填对方角色名。每秒一条，每条最多 80 字。可在「好友 → 黑名单」解除屏蔽。屏蔽名单按角色持久保存，客户端在本次会话中每个频道最多保留 100 条消息。 |

队伍栏和「我的队伍」都可传送至在线队友。传送者须存活并落地，归燕诀读条、首领决战、出招和硬直期间不可用。跨线另需连续脱战五秒且目标分线有空位。双方均须在城镇或普通野外，目标须存活。目的地仍受等级和沉砚峡北闸线索限制，无需先开通路标。同线同图相距不超过 4 米时无需传送。

野外按怪物每次生成的独立标识记录有效伤害。连续十秒无命中则贡献过期。击败时仅计算同场景、存活、距怪物不超过 20 米的有效参与者，按当时队伍汇总，独行者单独计算。总伤害最高的一方获胜，同分按队长或独行角色编号升序裁决。获胜方符合条件的成员分别结算一次任务、经验、金币与个人掉落。未参战者不领奖。

### E 验证方法

- 运行 `cargo test --locked -p client --bin swordman multiplayer::hall` 检查面板操作、交易确认、权限和输入法。调试构建运行 `cargo run --locked --bin swordman -- --preview --social-preview --panel=4`，在 `target/preview.png` 查看使用示例数据的界面。编号 0～5 依次对应队伍、好友、公会、首领、交易、托管。不指定 `--panel` 可查看聊天框和底栏。加 `--narrow` 或 `--wide` 可分别检查 800×600、1512×648。每次预览覆盖上一张图。
- 双客户端联调时，让两名角色在同线城内相遇。甲从附近玩家邀请乙，乙接受后核对双方名册。再从名牌发起面交，依次检查取消、重新提交、买断、领取。分别核对背包和金币，确认取消不会扣款，重复确认不会重复结算。
- 在仓库根目录运行 `cargo test --bin swordman authority:: -- --nocapture`。用例覆盖四章地图恢复、城际传送校验、换线、贡献、队伍和频道隔离。
- 在本机启动连接**一次性测试数据库**的 server，确保同一版本的模拟程序可用。安装 aiohttp 后运行 `python3 tools/check-district.py 18092`，将端口替换为本地测试端口。脚本创建并保留 101 个测试账号，连接真实 WebSocket，核对百人同图、第 101 人分线、移动确认、附近聊天和断线重登。

### F 发布构建与移动同步

以下记录为 M18.3 阶段的历史对照。v0.6.0 原生端使用 `EnterMotion`（SM04）。当时的原生端通过 EnterDelta 请求增量快照。每个连接以实际发出的上一帧为基准，重连后先发完整帧。EnterCompact 和 Enter 仍支持独立压缩帧与原始 JSON。存档按批校验控制权与代次，写入成功后才发布。

远端角色在相邻快照之间插值。本机移动最多提前显示 50 毫秒、0.35 米，收不到新快照时平滑回到已确认位置。换图、复活和大幅纠偏直接定位。碰撞、交互距离、命中和掉落仍由服务器判定。联网自动补给也通过原版商店交易结算，等待回执期间避免重复购买。

使用同机发布构建和本地 PostgreSQL，按 E 的方法运行探针。旧版本加 `--plain`。101 个连接各做 12 次行走、停步和反向输入，每组共 1,212 次。每个连接单独从发出指令计时到解码含确认序号的画面。帧大小按 WebSocket 文本消息的 UTF-8 字节数计算，不含传输层开销。

| 本机 Release | 中位确认时间 | P95 | 最慢确认 | 平均帧大小 |
| --- | ---: | ---: | ---: | ---: |
| A～E（`c81d00a`，`--plain`） | 53.9 ms | 179.2 ms | 193.9 ms | 8,085 B |
| F～G（压缩快照、存档合批） | 47.7 ms | 98.5 ms | 116.3 ms | 6,711 B |

本轮平均帧大小下降 17.0%，P95 下降 45.0%。数据包含本机调度、数据库和测试客户端开销。这里测量的是一次本机对照，公网延迟、长时间运行和容器故障恢复要在部署环境另测。

### G 四章对照

- `cargo test --bin swordman authority::` 在同一城门对原版和服务器输入相同的进出、移动和停止指令，逐帧核对四城十七野的场景、落点、生命、冷却、任务、成长和金币。联网画面经过压缩与解压后参与对照。
- 同一角色按 [M17 混合路线](world/m17/routes.csv) 分章计入战斗经验，模拟击杀、拾取、救援和调查，向服务器提交全部 28 项委托及驿车指令。每次交付都对照原版奖励和背包，每章从存档恢复，核对 50、100、150、200 级。该测试省略按原速刷怪的过程。

## M18.4 · 在线挑战与社交

操作见[问鼎江湖](playing.md#问鼎江湖)。更新时同时部署 server、模拟程序和客户端。启动时自动应用所有未执行的迁移。

| 项目 | 服务器规则 |
| --- | --- |
| A 单人 | 使用原版演武场、四个秘境、试炼塔和风雷原。挑战只接受项目和是否续关，服务器从个人记录计算层数。机关、提示、怪物、称号、外观与待领材料随快照同步。 |
| B 组队 | 准备请求绑定队伍顺序、分线和一次性编号。超时、拒绝、人员变化或失去资格时取消。每个房间每步推进一次。断线后 60 秒内，如原线有位置且房间仍有人、尚未结束，可凭该角色最近一次房内存档重入。退队不会重置他人进度。离线期间结束的房间不补发奖励。 |
| C 世界首领 | 每线按 UTC 整刻轮换，首人报名时开场。个人贡献按该场实际伤害累计，结算轮次保存在角色档案中。换线不重置领奖资格，满线沿用百人上限。 |
| D 好友 | 角色编号绑定关系。双向申请自动成为好友，屏蔽阻断聊天与邀请。状态取在线会话，托管状态另见角色列表。 |
| E 公会 | 同区跨线。公会、成员、管理、申请和公告由单个大区模拟进程顺序处理。主机通过 MySQL 8.0 版本校验写入关系数据，成功后再发布快照。当前按大区整体写入，适用于现有单实例部署，封测需评估大量社交变更对延迟的影响。 |

### F 回归

- `cargo test -p game-core -p protocol -p server` 验证好友与公会权限、消息和服务入口。
- `cargo test --bin swordman -- authority::district::acceptance endgame:: tests::instances multiplayer::` 覆盖原版与联网挑战路线、四人准备、重连、百人首领资格、跨线防重领、频道隔离。百人首领用固定伤害与击败事件检查结算，完整百人渲染与公网长稳留给 M18.6。

## 角色与聊天

每个账号在青墨镇一区可保留六个角色，按数字 1～6 或点名册中的卡片。空位进入创建页，职业栏展示武器、心法与武学。按 **Tab** 或点击职业行可在剑客与弓手间切换，输入名号后按 **Enter** 创建。旧角色保留原来的栏位和进度。角色被托管时，先进入原角色手动接管再换角。

左下角提供附近、世界、队伍、私聊、公会和信息频道。世界跨线，队伍仅当前队员可见，信息只读，显示个人战斗、经验、掉落和拾取记录（含金币）。Enter 展开，Page Up 和 Page Down 翻阅当前会话记录。滚轮翻阅，按住中键拖动位置，右键标题切换透明度。按住聊天框右上角的「↗」拖动可同时调整宽高，Ctrl 加滚轮也能调整高度。宽度不超过窗口的 36%，高度为 2～12 行，缩小窗口时会为队员血条和动作条留出空间。右键聊天消息可选择发言人。

右下角依次为队伍、好友、公会、首领、交易、托管。宽屏时六个入口排成一行，空间不足时分成两行。动作条依据左右剩余空间自动调整，窄窗口将聊天框移到动作条上方。

## 城内交易与野外托管

- 回城后打开「交易 → 上架拍卖」，点选背包里的未锁定药品、杂物或淬锋砂。例：选择淬锋砂，数量填 2，起拍总价填 10，一口价填 30。点击「核对交易」，确认后上架 24 小时。一口价留空表示仅竞价。每个角色最多同时挂 12 单，每单 1～999 件，总价上限 10 亿金。
- 当面交易要求双方同城同线、相距五米内。右键对方名牌选「当面交易」可带入名字，选货并填写数量、总价。买方在 60 秒内刷新交易行，点选面交挂单并买断。
- 在交易行点选挂单可出价、买断或撤回自己的挂单。已有出价后至少加一金，无法撤单。点击「+1」可加价。交易无手续费。野外只能浏览。剩余时间以刷新时为准。
- 成交款、货物、撤单与被超价的退款均进入待领取列表。点「领取一笔款物」并确认，空间不足时整理行囊后重试。服务端核对请求序号、库存和冻结款项。后台「经济流水」用于核对异常交易和金币变化。
- 在普通野外打开「托管」，查看补给与剩余额度后确认。仅在线运行，断线或重新登录即停止，登录同角色可查看报告，手动操作接管。每账号最多同时托管一个角色，滚动 24 小时最多 12 小时。维护重启后需重新确认，停服期间不补收益。

## 自建生产环境

[swordman.io](https://swordman.io/) 继续由 GitHub Pages 提供介绍和下载。游戏服务使用独立域名 `game.swordman.io`，将其 `A` 记录直接指向新服务器公网 IP（仅 DNS 解析，勿开启七层 CDN 代理），开放 TCP 80 和 443。后台路径支持通过环境变量 `ADMIN_PATH` 配置（默认 `/admin`，支持 `a-zA-Z0-9_-` 与 `/` 分段，接口同步挂载至 `/api<ADMIN_PATH>/*`）：未配置 `ADMIN_PATH` 时，Caddy 默认仅对本机回环及 `ADMIN_ALLOW`（可选 CIDR）放行 `/admin` 与 `/api/admin/*`（其余来源返回 `404`，可通过 `ssh -L 8080:127.0.0.1:8080` 访问 `http://127.0.0.1:8080/admin`）；配置了自定义 `ADMIN_PATH` 时，原 `/admin` 与 `/api/admin/*` 返回 `404`，并允许公网直接通过 `https://game.swordman.io<ADMIN_PATH>` 登录（仍受管理员密码保护；若同时设置了 `ADMIN_ALLOW`，则 Caddy 仍仅放行回环与该白名单 IP）。

1. GitHub 仓库 Actions 变量已配置 `SWORDMAN_SERVER_HOST=game.swordman.io` 和 `SWORDMAN_SERVER_PORT=443`。推送版本标签后，[客户端工作流](../.github/workflows/client.yml)发布桌面安装包，最新正式版通过校验后自动更新 [swordman.io](https://swordman.io/)。[官网检查与手动重发](development.md#官网发布)独立于游戏服务器部署。[服务端工作流](../.github/workflows/server.yml)依次执行 `verify`（MySQL 8.0 原子存档校验、联机回归与优雅停机校验）→ `release`（推送 `ghcr.io/yangshifu1024/swordman/server:vX.Y.Z`）→ `deploy`（通过 SSH 同步编排文件并调用 [rollout.sh](../deploy/rollout.sh)）。
2. 新生产主机（Ubuntu/Debian Linux）安装 Docker 与 Compose v2，准备专用部署用户（如 `swordman`，加入 `docker` 组）与目录 `/opt/swordman`；将已有部署公钥 `swordman.pub` 写入 `/home/swordman/.ssh/authorized_keys`（权限 `600`），并在权限 `600` 的 `/opt/swordman/.env` 中写入：
   - `GAME_HOST=game.swordman.io`
   - `DATABASE_URL=mysql://<账号>:<URL编码密码>@<云MySQL内网地址>:3306/<库名>?ssl-mode=DISABLED`（若启用云数据库 TLS，请改为 `ssl-mode=REQUIRED` 或 `VERIFY_IDENTITY`）
   - 如需按 IP 限制后台可追加 `ADMIN_ALLOW=<管理IP>/32`。
   在 GitHub 仓库 `production` 环境中限制部署标签为 `v*.*.*`，保留原有私钥 Secret `DEPLOY_SSH_KEY`，**更新新主机的 `DEPLOY_KNOWN_HOSTS`**（由 `ssh-keyscan` 生成），以及可选 Variables：`DEPLOY_HOST`（默认取 `SWORDMAN_SERVER_HOST`）、`DEPLOY_PORT`（默认 `22`）、`DEPLOY_USER`（默认 `swordman`）、`DEPLOY_PATH`（默认 `/opt/swordman`）、`ADMIN_PATH`（可选，自定义后台路径，如 `/ops-panel`，也可改存为同名 Secret）、`ADMIN_ALLOW`（可选，后台访问 IP/CIDR 白名单）。私有镜像需提前在主机登录 `ghcr.io`。
3. 每次推送标签部署时，[rollout.sh](../deploy/rollout.sh) 会先在旧服务保持在线期间预拉镜像，再发送 `SIGTERM` 优雅停服落盘与释放租约，随后原子更新 `.env` 的 `SERVER_IMAGE`（完整保留 `DATABASE_URL`、`GAME_HOST`）、拉起 `server` 与 `proxy`（不启动本地数据库容器）、热重载 Caddy 并等待 `/usr/local/bin/server healthcheck` 通过。首次部署完成后按上文执行一次 `bootstrap-admin` 创建管理员；**数据备份与时间点恢复依赖云 MySQL 8.0 自动备份策略**，重大升级前建议先创建手动快照。单区只启动一个 `server`。

```bash
# 手动复查或首次创建管理员（在 /opt/swordman 下执行）
docker compose --profile production ps
curl -fsS https://game.swordman.io/healthz
read -rsp '设置管理员密码 ' ADMIN_PASSWORD
printf '%s\n' "$ADMIN_PASSWORD" | docker compose --profile production exec -T server server bootstrap-admin keeper
unset ADMIN_PASSWORD
```

4. 回退前停止写入并保留失败现场。旧版无法识别新数据时，利用云 MySQL 8.0 快照恢复到新实例或临时库，修改 `.env` 的 `DATABASE_URL` 与镜像标签后重启校验，确认角色和冻结款一致后再切回流量。恢复快照会舍弃快照后的写入，需先核对差额。
