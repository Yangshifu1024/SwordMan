# 性能、渲染与压测基线

本文汇总《青墨行》现行有效的客户端帧耗、macOS Metal 呈现、同屏实战容量与服务端同区域百人压测基线及复测入口。各阶段历史明细与已清理的原始 `.zip` 采样包（原 `docs/benchmarks/`）保留在 Git 历史中。

专项复测见[联网挂机与怪物倒地平滑](online-motion.md)和[十二野区地形生成基准（v0.3.0）](field-performance.md)。

<a id="client"></a>
## 一、客户端帧耗、Metal 呈现与前台同屏容量

### 测试口径与门槛

- **硬件与画质**：Apple M4、macOS 27.3、单屏 144 Hz（标称刷新周期 6.944 ms），物理绘制分辨率 2304 × 1296（逻辑 1152 × 648）、4× MSAA、高阴影、FIFO 垂直同步、90 FPS 限帧上限（默认），模拟固定步 60 Hz。
- **验收门槛**：前台聚焦窗口下，应用帧间隔 P95 ≤ 16.667 ms、P99 ≤ 33.333 ms、固定步与墙钟累计偏差 ≤ 2 步，另核对显示器实际上屏 P95 ≤ 16.667 ms。
- **场景规则**：茶马古道落铃驿 47° 相机，1.56 米六角网格常规站点最多容纳 **246** 只怪（全数存活、完整入镜并双向交战）；超过 246 只的加密压力档（0.78 米间距）单列诊断，不与常规站点混算容量倍率。

### 关键优化与结论

1. **场景分块与启动预热**：青墨镇地表采用 [64 米分块](../../crates/simulation/src/court/geometry.rs)（保留阴影与碰撞，近景可见三角形大幅减少）；[启动加载流程](../../apps/client/src/loading/mod.rs)在山水插画下完成主相机实际绘制与管线预热（共 **32** 条管线、13～14 帧），使用本机缓存时约 **612～737 ms** 开放操作，消除首次群战切换材质时的编译尖峰。
2. **macOS Metal 渲染与事务呈现**：CPU 整理实例并使用单灯光分区（`apps/client/src/main.rs`、`apps/client/src/view.rs`）；主世界启用 MSAA 且含透明物体时合并单次多重采样解析（[world_pass.rs](../../apps/client/src/world_pass.rs)）；单屏 ≥ 120 Hz、聚焦且启用 Fifo 时使用 [Metal 事务呈现](../../apps/client/src/metal_present.rs)（自窗口图层可用时配置，刷新率变更或切换垂直同步时动态重检）。
3. **群战反馈与常驻 HUD**：名牌投影按纵向 32 区间筛选，名牌与伤害数字各合并为单一透传父节点；脚影、预警、血条与剑轨复用带 U32 索引的透明网格（246 个脚影顶点缓冲减少 55.56%）；34 组怪物 170 个共享部件按全属性逐字节去重。

### 最终前台与加密压力实测

| 调度与探针 | 请求怪物 | 最少存活 / 入镜交战 | 应用 P95 (ms) | 应用 P99 (ms) | 上屏 P95 (ms) | 上屏 P99 (ms) | 上屏超时率 | 上屏帧率 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 连续重绘（无探针） | 0 | 0 / 0 | 9.583 | 10.365 | — | — | — | — |
| 连续重绘（无探针） | 246 | 246 / 246 | 12.683 | 13.820 | — | — | — | — |
| 游戏上限 90 帧（有探针） | 0 | 0 / 0 | 12.633 | 13.068 | 13.889 | 13.889 | 0.00% | 90.00 |
| 游戏上限 90 帧（有探针） | 246 | 246 / 246 | 12.859 | 12.937 | 13.889 | 20.834 | 3.39% | 88.67 |
| 连续重绘（有探针） | 0 | 0 / 0 | 9.635 | 10.286 | 13.889 | 13.889 | 0.00% | 125.72 |
| 连续重绘（有探针） | 246 | 246 / 246 | 12.867 | 13.958 | 13.889 | 13.889 | 0.49% | 102.36 |
| 加密诊断（游戏调度） | 300 | 300 / 300 | 12.860 | — | 13.889 | — | 3.91% | — |
| 加密诊断（游戏调度） | 480 | 480 / 477 | 13.000 | — | 13.889 | — | 2.82% | — |
| 加密诊断（游戏调度） | 926 | 926 / 873 | 12.185 | — | 20.834 | — | 6.18% | 86.50 |

- 常规站点 0 与 246 只各三轮应用与上屏 P95 均 **3/3 通过**；较 M14 原始玩法版，空场与 246 只应用 P95 分别缩短 **60.19%** 与 **38.06%**，正常调度提交到上屏中位数由 32.47 ms 降至 **17.87 ms**。
- 246 只正常调度上屏 P99 仍为 20.834 ms，加密 926 只时上屏 P95 超标（2/3 未过）；原始玩法版空场未过线，无法计算百倍容量倍率。

### 客户端复测入口

```sh
cargo build --release --locked
# 青墨镇五场景与界面耗时（输出 target/perf/frames.csv / ui-frames.csv）
target/release/swordman --profile
target/release/swordman --ui-profile
python3 tools/perf-report.py

# 野外四段实机压测（spread / skirmish / crowd / plunge，输出 target/perf/field-frames.csv）
target/release/swordman --field-profile

# macOS Metal Trace / 图层统计与前台容量报告
python3 tools/metal-profile.py --instruments -- --startup
python3 tools/metal-profile.py -- --fps=90
python3 tools/capacity-report.py <采样输出目录>
```

采样探针与报告校验详见 [profile.rs](../../apps/client/src/profile.rs)、[field_profile.rs](../../apps/client/src/field_profile.rs) 与 [上屏采样工具](../../tools/metal/README.md)。历史 `.zip` 原始包（如 `mtl-final-front.zip`、`live-final.zip`）已从主分支移除，复算旧数据需先从 Git 历史检出。

---

<a id="server-scale"></a>
## 二、服务端与同区域百人联机压测基线

### 测试口径与关键实现

- **目标门槛**：单区 **100** 条真实认证 WebSocket 连接，服务端逻辑 **60.0 Hz**，本地输入确认 **P95 ≤ 100 ms、P99 ≤ 150 ms**，人均应用层下行 **≤ 25,000 B/s**（不含 WebSocket/TCP/TLS 封装）。
- **核心优化**：
  - [存档写入器](../../apps/server/src/checkpoints.rs)：对普通战斗与拾取将角色更新、金币差额与流水合并为单条原子 SQL（跨角色交易仍在显式事务中校验钱包与账本版本），混合场景连接获取 P99 从 11.961 ms 降至 **0.125 ms**。
  - [SM04 无损运动增量](../../crates/protocol/src/stream/motion.rs)（`EnterMotion`）：将坐标、速度、挥击进度、冷却等 17 个数值分列，以整数或 f32 原始位模式做可逆差值与变长编码；较 SM03，混合下行降 **23.3%**，首领战下行降 **42.0%**（共享块由 54,281 降至 30,213 B/s/人）。

### M18.6 I2-H～J 历史验收数据（PostgreSQL 时代基线）

> **说明**：下表采集于切换 MySQL 8.0 之前的 Linux 4 核配额环境（服务与 PostgreSQL 共用 CPU 0～3，压测端 CPU 4；受限于无 cgroup 下放，仅作参考基线，**不代表现行云 MySQL 8.0 生产拓扑及 8 GiB 整机上限**）。

| 阶段 / 场景 | 时长 | Hz | 确认 P95 / P99 (ms) | 人均下行 (B/s) | 完整块回退 | 服务 RSS (MiB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| I2-J 混合短测（SM04） | 30 s | 60.0 | 99.4 / 127.3 | 23,038 | 1,655 | 107.11 |
| I2-J 首领短测（SM04） | 40 s | 60.0 | 68.4 / 90.6 | 32,900 | 0 | 109.22 |
| I2-J 混合长测（SM04） | 120 s | 60.0 | 156.2 / 210.5 | 40,877 | 14,213 | 105.49 |
| I2-J 首领长测（SM04） | 300 s | 60.0 | 67.3 / 79.6 | 20,037* | 11 | 107.66 |

\* 首领长测前 90 秒持续战斗期下行约 **30.7～32.0 KB/s/人**；第 4 窗口后首领被击杀进入战后移动，下行回落至 ~13.2 KB/s/人，全程均值不能视作持续战斗达标。

### v0.7.0 MySQL 8.0 百人复测进展

完成远端 10 Hz 共享快照去重（零差分复用）与 48+ 人远端动画分量量化，并在独立 **MySQL 8.0.46** 隔离库完成 **6 场 × 300 秒** 百人同屏复测（全部保持 **60 Hz**，零数据库错误）：

- 城镇同步百伞：确认 P95/P99 **67.0 / 112.9 ms**，人均下行 **10,370 B/s**
- 野外 50 弓 50 伞：确认 P95/P99 **94.5 / 145.3 ms**，人均下行 **22,650 B/s**
- 首领 0 / 20 / 50 / 100 伞：确认 P95/P99 **60.8～71.0 / 96.3～112.5 ms**，人均下行 **11,313～23,749 B/s**（均已低于 25 KB/s）

完整 36 场矩阵与优化定位详见 [听雨百人复测与开放](../classes/umbrella/report.md#acceptance)。

### 已知瓶颈与后续优化

- 持续混合负载（80 追猎 / 10 托管 / 10 交易聊天）在 30 秒后尾延迟与完整块回退显著升高（120s 编码排队最高窗口 P99 达 22.65 ms），需按视野拆解回退与个人块占比。
- 百人同屏首领战持续下行仍高于 25 KB/s/人目标；共享运动残差压缩方案与短测数据见 [SM05 网络同步优化方案](../design/network-sm05.md#sm05-benchmark)。
- 弓手齐射与伞客百人混编压测结果分别见 [逐月验收报告](../classes/archer/report.md#百人同区) 与 [听雨实装与验收](../classes/umbrella/report.md#百人压测)。

### 服务端复测与原子性校验

```sh
cargo build --locked --release -p server
# 默认工作区与 MySQL 8.0 原子钱包流水测试（TEST_DATABASE_URL 指向隔离 MySQL 8.0 空库）
cargo test --locked -p server -p protocol -p game-core -p swordman-simulation
SWORDMAN_CHECKPOINT_TEST_URL="$TEST_DATABASE_URL" \
  cargo test --locked -p server --lib gold_audit_and_wallet_fences_are_atomic -- --ignored

# 并发规模与经济重启回归（test-scale.py 默认发起 SM04）
python3 tools/test-scale.py 18095 30 100 --scenario field --archers 50
python3 tools/test-economy.py
python3 tools/server-perf-report.py <host日志路径> --top 5
```

> 注：[tools/bench-limits.py](../../tools/bench-limits.py) 原用于旧 PostgreSQL 临时库限额压测，切至 MySQL 8.0 后需按新数据库实例单独准备隔离测试库。
