# 性能、渲染与同屏容量专题

本目录汇总客户端帧耗时、Metal 呈现时序与同屏实战容量测量结论。最新联网同步与百人首领短测见 [SM05 网络同步优化方案](../design/network-sm05.md) 与 [SM05 百人首领短测](../design/network-sm05-benchmark.md)。

| 文档 | 说明 |
| --- | --- |
| [联网挂机移动平滑](online-motion.md) | 角色与怪物同一时刻插值、缺包停步和自动追怪对照 |
| [第一轮帧时间分析](overview.md) | 青墨镇五场景帧时间分析与复测方法 |
| [同屏实战容量专项](capacity.md) | 246 怪容量规则与 M14 基准口径 |
| [前台战斗容量与帧时间](foreground-capacity.md) | 前台真实上屏时间、连续重绘与压测数据 |
| [Metal 呈现与启动预热](metal-performance.md) | Metal System Trace 分析与加载阶段优化 |
| [Metal 呈现与前台容量复测](metal-timing.md) | GPU 完工、呈现请求与上屏时序对齐复测 |

> **历史原始采样包说明**：原 `docs/benchmarks/` 下的 15 份 `.zip` 原始采样包（约 14 MB）已从主分支清理以保持仓库轻巧。各报告中的核心结论、统计表与复现方法均完整保留；如需解压旧原始包，可从 git 历史检出对应路径。
