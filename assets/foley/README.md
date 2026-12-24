# 剑客动作与界面音效

本目录的 27 个 WAV 由 47 份 [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) 原始音效剪辑、变速、均衡和叠混而成。处理后的 WAV 同样按 CC0 1.0 提供。授权范围仅限本目录的音效文件。游戏原有配乐、环境声和其他美术资产另计。

| 作者 | 素材包 | 使用部分 |
| --- | --- | --- |
| Kenney | [Impact Sounds](https://kenney.nl/assets/impact-sounds) | 石地、草地、积雪脚步，木、金属、软面撞击和铃声 |
| Kenney | [RPG Audio](https://kenney.nl/assets/rpg-audio) | 靴底、衣料、皮革、刀刃、翻页和钱币 |
| artisticdude | [RPG Sound Pack](https://opengameart.org/content/rpg-sound-pack) | 三段剑风、出鞘、厚布、珠串和金属余响 |

原件来自 [Open Game SFX Index 固定版本](https://github.com/Mcamento8/open-game-sfx-index/tree/34bbe8b525b5ceff3804915ea745532af11f6055)。[文件清单](sources.sha256)记录实际使用的相对路径和 SHA-256。普通游戏构建使用仓库内的成品，无需原始音源、Python 或网络。

## 听感与触发

- 靴底与衣料贯穿全套动作。脚步跟随 28 帧跑步循环的左右脚落点，每 14 帧一次。以地图主地表选择石地、土路或雪地，每类三份录音轮换。桥板等局部材质沿用所在地图。
- 起跳带蹬地声，二段跳偏轻，前滚翻强调衣袂扫过，普通落地回到鞋底和皮革声。只在成功起跳后发声。挑飞跟跳、缓冲中的输入不会误报。
- J 三刀依次为正斩、回斩和挑斩，空中追击沿用相同次序。K 地面重劈拖长剑风，空中震地在接地时发出重响并省去普通落地。L 随突进开始破风。命中后另加短促碰撞，每刀只触发一次，两份录音轮换。玩家受击和敌方出招单独反馈。
- 打开面板用翻页和轻木声，确认用短促扣响，拾砂与升级用金属和铃声。仍走界面音量。脚步、轻功与交锋走游戏音量。原有背景音乐与环境音量独立保留。

[事件判定](../../src/chime/events.rs)只读动作状态。[混音器](../../src/chime/mix.rs)直接读取单声道、24 kHz、16 位小端 PCM，音效共 350,580 字节。按设备采样率线性插值。55 毫秒内同类请求去重，每类最多两道尾音，总计最多 12 路。不同录音共用同一类限制。音效不加入启动等待条件，设备回调不加载或解压文件。

## 重新剪辑

从固定版本按清单取出原件，保留以 `audio/` 开头的路径。以下命令从项目根目录运行，假设原件位于 `target/foley/audio/`。剪辑脚本会验证输入摘要并覆盖本目录的成品 WAV。

```sh
python3 -m venv target/foley/env
target/foley/env/bin/python -m pip install numpy==2.0.2 scipy==1.13.1 soundfile==0.13.1
target/foley/env/bin/python tools/bake-foley.py target/foley
cargo test --release --locked chime::
```

复测时可把音乐、环境与界面音量暂设为零，依次试听三种地图脚步、连续三跳、挑飞追击、空中震地和突进。检查空挥与群体命中的差别，再单独打开界面音量试听翻页和拾砂。预览进程默认跳过声音设备，听感验收应使用正常启动的游戏。
