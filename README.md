# <img src="assets/icon.png" alt="" width="56" height="56" align="absmiddle"> SwordMan · 青墨镇、赤霞城、北溟关与天阙城

SwordMan 是一款使用 Bevy 0.20.1 和 Avian3D 0.8.0 的 2.5D 俯视角动作游戏。为剑客取名，携双手重剑「破晓」从听雨客栈出发。去西北的青岚庭试剑，或从南门进入茶马古道，沿着失踪商队的线索追查沉砚峡的钟声。

**第四章 · 迟到的回执**　Lv.150 可在任一驿站乘车到[天阙城](docs/m17-report.md)。在迎云驿西侧比对旧回执和账页，或直接从五个城门出发。按 M 打开区域图，Tab 查看[山河舆图](docs/m15-report.md)。四章共开放四城、十七张野外地图和二十八项委托。

**[下载 v0.4.0](https://github.com/Yangshifu1024/SwordMan/releases/tag/v0.4.0)** · [更新说明](docs/releases/v0.4.0.md) · [八方向三段跳演示](docs/world/screens/triple-jump.mp4)

![听雨客栈前的出生点](docs/world/screens/arrival.png)

[游戏设计文档](docs/game-design.md) · [城镇全景](docs/world/screens/map.jpg) · [九处地标与实机截图](docs/world/qingmo.md) · [环境模型资源库](docs/environment/README.md) · [开发手册](docs/README.md)

## 安装

在下表中按平台选择一个 v0.4.0 文件。其他版本见 [GitHub Releases](https://github.com/Yangshifu1024/SwordMan/releases) 的 **Assets**。

| 平台 | 下载 |
| --- | --- |
| Windows x64 | [SwordMan-windows-x86_64-setup.exe](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-windows-x86_64-setup.exe) |
| macOS Apple Silicon | [SwordMan-macos-arm64.dmg](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-macos-arm64.dmg) |
| Linux x86_64 · Ubuntu 24.04（DEB） | [SwordMan-linux-amd64.deb](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-linux-amd64.deb) |
| Linux x86_64 · Fedora（RPM） | [SwordMan-linux-x86_64.rpm](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-linux-x86_64.rpm) |
| [Web 版](#web-版) · 支持 WebGL 2 的桌面浏览器 | [SwordMan-web.zip](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-web.zip) |

- **Windows**　安装向导为当前用户创建开始菜单快捷方式，可从系统的“已安装的应用”中卸载。安装包尚未配置发行签名，系统可能提示无法验证发布者。
- **macOS**　双击 DMG，将 `SwordMan.app` 拖到同一窗口中的“应用程序”文件夹。复制完成后推出磁盘映像，从“应用程序”启动游戏。升级时先退出旧版，再替换原应用。发布前会对应用和 DMG 进行 Developer ID 签名，并在 DMG 通过 Apple 公证后附上公证票据。
- **Linux**　在下载目录用系统包管理器安装。Ubuntu 用户运行 `sudo apt install ./SwordMan-linux-amd64.deb`，Fedora 用户运行 `sudo dnf install ./SwordMan-linux-x86_64.rpm`。安装后可从应用菜单启动。

**升级前先备份。** 桌面版退出游戏后，将[设置目录](#暂停和设置)下的 `character-1.json` 与 `settings-v1.json` 复制到其他目录。v0.4.0 可继续使用 v0.3.0 的角色。新地区的路标和首领领地仍需亲自发现。旧版无法识别天阙城的新地点和委托，回退时请恢复升级前的备份。

## Web 版

将 `SwordMan-web.zip` 解压到静态站点目录，使用支持 WebGL 2 的桌面浏览器访问。也可在解压目录运行 `python3 -m http.server 8000 --bind 127.0.0.1` 后打开 [本地游戏](http://127.0.0.1:8000/)。直接双击 HTML 文件会受浏览器的本地文件访问限制。

首次按键或点击后启动音频。Web 版的角色和设置保存在当前浏览器、当前站点的本地存储中，与桌面版分别保存。下次游玩请使用相同的浏览器、协议、主机名和端口。清除站点数据会删除进度。请避免在多个标签页同时操作同一角色。

## 从源码启动

在 SwordMan 仓库根目录执行以下命令。

```sh
cargo run --release --locked
```

编译完成后也可以直接运行 `./target/release/swordman`。开发时可附加 `--practice` 直达无怪演武场，或用 `--battle` 直接挑战四名守卫。

当前工程只有一个游戏入口 [src/main.rs](src/main.rs)。[隼的 GLB](assets/kestrel.glb) 在编译时嵌入程序，包含角色、双手重剑和 14 段动画。下文按键与招式数据描述当前离线版本，后续玩法、目标参数与验收案例见[游戏设计文档](docs/game-design.md)。

首次启动在登录页输入 1～8 个汉字、英文字母或数字。回车确认，或用「随机取名」生成可编辑建议。已有角色可继续或改名。按 C 查看实装模型、属性与修炼进度。按 P 查阅武功，也可从角色面板按 Enter 进入。角色文件 `character-1.json` 与下文的设置文件同目录，改名会保留进度。损坏、高版本或冲突的角色文件会阻止覆盖。开发用的直达演武、录制、性能和预览入口不写正式角色文件。用 `--login-preview` 在 target 下创建隔离角色、检查登录和入场。

登录期间后台预热。提前确认入场时显示章节插画。程序会等到角色骨骼和模型就绪，再在插画下绘制实际场景，确认可见网格和渲染管线连续多帧稳定后开放操作。加载期间游戏时间暂停。若加载时间过长，界面会提示按 Esc 退出。

### 地图巡览

在桌面版使用 `tour` 或 `--tour`，启动预热完成后直接操作默认剑客「隼」。以下两种方式任选其一。

```sh
cargo run --release --locked -- tour
./target/release/swordman --tour
```

每次巡览从青墨镇砚心坪传送点开始，角色 Lv.200、巅峰 0、满气血，装备与气功保留初始配置。四城十七野共 21 个传送点和 17 处首领领地全部点亮，沉砚峡北闸已解锁。四处演武场仍从对应城镇进入。

巡览时可从任意位置传送到其他已开放的地图，空中、出招中或被怪物追击时也能传送。默认按 **M** 打开区域地图，**Tab** 切到山河舆图，用方向键选点，按两次 **Enter** 确认。演武场内按 **M** 直接打开山河舆图。传送成功会中止当前招式、回城读条和挂机，保留气血和技能冷却。普通游戏仍需靠近已开通的驿站或路标并连续脱战五秒。

巡览跳过登录，使用内存中的临时角色，不读取或改写正式角色文件。沿用当前画质、声音和键位设置，在巡览中应用的改动仅本次有效。退出后不带巡览参数启动即可正常登录。

## 暂停和设置

**键盘退出**　登录页按 Esc，再按 Enter 确认。改名时第一次 Esc 取消改名。游戏内先收起当前面板或地图，再依次按 Esc、↑、Enter、Enter。确认时按 Esc 可取消。普通回车和小键盘回车都能确认退出。游戏窗口收到 Ctrl+Q、⌘Q 或 Alt+F4 时会直接显示退出确认，操作系统可能优先处理这些组合键。

按 **Esc** 暂停并打开设置。上下键选择左侧菜单，按 → 进入设置项，在首列按 ← 返回菜单。Tab 切页，回车确认，也可用鼠标点击。点 **应用设置** 保存并立即生效。按 Esc 或选「继续游戏」会放弃尚未应用的修改。

- **键位设置**　点击移动、战斗、交互或面板的按键框，再按新键。重复绑定自动交换，Esc 取消录入。Esc 和系统 Super 键保留。游戏提示随键位更新。下文操作示例均使用默认键位。
- **画面设置**　帧率上限可选 60、90、120，默认 90。默认开启垂直同步和 FPS 显示。左上角约每 0.33 秒更新平均帧率和帧耗时。显示器和渲染负载会影响实际帧率，物理和战斗维持 60 Hz。
- **画质**　桌面版默认高画质，Web 版默认低画质。可单独设置抗锯齿和动态阴影，形成自定义组合。「重置本页」只重置当前页，仍需应用才会保存。

| 预设 | 抗锯齿 | 动态阴影 |
| --- | --- | --- |
| 高 | MSAA 4× | 2048，柔化过滤 |
| 中 | FXAA | 1024 |
| 低 | 关闭 | 关闭 |

阴影另有低档 512。macOS 配置保存在 `~/Library/Application Support/SwordMan/settings-v1.json`，Windows 使用 `%APPDATA%\SwordMan`，Linux 使用 `$XDG_CONFIG_HOME/SwordMan` 或 `~/.config/SwordMan`。缺失或无效的配置会回退到默认值。写入失败时保留当前设置并在菜单提示。

**性能复测**　使用 `cargo run --release --locked -- --profile` 自动跑五个场景，结束后执行 `python3 tools/perf-report.py`。加 `--continuous` 可暂时取消更新频率限制。详见 [Metal 实测和启动预热](docs/metal-performance.md)。

## 初次入镇

青墨镇和四张野外地图使用同一探索视角。居民和敌人头顶显示名字与等级。NPC 等级仅作展示。建筑挡住角色时会[逐渐变为半透明](docs/world/screens/cover.png)，走出遮挡后恢复。

从客栈前按 W 沿主街北上，到砚心坪后从石砚左侧绕过。沿北街往西走，见到青色旗帜后，走到门楼前的金圈即可选择演武模式。按 M 随时确认方向，图上方为北。

| 按键 | 功能 |
| --- | --- |
| M | 开关当前区域三维地图。地图打开时暂停角色移动，Esc 也可收起 |
| E | 与身边的人交谈、交付委托或在城门切图。空地可读见闻。青岚庭门口可挑战守卫 |
| F | 在青岚庭门口进入自由练习。野外手动拾取 |
| Tab | 从青岚庭回到镇内庭门外，挑战中、清场或败北时都可使用 |
| R | 站定后施展 5 秒归燕诀，回到登记客栈。再按一次、移动、起跳、手动服药、出招或受伤会打断。演武禁用 |

存活时进出青岚庭或在镇内回客栈，会保留当前气血与剩余冷却。演武场内按 Esc 选「重新演武」可满血重开，败北后也可按 Tab 恢复并回镇。

镇内可以移动、练习三段跳和剑招，攻击不会伤到居民。出城前可按 M 查看路线。在南门按 E 进入茶马古道，沿车辙走到断辕坡，击败车旁灰脊狼。走近掉落物自动拾取，F 可拾取已过滤物品。回到地图北端按 E 沿路返回，或按 R 施展归燕诀。野外败北时 E 回客栈复活，当前无死亡扣费。

松烟岭与白芦渡分别从西、东门进入。北闸通向沉砚峡，需先查明松烟与红绳两条线索。沉砚妖王败后在场地中心 4 至 8 米处按 E 再战。野外离场后原实例保留并继续计时，重新启动从上次安全城内坐标出发。运行 `--field-preview` 可在隔离角色下查看四地遭遇和高等级战斗。

## 跟着商队的线索走

1. **古道狼患**　任务自动接取。击败十只灰脊狼，回客栈找顾三娘。靠近角色按 E，用鼠标或方向键选择服务，点击按钮或按 Enter 查看条件和确认，Esc 返回。任务奖励要能全部放入行囊才会结算。
2. **追查商队**　升至 5 级后在云脚茶田收集货签，深入落铃驿击败铁辕，找到马夫。救人后可随马夫回南门。松烟岭的马铃和白芦渡的红绳可按任意顺序调查。到墨坊和归帆埠分别交付后开放北闸。按 T 打开六项委托，直接按 Enter 可轮换追踪。点选委托或按上下键查看目标、交付人和奖励，再确认追踪或取消。
3. **补给与成长**　去百草集买药，左右切换单份、十份或最大数量。Q 可把药设为快捷药。去鸣铁铺查看下一级强化花费，持有金币与淬锋砂后确认强化。按 G 打开气功页，点选或用方向键选择气功，查看下一重的属性变化后再按 Enter 投一点。青岚庭教头可洗点。角色每五级换一次甲胄和剑身，强化每五级提升一档剑光，两条进度独立保存。

[城内十位常驻人物与服务](docs/world/qingmo-services.md) · [人物对话](docs/world/screens/dialogue.png) · [强化报价](docs/world/screens/forge.png) · [委托详情](docs/world/screens/quests.png) · [角色属性](docs/world/screens/seals.png) · [武功进阶](docs/world/screens/skills.png) · [气功修炼](docs/world/screens/training.png) · [续航与群战帧时间](docs/field-balance.md)

## 青岚庭 · 第一次连招

| 地面挑飞后追击两名守卫 | 震地波同时击中身前和身后的目标 |
| --- | --- |
| ![空斩](docs/air-chain.png) | ![震地](docs/slam.png) |

用场内菜单重开，默认面朝右侧。等右边两名守卫走近约半秒，**按住 J**。第三刀打中后角色跟着目标升空。继续按住，等**空中第三刀打出伤害数字**后按 K。太早按 K 会直接转为震地。落地后往右下方按 S + D + L 可以追斩被抛开的精英。

想自己掌握节奏，可以按 **J → J → J → J → J → J → K**。面向以最后一次方向输入为准。攻击中途可以立即转向，包括命中停顿期间。青色或金色扇面标明当前剑招范围，红橙色扇面是守卫的攻击预警。

| 按键 | 动作 |
| --- | --- |
| W / A / S / D | 向屏幕上、左、下、右移动，两个方向键组合可斜跑 |
| 空格 | 依次触发起跳、二段跳和空中前滚翻。长按只触发一段，落地恢复全部次数 |
| J | 点按或按住。地面第三刀命中才会挑飞，空中最多三刀 |
| K | 地面重劈，前两次地面 J 命中后也可接。空中优先发动震地下劈 |
| L | 朝当前方向突进下劈，冷却 0.5 秒。可在其他招式伤害窗口结束后接入 |
| H | 野外开启或停止挂机，点击左上角设置选择半径和每次回城限购数量。移动或出招立即接管 |
| B | 行囊。方向键选格、F 定位所选物品的拾取规则、Enter 切换规则、Tab 切换页面、Z 整理。物品详情可设快捷药及自动服药阈值 |
| Q | 使用当前快捷药，与自动服药共享 3 秒冷却 |
| C | 打开角色面板。在模型上按住鼠标左键左右拖动，查看当前装备、武器和强化剑光。回车切换武功与属性 |
| P | 打开或收起武功界面。用方向键或鼠标查阅三门七阶共 21 式，预览未解锁的招式。回车切回角色属性 |
| Esc | 收起地图、打开设置或返回游戏 |

行囊剩余 10 格时，快捷栏开始提示「将满」，没有空格时提示「已满」。按 **B** 查看占格最多的三种物品。点选物品后可查看它的总量和占格数，再点「拾取规则」调整自动拾取。过滤不会清除已有物品。

动作条最右侧依次是「拾取」和「归燕诀」，都支持鼠标点击。演武场入口处，「拾取」会切换为「练习」。动作条下方依次是经验条和快捷栏，城内与野外的八个快捷按钮顺序一致，键名随改键设置更新。

动作条和[武功界面](docs/world/screens/skills.png)共用招式图标。腾空后连斩和重劈会切换成[空中追斩和震地](docs/air-chain.png)。金边提示续招窗口，冷却时显示扇形遮罩与剩余秒数。旧设置已占用 P 时，游戏保留原绑定，为武功分配空闲键。

J、K、L 各自冷却 30 个逻辑帧，J 连段只在起手时计冷却。三招在普通等级 30、60、90、120、150、180 时一同进阶。下表为初阶。运行 `--journey-preview` 可复测行囊、服药、查看武功及归燕诀。

## 攻击与防守

| 招式 | 基础伤害 | 水平判定 |
| --- | --- | --- |
| 地面三刀 | 10 / 14 / 16 | 120°，2.22 / 2.23 / 2.22 米 |
| 空中三刀 | 10 / 12 / 16 | 120°，2.22 / 2.24 / 2.35 米 |
| 地面重劈 | 26 | 140°，2.37 米 |
| 突进下劈 | 18 | 86°，2.42 米，另有 1.2 米突进 |
| 震地下劈 | 36 | 落地时全周半径 3.6 米，距离计入高度差 |

- 单刀可击中多名敌人，同一刀的所有有效帧对每个目标只结算一次。命中按怪物实例记录，已移除 32 个目标的限制。以敌人脚下位置判断水平扇形，再检查身体与剑招的高度范围。连击数按有效命中的目标数累计。飘字显示实际扣除的生命。
- 空斩命中时有 2 帧打击停顿，双方随后短暂滞空 16 帧。挥空不会延长滞空。可用剩余的二段跳或前翻脱离，落地后重新获得三次空斩。震地发动后会完成下劈，落地前不能用突进、二段跳或前翻取消。
- 守卫会追击并跳上高台。蓄力开始后攻击方向锁定，可以侧移出扇面、跳过刀锋或用剑打断。普通守卫攻击造成 10 点伤害，精英造成 15 点。精英能扛住前两刀和突进的打断，重劈和挑飞仍然有效。
- 一级角色有 100 点生命，受击后保护 48 个逻辑帧。失去窗口焦点时暂停战斗。清场或败北后按 Esc 选择「重新演武」。

## 无怪练习

练习场保留出招、跳跃和地形碰撞。

![无怪演武场地形](docs/world/screens/practice.jpg)

- **左侧单纹台**高 1 米。先向左跑到台前，按住 W，接近台沿时按一次空格即可跳上去。
- **右侧双纹台**高 2.15 米。在暂停菜单重新演武归位，向右跑到台前，按住 W 起跳，接近最高点时再按一次空格。底部动作条显示剩余跳跃次数。
- **三段跳**可以在平地练习。二段跳后，动作条会显示「前翻 1/3」。再按一次跳跃键，角色会朝输入方向做一次[空中前滚翻](docs/world/screens/triple-jump.mp4)，没按方向键时沿当前朝向翻出。前翻本身用 0.4 秒前进 3 米。中途松开方向键，翻完后仍会像二段跳一样向前滑行、逐渐减速，可以反向修正落点。前翻不造成伤害，也没有无敌时间。
- **空中转向**可以从高台向左下方跑出，尝试松开方向键滑行，再按其他方向修正。青环标记角色正下方的地面或台面，金环标记最近一次二段跳或前翻的起点。

## 实现与验证

[交接与回归命令](docs/handoff.md)包括登录、场景预热、城内交易、居民、装备和野外测试。可在发布构建后单独运行 `./target/release/swordman --service-preview` 验证强化、修炼、购买和读档。用 `--field-profile` 复测 93 个存活点和密集震地，原始记录写入 `target/perf/field-frames.csv`。

- [本地输入](src/input.rs) 把按键和演示脚本转换成带角色 ID 与序号的操作命令。角色的三槽由[门派和武器](src/character.rs)解析。[场景](src/scene.rs)分别管理守卫。当前只开放离线单人剑客，双角色模拟用于验证命令、战斗与切图互不干扰。
- [移动](src/movement.rs) 使用 60 Hz 固定步长和 Avian3D 胶囊体扫掠。XZ 为地面，Y 为高度。直跑和斜跑的地面最高速均为 5.4 米每秒，离台宽限 5 帧，跳跃输入缓冲 7 帧。
- [角色与镜头](src/view.rs) 沿用「隼」与「破晓」的基础外观和原有 13 段动画，新增一段收腿抱剑的前滚翻。跑步按实际移动距离采样，朝镜头纵向移动时略侧身持剑。镇内从水平向下俯视 47°，大地图为 64°，演武场为 39°。镜头随台面高度变化，空中只跟随跳跃高度的 20%。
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
cargo run --release --locked -- --flip-demo
```

用 `--loading-preview` 截取启动插画和进入场景后的画面，分别写入 `target/loading.png` 和 `target/after-loading.png`。用 `--settings-preview --battle` 验证战斗暂停、改键和各档画质，截图和独立配置放在 `target/settings-preview/`。两种模式均自动退出。

运行 `--character-preview` 可复测角色面板内的模型旋转，四组装备的八向截图写入 `target/character/`。

单张预览写入 `target/preview.png`。城镇巡览 `--town-preview` 自动截取九处地标、桥梁、遮挡和演武往返，写入 `target/qingmo/`。移动演示写入 `target/demo/`，共 270 帧。战斗演示写入 `target/battle-demo/`，共 210 帧。八方向三段跳演示写入 `target/flip-demo/`，每个方向 60 帧，共 480 帧。各采集模式完成后自动退出，日常游玩不生成截图。

## 推送标签构建

推送 `v0.4.0` 这类版本标签会触发 [Build SwordMan](.github/workflows/build-tag.yml)，并行构建 Windows x86_64、Linux x86_64、macOS arm64（Apple Silicon）和 WebAssembly。普通分支推送和删除标签不会执行构建。首次发布需配置 [macOS 签名与公证](packaging/macos/README.md)。DMG 未通过验证时，工作流会停止发布。

四个桌面安装包（EXE、DMG、DEB、RPM）和一个 Web 站点压缩包全部就绪后，工作流会自动创建对应标签的 GitHub Release，生成发布说明，并将五个文件上传到 **Releases → Assets**。重跑时会替换同名附件，保留已有的标题和说明。如果对应版本仍是草稿，上传成功后会发布该草稿。

也可以在 **Actions → Build SwordMan** 的运行记录中从 **Artifacts** 下载各平台的构建产物。打包命令、安装版本号和图标源文件见[安装包维护说明](packaging/README.md)。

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

编辑 [角色源文件](art/kestrel.sculta) 或 [重剑源文件](art/daybreak.sculta) 后，执行以下命令。工具调用 Sculta 严格检查并生成几何，随后组装关节、求解双臂并写入十四段动画。可用环境变量 SCULTA 指定 CLI 路径。

```sh
python3 tools/bake-kestrel.py
python3 tools/check-grip.py
cargo run --release --locked
```

如需单独导出重剑，可运行以下命令。

```sh
~/.local/share/sculta-0.4.6/node_modules/.bin/sculta eval --strict --scene --out assets/daybreak.glb < art/daybreak.sculta
```

## 驿车、委托与自动挂机

Lv.50 后找青墨镇书吏许知白乘车，不要求完成委托。赤霞城西、东、北三门分别通往赤岩峡道、流沙古道和日轮遗址。找驿丞沈驿交信，跟随六项委托追查断水案。登记地点仍由客栈决定。

Lv.100 后可从青墨镇或赤霞城乘驿车前往北溟关。在归雁驿接取「空袋来信」，先查寒松林车辙或冰镜湖铜印都可以。调查和击杀从接取委托后开始计数。也可直接前往五张野外地图练级。

Lv.150 后可乘车前往天阙城。找驿正苏澄交付「迟到的回执」，云栈古道和悬星群岛的调查可任选先后。提前查验的线索和天衡执令使首胜会保留，数量目标从接取后累计。在万剑冢拓碑，去九霄禁庭核对名册，最后从北天门前往天外秘境。这里是可巡猎和补药的野外地图。到 Lv.200 后，多出的经验计入巅峰。

走到野外路标 3 米内可开通传送点。靠近起点、停止挂机并连续脱战 5 秒，按 **M**、**Tab** 切到山河舆图，选中已开通的目的地，按两次 **Enter** 即可免费传送。传送保留客栈绑定。

每处营地有八只怪物。走到野外首领领地中心 16 米内且视线畅通即可发现领地。首领半血时变招，已出现的预警仍有效。击败后可在地图查看剩余重生时间，换图继续计时，退出游戏后暂停。四个章末挑战都可单独重开。

挂机会绕开精英及其护卫、野外首领和章末首领。在野外选择练级点，按 B 设置快捷药、自动服药阈值与拾取过滤。点左上角设置选择巡猎半径和每趟购买上限，按 H 开始。自动服药关闭时不买药。开启后可以切到后台。按 H 停机，或移动、出招接管。关闭游戏、电脑挂起与败北均停止。详情见[双城与挂机验收](docs/chixia.md)。

两章流程、提交和验收结果见[双城版本交付报告](docs/m14-report.md)。[同屏实战容量专项](docs/capacity.md)附带性能对照及原始数据，区分失焦窗口、离屏渲染与前台实战。[前台容量报告](docs/foreground-capacity.md)记录早期基线和高密度压测，[Metal 呈现与前台容量复测](docs/metal-timing.md)记录上屏计时方法。[十二野区交付报告](docs/world/field-report.md)汇总 v0.3.0 布点、战斗、收益与前台性能。
