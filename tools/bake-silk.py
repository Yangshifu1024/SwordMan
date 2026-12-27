"""千丝引的飞针、针脚、绷线、收线与花扣。"""
from foley import Clip


def silk():
    # 三段出针依次缩短、放长气流；针脚另由实际命中触发。
    for i, (name, hz, ms, level) in enumerate([
        ("needle", 1684, 117, .072), ("needle-back", 1872, 104, .071),
        ("needle-last", 1512, 151, .086)
    ]):
        c = Clip(name, ms, 400 + i)
        c.knock(.63, 2, hz, 13 + 2 * i, .10)
        c.air(.83, 22, 17, 7, 22)
        c.air(.54, 41, ms / 4, 14, 43)
        if i == 2:
            c.knock(.43, 19, 726, 27, -.34)
        c.save(level, .36)

    c = Clip("stitch", 98, 410)
    c.air(.58, 8, 6, 7, 37)
    c.knock(.79, 2, 364, 17, .72)
    c.knock(.36, 11, 963, 17, -.14)
    c.save(.062, .32)

    c = Clip("weave", 208, 411)
    c.take("flip", .78, 1.45, 18)
    c.air(.83, 54, 39, 9, 52)
    c.knock(.62, 11, 559, 54, -.53)
    c.save(.094, .43)

    c = Clip("cinch", 206, 412)
    c.air(.52, 18, 16, 15, 56)
    c.air(.85, 35, 7, 5, 26)
    c.knock(.75, 35, 215, 26, .7)
    c.air(.61, 79, 35, 11, 49)
    c.save(.112, .52)

    # 错开收线的脆响，给成花的双扣留出清晰的起音。
    c = Clip("clasp", 214, 413)
    c.knock(.51, 7, 1249, 19)
    c.knock(.72, 76, 1625, 37)
    c.air(.27, 76, 6, 6, 27)
    c.save(.075, .36)


if __name__ == "__main__":
    silk()
