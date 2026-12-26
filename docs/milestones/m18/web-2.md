# M18.2-A 与 M18.2-B · Web 客户端和独立服务器

> 本文记录早期计划与验收。当前采用原生客户端、自建服务及独立 GitHub Pages 官网。Web 游戏和 Cloudflare 发布已退役。请先阅读[最新交接](handoff.md)及[部署说明](../../online.md)。

本文记录 A/B 阶段，并保留本机无数据库调试步骤。正式联机请看[账号、跨端角色与部署](../../online.md)。

根路径提供「单机江湖」和「联网江湖」。`/?solo` 保留原版游戏和本地存档。联网角色需要 PostgreSQL。选角后加载与单机相同的游戏 WASM，改由服务器运行世界模拟，服务器无法读取本地档。

## 本机启动

在仓库根目录执行。Web 工具链安装见[打包说明](../../../packaging/README.md)（原 WebAssembly 章节已随 Web 版退役移除）。不构建网页也可以单独运行 `cargo run --locked -p server`，提供健康检查、模式查询与 WebSocket。

```sh
bash packaging/web/build.sh
SWORDMAN_WEB_ROOT=target/web cargo run --locked -p server
```

| 地址 | 用途 |
| --- | --- |
| [单机](http://127.0.0.1:8080/?solo) | 保留原有青墨镇入口。沿用旧存档时保持浏览器、协议、主机名、端口一致 |
| [联网角色](http://127.0.0.1:8080/online.html) | 按[角色服务指南](../../online.md)配置数据库后登录、建角、查看档案、进入原版地图与接管。未启用时显示服务提示 |
| [健康检查](http://127.0.0.1:8080/healthz) | 返回 `ok` |
| `ws://127.0.0.1:8080/ws` | v1 文本协议。浏览器只连接同源地址 |

默认监听回环地址。若原来在 8000 端口游玩，可在启动命令前加 `SWORDMAN_BIND=127.0.0.1:8000`。仅将构建好的站点目录设置为 `SWORDMAN_WEB_ROOT`。桌面版在根目录运行 `cargo run --locked --release`。

## 工作区

| 路径 | 职责 |
| --- | --- |
| [apps/client](../../../apps/client/) | `swordman` 保留 Bevy 游戏与原版存档。[角色会话模块](../../../crates/simulation/src/lib.rs)由桌面和 旧 Web 角色页共用 |
| [apps/server](../../../apps/server/) | Axum 与 Tokio 负责 HTTP 升级、连接限制、时钟和会话。独立构建无需 Bevy、图形或音频依赖 |
| [crates/game-core](../../../crates/game-core/) | 角色 ID、名号校验、命令、方向归一化、速度和步频 |
| [crates/protocol](../../../crates/protocol/) | 共用 JSON 消息、版本号、控制代次与输入校验。消息不含存档或账户凭据 |

## Web 加载和渲染

在普通静态 HTTP 服务、不额外开启压缩的条件下，比较拆分前与两个入口一起打包的构建。数值为字节，实际网络还包括请求头、图标、JS 和 HTML。

| 项目 | 原版 | 当前构建 |
| --- | ---: | ---: |
| 单机 WASM 解压后大小 | 93,317,297 | 92,197,716 |
| 单机 WASM 首次下载正文 | 93,317,297 | 25,593,188 |
| 站点 ZIP | 26,817,402 | 26,641,036 |
| 联机入口的 WASM | 无 | 166,306 |

- 仅对客户端启用体积优化，去掉 Web 用不到的原生录制和采样路径。先并发加载 JS 和游戏包，下载时显示进度，流式解压并交给浏览器编译。
- 在 HTTPS 或回环地址首次联网启动并完成缓存后，Service Worker 支持断网刷新。在线导航优先取新页面，资源按内容指纹复用。新游戏启动、资源写完并核对版本后才替换离线入口。缓存按站点目录隔离，未缓存角色页、接口或玩家档案。
- 小地图在场景和中心点不变时复用底图，每次刷新省去 25,920 次地表取样与道路绘制。敌人、任务、传送点和朝向继续更新。Web 主视图沿用单光照簇配置，减少光照分区处理。无硬件 GPU 帧率结论。

## 双向通信

每条上行 UTF-8 JSON 消息最多 4 KiB。客户端在连接后 5 秒内发送带版本号和一次性票据的 Join。服务器校验票据所属的登录会话、账号和控制代次，回复 Welcome。角色标识用十进制字符串传递。查看档案时不进入地图。发送 Enter 后通过 Intent 和 Operation 提交操作，客户端按代次与模拟步接收 Frame，单帧上限 2 MiB。

客户端每 3 秒发送 Ping，Pong 回传 nonce。服务器每秒续租一次，角色被接管或账号停用时旧连接失效。连接上限 128，每连接每秒最多 90 帧，空闲 15 秒或写阻塞超过 2 秒会断开。公开网络使用 WSS，代理需透传原始 Host 和 WebSocket 升级头。

## 回归

```sh
cargo fmt --all --check
cargo test --locked -p game-core -p protocol -p server
cargo test --locked --release -p client -- --test-threads=3
cargo clippy --locked -p server -p protocol -p game-core --all-targets -- -D warnings
cargo clippy --locked -p client --all-targets -- -D warnings
cargo clippy --locked -p client --target wasm32-unknown-unknown --all-targets --all-features -- -D warnings
```

启动上述站点后，在另一个终端使用 Python Playwright 和 Chromium 运行浏览器回归（历史 Web 端文件，已退役移除）。使用系统 Chromium 时可通过 `CHROMIUM` 指定可执行文件。

```sh
python3 -m pip install playwright
python3 -m playwright install chromium
python3 tools/check-web.py http://127.0.0.1:8080/
```

[M18.2-C/D](../../online.md) 已接入账号、角色、同图同步、服务器战斗与角色成长。完整目标见[双模式协议](boundary.md)与[联网计划](mmorpg.md)。

## A 阶段 Web 加载实测

Linux 上使用 Chromium、SwiftShader 和 1152 × 648 画布。以下是一次本机回环运行，从导航到 WASM 初始化完成的时间，未包含后续 Bevy 场景预热。网络列只统计游戏主体请求，包含 Chromium 记录的响应头开销。

| 场景 | 网络传输 | 启动耗时 |
| --- | ---: | ---: |
| 首次启动 | 25,593,488 字节 | 3,795 毫秒 |
| 在线刷新 | 0 字节 | 3,096 毫秒 |
| 断网刷新 | 0 字节 | 1,079 毫秒 |

- 离线回归使用 Lv.200 旧档，断网刷新后核对名字、等级、强化和待领奖励。
- Linux 桌面版使用 Xvfb 和软件渲染。调试版交易预览超出 90 秒。发布版以较小窗口重跑，单进程超时放宽到 240 秒，原交易断言和两次键盘退出重启后的存档比对均通过。
- 未进行公网部署、多人容量测试、Windows 或 macOS 实机验证。
