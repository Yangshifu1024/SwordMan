# macOS 实际呈现采样

此工具只构建用于前台容量回放的独立程序。它从 Cargo 缓存复制锁定的 wgpu-hal 30.0.2，在其 Metal 后端为本程序提交的 drawable 注册 `addPresentedHandler`。仓库的游戏源码、依赖缓存和正常 Release 程序都不会被改写。依赖版本或呈现路径改变时需要先重新核对采样位置。

## 运行

在仓库根目录执行。需要已有可离线构建的依赖。以下命令把脚本输出的独立程序路径存在 shell 变量中。测量期间保持游戏窗口在前台，避免同时编译和采样。

```sh
set -e
mkdir -p target
python3 tools/metal/prepare.py --revision HEAD --build > target/metal-build.log
binary=$(tail -n 1 target/metal-build.log)
caffeinate -d python3 tools/run-capacity.py --bin "$binary" --revision "$(git rev-parse --short HEAD)+probe" --role candidate --metal --coalesced --game-pacing --output target/front 0 93 246
python3 tools/capacity-report.py target/front
python3 -B tools/metal/test_screen.py
```

`--game-pacing` 采用游戏实际帧率调度，省略时沿用上一轮的连续请求重绘。两种模式分组比较。对基线版本指定同样的参数、对应的提交与 `--role baseline`。第一轮探测之后，空场及临界档需补齐三次。工具无法自动纠正手填版本，核对 `target/metal-probe` 的同名 JSON、Git 提交与每轮 metadata.json 中的程序摘要。

不带 `--revision` 时使用当前工作树的副本。不带 `--build` 时只准备源码。若已在 APFS 上完成正常 Release 构建，且此时没有 Cargo 进程写入，可在初次准备时加 `--seed-release`，用写时复制复用未受影响的构建缓存。隔离项目、对象和输出均放在 `target/metal-probe`。不并行构建多个采样版本。

## 记录边界

- 在容量回放的帧首记录 `CACurrentMediaTime`。第一次帧首 tick 达到 WARM 时开始，第一次达到 END 时结束。两处紧邻应用计时读数。结束后最多等待两秒收齐回调。文件在采样结束后写入。
- 只统计显示时间 `presentedTime` 落入区间的相邻正值。保留预热末尾提交、测量期间显示的画面。零值代表被跳过，单列按提交时刻统计的丢弃数。没有回调或时间无效时拒绝汇总。
- `screen.py` 对照进程号、窗口表面、drawable 标识、记录数量和应用时间跨度。采样工具自动写入 `metadata.json`。保留原始运行目录时可执行 `python3 tools/metal/screen.py --coalesced 轮次目录` 单独复核。日志记录了原始路径，发布数据包时只保留两份 CSV 和去除路径信息的元数据。
- 屏幕模式由 CoreGraphics 在每次运行前后读取，单显示器时记录标称刷新率和亮屏状态。焦点沿用窗口逐帧记录。只有设备、画质、调度、采样方式和场景一致时才作对照。内存按整个进程计，包含测量工具自身的开销。

## 对齐 GPU、请求和显示

探针在 `Queue::submit` 提交前按表面纹理关联 Metal 命令缓冲，完成回调读取 `GPUStartTime` 与 `GPUEndTime`。用同一个 drawable 对象和编号关联后续的呈现请求。只导出编号，不记录对象地址。一个显示帧可能跨多次提交，每次提交也可能包含多个命令缓冲。导出第一次关联提交前的 CPU 时间，以及最早 GPU 开始到最晚结束的范围。范围可能包含空隙，也可能包含同批的其他工作。单独的呈现命令不参与绘制跨度。

`screen.py` 继续兼容旧的纯呈现 CSV。新格式另输出 `gpu`，报告按探针类型分组。以实际显示的上一张画面为起点，加 16.667 毫秒作为比较时刻。对超过该间隔的帧，分别核对该时刻是否已经进入 HAL 呈现函数，以及所有关联绘制命令是否已经完成。两者都已发生时，`ready_to_display_us` 表示两者中较晚一个到实际显示的时间。它包含后续同步、排队和显示等待，不能由此单独归因。这个时刻也不等于系统接收下一帧的最后时限。

未关联、回调缺失、计时无效或时序矛盾的 GPU 事件不参与时间分位数，归为未知。无有效观测返回 null。时长采用微秒，分位数取最近秩。归档省去带绝对路径的运行日志，解压后用 `python3 tools/capacity-report.py 解压目录` 读取已核验的元数据。重新校验进程和路径须使用原运行目录。

## 合并回调和显示覆盖

默认拒绝重复的正呈现时间。在事务呈现下，多个 drawable 可能报告完全相同的显示时刻。对照两版时都向 `run-capacity.py` 增加 `--metal --coalesced`，或对原运行目录单独使用 `screen.py --coalesced`。此模式仍逐行核对回调，只将采样区间内完全相同的时刻算作一次显示。共享时刻不指定哪一帧赢得显示，所有相关帧都不提供 GPU 时间归因。零时刻按提交窗口单独计入跳过数。回调重复、跳过和唯一显示数的边界不同，不能直接相加推算提交数。

报告将两种读取模式分开。首尾未覆盖超过 33.333 毫秒、相邻显示间隔超过 100 毫秒或时长不一致，会显示“上屏覆盖不足”。这些轮次保留应用判定和异常说明，单列上屏有效轮次，不让剩余片段的分位数代表整次回放。出现这种情况要检查原始时间戳并报告缺口。若没有足够的实际显示，脚本直接报错，不能据此宣称流畅。

### 复查高刷新率屏幕的长短帧

批量采样时给 `tools/run-capacity.py` 增加 `--require-foreground`。若预热或正式帧失焦，脚本保留逐帧记录并停止这一批次。不要把这类结果加入前台容量。该选项与离屏或取消限速的诊断互斥。

用 `python3 -B tools/metal/cadence.py target/front/*` 逐轮分析已通过采集器校验、带 GPU 时间和已知刷新率的 Metal 数据，也可读取解压后的归档。显示间隔仍按 16.667 毫秒判定。额外统计长帧后紧随一个刷新周期的次数，以及 GPU 完成和 HAL 请求两者较晚的时刻，距预算内最后一个标称刷新时点还剩多少微秒。144 Hz 下该时点为上次显示后 13.889 毫秒。重复时间戳不归给任何单独的 GPU 帧。标称刷新时点无法替代合成器实际截帧时间，不能由此推断具体驱动成因。
