# 逐月开发与验收记录

[方案及验收矩阵](archer.md#milestones) · 基线 `bff07df` · Linux x86_64，固定步 60 Hz。每段记录实际验证范围，忽略项不计作通过。

## A　职业拆分

保留原剑客、武器与气功次序。逐月使用独立门派与挂点、三门七阶数据和成长规则。用 `cargo test --locked -p game-core -p protocol -p swordman-simulation -p client -p server` 验证，604 通过、44 忽略、0 失败，含旧档、服药、复活、首领往返和全路线回归。复跑平衡脚本得到的 800 行数据与原表相同，属于模型基线。

## B　单箭原型

`cargo test --workspace --locked -- archery archer_` 通过 7 项。青岚庭沿 +X，5 米、100 血、延迟行动的守卫，一级 J 点按。单机与 Realm（同场另有剑客）均在第 5 步离弦，第 15 步命中，剩 85 血。第 5 步只飞 0.4 米。2 米处加墙，24 步内无伤害且箭已销毁。测试覆盖重合靶排序、切场清理、相对运动穿越与端帽。用 `--battle --archer` 手试，`--battle-demo --archer` 录制。原型镜头和后续武功共用同一入口。
