# 四职业战斗、轻功与界面音效

本目录的 27 个基础 WAV 由 45 份 [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) 原始音效剪辑、变速、均衡和叠混而成。处理后的 WAV 同样按 CC0 1.0 提供。授权范围仅限本目录的音效文件。游戏原有配乐、环境声和其他美术资产另计。

| 作者 | 素材包 | 使用部分 |
| --- | --- | --- |
| Kenney | [Impact Sounds](https://kenney.nl/assets/impact-sounds) | 石地、草地、积雪脚步，木、金属、软面撞击、矿石和铃声 |
| Kenney | [RPG Audio](https://kenney.nl/assets/rpg-audio) | 靴底、衣料、皮革、刀刃、翻页和钱币 |
| artisticdude | [RPG Sound Pack](https://opengameart.org/content/rpg-sound-pack) | 三段剑风、出鞘、厚布、珠串和金属余响 |
| Kenney | [Sci-Fi Sounds](https://kenney.nl/assets/sci-fi-sounds) | 震地后低频余震 |
| TinyWorlds | [Different Steps](https://opengameart.org/content/different-steps-on-wood-stone-leaves-gravel-and-mud) | 震地碎石尾声 |
| StarNinjas | [20 Sword Sound Effects](https://opengameart.org/content/20-sword-sound-effects-attacks-and-clashes) | 两种剑刃交击 |

`public/audio/sfx/` 下的两份交击原件来自 [Hollowmere 音效镜像](https://github.com/euuuuuuan/hollowmere-public/tree/c6660c636e8071d2e219894835475857b1c3c405/public/audio/sfx)，[授权记录](https://github.com/euuuuuuan/hollowmere-public/blob/c6660c636e8071d2e219894835475857b1c3c405/CREDITS.md)标注了原作和摘要。其余原件来自 [Open Game SFX Index 固定版本](https://github.com/Mcamento8/open-game-sfx-index/tree/34bbe8b525b5ceff3804915ea745532af11f6055)。[文件清单](sources.sha256)记录实际使用的相对路径和 SHA-256。普通游戏构建使用仓库内的成品，无需原始音源、Python 或网络。

## 四职业战斗音效

[事件判定](../../apps/client/src/chime/events.rs)只读取本机角色的战斗状态。下表使用默认键位，改键后跟随招式。时间按每秒 60 步计算。只有命中才叠加接触声，同一步击中多个敌人只响一次。切图或角色重置后重新记录状态。

| 职业 | J | K | L | 命中反馈 |
| --- | --- | --- | --- | --- |
| 破晓 · 剑客 | 正斩、回斩、挑斩。空中三段剑风更短，末段加下压风声 | 重劈拖长剑风。震地在接地时响起碎石和低频余震，省去普通落地 | 突进开始时响起短剑风 | 普通交击削去尖锐高频，重劈与震地另加低频撞击，各有两种变化。每刀最多一次 |
| 逐月 · 弓手 | 连珠箭交替使用两种弦音 | 拉弓摩擦逐渐加密，满弦时轻鸣。贯云箭按是否满弦区分离弦声 | 退燕射带后撤衣袂声 | 箭矢实际造成伤害时叠加短促的箭杆颤动。提前松弦或弃蓄时拉弓声淡出 12 毫秒 |
| 听雨 · 伞客 | 持伞时前两段轻叩伞骨，第三段撑开伞面。离手时换成指诀气刃 | 掷出、悬停切割、接伞各自发声。第 22、40、58、76 步切割，延长后第 94 步再响一次 | 第 3 步滑出，成功延长旋伞时另响机括声 | 轻木撞击叠加水滴声，旋转风声较轻，便于听清同时施放的指诀 |
| 千丝引 · 绣娘 | 三段飞针的针鸣与气流长短不同 | 第 3 步蹬地绷线，第 15 步可命中 | 第 7 步收紧布帛，确认花结后另响双扣 | 每次伤害结算附带短针脚声，空挥与未成花的收线均无花扣 |

## 共用音效与混音

- 靴底与衣料贯穿全套动作。脚步跟随 28 帧跑步循环的左右脚落点，每 14 帧一次。退燕、借风、穿花滑行时暂停脚步，走射时保留。以地图主地表选择石地、土路或雪地，每类三份录音轮换。桥板等局部材质沿用所在地图。在应用游戏音量和限幅前，将这九段脚步声的振幅乘以 0.30。起跳、落地与招式音效保持原音量。
- 起跳带蹬地声，二段跳偏轻，前滚翻强调衣袂扫过，普通落地回到鞋底和皮革声。只在成功起跳后发声。挑飞跟跳、缓冲中的输入不会误报。
- 打开面板用翻页和轻木声，确认用短促扣响，拾砂与升级用金属和铃声。仍走界面音量。脚步、轻功与交锋走游戏音量。原有背景音乐与环境音量独立保留。

[混音器](../../apps/client/src/chime/mix.rs)直接读取单声道、24 kHz、16 位小端 PCM，共嵌入 60 个 WAV，650,832 字节（含文件头）。原始交击片段 `hit0.wav` 和 `hit1.wav` 只用于重新剪辑。混音器按设备采样率线性插值。55 毫秒内同类请求去重，每类最多两道尾音，总计最多 12 路。不同录音共用同一类限制。音效不加入启动等待条件，设备回调不加载或解压文件。

## 重建四职业音效

三个脚本共用 [foley.py](../../tools/foley.py)，使用固定随机种子、弦振动、衰减噪声和仓库中的基础 WAV 分层混音，以最响的 70 毫秒匹配音量并限制峰值。只需 Python 和 NumPy，无需联网下载原件。运行时不需要 Python。

```sh
python3 tools/bake-combat.py  # 剑客与伞客
python3 tools/bake-bow.py     # 弓手
python3 tools/bake-silk.py    # 绣娘
cargo test --workspace --locked chime::
```

## 重新剪辑基础录音

从两个固定版本按清单取出原件，保留以 `audio/` 和 `public/audio/sfx/` 开头的相对路径。以下命令从项目根目录运行，假设原件根目录为 `target/foley/`。剪辑脚本会验证输入摘要并覆盖本目录的 27 个基础 WAV。替换基础录音后，再用上节三个脚本重建职业音效。

```sh
python3 -m venv target/foley/env
target/foley/env/bin/python -m pip install numpy==2.0.2 scipy==1.13.1 soundfile==0.13.1
target/foley/env/bin/python tools/bake-foley.py target/foley
```

按[演武启动参数](../../docs/development.md#从源码启动)使用隔离角色复测。暂时关闭音乐、环境与界面音量，先空挥，再对单体和多个守卫出招。检查空连与震地、提前松弦与弃蓄、持伞和离手指诀、直收与交叉成花。预览和演示录制进程默认跳过声音设备。
