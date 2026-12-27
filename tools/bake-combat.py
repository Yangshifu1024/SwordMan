"""用现有的 CC0 动作素材与合成拟音制作破晓、听雨的专属音效。"""
from foley import Clip


def sword():
    # 保留三段挥剑的次序，空连加快刃口、减短余响，末段带下压风声。
    for i, (base, speed, ms, level) in enumerate([
        ("blade", 1.23, 157, .094), ("return", 1.19, 142, .093), ("rising", 1.12, 224, .112)
    ]):
        c = Clip(f"air{i}", ms, 100 + i)
        c.take(base, 1., speed, 7, soften=7)
        c.air(.43, 18, 17, 6, 22)
        c.air(.55, 48, 38, 20, 70)
        if i == 2:
            c.take("heavy", .61, 1.15, 12, 13)
        c.save(level, .48)

    # 轻击保留交刃的短瞬态，重击增加刃背和低频闷响。两种都仅在命中时播放。
    for i in range(2):
        c = Clip(f"steel{i}", 121, 110 + i)
        c.take(f"hit{i}", 1., .94, soften=6)
        c.take("land", .49, 1.35 + .09 * i, 2)
        c.knock(.22, 3, 641 + 77 * i, 15)
        c.save(.095, .46)

        c = Clip(f"cleave{i}", 205, 120 + i)
        c.take(f"hit{i}", .89, .73, soften=5)
        c.take("hurt", .72, 1.16 + .09 * i, 18, 4)
        c.knock(.55, 4, 134 + 14 * i, 33, .6)
        c.knock(.23, 12, 938 - 77 * i, 53)
        c.save(.126, .54)


def umbrella():
    # 伞柄轻叩、纸面掠风。离手的指诀保留气刃，去掉伞骨的木响。
    for i in range(2):
        c = Clip(f"canopy{i}", 169, 200 + i)
        c.take("flip", .89, 1.38 + .12 * i, 22)
        c.take("confirm", .66, .84 + .1 * i, soften=9)
        c.air(.45, 31, 21, 8, 24)
        c.knock(.29, 8, 390 + 47 * i, 21)
        c.save(.093, .46)

        c = Clip(f"ink{i}", 142, 210 + i)
        c.air(1., 23, 21, 19, 65)
        c.air(.56, 40, 26, 6, 22)
        c.knock(.34, 3, 872 + 95 * i, 18, -.44)
        c.save(.076, .39)

        # 悬停切割比主动挥击轻，给同时发生的指诀和命中留空间。
        c = Clip(f"spin{i}", 220, 220 + i)
        c.take("flip", .8, 1.27 + .11 * i, 21, soften=9)
        c.air(.67, 26, 23, 11, 42)
        c.air(.47, 94, 28, 15, 41)
        c.air(.28, 156, 32, 21, 86)
        c.save(.063, .32)

    c = Clip("unfurl", 262, 230)
    c.take("land", .78, 1.28, 1)
    c.take("open", .69, .64, 112, soften=8)
    c.take("flip", .89, 1.15, 16)
    c.knock(.39, 14, 276, 36, .42)
    c.air(.51, 55, 36, 9, 32)
    c.save(.12, .53)

    c = Clip("cast", 233, 231)
    c.take("confirm", .67, 1.37)
    c.take("double", 1., 1.09, 14)
    c.air(.61, 42, 38, 16, 66)
    c.air(.39, 104, 53, 7, 26)
    c.knock(.31, 16, 350, 24, -.43)
    c.save(.106, .49)

    c = Clip("breeze", 213, 232)
    c.take("jump", .67, 1.17)
    c.take("flip", 1., 1.32, 14)
    c.air(.6, 62, 49, 12, 37)
    c.save(.097, .47)

    c = Clip("extend", 194, 233)
    c.take("confirm", .68, 1.62, delay=12)
    c.knock(.48, 12, 718, 34, -.25)
    c.knock(.38, 37, 1216, 40)
    c.air(.42, 25, 17, 7, 27)
    c.save(.068, .34)

    c = Clip("catch", 186, 234)
    c.take("confirm", 1., .87, delay=9)
    c.take("open", .66, .94, 127, soften=9)
    c.knock(.56, 5, 265, 28)
    c.knock(.34, 30, 518, 18)
    c.air(.56, 10, 17, 16, 64)
    c.save(.098, .46)

    c = Clip("rain-hit", 116, 235)
    c.take("confirm", .85, .73)
    c.air(.52, 8, 7, 6, 20)
    c.knock(.54, 3, 179, 18, .37)
    c.knock(.29, 16, 1070, 12, -.42)
    c.save(.078, .39)


if __name__ == "__main__":
    sword()
    umbrella()
