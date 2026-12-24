# <img src="assets/icon.png" alt="" width="48" height="48" align="absmiddle"> SwordMan

一款离线单人武侠动作游戏。背上重剑「破晓」，从青墨镇的听雨客栈出发，沿失踪商队的线索一路追到天阙城。四座城镇、十七张野外地图和二十八项委托可供探索，普通等级上限为 Lv.200，满级后继续修炼巅峰。

**[下载 v0.4.0](https://github.com/Yangshifu1024/SwordMan/releases/tag/v0.4.0)** · [安装](#安装) · [第一次游玩](#初次入镇) · [默认按键](#默认按键) · [游玩指南](docs/playing.md) · [更新说明](docs/releases/v0.4.0.md)

![天阙城迎云驿，剑客与驿正苏澄](docs/world/m17/sky-town.png)

## 安装

**从 v0.3.0 升级可沿用原角色。** 请先退出游戏，备份[角色与设置](#存档与备份)。回退旧版时使用升级前的副本，以免丢失天阙城的地点和委托记录。

| 平台 | 下载 |
| --- | --- |
| Windows x64 | [SwordMan-windows-x86_64-setup.exe](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-windows-x86_64-setup.exe) |
| macOS Apple Silicon | [SwordMan-macos-arm64.dmg](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-macos-arm64.dmg) |
| Linux x86_64 · Ubuntu 24.04（DEB） | [SwordMan-linux-amd64.deb](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-linux-amd64.deb) |
| Linux x86_64 · Fedora（RPM） | [SwordMan-linux-x86_64.rpm](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-linux-x86_64.rpm) |
| [Web 版](#web-版) · 支持 WebGL 2 的桌面浏览器 | [SwordMan-web.zip](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.4.0/SwordMan-web.zip) |

- **Windows**　运行安装程序，按向导完成安装，从开始菜单启动。安装程序尚未签名，系统可能提示无法验证发布者。可在系统的“已安装的应用”中卸载。
- **macOS**　打开 DMG，将 `SwordMan.app` 拖到“应用程序”，推出磁盘映像后启动。升级时先退出旧版，再替换原应用。
- **Linux**　在下载目录运行 `sudo apt install ./SwordMan-linux-amd64.deb` 或 `sudo dnf install ./SwordMan-linux-x86_64.rpm`，安装后从应用菜单启动。

[其他版本与下载文件](https://github.com/Yangshifu1024/SwordMan/releases)

### Web 版

解压 `SwordMan-web.zip`，在解压目录打开终端。如果已安装 Python 3，运行 `python3 -m http.server 8000 --bind 127.0.0.1`，然后在浏览器打开 [本地游戏](http://127.0.0.1:8000/)。游玩期间保持终端开启。直接双击 `index.html` 会受到浏览器的本地文件访问限制。

首次点击或按键后启动音频。继续旧档请使用同一浏览器配置和同一网址，详见[存档与备份](#存档与备份)。

## 初次入镇

1. **取名入场**　输入 1～8 个汉字、英文字母或数字，也可以随机取名后修改。按 Enter 确认。下次登录可继续游戏或改名，进度会保留。
2. **接第一份委托**　「古道狼患」会自动接取。按 **M** 看地图，走到南门，按 **E** 进入茶马古道，沿车辙找到断辕坡，击败十只灰脊狼。回听雨客栈找顾三娘交付。
3. **练一套连招**　想先练剑，可以前往镇子西北的青岚庭。在门口按 **F** 自由练习，按 **E** 挑战守卫。按住 **J** 将对手挑飞，空中第三刀命中后按 **K** 震地。按 **Tab** 回镇。

[听雨客栈出生点](docs/world/screens/arrival.png) · [青墨镇全景](docs/world/screens/map.jpg) · [委托与补给](docs/playing.md#跟着商队的线索走) · [连招和三段跳](docs/playing.md#青岚庭连招) · [三段跳演示](docs/world/screens/triple-jump.mp4)

## 默认按键

| 按键 | 操作 |
| --- | --- |
| W / A / S / D | 移动，组合两个方向可斜跑 |
| 空格 | 依次起跳、二段跳、空中前翻，每段单独按一次 |
| J / K / L | 连斩、重劈、突进。空中按 K 震地 |
| E / F | 交互、手动拾取。在演武场门口分别为挑战、练习 |
| Q / R | 使用快捷药、施展归燕诀回登记客栈。回城需站定 5 秒 |
| M / Tab | 开关区域图，地图内按 Tab 切换山河舆图。演武场内按 Tab 回镇 |
| B / H | 打开行囊、开启或停止野外挂机 |
| C / P / G / T | 角色、武功、气功、委托 |
| Esc | 收起面板或地图，暂停游戏并打开设置 |

动作条右侧的「拾取」和「归燕诀」都能点击。经验条下方是快捷栏，城内和野外的按钮顺序一致，键名随改键更新。

**行囊剩余 10 格或更少时**，快捷栏会提示「将满」或「已满」。按 **B** 查看占格最多的三种物品。选中物品按 **F** 定位拾取规则，再按 **Enter** 切换。过滤只影响自动拾取，已有物品会保留。野外按 **F** 仍可手动拾取。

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

按 **Esc** 打开设置，可改键、调节音量和画质。选择「应用设置」后生效并保存，直接返回会放弃未应用的改动。桌面版默认高画质，Web 版默认低画质。若画面卡顿，可先降低阴影或关闭抗锯齿。[设置与退出方法](docs/playing.md#暂停和设置)

### 存档与备份

桌面版退出后，将下列目录里的 `character-1.json` 和 `settings-v1.json` 一起复制到其他目录。重新启动时，角色从上次记录的城内安全位置出发。

| 系统 | 存档目录 |
| --- | --- |
| Windows | `%APPDATA%\SwordMan` |
| macOS | `~/Library/Application Support/SwordMan` |
| Linux | `$XDG_CONFIG_HOME/SwordMan`，未设置时为 `~/.config/SwordMan` |

Web 版独立保存在浏览器的站点数据里。请保持浏览器配置、协议、主机名和端口一致，避免同时打开多个游戏标签页。清除站点数据会删除进度。

---

[完整游玩指南](docs/playing.md) · [源码构建与测试](docs/development.md) · [开发文档索引](docs/README.md)
