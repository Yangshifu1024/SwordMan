"""Edit CC0 field recordings into the game's short effects. See assets/foley/README.md."""
import argparse
import hashlib
import math
from pathlib import Path
import wave

import numpy as np
import soundfile as sf
from scipy import signal

RATE = 24000
OUT = Path(__file__).resolve().parents[1] / "assets/foley"


def recordings(root):
    files = {}
    manifest = Path(__file__).resolve().parents[1] / "assets/foley/sources.sha256"
    for line in manifest.read_text().splitlines():
        digest, name = line.split("  ", 1)
        path = root / name
        if path.stem in files:
            raise ValueError(path)
        files[path.stem] = (path, digest)
    return files


def loudest(x):
    # Short-term energy keeps the two shoes even despite different transients.
    width = int(0.070 * RATE)
    energy = np.cumsum(np.pad(x * x, (width, width)))
    return np.sqrt(np.max(energy[width:] - energy[:-width]) / width)


def bake(files):
    used = set()

    def take(name, gain=1., speed=1., start=0, delay=0):
        path, digest = files[name]
        if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError(path)
        used.add(path)
        samples, rate = sf.read(path, always_2d=True)
        x = samples[round(start * rate / 1000):].mean(axis=1)
        source_rate = round(rate * speed)
        gcd = math.gcd(RATE, source_rate)
        x = signal.resample_poly(x, RATE // gcd, source_rate // gcd)
        # Clear handling rumble and the thin top octave of close metal scrapes.
        sos = signal.butter(2, [60, 7800], fs=RATE, btype="bandpass", output="sos")
        x = signal.sosfilt(sos, x)
        x[:12] *= np.linspace(0, 1, 12)
        return np.pad(x * (gain / loudest(x)), (delay * 24, 0))

    def clip(name, ms, rms, ceiling, *layers):
        x = np.zeros(ms * 24)
        for layer in layers:
            x[:len(layer)] += layer[:len(x)]
        fade = min(ms // 3, 55) * 24
        x[-fade:] *= np.linspace(1, 0, fade) ** 2
        if name in ("open", "level", "plunge"):
            # Soften isolated paper, bell and gravel transients before matching levels.
            x = np.tanh(x * (rms / ceiling / loudest(x)))
        x *= min(rms / loudest(x), ceiling / np.max(np.abs(x)))
        with wave.open(str(OUT / (name + ".wav")), "wb") as out:
            out.setparams((1, 2, RATE, 0, "NONE", ""))
            out.writeframes(np.rint(x * 32767).astype("<i2").tobytes())
        print(f"{name:12} {ms:4}ms peak={max(abs(x)):.3f} rms70={loudest(x):.3f}")

    for i, (shoe, trim) in enumerate([("footstep00", 25), ("footstep01", 33), ("footstep02", 15)]):
        for surface, texture, amount in [
            ("stone", "concrete", .52), ("earth", "grass", .85), ("snow", "snow", 1.65)
        ]:
            clip(f"{surface}{i}", 175, .047, .29, take(shoe, 1, .96, trim),
                 take(f"footstep_{texture}_00{i}", amount, 1.04))
    clip("jump", 230, .076, .42, take("footstep02", .6, .88, 14),
         take("cloth3", .84, 1.23, 26), take("swing2", .38, .94, 12, 13))
    clip("double", 245, .081, .43, take("cloth2", .61, 1.19, 54),
         take("swing3", .65, .94, 23), take("drawKnife1", .12, .88, 66))
    clip("flip", 353, .087, .44, take("cloth-heavy", .72, 1., 18),
         take("swing", .88, .74, 33), take("cloth4", .56, 1.04, 9, 89))
    clip("land", 255, .089, .48, take("impactSoft_medium_001", .92),
         take("footstep01", .73, .82, 32), take("dropLeather", .43, 1.08, 5, 9))

    # One blade throughout. The backswing is shorter, the uppercut has more ring.
    clip("blade", 212, .118, .56, take("swing", 1, .87, 32),
         take("knifeSlice", .36, .94, 81), take("cloth2", .22, 1.25, 61))
    clip("return", 175, .116, .56, take("swing2", 1, .93, 13),
         take("sword-unsheathe2", .33, 1.02, 19), take("cloth4", .24, 1.2))
    clip("rising", 285, .131, .59, take("swing3", 1, .77, 30),
         take("sword-unsheathe", .42, .87, 7), take("metal-ringing", .26, .82, 8, 22))
    clip("heavy", 355, .146, .64, take("swing", 1, .62, 32),
         take("drawKnife2", .48, .63), take("cloth-heavy", .58, .83, 20))
    # The sword and the ground have separate attacks. Stone first, then a
    # much quieter rolling tail. Keep the crack audible on small speakers.
    clip("plunge", 548, .162, .67,
         take("impactMining_001", 1, 1.14),
         take("gravel", .43, .79, 174),
         take("impactMetal_medium_000", .44, .68),
         take("lowFrequency_explosion_001", .64, 1.08, 32, 21))
    # The travel window is eight ticks. A continuous sweep leaves room
    # for an independent hit anywhere along the path.
    clip("rush", 184, .114, .54, take("swing3", .95, 1.18, 31),
         take("swing", .66, .82, 30, 15), take("swing2", .42, .68, 12, 46),
         take("sword-unsheathe2", .23, .83, 53, 10))
    # Trim the blade recordings independently, then soften their top end
    # by slowing the ring. A short contact layer anchors both variations.
    for i, (name, trim, speed) in enumerate([
        ("sword-impact-1", 159, .58), ("sword-impact-2", 40, .65)
    ]):
        clip(f"hit{i}", 119, .105, .52, take(name, .81, speed, trim),
             take("chop", .57, 1.2, 48), take("impactGeneric_light_000", .65, .84 + .06 * i))
    clip("hurt", 283, .136, .61, take("impactPunch_heavy_001", 1, .91, 6),
         take("impactWood_heavy_000", .77, .84), take("dropLeather", .38, .92, 8))
    clip("enemy", 245, .081, .41, take("swing3", .82, .64, 27),
         take("cloth-heavy", .89, .99, 18), take("impactWood_light_001", .37, .78))

    clip("open", 280, .075, .36, take("bookFlip2", 1, 1.04, 50),
         take("impactWood_light_000", .52, 1.08))
    clip("confirm", 148, .082, .4, take("impactWood_light_001"),
         take("impactPlate_light_000", .47, .92, 0, 8))
    clip("sand", 500, .092, .46, take("metal-small1", .84, .95, 6),
         take("handleCoins2", .62, .85, 16, 29), take("metal-ringing", .65, 1.05, 9, 78))
    clip("level", 970, .113, .52, take("impactBell_heavy_001", 1, 1.12),
         take("beads", .55, .89, 8), take("metal-ringing", .68, .8, 9, 53))
    if len(used) != len(files):
        raise ValueError("Unused source in manifest")
    print(f"Used {len(used)} CC0 files")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="local checkout containing the audio directory")
    bake(recordings(parser.parse_args().source))
