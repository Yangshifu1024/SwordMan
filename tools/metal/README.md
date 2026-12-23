# macOS 实际呈现采样

此工具只构建用于前台容量回放的独立程序。它从 Cargo 缓存复制锁定的 wgpu-hal 30.0.2，在其 Metal 后端为本程序提交的 drawable 注册 `addPresentedHandler`。仓库的游戏源码、依赖缓存和正常 Release 程序都不会被改写。依赖版本或呈现路径改变时需要先重新核对采样位置。

## 运行

在仓库根目录执行。需要已有可离线构建的依赖。以下命令把脚本输出的独立程序路径存在 shell 变量中。测量期间保持游戏窗口在前台，避免同时编译和采样。

```sh
set -e
mkdir -p target
python3 tools/metal/prepare.py --revision HEAD --build > target/metal-build.log
binary=$(tail -n 1 target/metal-build.log)
caffeinate -d python3 tools/run-capacity.py --bin "$binary" --revision "$(git rev-parse --short HEAD)+probe" --role candidate --metal --game-pacing --output target/front 0 93 246
python3 tools/capacity-report.py target/front
python3 -B tools/metal/test_screen.py
```

`--game-pacing` 采用游戏实际帧率调度，省略时沿用上一轮的连续请求重绘。两种模式分组比较。对基线版本指定同样的参数、对应的提交与 `--role baseline`。第一轮探测之后，空场及临界档需补齐三次。工具无法自动纠正手填版本，核对 `target/metal-probe` 的同名 JSON、Git 提交与每轮 metadata.json 中的程序摘要。

不带 `--revision` 时使用当前工作树的副本。不带 `--build` 时只准备源码。若已在 APFS 上完成正常 Release 构建，且此时没有 Cargo 进程写入，可在初次准备时加 `--seed-release`，用写时复制复用未受影响的构建缓存。隔离项目、对象和输出均放在 `target/metal-probe`。不并行构建多个采样版本。

## 记录边界

- 在容量回放的帧首记录 `CACurrentMediaTime`。第一次帧首 tick 达到 WARM 时开始，第一次达到 END 时结束。两处紧邻应用计时读数。结束后最多等待两秒收齐回调。文件在采样结束后写入。
- 只统计显示时间 `presentedTime` 落入区间的相邻正值。保留预热末尾提交、测量期间显示的画面。零值代表被跳过，单列按提交时刻统计的丢弃数。没有回调或时间无效时拒绝汇总。
- `screen.py` 对照进程号、窗口表面、drawable 标识、记录数量和应用时间跨度。采样工具自动写入 `metadata.json`。保留原始运行目录时可执行 `python3 tools/metal/screen.py 轮次目录` 单独复核。日志记录了原始路径，发布数据包时只保留两份 CSV 和去除路径信息的元数据。
- 屏幕模式由 CoreGraphics 在每次运行前后读取，单显示器时记录标称刷新率和亮屏状态。焦点沿用窗口逐帧记录。只有设备、画质、调度、采样方式和场景一致时才作对照。内存按整个进程计，包含测量工具自身的开销。
