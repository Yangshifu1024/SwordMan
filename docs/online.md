# M18.2 · 联网江湖与封测部署

桌面版和 Web 共用账号、角色库与控制权。选择新角色后从青墨镇出发。两端沿用[原版操作](playing.md)、场景、剑客模型、动作条、经验条和快捷按钮。联网进度由服务器保存，单机存档单独保留。

## 运行与管理

在仓库根目录准备 [Web 工具链](../packaging/README.md#webassembly)和 Docker Compose v2。下面的 Bash 命令首次启动时生成数据库密码。后续启动复用相同密码和数据卷，可把密码保存到权限为 600 的本地 `.env` 或密钥管理器。请勿提交凭据。

```bash
bash packaging/web/build.sh
export POSTGRES_PASSWORD="$(openssl rand -hex 24)"
docker compose up --build -d
curl --retry 8 --retry-all-errors -fsS http://127.0.0.1:8080/healthz
read -rsp '设置管理员密码 ' ADMIN_PASSWORD
printf '%s\n' "$ADMIN_PASSWORD" | docker compose exec -T server server bootstrap-admin keeper
unset ADMIN_PASSWORD
```

- [管理后台](http://127.0.0.1:8080/admin)使用刚创建的管理员登录。首次初始化仅允许执行一次，没有默认密码。发放封测账号后通过安全渠道交付给玩家。账号为 3～32 位英文字母、数字、短横线或下划线，按小写保存。密码为 12～128 个字符。
- [网页入口](http://127.0.0.1:8080/)选择「联网江湖」或直接进入[角色页](http://127.0.0.1:8080/online.html)。登录或注册账号，选空位创建 Lv.1 角色，选择已有角色查看等级、经验和金币，点 **进入江湖** 开始游戏。按 **Esc → 返回角色选择** 回到角色列表。异常断线时 Web 会尝试重连一次，遇到占用须本人确认。
- 桌面登录页点击右上角「联网江湖」，或用 `swordman --online` 直接启动。点击「注册账号」并确认密码，或用已有账号登录。点击三个角色栏位或按数字 1～3 选角或创建。接管时 Enter 确认，Esc 取消。选角后直接进图。游戏内按 Esc 打开设置，选择「返回角色选择」，可换角或退出账号。网络异常时重新选角或登录。原生客户端只连接打包时绑定的服务器，不读取运行时环境变量、配置文件或地址参数。未注入地址的构建会提示联网服务不可用。开发者本机联调时使用 `SWORDMAN_ORIGIN=http://127.0.0.1:8080 cargo build --locked --release --bin swordman` 编译，再启动 `target/release/swordman --online`。
- 后台可筛选账号、查看角色与在线人数、查阅最近 100 条操作记录。停用会撤销全部会话、断开在线角色并保留档案，恢复后需重新登录。后台不支持改金币、改等级或导入本机存档。

Compose 的 PostgreSQL 17 不开放宿主机端口，数据保存在 `pgdata`。服务端默认从源码构建，也可将同版本、同架构的 Linux 程序分别放到 `target/deploy/server` 与 `target/deploy/swordman`，用 `SERVER_TARGET=prebuilt docker compose up --build -d`。Web 目录只读挂载，重新打包后重建服务容器以绑定新目录。用 `docker compose down` 停止并保留卷。更换本地端口设置 `PORT`，测试用桌面包需重新编译。

已有 PostgreSQL 时可单独设置 `DATABASE_URL`，运行 `cargo run --locked -p server -- migrate` 和 `cargo run --locked -p server -- bootstrap-admin keeper`（密码从标准输入读取），运行 `cargo build --locked --bin swordman` 生成同目录的无窗口模拟程序，再执行 `SWORDMAN_WEB_ROOT=target/web cargo run --locked -p server`。启动自动执行[版本化迁移](../apps/server/migrations/)。缺少数据库地址时仅允许[回环监听](m18-2.md)，角色服务不可用。数据库连接或迁移失败时停止启动。

## C1 账号与 C2 角色

| 环节 | 约束 |
| --- | --- |
| 账号 | 玩家可自助注册或使用管理员发放的账号。注册成功后直接登录，不能注册管理员。Argon2id 加盐保存密码。连续五次失败冷却一分钟。玩家与管理员使用独立的 HttpOnly、Secure、SameSite=Strict Cookie，有效期 12 小时。数据库只存令牌摘要。 |
| 接口 | `GET /api/mode` 确认服务模式。玩家使用 `/api/register`、`/api/login`、`/api/logout`、`/api/me`、`/api/characters` 和 `/api/play`。管理接口在 `/api/admin/` 下。写请求带 `x-swordman: 1`，同源 JSON。账号、角色和后台响应禁止缓存。 |
| 角色 | 青墨镇一区，每账号三个栏位。名字为 1～8 个汉字、英文字母或数字，区内唯一。新建仅接受名号与栏位，初始等级、经验、金币、位置由服务端设置。 |
| 控制权 | 选角签发绑定当前会话的 30 秒一次性票据。WebSocket 首帧为 `Join`。角色在线时先确认所见的控制代次。数据库原子消费票据并推进代次，重复票据和旧代次无法接管，旧连接不能继续写入或释放新连接。 |
| 恢复 | 每秒续租并核对会话、代次和账号状态。异常中断后租期最长 5 秒。查看角色不会变更位置、经验、金币或存档修订号。 |

## D1～D3 · 原版场景、战斗与成长

- **同图同步**　角色档案连接收到 `Welcome` 后发送 `Enter`。同一服务器的玩家共享一个[模拟进程](../apps/server/src/world.rs)。默认从服务程序所在目录启动 `swordman --world-worker`，开发时服务端可用 `SWORDMAN_WORLD` 指定路径。进程通过私有管道接收身份和存档，不监听网络端口。原生与 Web 都从服务器帧更新本地角色、同实例玩家和周围怪物。打开面板、地图或切出窗口不会暂停世界。
- **战斗**　两端把键盘、改键和 HUD 输入编码成[统一意图](../crates/protocol/src/lib.rs)。服务端按 60 Hz 运行原版[固定模拟](../apps/client/src/simulation.rs)和碰撞，约 20 Hz 返回状态。连续 15 个模拟步缺少输入就松开按住的键。角色代次、序号、场景和实例隔离旧连接与重复命令。普通野怪按下方贡献规则确定归属，再按原版规则发放经验与个人掉落，自动拾取遵守行囊过滤，F 手动拾取。野外败北后 E 回城。
- **存档**　[角色记录](../apps/client/src/authority.rs)包含地图与落点、气血、冷却、进度、金币、行囊、未拾取掉落及剩余时间、武器、强化、任务与路标。服务端校验商店、训练和传送条件。角色记录变化时，先按控制代次与会话校验写入 PostgreSQL，再发帧。查看档案不会创建模拟角色。临时副本重登回到安全城镇，客户端不能上传本地档案或奖励。

## M18.3 · 共享世界

按 **Enter** 或点击左侧「江湖」打开面板。点输入栏或按 Tab 在角色名和消息间切换。Enter 发言，PageUp / PageDown 翻看最近消息，Esc 收起，再按 Esc 进入原版设置。打开面板不暂停服务器。

| 功能 | 操作与规则 |
| --- | --- |
| A 地图 | 青墨镇、赤霞城、北溟关、天阙城及所辖野外共用原版城门、驿车、路标、任务和交互。敌人按场景共享。剧情、发现、行囊与客栈绑定各自保存。重登保留脱战倒计时。 |
| B 分线 | 在角色名栏输入 1～20，点击「换线」。须在城内落地、存活、脱战五秒且未出招或施展归燕诀。每线合计 100 人，首次进入或原线已满时自动选有空位的线。换线保留位置和进度，重登优先回到存档分线。 |
| C 队伍 | 输入角色名后邀请，30 秒内接受或拒绝。上限四人，接受后尝试跟随队长分线，受安全条件和容量限制。队长可转让或解散，离队或断开后由队内下一人接任，独自一人时队伍结束。 |
| D 聊天 | 附近限同线同图，世界跨线，队伍限当前队员。私聊先填对方角色名。每秒一条，每条最多 80 字。再次屏蔽同一在线角色可解除。屏蔽名单按角色持久保存，最近六条消息只保留在本次会话。 |

野外按怪物每次生成的独立标识记录有效伤害。连续十秒无命中则贡献过期。击败时仅计算同场景、存活、距怪物不超过 20 米的有效参与者，按当时队伍汇总，独行者单独计算。总伤害最高的一方获胜，同分按队长或独行角色编号升序裁决。获胜方符合条件的成员分别结算一次任务、经验、金币与个人掉落。未参战者不领奖。

### E 验证方法

- 在仓库根目录运行 `cargo test --bin swordman authority:: -- --nocapture`。用例覆盖四章地图恢复、城际传送校验、换线、贡献、队伍和频道隔离。
- 在本机启动连接**一次性测试数据库**的 server，确保同一版本的模拟程序可用。安装 aiohttp 后运行 `python3 tools/check-district.py 18092`，将端口替换为本地测试端口。脚本创建并保留 101 个测试账号，连接真实 WebSocket，核对百人同图、第 101 人分线、移动确认、附近聊天和断线重登。

### F 发布构建与移动同步

Web 和原生端通过 `EnterCompact` 请求压缩快照。每帧独立解压，允许丢弃过期画面。压缩无收益时直接发送原文。旧版探针仍能用 `Enter` 读取原始 JSON。存档无变化时跳过写入，变化时合并同期写入，每批最多 128 个角色。数据库逐角色校验会话、控制权和代次，写入成功后才发送对应画面。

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
- Web（Chromium）与 Linux 原生 Release 使用同一测试角色。仅在一次性数据库中、角色离线时准备各章城门存档，依次验证青墨镇、赤霞城、北溟关和天阙城。每章选角进入，按 E 进入首张野外地图，按 J 出招，按 E 回城，最后通过 Esc 设置返回选角。核对服务端场景及控制权释放，截图对照两排按钮、经验条、任务区、地图和设置菜单。沿用原版画质默认值，Web 为低、原生为高，场景阴影不同。Web 冷启动阻塞主线程后，连接计时器先等排队的消息处理，再判断是否超时。

## M18.4 · 在线挑战与社交

操作见[问鼎江湖](playing.md#问鼎江湖)。Web 与原生端共用问鼎、角色页、装备外观、HUD 和江湖面板。更新时同时部署 server、模拟程序和客户端。启动时自动应用 `0004_community.sql`。

| 项目 | 服务器规则 |
| --- | --- |
| A 单人 | 使用原版演武场、四个秘境、试炼塔和风雷原。挑战只接受项目和是否续关，服务器从个人记录计算层数。机关、提示、怪物、称号、外观与待领材料随快照同步。 |
| B 组队 | 准备请求绑定队伍顺序、分线和一次性编号。超时、拒绝、人员变化或失去资格时取消。每个房间每步推进一次。断线后 60 秒内，如原线有位置且房间仍有人、尚未结束，可凭该角色最近一次房内存档重入。退队不会重置他人进度。离线期间结束的房间不补发奖励。 |
| C 世界首领 | 每线按 UTC 整刻轮换，首人报名时开场。个人贡献按该场实际伤害累计，结算轮次保存在角色档案中。换线不重置领奖资格，满线沿用百人上限。 |
| D 好友 | 角色编号绑定关系。双向申请自动成为好友，屏蔽阻断聊天与邀请。状态取在线会话，未接入托管。 |
| E 公会 | 同区跨线。公会、成员、管理、申请和公告由单个大区模拟进程顺序处理。主机通过 PostgreSQL 版本校验写入关系数据，成功后再发布快照。当前按大区整体写入，适用于现有单实例部署，封测需评估大量社交变更对延迟的影响。 |

### F 回归

- `cargo test -p game-core -p protocol -p server` 验证好友与公会权限、消息和服务入口。
- `cargo test --bin swordman -- authority::district::acceptance endgame:: tests::instances multiplayer::` 覆盖原版与联网挑战路线、四人准备、重连、百人首领资格、跨线防重领、频道隔离。百人首领用固定伤害与击败事件检查结算，完整百人渲染与公网长稳留给 M18.6。
- 使用一次性数据库运行 `tools/check-online.py`，同时检查账号接管、好友确认、普通成员无法改公告、任命管理、公会频道和重登状态。服务器重启后，持久关系与个人结算记录保留，临时房间和准备状态清空。
- 本机验收使用 Chromium 和 Linux 原生客户端，各自完成问鼎入场、回镇、江湖页签、首领入场与 Esc 选角。双端同时在线，由 Web 发邀请和准备请求，原生端接受，核对相同房间编号和分别回镇。测试角色通过独立数据库准备到 200 级。另以真实套接字验证模拟进程与主机重启后恢复好友、公会和在线状态。
- M18.4 未接入 PvP、共享仓库、交易或离线托管。Cloudflare 实部署独立跟踪。

## M18-CF · 通过 GitHub Actions 标签部署到 Cloudflare

生产拓扑由 [wrangler.jsonc](../wrangler.jsonc) 管理。同一域名下，Workers Static Assets 提供 Web，Worker 校验来源后转发 `/api/*`、`/admin`、`/ws` 和 `/healthz` 到一个 [Cloudflare Container](https://developers.cloudflare.com/containers/)。[Durable Object 调度](https://developers.cloudflare.com/containers/configuration/scheduling-policy/)使用固定的一区名称来定位唯一实例。Worker 版本变化后首次访问会替换旧容器，在线玩家需重连。空闲 30 分钟后可休眠。[容器磁盘是临时的](https://developers.cloudflare.com/containers/faq/)，所有持久数据放在外部托管 PostgreSQL。Compose 用于本地或自托管。

首次发布前完成以下配置。

1. 开通 Workers Paid、Containers 与 workers.dev 子域名。准备可由容器访问的 PostgreSQL 直连地址，启用备份，使用受信任的证书和 `sslmode=verify-full`。为游戏分配独立数据库和有权执行迁移的用户。生产首次管理员由可信环境使用同版本的 `server bootstrap-admin keeper` 初始化，密码不进入 CI。
2. 在 GitHub 仓库 Actions **Variables** 中分别设置 `SWORDMAN_SERVER_HOST`（例如 `swordman.example.workers.dev`，只填主机名）和 `SWORDMAN_SERVER_PORT`（Cloudflare 默认填 `443`）。标签工作流统一校验并生成 HTTPS 地址，Windows、macOS、Linux 编译和部署探测复用同一值。修改需重新构建并发布客户端。如使用自定义域名，先绑定到该 Worker。建议对 `/admin` 和 `/api/admin/*` 同时启用 Cloudflare Access，并限制登录频率。
3. 建立 GitHub **production** 环境，限制可部署标签并保护版本标签。设置环境 Secrets `CLOUDFLARE_ACCOUNT_ID`、`CLOUDFLARE_API_TOKEN` 和 `DATABASE_URL`。令牌限目标账号，授权 Worker 部署、Containers 和容器镜像推送。保留[原有桌面签名配置](../packaging/README.md)。数据库 URI 仅在发布步骤写入临时密钥文件并传给 Worker，容器运行时注入，不写进 Web 或镜像。
4. 在 `main` 确认版本和备份后推送新的版本标签，例如 `git tag -a v0.5.0 -m v0.5.0`、`git push origin v0.5.0`。普通分支推送不部署。[工作流](../.github/workflows/build-tag.yml)沿用 `v*.*.*`，带后缀的版本也可能发布到生产。测试请使用独立环境，避免用生产标签试跑。
5. 工作流从本次 Linux DEB 提取 `swordman`，用临时 PostgreSQL 和 Chromium 测试同版本服务器、模拟进程与 Web 包。桌面、Web 与联机验证成功后发布 GitHub Release，再由[独立部署工作流](../.github/workflows/cloudflare.yml)复用同批产物执行 Wrangler 预检、复核标签指向、串行部署并检查 `/healthz` 与 `/api/mode`。部署失败时 Release 可能已存在，检查 Actions 中的部署结果。首发再用测试玩家验证 WSS 和跨端接管。

回退时先停止新入场、备份当前库，核对旧程序与迁移兼容性，再从可兼容的修复提交发布新标签。回退 Worker 不会回滚数据库。禁止用空库替换线上记录。

### 费用与容量边界

纯静态资源按 [Workers 定价](https://developers.cloudflare.com/workers/platform/pricing/)不消耗动态请求额度。免费 Worker 每天 100,000 次动态请求，UTC 零点重置。[WebSocket](https://developers.cloudflare.com/network/websockets/)按升级请求计数。假设另有外部后端、每人每天 10 次动态请求且留 20% 余量，约为 8,000 日活的请求预算。**当前全套生产配置从首次使用 Containers 起就需要付费**，数据库另计，没有全栈免费运行期。

当前进程限制 128 个同时连接。即使全天满载且每人只玩两小时，理论上限也只有 1,536 人次。该值未经压测，不能据此承诺实际并发或 M18 的 2,000 人目标。

## 回归

`cargo test --locked -p server -p game-core -p protocol` 验证协议与连接限制。`cargo test --locked -p client --bin swordman -- authority::` 验证场景隔离、复活、两人合击、奖励去重与接管恢复。在临时数据库初始化管理员后安装 Playwright 和 Chromium，设置 `TEST_ADMIN`、`TEST_PASSWORD`、`TEST_ORIGIN`，执行 `python3 tools/check-online.py`。脚本会创建账号和角色、验证票据、刷新、接管、撤销、审计、双账号互见、移动、离场、伪造奖励和重连恢复，切勿指向生产。再用桌面与浏览器交叉接管，替换服务容器并核对位置和修订号。
