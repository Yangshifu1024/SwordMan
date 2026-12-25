# 逐月开发与验收记录

[方案及验收矩阵](archer.md#milestones) · 基线 `bff07df` · Linux x86_64，固定步 60 Hz。每段记录实际验证范围，忽略项不计作通过。

## A　职业拆分

保留原剑客、武器与气功次序。逐月使用独立门派与挂点、三门七阶数据和成长规则。用 `cargo test --locked -p game-core -p protocol -p swordman-simulation -p client -p server` 验证，604 通过、44 忽略、0 失败，含旧档、服药、复活、首领往返和全路线回归。复跑平衡脚本得到的 800 行数据与原表相同，属于模型基线。

## B　单箭原型

`cargo test --workspace --locked -- archery archer_` 通过 7 项。青岚庭沿 +X，5 米、100 血、延迟行动的守卫，一级 J 点按。单机与 Realm（同场另有剑客）均在第 5 步离弦，第 15 步命中，剩 85 血。第 5 步只飞 0.4 米。2 米处加墙，24 步内无伤害且箭已销毁。测试覆盖重合靶排序、切场清理、相对运动穿越与端帽。用 `--battle --archer` 手试，`--battle-demo --archer` 录制。原型镜头和后续武功共用同一入口。

[青岚庭 J 原型实机片段](archer/volley.mp4) · 800×450，30 帧/秒。

## C　建角与存档

建角默认关闭。客户端用 `--archer` 或 `SWORDMAN_ARCHER=1` 开启，服务端独立检查后者。本机 F2 换栏、空栏 F3 换职业，剑客仍写 v2，弓手写 v3。联网六栏共用，数据库和角色记录必须匹配。33 项角色、存档、登录与旧数据测试通过，含离线一栏原字节不变、二栏残血恢复、联网死亡重登与错配拒绝。首次文档测试时并发编译替换了依赖，单独重跑 `cargo test --workspace --locked --doc` 通过。PostgreSQL 16 执行 [事务演练](../tools/check-archer-migration.sql) 验证 0001～0007、六栏混建、历史行一致、非法门派拒绝及回滚。

## D　联机与蓄力

协议 v2 在 Join 拦截旧端，按下、松开、取消分别编码。角色预测只更新动作，命中、伤害和可见箭由服务器决定。按场景和 48 米相邻格选取箭，坐标精确至厘米。50 项输入、预测、网络和弓术测试通过，补加茶马古道录像后重跑 12 项职业测试通过。断流第 44 步仍蓄力，45 弃蓄，持续输入第 60 步只出一箭，同步取消优先。贯穿实测 49/39/29，第四人不受伤，加墙后仅伤第一人。

- [真实 WebSocket 测试](../tools/check-archer.py) 连接本机 PostgreSQL 服务，验证六栏、换角、v1 拒绝及两个独立连接。满弦箭两端各收到 6 帧，重合的 5 步坐标、编号、方向和满弦位均一致，销毁后列表清空。
- 用 `SWORDMAN_RECORD_ARCHER=$PWD/target cargo test --locked --workspace -- archer_chama_two_view_recording` 生成同场两路 Realm 快照。开发版从仓库根目录用 `SWORDMAN_PREDICT=0 target/debug/swordman --online --archer-replay --battle-demo` 回放，加 `--observer` 切剑客视角。J 接 K 后三靶从 120 血降至 56、81、91，逐帧校验两人的怪物和箭数据。

## E　武功与收益

`cargo test --workspace --locked -- archer_ archery character::tests skills::tests loot:: authority::tests::party panels::tests` 通过 58 项，忽略 2 项。J 连射实测第 5/17/29/49 步，二段跳不刷新三箭上限。L 同步松 K 时舍弃蓄力，第 3 步出箭，空地退 2.4 米，后方墙体或敌人均挡住。等级边界、十六气功逐点至 20 与洗点、强化 0～100 的攻击取整已验证。远射按每次接触的实际距离结算，贯穿共用会心。剑弓混队对 20 血目标分别打掉 15 与剩余 5，重复按键和换 epoch 后两人所得经验与金钱保持不变。

## F　造型、界面与音效

[双端茶马古道回放](archer/chama.mp4) 是 D 阶段权威快照的左右视角，录制时使用原型图标。正式弓手用独立程序化网格，手、弦与箭尾共用关节点。分组替换头部、护臂、箭囊、衣摆与弓体，叠加强化层。C 角色页可旋转，P 武功册可看七阶，K 提示随射程、遮挡和满弦变化。四种弓声由 [脚本](../tools/bake-bow.py) 合成。

55 项通过，含 41×21 个组合的几何有限性和顶点、颜色差异检查，HUD、音频、装备及面板回归。组合测试不代替人工逐件审美验收。用 `--character-preview --archer` 生成 1/100/200 级八方向检查图。
