"""Synthesize needle, taut thread, silk snap and clasp foley. No external samples."""
import wave
from pathlib import Path

import numpy as np

RATE = 24000
OUT = Path(__file__).resolve().parents[1] / 'assets/foley'


def render(name, ms, seed, peak):
    rng = np.random.default_rng(seed)
    t = np.arange(ms*24) / RATE
    noise = rng.normal(size=len(t))
    soft = np.convolve(noise, np.hanning(14)/6.5, mode="same")
    rustle = soft - np.convolve(soft, np.hanning(44)/21.5, mode="same")

    def burst(at, length):
        return np.exp(-((t-at)/length)**2)

    def impact(at, frequency, tail):
        u = np.maximum(t-at, 0)
        modes = [(1, 1), (2.67, .35), (4.15, .2)]
        return np.exp(-u/tail)*sum(weight*np.sin(2*np.pi*frequency*f*u) for f, weight in modes)

    if name == 'needle':
        # A brief metallic contact followed by the narrow hiss of the shaft.
        x = .56*impact(.002, 1820, .014) + .15*(noise-soft)*burst(.026, .02)
        x += rustle*burst(.041, .03)
    elif name == 'weave':
        x = rustle*burst(.061, .049) + .53*impact(.012, 407, .071)
        x += .21*noise*burst(.021, .01)
    elif name == 'cinch':
        x = .61*rustle*burst(.023, .02) + .36*noise*burst(.04, .006)
        x += .63*impact(.04, 304, .022) + rustle*burst(.085, .029)
    else:
        x = .69*impact(.002, 1337, .039) + .33*impact(.014, 1802, .034)
        x += .12*noise*burst(.006, .003)
    x *= np.clip(t/.0015, 0, 1) * np.clip((t[-1]-t)/.022, 0, 1)
    with wave.open(str(OUT / (name+'.wav')), 'wb') as f:
        f.setparams((1, 2, RATE, 0, 'NONE', ''))
        f.writeframes(np.rint(x * (peak*32767 / np.max(np.abs(x)))).astype('<i2').tobytes())


if __name__ == '__main__':
    render('needle', 114, 157, .36)
    render('weave', 211, 208, .46)
    render('cinch', 179, 309, .54)
    render('clasp', 164, 774, .34)
