# SwordMan · 第一章 · 青墨镇

SwordMan 是一款使用 Bevy 0.20.1 和 Avian3D 0.8.0 的 2.5D 俯视角动作游戏。为剑客取名，携双手重剑「破晓」从青墨镇南门进镇。可以沿青溪探索市集、码头与墨坊，也可以去西北角的青岚庭练剑。

![听雨客栈前的出生点](docs/world/screens/inn.jpg)

[游戏设计文档](docs/game-design.md) · [城镇全景](docs/world/screens/map.jpg) · [九处地标与实机截图](docs/world/qingmo.md) · [环境模型资源库](docs/environment/README.md) · [开发手册](docs/README.md)

## 启动

在 SwordMan 仓库根目录执行以下命令。

```sh
cargo run --release --locked
```

编译完成后也可以直接运行 `./target/release/swordman`。开发时可附加 `--practice` 直达无怪演武场，或用 `--battle` 直接挑战四名守卫。

当前工程只有一个游戏入口 [src/main.rs](src/main.rs)。[隼的 GLB](assets/kestrel.glb) 在编译时嵌入程序，包含角色、双手重剑和 13 段动画。下文按键与招式数据描述当前原型，后续玩法、目标参数与验收案例见[游戏设计文档](docs/game-design.md)。

首次启动在登录页输入 1～8 个汉字、英文字母或数字。回车确认，或用「随机取名」生成可编辑建议。已有角色可继续或改名。按 C 查看属性与修炼进度。角色文件 `character-1.json` 与下文的设置文件同目录，改名会保留进度。损坏、高版本或冲突的角色文件会阻止覆盖。开发用的直达演武、录制、性能和预览入口不写正式角色文件。用 `--login-preview` 在 target 下创建隔离角色、检查登录和入场。

登录期间后台预热。提前确认入场时显示章节插画。程序会等到角色骨骼和模型就绪，再在插画下绘制实际场景，确认可见网格和渲染管线连续多帧稳定后开放操作。加载期间游戏时间暂停。若加载时间过长，界面会提示按 Esc 退出。

## 暂停和设置

按 **Esc** 暂停并打开设置。若全镇地图已打开，先按一次收起地图。可用鼠标点击，或按 Tab 切页、方向键移动焦点、回车确认。点 **应用设置** 保存并立即生效。按 Esc 或选「继续游戏」会放弃本次尚未应用的修改。退出游戏需要再次确认。

- **键位设置**　点击方向、跳跃、连斩、重劈或突进的按键框，再按新键。重复绑定自动交换，Esc 取消录入。E、F、M、R、Tab、Esc 和系统 Super 键保留。游戏提示随键位更新。下文操作示例均使用默认键位。
- **画面设置**　帧率上限可选 60、90、120，默认 90。默认开启垂直同步和 FPS 显示。右上角约每 0.33 秒更新平均帧率和帧耗时。显示器和渲染负载会影响实际帧率，物理和战斗维持 60 Hz。
- **画质**　默认高画质。可单独设置抗锯齿和动态阴影，形成自定义组合。「重置本页」只重置当前页，仍需应用才会保存。

| 预设 | 抗锯齿 | 动态阴影 |
| --- | --- | --- |
| 高 | MSAA 4× | 2048，柔化过滤 |
| 中 | FXAA | 1024 |
| 低 | 关闭 | 关闭 |

阴影另有低档 512。macOS 配置保存在 `~/Library/Application Support/SwordMan/settings-v1.json`，Windows 使用 `%APPDATA%\SwordMan`，Linux 使用 `$XDG_CONFIG_HOME/SwordMan` 或 `~/.config/SwordMan`。缺失或无效的配置会回退到默认值。写入失败时保留当前设置并在菜单提示。

**性能复测**　使用 `cargo run --release --locked -- --profile` 自动跑五个场景，结束后执行 `python3 tools/perf-report.py`。加 `--continuous` 可暂时取消更新频率限制。详见 [Metal 实测和启动预热](docs/metal-performance.md)。

## 初次入镇

从客栈前按 W 沿主街北上，到砚心坪后从石砚左侧绕过。沿北街往西走，见到青色旗帜后，走到门楼前的金圈即可选择演武模式。按 M 随时确认方向，图上方为北。

| 按键 | 功能 |
| --- | --- |
| M | 开关全镇三维地图。地图打开时暂停角色移动，Esc 也可收起 |
| E | 查看当前区域的见闻，再按一次或走动即可收起。在青岚庭门口改为挑战四名守卫 |
| F | 在青岚庭门口进入自由练习 |
| Tab | 从青岚庭回到镇内庭门外，挑战中、清场或败北时都可使用 |
| R | 镇内回到客栈前，演武场内重置当前模式 |

存活时进出青岚庭或在镇内回客栈，会保留当前气血与剩余冷却。演武场内按 R 仍可满血重开，败北后也可按 Tab 恢复并回镇。

镇内可以移动、二段跳和练习剑招。居民仅作场景展示，攻击不会伤到居民。城门外的野外地图、建筑室内、商店和任务流程尚未开放。

## 青岚庭 · 第一次连招

| 地面挑飞后追击两名守卫 | 震地波同时击中身前和身后的目标 |
| --- | --- |
| ![空斩](docs/air-chain.png) | ![震地](docs/slam.png) |

按 R 重开，默认面朝右侧。等右边两名守卫走近约半秒，**按住 J**。第三刀打中后角色跟着目标升空。继续按住，看到「空斩 3/3」**且第三刀打出伤害数字**后按 K。太早按 K 会直接转为震地。落地后往右下方按 S + D + L 可以追斩被抛开的精英。

想自己掌握节奏，可以按 **J → J → J → J → J → J → K**。面向以最后一次方向输入为准。攻击中途可以立即转向，包括命中停顿期间。青色或金色扇面标明当前剑招范围，红橙色扇面是守卫的攻击预警。

| 按键 | 动作 |
| --- | --- |
| W / A / S / D | 向屏幕上、左、下、右移动，两个方向键组合可斜跑 |
| 空格 | 起跳，松开后在空中再按一次可二段跳。长按只触发一次 |
| J | 点按或按住。地面第三刀命中才会挑飞，空中最多三刀 |
| K | 地面重劈，前两次地面 J 命中后也可接。空中优先发动震地下劈 |
| L | 朝当前方向突进下劈，冷却 2 秒。可在其他招式伤害窗口结束后接入 |
| R | 随时满血重开，重置守卫、镜头、连击和冷却 |
| Esc | 收起地图、打开设置或返回游戏 |

## 攻击与防守

| 招式 | 基础伤害 | 水平判定 |
| --- | --- | --- |
| 地面三刀 | 10 / 14 / 16 | 120°，2.22 / 2.23 / 2.22 米 |
| 空中三刀 | 10 / 12 / 16 | 120°，2.22 / 2.24 / 2.35 米 |
| 地面重劈 | 26 | 140°，2.37 米 |
| 突进下劈 | 18 | 86°，2.42 米，另有 1.2 米突进 |
| 震地下劈 | 36 | 落地时全周半径 3.6 米，距离计入高度差 |

- 单刀可击中多名敌人，同一刀的所有有效帧对每个目标只结算一次。命中按怪物实例记录，已移除 32 个目标的限制。以敌人脚下位置判断水平扇形，再检查身体与剑招的高度范围。连击数按有效命中的目标数累计。飘字显示实际扣除的生命。
- 空斩命中时有 2 帧打击停顿，双方随后短暂滞空 16 帧。挥空不会延长滞空。可用二段跳脱离，落地后重新获得三次空斩。震地发动后会完成下劈，落地前不能用突进或二段跳取消。
- 守卫会追击并跳上高台。蓄力开始后攻击方向锁定，可以侧移出扇面、跳过刀锋或用剑打断。普通守卫攻击造成 10 点伤害，精英造成 15 点。精英能扛住前两刀和突进的打断，重劈和挑飞仍然有效。
- 角色有 100 点生命，受击后保护 48 个逻辑帧。失去窗口焦点时暂停战斗。清场或败北后按 R 重试。

## 无怪练习

练习场保留出招、跳跃和地形碰撞。

![无怪演武场地形](docs/world/screens/practice.jpg)

- **左侧单纹台**高 1 米。先向左跑到台前，按住 W，接近台沿时按一次空格即可跳上去。
- **右侧双纹台**高 2.15 米。按 R 归位，向右跑到台前，按住 W 起跳，接近最高点时再按一次空格。右上角的两格青条表示可用跳跃次数。
- **空中转向**可以从高台向左下方跑出，尝试松开方向键滑行，再按其他方向修正。青环标记角色正下方的地面或台面，金环标记第二次起跳的位置。

## 实现与验证

- [本地输入](src/input.rs) 把按键和演示脚本转换成带角色 ID 与序号的操作命令。角色的三槽由[门派和武器](src/character.rs)解析。[场景](src/scene.rs)分别管理守卫。当前只开放离线单人剑客，双角色模拟用于验证命令、战斗与切图互不干扰。
- [移动](src/movement.rs) 使用 60 Hz 固定步长和 Avian3D 胶囊体扫掠。XZ 为地面，Y 为高度。直跑和斜跑的地面最高速均为 5.4 米每秒，离台宽限 5 帧，跳跃输入缓冲 7 帧。
- [角色与镜头](src/view.rs) 沿用「隼」与「破晓」的基础外观和原有 13 段动画。跑步按实际移动距离采样，朝镜头纵向移动时略侧身持剑。镇内从水平向下俯视 47°，大地图为 64°，演武场为 39°。镜头随台面高度变化，空中只跟随跳跃高度的 20%。
- [青墨镇](src/town/mod.rs) 使用固定布局的三维网格。地形、河道和通行碰撞见 [landscape.rs](src/town/landscape.rs)，民居与普通门楼见 [buildings.rs](src/town/buildings.rs)，独立地标及锻造道具见 [models.rs](src/town/models.rs)，布景与居民见 [streets.rs](src/town/streets.rs)，特色道具见 [props.rs](src/town/props.rs)。[全镇地图](src/town/atlas.rs) 使用同一场景的正交远景。
- [青岚庭](src/court.rs) 使用分面顶点色网格建立石台、门楼、红枫与围栏。美术基准见[项目美术规范](docs/art-style-guide.md)。
- [战斗](src/combat.rs) 定义各招式的伤害、动作帧、衔接窗口和命中停顿。[怪物](src/enemy.rs) 使用同一套地形碰撞。[守卫模型](src/demon.rs) 分部位驱动腿、躯干和持刀手臂。[战斗特效](src/feedback.rs) 沿双手握点的实际动画轨迹绘制剑光。
- [测试](src/tests.rs) 覆盖移动与跳跃、八方向群攻、93 个目标的命中去重、追击登台、跳跃躲刀、连段衔接和重开。另有[输入时序](src/tests/input.rs)和[双角色与切图](src/tests/instances.rs)回归。[演示](src/demo.rs) 将模拟按键送入实际输入系统，使用每秒 30 帧的固定采样。战斗路线检查九种剑招均有命中且成功清场。

在仓库根目录运行测试、截取正常窗口或重新录制演示帧。

```sh
cargo test --release --locked
cargo run --release --locked -- --preview
cargo run --release --locked -- --town-preview
cargo run --release --locked -- --battle --preview
cargo run --release --locked -- --demo
cargo run --release --locked -- --battle-demo
```

用 `--loading-preview` 截取启动插画和进入场景后的画面，分别写入 `target/loading.png` 和 `target/after-loading.png`。用 `--settings-preview --battle` 验证战斗暂停、改键和各档画质，截图和独立配置放在 `target/settings-preview/`。两种模式均自动退出。

单张预览写入 `target/preview.png`。城镇巡览 `--town-preview` 自动截取九处地标、桥梁、遮挡和演武往返，写入 `target/qingmo/`。移动演示写入 `target/demo/`，共 270 帧。战斗演示写入 `target/battle-demo/`，共 210 帧。各采集模式完成后自动退出，日常游玩不生成截图。

## 管理构建空间

开发配置关闭调试符号，保留增量编译。项目使用 [tools/target-budget](tools/target-budget) 统计磁盘占用并调用 Cargo 清理。所有操作限定到本项目 target。

| 命令 | 行为 |
| --- | --- |
| `tools/target-budget` | 显示占用，超过 5120 MiB 时预览清理范围。可用 TARGET_MIB 修改阈值 |
| `tools/target-budget --apply` | 仅超限时清理工作区自身构建产物，保留第三方依赖。之后用 cargo run 重建 |
| `tools/target-budget --full` | 仅超限时删除整个本地 target，包括依赖和预览截图，需要全量重编 |
| `cargo space` | 无条件预览整个 target 清理范围 |
| `cargo trim` | 无条件清理工作区自身产物，保留依赖 |

这是手动触发的软预算。未添加后台任务，也不会在正常构建时自动删除文件。Cargo 的清理预览可能重复统计硬链接，以 du 实测为准。

## Sculta

[环境模型资源库](docs/environment/README.md) 包含听雨客栈、望水楼、鸣铁铺和 8 个可复用部件。使用 `python3 tools/bake-environment.py --preview` 重建模型和预览，使用 `python3 tools/bake-environment.py --check` 验证导出文件。运行游戏只需要已导出的模型。

角色的造型与动作应遵循 [SwordMan 美术规范](docs/art-style-guide.md)。Sculta 接入配置见 [项目技能](.agents/skills/sculta/SKILL.md)。

编辑 [角色源文件](art/kestrel.sculta) 或 [重剑源文件](art/daybreak.sculta) 后，执行以下命令。工具调用 Sculta 严格检查并生成几何，随后组装关节、求解双臂并写入十三段动画。可用环境变量 SCULTA 指定 CLI 路径。

```sh
python3 tools/bake-kestrel.py
python3 tools/check-grip.py
cargo run --release --locked
```

如需单独导出重剑，可运行以下命令。

```sh
~/.local/share/sculta-0.4.6/node_modules/.bin/sculta eval --strict --scene --out assets/daybreak.glb < art/daybreak.sculta
```
