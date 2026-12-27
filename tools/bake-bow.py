"""逐月的离线弓弦、弓臂与箭羽拟音。"""
import numpy as np

from foley import Clip, smooth


def string(c, gain, length, decay):
    # 对延迟线逐圈低通，弦的高频在放箭瞬间最强。
    line = smooth(c.rng.normal(size=length), 6)
    x = np.empty_like(c.t)
    for i in range(len(x)):
        j = i % length
        x[i] = line[j]
        line[j] = .989 * (line[j] + line[(j + 1) % length]) / 2
    c.add(x * np.exp(-c.t / decay), gain)


def bow():
    # 先搭箭后绷紧。摩擦渐密，最后一次在最短满弦时间（32 步）之前结束。
    c = Clip("bow-draw", 472, 300)
    c.knock(.68, 2, 338, 19)
    c.air(.62, 27, 22, 9, 38)
    for i, at in enumerate([55, 149, 227, 291, 344, 386, 418]):
        c.air(.41, at, 26, 18 - i, 59 - i * 3)
        c.knock(.21, at, 216 + 27 * i, 13, -.1)
    c.save(.068, .36)

    c = Clip("bow-full", 218, 301)
    string(c, .58, 33, 47)
    c.knock(.62, 5, 1038, 47)
    c.knock(.29, 13, 1723, 27)
    c.save(.075, .34)

    # 连珠箭用短尾音，贯云加重弓臂反冲，退燕保留后撤的衣袂声。
    for i, (name, ms, length, level) in enumerate([
        ("loose", 171, 77, .092), ("loose-alt", 174, 82, .092),
        ("pierce", 258, 103, .11), ("pierce-full", 317, 116, .13),
        ("retreat", 234, 68, .098)
    ]):
        c = Clip("bow-" + name, ms, 310 + i)
        string(c, 1., length, ms / 4)
        c.knock(.58, 3, 235, 22, .56)
        c.air(.38, 11, 10, 6, 19)
        c.air(.43, 42, 31, 11, 38)
        if name.startswith("pierce"):
            c.air(.65, 65, 47, 24, 92)
            c.air(.29, 102, 59, 7, 21)
        if name == "pierce-full":
            c.knock(.72, 8, 123, 45, .38)
            c.air(.52, 129, 78, 16, 54)
        if name == "retreat":
            c.take("flip", .91, 1.29, 13, 21)
        c.save(level, .51)

    for i, name in enumerate(["bow-hit", "bow-hit-alt"]):
        c = Clip(name, 139, 320 + i)
        c.take("land", .78, 1.4 + .11 * i, 3)
        c.knock(.81, 2, 178 + 17 * i, 19, .49)
        c.knock(.3, 12, 491 + 54 * i, 29, -.17)
        c.air(.58, 7, 8, 6, 26)
        c.save(.093, .44)


if __name__ == "__main__":
    bow()
