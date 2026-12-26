# <img src="assets/icon.png" alt="" width="48" height="48" align="absmiddle"> 青墨行 · 听雨

**《青墨行》**（英文名 **SwordMan**，当前版本 **v0.7.0《听雨》**）是一款支持离线单机与联网多人的武侠动作游戏。背上重剑「破晓」、挽起长弓「逐月」或撑开墨伞「听雨」，从青墨镇的听雨客栈出发，沿失踪商队的线索一路追到天阙城。四座城镇、十七张野外地图和二十八项委托可供探索，普通等级上限为 Lv.200，满级后可继续修炼巅峰并开启问鼎挑战。

**[下载 v0.7.0](https://github.com/Yangshifu1024/SwordMan/releases/tag/v0.7.0)** · [安装](#安装) · [第一次游玩](#初次入镇) · [默认按键](#默认按键) · [游玩指南](docs/playing.md) · [更新说明](docs/releases/v0.7.0.md)

[官方网站](https://swordman.io/) · 默认进入离线单机模式，登录页右上角可切换「联网江湖」，支持账号登录、六个角色栏位、组队秘境、公会与城内交易，详见[联网指南](docs/online.md)。

联网时，鼠标悬停在左上角可查看延迟和网络抖动。按 Enter 聊天，右键玩家名牌邀请组队，点击右下角图标打开好友、公会、首领、交易和托管面板。

> **伞客正式开放。** 在单机或联网的「江湖名册」点选空栏，取名后选择「伞客」。先用 **K** 掷伞聚敌，再用 **J** 施展指诀、**L** 滑步调整归伞路线。[听雨上手](docs/playing.md#听雨试玩) · [角色管理](docs/playing.md#初次入镇)
>
> [逐月上手](docs/playing.md#逐月试玩) · [41 档外观与 21 档弓光](docs/classes/archer/gallery.mp4) · [满级演武](docs/classes/archer/peak.mp4) · [新版界面与聊天](docs/design/ui-upgrade.md)

![逐月弓手满弦蓄力与新版战斗界面](docs/ui/charge.png)

## 安装

**升级前请备份[单机角色与设置](#存档与备份)。** 已有剑客和弓手可继续使用。请先升级服务端，再更新客户端。自 v0.6.2 起使用 MySQL 8.0，详见[部署指南](docs/online.md#自建生产环境)。

| 平台 | 下载 |
| --- | --- |
| Windows x64 | [SwordMan-v0.7.0-windows-x86_64-setup.exe](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.7.0/SwordMan-v0.7.0-windows-x86_64-setup.exe) |
| macOS Apple Silicon | [SwordMan-v0.7.0-macos-arm64.dmg](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.7.0/SwordMan-v0.7.0-macos-arm64.dmg) |
| Linux x86_64 · Ubuntu 24.04（DEB） | [SwordMan-v0.7.0-linux-amd64.deb](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.7.0/SwordMan-v0.7.0-linux-amd64.deb) |
| Linux x86_64 · Fedora（RPM） | [SwordMan-v0.7.0-linux-x86_64.rpm](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.7.0/SwordMan-v0.7.0-linux-x86_64.rpm) |

- **Windows**　运行安装程序，按向导完成安装，从开始菜单启动。安装程序尚未签名，系统可能提示无法验证发布者。可在系统的“已安装的应用”中卸载。
- **macOS**　打开 DMG，将 `SwordMan.app` 拖到“应用程序”，推出磁盘映像后启动。升级时先退出旧版，再替换原应用。
- **Linux**　在下载目录运行 `sudo apt install ./SwordMan-v0.7.0-linux-amd64.deb` 或 `sudo dnf install ./SwordMan-v0.7.0-linux-x86_64.rpm`，安装后从应用菜单启动。

[其他版本与下载文件](https://github.com/Yangshifu1024/SwordMan/releases)

## 初次入镇

1. **选择职业并取名**　单机有两个栏位，联网有六个栏位。选定空栏和职业后，输入 1～8 个汉字、英文字母或数字，也可以随机取名后修改。按 Enter 确认。下次登录可继续游戏或改名，进度会保留。
2. **接第一份委托**　「古道狼患」会自动接取。按 **M** 看地图，走到南门，按 **E** 进入茶马古道，沿车辙找到断辕坡，击败十只灰脊狼。回听雨客栈找顾三娘交付。
3. **到青岚庭练习**　前往镇子西北，在门口按 **F** 自由练习，按 **E** 挑战守卫。剑客按住 **J** 挑飞对手，空中第三刀命中后按 **K** 震地。弓手走位时可自动锁定周身多个目标齐射，蓄满 **K** 爆发重击，再用 **L** 反身后撤拉开距离。按 **Tab** 回镇。

[听雨客栈出生点](docs/world/screens/arrival.png) · [青墨镇全景](docs/world/screens/map.jpg) · [委托与补给](docs/playing.md#跟着商队的线索走) · [连招和三段跳](docs/playing.md#青岚庭连招) · [三段跳演示](docs/world/screens/triple-jump.mp4)

## 默认按键

| 按键 | 操作 |
| --- | --- |
| W / A / S / D | 移动，组合两个方向可斜跑 |
| 空格 | 依次起跳、二段跳、空中前翻，每段单独按一次 |
| J / K / L（剑客） | 连斩、重劈、突进。空中按 K 震地 |
| J / K / L（伞客） | 近身三弄、掷伞、滑步。离手时 J 改为指诀，持伞时在空中按住 J 缓降。 |
| J / K / L（弓手） | 连珠箭、贯云箭、退燕射。周身 360° 自动索敌多目标齐射（5～11 人），按住 J 连射，按住 K 蓄力松开离弦，L 背离主目标后撤 |
| E / F | 交互、手动拾取。在演武场门口分别为挑战、练习 |
| Q / R | 使用快捷药、施展归燕诀回登记客栈。回城需站定 5 秒 |
| M / Tab | 开关区域图，地图内按 Tab 切换山河舆图。演武场内按 Tab 回镇 |
| B / H | 打开行囊、开启或停止野外挂机 |
| C / P / G / T / V | 角色、武功、气功、委托、问鼎（Lv.200 城内） |
| Esc | 收起面板或地图，打开设置。仅单机暂停，联网世界继续运行 |

在「Esc → 画面设置 → 战斗界面」选择标准、紧凑或专注布局。左键点击动作，按住贯云箭可蓄力。悬停查看冷却与射程，右键可改键。角色、武功、气功和任务共用页签。聊天按频道保留草稿，支持折叠、回看和未读提醒。

**野外 18 米内符合自动拾取规则且行囊放得下的掉落物会自动磁吸飞向角色；** 行囊剩余 10 格或更少时，快捷栏会提示「将满」或「已满」。按 **B** 查看占格最多的三种物品。选中物品按 **F** 定位拾取规则，再按 **Enter** 切换。过滤只影响自动拾取，已有物品会保留。野外按 **F** 仍可将 18 米内被过滤的物品拉回手动拾取。

## 四章路线

| 城镇 | 乘车等级 | 第一条线索 |
| --- | --- | --- |
| 青墨镇 | 出生地 | 听雨客栈的「古道狼患」 |
| 赤霞城 | Lv.50 | 找驿丞沈驿交信，追查断水案 |
| 北溟关 | Lv.100 | 在归雁驿接取「空袋来信」 |
| 天阙城 | Lv.150 | 在迎云驿西侧比对旧回执和账页 |

达到等级后可在驿站直接乘车前往下一城，无需交齐前一章的委托。驿车和传送都会保留归燕诀的客栈绑定。要变更回城地点，请去当地客栈登记。

[驿车、传送与挂机](docs/playing.md#驿车委托与自动挂机) · [山河舆图](docs/world/m17/web-world.png)

### 地图巡览

桌面版可用临时的 Lv.200 剑客游览四城十七野，全部传送点和首领领地已点亮。巡览不会改写正式角色或设置。退出后正常启动即可继续原档。[各平台启动方法](docs/playing.md#地图巡览)

## 暂停和设置

按 **Esc** 打开设置，可改键、切换窗口化或全屏、调节音量和画质。选择「应用设置」后生效并保存，直接返回会放弃未应用的改动。桌面版默认高画质。若画面卡顿，可先降低阴影或关闭抗锯齿。[设置与退出方法](docs/playing.md#暂停和设置)

### 存档与备份

桌面版退出后，将下列目录中已有的 `character-1.json`、`character-2.json` 和 `settings-v1.json` 一起复制到其他目录。重新启动时，角色从上次记录的城内安全位置出发。删除角色后同目录保留的 `character-*.revision` 只记录修订号，用于防止旧窗口覆盖新角色，不包含角色资料。

| 系统 | 存档目录 |
| --- | --- |
| Windows | `%APPDATA%\SwordMan` |
| macOS | `~/Library/Application Support/SwordMan` |
| Linux | `$XDG_CONFIG_HOME/SwordMan`，未设置时为 `~/.config/SwordMan` |


---

[完整游玩指南](docs/playing.md) · [源码构建与测试](docs/development.md) · [开发文档索引](docs/README.md)
