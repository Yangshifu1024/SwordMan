<div align="center">

<img src="assets/icon.png" alt="青墨行" width="72" height="72">

# 青墨行 · SwordMan

东方武侠动作游戏 · 离线单机与联网多人 · **v0.8.5《千丝引》**

[官方网站](https://swordman.io/) · [下载 v0.8.5](https://github.com/Yangshifu1024/SwordMan/releases/tag/v0.8.5) · [安装](#安装) · [游玩指南](docs/playing.md) · [联网部署](docs/online.md) · [更新说明](docs/releases/v0.8.5.md)

</div>

![逐月弓手满弦蓄力与新版战斗界面](docs/ui/charge.png)

**《青墨行》**以青墨镇听雨客栈为起点，沿失踪商队线索横跨四座城镇、十七张野外地图与六十四项主支线委托。普通等级上限 Lv.200，满级后可继续修炼巅峰并开启问鼎挑战；单机与联网模式现均支持 **6 个角色栏位**的「江湖名册」。

## 四大职业

[在官网切换四幅职业立绘，查看招式与起手连招](https://swordman.io/#schools)。单机与联网默认都能创建绣娘。选一个空栏，取名后选择职业即可。

| 职业 | 兵刃 | 战斗特点（J / K / L） | 试玩与演示 |
| --- | --- | --- | --- |
| **剑客 · 破晓** | 重剑 | 近身连斩、重劈与突进；空中三段连击接 **K** 震地 | [青岚庭连招](docs/playing.md#青岚庭连招) · [三段跳](docs/world/screens/triple-jump.mp4) |
| **弓手 · 逐月** | 长弓 | 周身 360° 自动索敌多目标齐射（5～11 人），**K** 蓄力贯云、**L** 退燕后撤 | [逐月试玩](docs/playing.md#逐月试玩) · [外观与弓光](docs/classes/archer/gallery.mp4) · [满级演武](docs/classes/archer/peak.mp4) |
| **伞客 · 听雨** | 机括墨伞 | **K** 掷伞聚敌切割并飞回，离手时 **J** 改为指诀、**L** 滑步改道；持伞空中按住 **J** 缓降 | [听雨试玩](docs/playing.md#听雨试玩) |
| **绣娘 · 千丝引** | 绣针与腕绷 | **J** 分针缝住三人，**K** 侧滑让首尾两段线交叉，**L** 收线将普通敌人牵向花心。对首领可三针直收 | [千丝引试玩](docs/playing.md#千丝引试玩) · [花结示意](docs/classes/embroiderer/thread.svg) |

## 游戏特色

- **内置启动器与双模式**　直接启动默认进入轻量启动器，可选择「单机江湖」或「联网江湖」，并自动检查和安装更新（无需重复预热 3D 场景）。联网模式支持账号登录、组队秘境、公会、城内交易与托管（详见[联网指南](docs/online.md)）。单机与联网统一提供 **6 个角色栏位**，可在名册中切换四个职业的角色。
- **结伴练级**　队伍取得野外击杀归属后，同线同图、存活且距怪物 60 米以内的队友即使没有命中，也能按个人等级获得[经验与独立掉落](docs/online.md#field-rewards)。按 **Esc → 通知设置** 可分别开启或关闭好友和公会成员的上线提醒。
- **四城十七野与实景图集**　青墨镇（出生地）、赤霞城（Lv.50）、北溟关（Lv.100）、天阙城（Lv.150）达标即可乘驿车直达，也可用临时 Lv.200 剑客进行[地图巡览](docs/playing.md#地图巡览)。图集：[听雨客栈](docs/world/screens/arrival.png) · [青墨镇全景](docs/world/screens/map.jpg) · [山河舆图](docs/world/m17/web-world.png)。
- **37 首场景与战斗配乐**　四城十七野各有一曲，挑战首领时切换战曲。按 **Esc** 进入「声音设置」，可单独调节背景音乐。查看[完整曲目与试听方式](assets/music/README.md)。
- **顺手拾取与新版界面**　野外 18 米内符合拾取规则的掉落物会自动飞向角色，按 **F** 可手动拉回被过滤物品。任务物品直接计入任务进度，满包也能收集。战斗动作居中，右下角图标显示名称和当前按键，支持右键改键与分频道聊天。详见[界面升级说明](docs/design/ui-upgrade.md)。

## 安装

> 升级前请退出游戏并备份[单机角色与设置](#存档与备份)。**v0.8.2～v0.8.4** 玩家可在启动器中选择「立即更新」。使用 v0.8.1 或更早版本的玩家请手动安装一次 **v0.8.5**。旧版 Linux `.deb` / `.rpm` 可通过系统包管理器卸载，不影响 `~/.config/SwordMan` 下的存档。
>
> **旧存档变化**　现有角色可无缝沿用，旧版已完成委托进度自动兼容，MySQL 8.0 数据库结构无需迁移。因联网协议新增断线区分，自建服请先更新服务端，再同步更新客户端。详见[更新说明](docs/releases/v0.8.5.md)。
>
> 自建服从更早版本升级时，请先备份数据库并升级服务端。服务器开放绣娘或已有绣娘角色时，所有玩家都需要 v0.8.0 或更新的客户端。可用 `SWORDMAN_EMBROIDERER=0` [暂停新建](docs/online.md#千丝引升级与建角)，已有角色仍可使用。

| 平台 | 下载（v0.8.5） | 安装说明 |
| --- | --- | --- |
| Windows x64 | [setup.exe](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.8.5/SwordMan-v0.8.5-windows-x86_64-setup.exe) | 运行向导后从开始菜单启动；未签名可能弹出发布者提示 |
| macOS Apple Silicon | [arm64.dmg](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.8.5/SwordMan-v0.8.5-macos-arm64.dmg) | 拖入「应用程序」后推出映像；升级前先退出旧版 |
| Linux x86_64 AppImage | [x86_64.AppImage](https://github.com/Yangshifu1024/SwordMan/releases/download/v0.8.5/SwordMan-v0.8.5-linux-x86_64.AppImage) | `chmod +x ./SwordMan-v0.8.5-linux-x86_64.AppImage` 后直接运行；极简英文环境可按需安装 `fonts-noto-cjk` |

[其他版本与历史安装包](https://github.com/Yangshifu1024/SwordMan/releases)

## 默认按键

| 按键 | 功能 |
| --- | --- |
| `W / A / S / D` | 八方向移动 |
| `空格` | 起跳、二段跳、空中前翻（三段逐次按下） |
| `J / K / L` | 按职业出招，详见[四大职业](#四大职业) |
| `E / F` | 交互、手动拾取（演武场门口分别为挑战 / 练习） |
| `Q / R` | 快捷药、归燕诀回登记客栈（站定 5 秒） |
| `M / Tab` | 区域地图与山河舆图（演武场内 `Tab` 回镇） |
| `B / H / C / P / G / T / V` | 行囊、野外挂机、角色、武功、气功、委托、问鼎（Lv.200 城内） |
| `Esc` | 收起面板或打开设置（仅单机暂停，联网世界继续运行） |

登录页查看角色详情时可按数字键 `1～6` 或 `F2` 切换栏位，创建角色时按 `F3` 切换职业。更多指引见[初次入镇](docs/playing.md#初次入镇)、[驿车与挂机](docs/playing.md#驿车委托与自动挂机)与[暂停和设置](docs/playing.md#暂停和设置)。

## 存档与备份

退出桌面版后，将下列目录中已有的 `character-1.json`～`character-6.json`（即 `character-*.json`）与 `settings-v1.json` 一并复制到安全位置。删除角色后保留的 `character-*.revision` 仅记录修订号，用于防止旧窗口覆盖新角色。

| 系统 | 存档目录 |
| --- | --- |
| Windows | `%APPDATA%\SwordMan` |
| macOS | `~/Library/Application Support/SwordMan` |
| Linux | `$XDG_CONFIG_HOME/SwordMan`（未设置时为 `~/.config/SwordMan`） |

## 异常退出与反馈

如果游戏意外关闭，在「青墨行 · 本地诊断」窗口点 **复制反馈信息**，粘贴给开发者，附上退出前的操作即可。也可点 **打开日志目录** 找到窗口中显示的 `swordman-crash-*.log` 文件。无需提供账号、密码或存档。

| 系统 | 默认日志目录 |
| --- | --- |
| Windows | 按 `Win + R`，输入 `%LOCALAPPDATA%\SwordMan\logs` |
| macOS | `~/Library/Logs/SwordMan` |
| Linux | `$XDG_STATE_HOME/SwordMan/logs`，未设置时为 `~/.local/state/SwordMan/logs` |

报告仅在本机保存，每个目录保留最近 10 份。内容包括版本、平台、图形设备类型与编号、最近操作阶段、职业、等级、场景和可用的错误位置。客户端不会自动上传报告。若写入失败，仍可在关闭窗口前复制反馈信息。

---

[游玩指南](docs/playing.md) · [联网指南](docs/online.md) · [源码构建与测试](docs/development.md) · [文档索引](docs/README.md) · [变更记录](docs/CHANGELOG.md)
