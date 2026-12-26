"""Rebuild the four non-musical Moonchaser Foley clips with the standard library."""
import math
from pathlib import Path
import random
import struct
import wave

rate = 24000
folder = Path(__file__).resolve().parents[1] / "assets/foley"


def effect(name, duration, length, feedback, hiss, knock):
    # Short filtered noise, damped string and wooden impact. No samples.
    rng = random.Random(name)
    line = [rng.uniform(-1, 1) for _ in range(length)]
    values = []
    air = 0
    for i in range(round(duration * rate)):
        t = i / rate
        index = i % length
        tap = line[index]
        line[index] = feedback * (tap + line[(index + 1) % length]) / 2
        air = 0.78 * air + 0.22 * rng.uniform(-1, 1)
        edge = min(1., i / 35, (round(rate * duration) - 1 - i) / 140)
        wind = hiss * air * (1 + .42 * math.sin(242 * t)) * math.exp(-3 * t / duration)
        wood = knock * math.sin(1390 * t) * math.exp(-52 * t)
        values.append(edge * (tap * math.exp(-4 * t / duration) + wind + wood))
    scale = 14500 / max(map(abs, values))
    with wave.open(str(folder / f"bow-{name}.wav"), "wb") as wav:
        wav.setparams((1, 2, rate, len(values), "NONE", "not compressed"))
        wav.writeframes(b"".join(struct.pack("<h", round(x * scale)) for x in values))


effect("draw", .38, 161, .90, 2.8, .1)
effect("loose", .23, 74, .983, .48, .42)
effect("full", .24, 29, .996, .032, .045)
effect("hit", .16, 173, .87, .5, 1.15)
