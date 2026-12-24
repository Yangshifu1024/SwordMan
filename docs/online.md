# M18.2-C · 联网江湖与封测部署

桌面版和 Web 共用账号、角色库与演武场协议。当前可验证从发号到登录、建角、移动、退出、换端和恢复的完整流程。每个角色仍在独立演武场，**还没有同图可见、战斗或四章进度**。下一步先接入同图多人同步，再接入服务端战斗。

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
- [网页入口](http://127.0.0.1:8080/)选择「联网江湖」或直接进入[角色页](http://127.0.0.1:8080/online.html)。选空位创建 Lv.1 角色，WASD 或方向键移动。刷新后可重新选择。异常断线时 Web 会尝试重连一次，遇到占用须本人确认。
- 桌面登录页按 **F8**，或用 `swordman --online` 直接启动。输入账号、回车、密码、回车。数字 1～3 选角或创建。接管时 Enter 确认，Esc 取消。场内 Esc 返回角色列表，列表 Esc 退出账号。网络异常时重新选角或登录。原生客户端只连接打包时绑定的服务器，不读取运行时环境变量、配置文件或地址参数。未注入地址的构建会提示联网服务不可用。开发者本机联调时使用 `SWORDMAN_ORIGIN=http://127.0.0.1:8080 cargo build --locked --release --bin swordman` 编译，再启动 `target/release/swordman --online`。
- 后台可筛选账号、查看角色与在线人数、查阅最近 100 条操作记录。停用会撤销全部会话、断开在线角色并保留档案，恢复后需重新登录。后台不支持改金币、改等级或导入本机存档。

Compose 的 PostgreSQL 17 不开放宿主机端口，数据保存在 `pgdata`。服务端默认从源码构建，也可将 Linux 同架构的可执行文件放到 `target/deploy/server`，用 `SERVER_TARGET=prebuilt docker compose up --build -d`。Web 目录只读挂载，重新打包后重建服务容器以绑定新目录。用 `docker compose down` 停止并保留卷。更换本地端口设置 `PORT`，测试用桌面包需重新编译。

已有 PostgreSQL 时可单独设置 `DATABASE_URL`，运行 `cargo run --locked -p server -- migrate` 和 `cargo run --locked -p server -- bootstrap-admin keeper`（密码从标准输入读取），再执行 `SWORDMAN_WEB_ROOT=target/web cargo run --locked -p server`。启动自动执行[版本化迁移](../apps/server/migrations/)。缺少数据库地址仅允许回环监听的[临时演武场](m18-2.md)。非回环监听、数据库连接或迁移失败时禁止回退到临时档。

## C1 账号与 C2 角色

| 环节 | 约束 |
| --- | --- |
| 账号 | 管理员发号，不提供公开注册。Argon2id 加盐保存密码。连续五次失败冷却一分钟。玩家与管理员使用独立的 HttpOnly、Secure、SameSite=Strict Cookie，有效期 12 小时。数据库只存令牌摘要。 |
| 接口 | `GET /api/mode` 确认服务模式。玩家使用 `/api/login`、`/api/logout`、`/api/me`、`/api/characters` 和 `/api/play`。管理接口在 `/api/admin/` 下。写请求带 `x-swordman: 1`，同源 JSON。账号、角色和后台响应禁止缓存。 |
| 角色 | 青墨镇一区，每账号三个栏位。名字为 1～8 个汉字、英文字母或数字，区内唯一。新建仅接受名号与栏位，初始等级、经验、金币、位置由服务端设置。 |
| 控制权 | 选角签发绑定当前会话的 30 秒一次性票据。WebSocket 首帧为 `Join`。角色在线时先确认所见的控制代次。数据库原子消费票据并推进代次，重复票据和旧代次无法接管，旧连接不能继续写入或释放新连接。 |
| 恢复 | 服务端每秒模拟 60 步，发送快照前先保存变更的位置和修订号。静止时每秒续租，异常中断后租期最长 5 秒。恢复以数据库已提交位置为准。跨地域数据库的写延迟会影响移动，放量前要测延迟和写入吞吐。 |

## GitHub Actions 标签发布到 Cloudflare

生产拓扑由 [wrangler.jsonc](../wrangler.jsonc) 管理。同一域名下，Workers Static Assets 提供 Web，Worker 校验来源后转发 `/api/*`、`/admin`、`/ws` 和 `/healthz` 到一个 [Cloudflare Container](https://developers.cloudflare.com/containers/)。[Durable Object 调度](https://developers.cloudflare.com/containers/configuration/scheduling-policy/)使用固定的一区名称来定位唯一实例。Worker 版本变化后首次访问会替换旧容器，在线玩家需重连。空闲 30 分钟后可休眠。[容器磁盘是临时的](https://developers.cloudflare.com/containers/faq/)，所有持久数据放在外部托管 PostgreSQL。Compose 用于本地或自托管。

首次发布前完成以下配置。

1. 开通 Workers Paid、Containers 与 workers.dev 子域名。准备可由容器访问的 PostgreSQL 直连地址，启用备份，使用受信任的证书和 `sslmode=verify-full`。为游戏分配独立数据库和有权执行迁移的用户。生产首次管理员由可信环境使用同版本的 `server bootstrap-admin keeper` 初始化，密码不进入 CI。
2. 在 GitHub 仓库 Actions **Variables** 中分别设置 `SWORDMAN_SERVER_HOST`（例如 `swordman.example.workers.dev`，只填主机名）和 `SWORDMAN_SERVER_PORT`（Cloudflare 默认填 `443`）。标签工作流统一校验并生成 HTTPS 地址，Windows、macOS、Linux 编译和部署探测复用同一值。修改需重新构建并发布客户端。如使用自定义域名，先绑定到该 Worker。建议对 `/admin` 和 `/api/admin/*` 同时启用 Cloudflare Access，并限制登录频率。
3. 建立 GitHub **production** 环境，限制可部署标签并保护版本标签。设置环境 Secrets `CLOUDFLARE_ACCOUNT_ID`、`CLOUDFLARE_API_TOKEN` 和 `DATABASE_URL`。令牌限目标账号，授权 Worker 部署、Containers 和容器镜像推送。保留[原有桌面签名配置](../packaging/README.md)。数据库 URI 仅在发布步骤写入临时密钥文件并传给 Worker，容器运行时注入，不写进 Web 或镜像。
4. 在 `main` 确认版本和备份后推送新的版本标签，例如 `git tag -a v0.5.0 -m v0.5.0`、`git push origin v0.5.0`。普通分支推送不部署。[工作流](../.github/workflows/build-tag.yml)沿用 `v*.*.*`，带后缀的版本也可能发布到生产。测试请使用独立环境，避免用生产标签试跑。
5. 工作流用临时 PostgreSQL 和 Chromium 测试本次 Linux 服务器与 Web 包。桌面、Web 与联机验证成功后发布 GitHub Release，再复用同批产物执行 Wrangler 预检、复核标签指向、串行部署并检查 `/healthz` 与 `/api/mode`。部署失败时 Release 可能已存在，检查 Actions 中的部署结果。首发再用测试玩家验证 WSS 和跨端接管。

回退时先停止新入场、备份当前库，核对旧程序与迁移兼容性，再从可兼容的修复提交发布新标签。回退 Worker 不会回滚数据库。禁止用空库替换线上记录。

### 费用与容量边界

纯静态资源按 [Workers 定价](https://developers.cloudflare.com/workers/platform/pricing/)不消耗动态请求额度。免费 Worker 每天 100,000 次动态请求，UTC 零点重置。[WebSocket](https://developers.cloudflare.com/network/websockets/)按升级请求计数。假设另有外部后端、每人每天 10 次动态请求且留 20% 余量，约为 8,000 日活的请求预算。**当前全套生产配置从首次使用 Containers 起就需要付费**，数据库另计，没有全栈免费运行期。

当前进程限制 128 个同时连接。即使全天满载且每人只玩两小时，理论上限也只有 1,536 人次。该值未经压测，不能据此承诺实际并发或 M18 的 2,000 人目标。

## 回归

`cargo test --locked -p server -p game-core -p protocol` 验证协议与演武场。在临时数据库初始化管理员后安装 Playwright 和 Chromium，设置 `TEST_ADMIN`、`TEST_PASSWORD`、`TEST_ORIGIN`，执行 `python3 tools/check-online.py`。脚本会创建账号和角色、验证票据、刷新、接管、撤销和审计，切勿指向生产。再用桌面与浏览器交叉接管，替换服务容器并核对位置和修订号。
