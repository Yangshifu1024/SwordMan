"""四职业近战与远程短音效共用的离线分层工具。时间参数均为毫秒。"""
from pathlib import Path
import wave

import numpy as np

RATE = 24_000
OUT = Path(__file__).resolve().parents[1] / "assets/foley"


def loudest(x):
    # 与 bake-foley.py 的 70 ms 滑窗一致，避免用单个金属尖峰决定整段响度。
    width = 70 * 24
    power = np.cumsum(np.pad(x * x, (width, 0)))
    return np.sqrt(np.max(power[width:] - power[:-width]) / width)


def smooth(x, width):
    window = np.hanning(width)
    return np.convolve(x, window / window.sum(), mode="same")


class Clip:
    def __init__(self, name, ms, seed):
        self.name = name
        self.t = np.arange(ms * 24) / 24
        self.x = np.zeros_like(self.t)
        self.rng = np.random.default_rng(seed)

    def add(self, x, gain):
        self.x += x * (gain / loudest(x))

    def take(self, name, gain, speed=1., trim=0, delay=0, soften=0):
        """只读取仓库内已经剪好的 CC0 素材，不依赖外部原件。"""
        with wave.open(str(OUT / (name + ".wav")), "rb") as wav:
            assert wav.getparams()[:3] == (1, 2, RATE)
            x = np.frombuffer(wav.readframes(wav.getnframes()), "<i2").astype(float)
        if soften:
            x = smooth(x, soften)
        pos = (self.t - delay) * speed
        x = np.interp((pos + trim) * 24, np.arange(len(x)), x, left=0, right=0)
        self.add(x * np.clip(pos / 1.5, 0, 1), gain)

    def air(self, gain, at, width, fine, coarse):
        # 两个平滑尺度之差形成带通，用宽、窄气流的先后模拟挥动方向。
        noise = self.rng.normal(size=len(self.t))
        band = smooth(noise, fine) - smooth(noise, coarse)
        self.add(band * np.exp(-((self.t - at) / width) ** 2), gain)

    def knock(self, gain, at, hz, decay, bend=0.):
        # 杆、扣与刃的非谐振动，高次振动随时间更快消散。
        t = np.maximum(0., self.t - at)
        phase = (2 * np.pi * hz / 1000) * (t + bend * decay * (1 - np.exp(-t / decay)))
        x = sum(a * np.sin(phase * f) * np.exp(-t * k / decay)
                for f, a, k in [(1, 1, 1), (2.67, .43, 1.8), (4.15, .23, 2.8)])
        self.add(x, gain)

    def save(self, rms, peak):
        x = self.x
        x *= np.clip(self.t / 1.2, 0, 1) * np.clip((self.t[-1] - self.t) / 26, 0, 1) ** 2
        x = np.tanh(x * (rms / peak / loudest(x)))
        x *= min(rms / loudest(x), peak / np.max(np.abs(x)))
        with wave.open(str(OUT / (self.name + ".wav")), "wb") as wav:
            wav.setparams((1, 2, RATE, 0, "NONE", ""))
            wav.writeframes(np.rint(x * 32767).astype("<i2").tobytes())
