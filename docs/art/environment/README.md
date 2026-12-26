# 青墨镇 · Low-Poly 环境模型资源库

首批包含 3 座地标建筑和 8 个通用部件。每项都有 Sculta 源稿、独立 GLB 和预览图。单位为米，尺寸顺序为宽、高、深，包含挑檐和装饰。地图位置和通行边界单独维护。

[青墨镇实机巡览](../../world/qingmo.md) · [美术规范](../style-guide.md) · [材质与屋面函数](../../../art/environment/library.sculta) · [Sculta 导出工具](../../../tools/bake-environment.py) · [Bevy 场景接入](../../../crates/simulation/src/town/models.rs)

## 地标

| 听雨客栈 | 望水楼 | 鸣铁铺 |
| --- | --- | --- |
| ![听雨客栈](tingyu-inn.jpg) | ![望水楼](wangshui-tower.jpg) | ![鸣铁铺](mingtie-forge.jpg) |
| [Sculta](../../../art/environment/buildings/tingyu-inn.sculta) · [GLB](../../../assets/models/environment/buildings/tingyu-inn.glb) | [Sculta](../../../art/environment/buildings/wangshui-tower.sculta) · [GLB](../../../assets/models/environment/buildings/wangshui-tower.glb) | [Sculta](../../../art/environment/buildings/mingtie-forge.sculta) · [GLB](../../../assets/models/environment/buildings/mingtie-forge.glb) |
| 14.64 × 10.67 × 9.65 | 10.30 × 14.47 × 5.34 | 14.42 × 6.23 × 8.84 |
| 16,112 个三角形 | 21,504 个三角形 | 7,900 个三角形 |
| 双檐红瓦、月窗、双层回廊、五盏灯和酒旗 | 青瓦三层、双鱼纹门额、铜钟和八角塔刹 | 交叉锤徽、通风脊、赭色布帘和外廊 |

鸣铁铺在场景中另配一台锻炉、一座铁砧和两副剑架。它们各自有放置点与碰撞，两个剑架复用同一个网格。炉火和烟气继续由游戏驱动。

## 通用部件

| 灯笼 | 八角漆柱 | 花窗 | 回廊栏杆 |
| --- | --- | --- | --- |
| ![灯笼](lantern.jpg) | ![立柱](pillar.jpg) | ![花窗](lattice.jpg) | ![栏杆](rail.jpg) |
| [Sculta](../../../art/environment/kit/lantern.sculta) · [GLB](../../../assets/models/environment/kit/lantern.glb) | [Sculta](../../../art/environment/kit/pillar.sculta) · [GLB](../../../assets/models/environment/kit/pillar.glb) | [Sculta](../../../art/environment/kit/lattice.sculta) · [GLB](../../../assets/models/environment/kit/lattice.glb) | [Sculta](../../../art/environment/kit/rail.sculta) · [GLB](../../../assets/models/environment/kit/rail.glb) |
| 灯身中心，高 1.62 | 柱脚中心，高 3.00 | 窗框中心，宽 2.61 | 底部中心，宽 2.02 |

| 铜钟 | 锻炉 | 铁砧 | 五剑架 |
| --- | --- | --- | --- |
| ![铜钟](bell.jpg) | ![锻炉](kiln.jpg) | ![铁砧](anvil.jpg) | ![剑架](rack.jpg) |
| [Sculta](../../../art/environment/kit/bell.sculta) · [GLB](../../../assets/models/environment/kit/bell.glb) | [Sculta](../../../art/environment/kit/kiln.sculta) · [GLB](../../../assets/models/environment/kit/kiln.glb) | [Sculta](../../../art/environment/kit/anvil.sculta) · [GLB](../../../assets/models/environment/kit/anvil.glb) | [Sculta](../../../art/environment/kit/rack.sculta) · [GLB](../../../assets/models/environment/kit/rack.glb) |
| 钟口中心，高 2.56 | 地面中心，高 5.99 | 地面中心，高 1.18 | 地面中心，宽 3.77 |

## 游戏镜头验收

[客栈正面](../../world/screens/facade.jpg) · [北门悬钟](../../world/screens/tower.jpg) · [锻炉与铺面](../../world/screens/smithy.jpg) · [客栈背面遮挡测试](../../world/screens/cover.png)

## 编辑与重建

1. 在 [art/environment](../../../art/environment) 编辑 Sculta 源稿。以 +Z 为上、−Y 为正面，导出时 Sculta 自动转换到 Bevy 的 +Y 向上、+Z 朝南。地标原点放在建筑地面中心。
2. 共用颜色、屋面曲线与基础形体定义在 `library.sculta`。在 `kit` 中用一行一个具名实体描述可复用部件，材质写在实体表达式上。建筑在 `buildings` 中组合。
3. 源稿中的 `#@place lantern 0 -4.334 2.53 0.94` 表示将灯笼放到指定的 X、Y、Z 坐标，统一缩放到 94%。`#@roof hall 6.659 4.123 1.877 0.767 7.516 rust clay` 依次指定名称、半宽、半深、起拱高度、翘角、檐口基准高度、瓦面和瓦垄材质。这两个指令由项目导出脚本预处理。直接把单份源稿交给 CLI 会缺少公共函数和组合部件。
4. 从仓库根目录运行以下命令。脚本通过环境变量 `SCULTA`、PATH 或本机已安装的 Sculta 0.4.6 定位 CLI，只用 Python 标准库。

```sh
python3 tools/bake-environment.py --preview
python3 tools/bake-environment.py --check
cargo test --release --locked
cargo run --release --locked -- --town-preview
```

`--preview` 同时重建 GLB，并在 `target/environment/` 生成完整可直接交给 Sculta 的源文件和工作室预览。只更新 GLB 时省略该参数。`--check` 在临时目录重建后逐字节比对项目中的 GLB。游戏巡览输出到 `target/qingmo/`。

导出脚本对每个具名实体执行 Sculta 严格检查，要求封闭且无非流形边。检查针对单件，建筑允许梁柱、檐口等部件相交。脚本保留切面法线，将材质基础色写成线性顶点色，合并每个文件的静态几何。运行时每个文件只取一个网格，沿用镇内的实色与遮挡淡出材质。支持普通不透明色块，发光、透明或动画需求应分件处理。

## 游戏内放置

[模型注册与碰撞](../../../crates/simulation/src/town/models.rs) 只嵌入游戏运行所需的 GLB。新放置的资产在此登记路径、可见尺寸和独立碰撞，随后在街区中调用 `landmark`。改变屋檐尺寸时检查前景淡出范围，保持既定街道宽度。地标位置以砚心坪为地面原点，向东为 +X，向南为 +Z。

| 地标 | 镇内 X、Z | 原始碰撞 |
| --- | --- | --- |
| 听雨客栈 | −11.9，42.1 | 12.6 × 9 × 7.6 米 |
| 望水楼 | 0，−56 | 沿用北面城墙，无新增碰撞体 |
| 鸣铁铺 | −48，−13 | 12.7 × 9 × 7 米 |

本次替换前后对照了 182 个静态碰撞体的位置、尺寸、旋转及排列顺序，结果一致。回归测试覆盖建筑和锻造区的原始占地、三座桥、码头、地图切换与演武场往返。截图采集会产生额外耗时，图中 FPS 只反映采集时的短时间窗口。
