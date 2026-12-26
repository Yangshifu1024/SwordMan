"""Unified nine-class steady-state balance model, including 千丝引.
Run with Python 3 + numpy. No game saves are read or modified.
Cross-checks Swordsman and Archer rows (including late6) against tools/archer-balance.py.
"""
import csv
import importlib.util
import math
from pathlib import Path
from statistics import median
import numpy as np

F = np.float32
LEVELS = (1, 15, 30, 60, 90, 100, 120, 150, 180, 200)
FORGE = (0, 20, 50, 100)
# Each group is trained round-robin before moving to the next.
BUILDS = {
    '空白': [],
    '进攻': [[0, 2], [1, 3, 14, 15], [13, 4, 9, 5, 6, 8]],
    '均衡': [[0, 2, 4, 5, 9, 13, 14, 15], [1, 3, 6, 8]],
    '生存': [[4, 5, 9], [6, 7, 8], [0, 1, 2, 3, 13, 14, 15]],
    '专修': [[13, 14, 15], [0, 1, 2, 3], [12, 8, 11], [4, 5, 9]],
}

CLASSES = ('剑客', '逐月', '惊澜', '霜刃', '听雨', '青囊', '撼山', '清商', '千丝引')

# (atk0, atk_num, atk_den, hp0, hp_lin, hp_quad_num, hp_quad_den,
#  arm0, arm_num, arm_den, arm_q, crit0, dcrit, mult0, dmult,
#  dodge0, ddodge, hp_pct, speed)
PROFILES = {
    '千丝引': (21, 21, 10, 86, 10, 9, 40, 4, 9, 10, 2, 0.07, 0.011, 1.55, 0.046, 0.06, 0.010, 2, 5.85),
    '剑客': (20,  2,  1, 100, 12, 1,  4, 5,  1,  1, 2, 0.05, 0.010, 1.50, 0.050, 0.03, 0.010, 2, 5.40),
    '逐月': (25,  5,  2,  80, 10, 1,  5, 3,  9, 10, 2, 0.09, 0.012, 1.60, 0.042, 0.06, 0.010, 2, 5.94),
    '惊澜': (22, 11,  5,  96, 11, 9, 40, 5, 19, 20, 2, 0.07, 0.011, 1.55, 0.046, 0.04, 0.010, 2, 5.67),
    '霜刃': (20,  2,  1, 118, 15, 3, 10, 8,  6,  5, 3, 0.04, 0.010, 1.50, 0.048, 0.02, 0.008, 2, 5.30),
    '听雨': (21, 21, 10,  90, 11, 9, 40, 4, 19, 20, 2, 0.06, 0.011, 1.55, 0.046, 0.05, 0.010, 2, 5.76),
    '青囊': (20,  2,  1,  94, 11, 9, 40, 5, 19, 20, 2, 0.06, 0.010, 1.50, 0.048, 0.04, 0.010, 2, 5.67),
    '撼山': (22, 11,  5, 110, 13, 1,  4, 6, 11, 10, 2, 0.06, 0.010, 1.55, 0.048, 0.03, 0.009, 2, 5.52),
    '清商': (21, 21, 10,  88, 10, 9, 40, 4,  9, 10, 2, 0.07, 0.011, 1.55, 0.046, 0.05, 0.010, 2, 5.85),
}

MILESTONES = (
    (1, 0, '空白'),
    (30, 20, '均衡'),
    (60, 20, '专修'),
    (100, 50, '均衡'),
    (150, 50, '均衡'),
    (200, 100, '均衡'),
)


def train(level, style):
    points = level - 1 + 2 * (level // 10)
    q = [0] * 16
    for group in BUILDS[style]:
        for _ in range(20):
            for index in group:
                if sum(q) < points:
                    q[index] += 1
    assert sum(q) == (points if BUILDS[style] else 0) and max(q) <= 20
    return q


def calc_stats(cls, level, forge, q):
    n = level - 1
    a0, an, ad, h0, hl, hqn, hqd, r0, rn, rd, rq, c0, dc, m0, dm, d0, dd, hpp, _ = PROFILES[cls]
    atk = a0 + an * (n + q[0] + forge) // ad
    base_hp = h0 + hl * n + (hqn * n * n) // hqd
    hp = int(base_hp * (100 + hpp * q[4]) // 100)
    arm = r0 + (rn * n) // rd + rq * q[5]
    crit = F(c0) + F(dc) * F(q[2])
    mult = F(m0) + F(dm) * F(q[3])
    dodge = F(d0) + F(dd) * F(q[9])
    return atk, hp, arm, crit, mult, dodge


def rounded(x):
    return max(1, math.floor(float(x) + 0.5))


def evaluate(cls, level, forge, style):
    q = train(level, style)
    tier = min(6, level // 30)
    atk, hp, arm, crit, mult, dodge = calc_stats(cls, level, forge, q)
    defense = F(level) * (F(1) - F(0.02) * F(q[1]))
    chain = F(1) + F(0.001) * F(q[15]) * F(10) if cls not in ('逐月', '清商') else F(1)

    def hit(base, bonus=1.0, skill=1.0, weakened=False):
        eff_arm = F(level // 2) * (F(1) - F(0.02) * F(q[1])) if weakened else defense
        raw = F(base) * F(atk) / F(20)
        scale = chain * F(skill) * F(bonus)

        def roll(factor):
            return rounded(raw * (scale * F(factor)) * F(100) / (F(100) + eff_arm))

        return roll(1) * (1 - float(crit)) + roll(mult) * float(crit)

    result = dict(
        school=cls,
        level=level,
        forge=forge,
        build=style,
        points=sum(q),
        ranks='/'.join(map(str, q)),
        attack=atk,
        hp=hp,
        armor=arm,
        crit=float(crit),
        crit_damage=float(mult),
        dodge=float(dodge),
        speed=PROFILES[cls][-1],
    )
    for key, raw in (('normal', 5 + level), ('elite', 12 + 2 * level), ('boss', 40 + 3 * level)):
        loss = rounded(F(raw) * F(105) / F(100 + arm))
        count = math.ceil(hp / loss)
        attempts = count / (1 - float(dodge))
        result[key + '_hit'] = loss
        result[key + '_seconds'] = attempts
        result[key + '_fast_seconds'] = (attempts + count - 1) / 2
    result['ehp'] = hp * (100 + arm) / 105 / (1 - float(dodge))
    result['mist_hps'] = 0.0
    result['shield_cap'] = 0.0

    if cls == '剑客':
        center = 1.25 if tier else 1.0
        wave = F(1) + F(0.01) * F(q[14])
        cycle = 37
        single = hit(36, center, wave, False) * 60 / cycle
        sub = hit(36, 1.0, wave, False) * 60 / cycle
        pack3 = 3 * hit(36, center, wave, tier >= 4) * 60 / cycle
        miss10 = single * 0.90
        late6 = single * cycle / (cycle + 6)
    elif cls == '千丝引':
        # J splits between three bodies in packs. Only K and L hit each body.
        period = sum(math.ceil(t / (1 + 0.01 * q[13])) for t in (12, 13, 17))
        j = sum(hit(b) for b in (12, 13, 19 if tier else 15))
        k = hit((16, 20, 20, 20, 23, 23, 23)[tier], skill=1 + 0.01 * q[11])
        wave = 1 + 0.014 * q[14]
        cut = hit(33 if tier else 24, skill=wave)
        plain = hit(61 if tier else 48, skill=wave, weakened=tier >= 4)
        flower = hit(61 if tier else 48, skill=1.10 * wave, weakened=tier >= 4)
        cycle = period + 22
        single = (j + cut) * 60 / cycle
        sub = j * 60 / max(30, period)
        pack3 = (j + 3 * (k + flower)) * 60 / (cycle + 16)
        miss10 = single * 0.90
        late6 = single * cycle / (cycle + 6)
        ref = evaluate('剑客', level, forge, style)
        slide = (j + k + cut) * 60 / (cycle + 16) / ref['single']
        walk = (j + 3 * flower) * 60 / cycle / ref['pack3']
        assert 0.95 <= slide <= 1.16 and pack3 / ref['pack3'] <= walk <= 1.30
        assert plain <= flower
    elif cls == '逐月':
        j3 = (15, 21, 21, 21, 21, 21, 21)[tier]
        full = (39, 49, 49, 49, 49, 49, 49)[tier]
        spd = 1 + 0.01 * q[13]
        fr = lambda t: math.ceil(t / spd)
        period = max(30, 2 * fr(12) + fr(20))
        charge = (36, 36, 36, 34, 34, 34, 32)[tier] + 14
        sk = 1 + 0.01 * q[14]

        def dist(m):
            return 1 + max(0.0, min(1.0, (m - 2) / 6)) * 0.0105 * q[15]

        def volley(m, coeff=1.0):
            return sum(hit(b, dist(m) * coeff) for b in (12, 14, j3))

        volley6 = volley(6)
        k6 = hit(full, dist(6), sk)
        j_dps = volley6 * 60 / period
        k_dps = k6 * 60 / charge
        cycle = 2 * fr(12) + fr(8) + charge
        mixed = (volley6 + k6) * 60 / cycle
        single = max(j_dps, k_dps, mixed)
        sub = j_dps
        k_scales = (
            (1.0, 1.0, 1.0)
            if tier >= 4
            else (1.0, 0.85 if tier >= 2 else 0.80, 0.85 if tier >= 2 else 0.80)
        )
        j_scales = (1.0, 0.55, 0.55)
        j_pack = sum(volley(m, s) for m, s in zip((4, 5, 6), j_scales)) * 60 / period
        k_pack = sum(hit(full, dist(m) * s, sk) for m, s in zip((4, 5, 6), k_scales)) * 60 / charge
        mix_pack = (
            sum(
                volley(m, js) + hit(full, dist(m) * ks, sk)
                for m, js, ks in zip((4, 5, 6), j_scales, k_scales)
            )
            * 60
            / cycle
        )
        pack3 = max(j_pack, k_pack, mix_pack)
        miss10 = mixed * 0.90
        late6 = mixed * cycle / (cycle + 6)
    elif cls == '惊澜':
        spd = 1 + 0.01 * q[13]
        fr = lambda t: math.ceil(t / spd)
        tip = 1.20 + 0.009 * q[14]  # +0.9%/pt -> max 1.38 tip sweet-spot multiplier
        j_bases = (11, 13, 19 if tier >= 1 else 16)
        k_base = 30 if tier >= 1 else 25
        cycle = fr(12) + fr(13) + fr(14) + 32
        single = (sum(hit(b, tip) for b in j_bases) + hit(k_base, tip)) * 60 / cycle
        sub = (sum(hit(b, 1.0) for b in j_bases) + hit(k_base, 1.0)) * 60 / cycle
        pmod = (1.0, 0.90, 0.82) if tier < 3 else (1.0, 0.95, 0.90)
        wk = tier >= 4
        pack3 = sum(
            sum(hit(b, tip * m, weakened=wk) for b in j_bases) + hit(k_base, tip * m, weakened=wk)
            for m in pmod
        ) * 60 / cycle
        miss10 = single * 0.90
        late6 = single * cycle / (cycle + 6)
    elif cls == '霜刃':
        spd = 1 + 0.01 * q[13]
        fr = lambda t: math.ceil(t / spd)
        k_sk = 1.0 + 0.014 * q[14]  # +1.4%/pt on shield-saber K & counter
        j_bases = (10, 11, 12, 19 if tier >= 1 else 16)
        k_base = 33 if tier >= 1 else 28
        cycle = fr(10) + fr(10) + fr(11) + fr(13) + 30
        sub = (sum(hit(b) for b in j_bases) + hit(k_base, 1.0, k_sk)) * 60 / cycle
        single = (sum(hit(b) for b in j_bases) + hit(k_base, 1.45, k_sk)) * 60 / cycle
        wk = tier >= 4
        pack3 = 3 * (
            sum(hit(b, weakened=wk) for b in j_bases) + hit(k_base, 1.16, k_sk, weakened=wk)
        ) * 60 / cycle
        miss10 = single * 0.90
        late6 = single * cycle / (cycle + 6)
    elif cls == '听雨':
        spd = 1 + 0.01 * q[13]
        fr = lambda t: math.ceil(t / spd)
        v_sk = 1.0 + 0.016 * q[14]  # +1.6%/pt on hovering vortex & return pierce
        j_bases = (10, 12, 18 if tier >= 1 else 14)
        p_base = 10 if tier >= 1 else 8
        r_base = 16 if tier >= 1 else 13
        j_len = fr(13) + fr(14) + fr(18)
        # Physical flight-hover-return floor: 8 windup + 14 out + 72 hover + 12 return = 106 ticks.
        cycle = max(106, 22 + 2 * j_len)
        v_dmg = 4 * hit(p_base, 1.0, v_sk) + hit(r_base, 1.0, v_sk)
        j_dmg = sum(hit(b) for b in j_bases)
        single = (v_dmg + 2 * j_dmg) * 60 / cycle
        sub = j_dmg * 60 / max(30, j_len)
        wk = tier >= 4
        pull_b = 1.10 if tier >= 2 else 1.05
        vp_dmg = 4 * hit(p_base, pull_b, v_sk, weakened=wk) + hit(r_base, pull_b, v_sk, weakened=wk)
        jp_dmg = sum(hit(b, 1.05, weakened=wk) for b in j_bases)
        pack3 = 3 * (vp_dmg + 2 * jp_dmg) * 60 / cycle
        miss10 = single * 0.90
        late6 = single * cycle / (cycle + 6)
    elif cls == '青囊':
        spd = 1 + 0.01 * q[13]
        fr = lambda t: math.ceil(t / spd)
        p_sk = 1.0 + 0.015 * q[14]  # +1.5%/pt on mark detonation
        j_bases = (9, 11, 15 if tier >= 1 else 13)
        k_det = (26 + 3 * 8) if tier >= 1 else (20 + 3 * 6)
        cycle = fr(13) + fr(14) + fr(16) + 31
        j_dmg = sum(hit(b) for b in j_bases)
        k_dmg = hit(k_det, 1.0, p_sk)
        single = (j_dmg + k_dmg) * 60 / cycle
        sub = j_dmg * 60 / max(30, fr(13) + fr(14) + fr(18))
        wk = tier >= 4
        pack3 = 3 * (
            sum(hit(b, weakened=wk) for b in j_bases) + hit(k_det, 1.04, p_sk, weakened=wk)
        ) * 60 / cycle
        miss10 = single * 0.90
        late6 = single * cycle / (cycle + 6)
        result['mist_hps'] = (2 + (level - 1) // 4) * (1.0 + 0.02 * q[7] + 0.015 * q[15])
    elif cls == '撼山':
        spd = 1 + 0.01 * q[13]
        fr = lambda t: math.ceil(t / spd)
        f_sk = 1.0 + 0.014 * q[14]  # +1.4%/pt on heavy fist & meteor plunge
        j_bases = (10, 11, 12, 18 if tier >= 1 else 15)
        k_base = 50 if tier >= 1 else 40
        cycle = fr(10) + fr(10) + fr(11) + fr(13) + 34
        j_dmg = sum(hit(b) for b in j_bases)
        k_dmg = hit(k_base, 1.0, f_sk)
        single = (j_dmg + k_dmg) * 60 / cycle
        sub = j_dmg * 60 / max(30, fr(10) + fr(10) + fr(11) + fr(15))
        wk = tier >= 4
        shock = 0.80 if tier >= 2 else 0.72
        jp = sum(hit(b, 0.80, weakened=wk) for b in j_bases)
        pack3 = (
            hit(k_base, 1.0, f_sk, weakened=wk)
            + 2 * hit(k_base, shock, f_sk, weakened=wk)
            + 3 * jp
        ) * 60 / cycle
        miss10 = single * 0.90
        late6 = single * cycle / (cycle + 6)
        result['shield_cap'] = hp * (15.0 + 0.5 * q[15]) / 100.0
    elif cls == '清商':
        cadence = 1.06 + 0.002 * q[15]
        # While inspired by own cadence, Zither gains +0.6%/pt sonic resonance amplitude (max +12%).
        res_amp = 1.0 + 0.006 * q[15]
        spd = (1 + 0.01 * q[13]) * cadence
        fr = lambda t: math.ceil(t / spd)
        r_sk = 1.0 + 0.014 * q[14]
        j_bases = (10, 12, 17 if tier >= 1 else 15)
        l_base = 14 if tier >= 1 else 12
        k_base = 32 if tier >= 1 else 26
        res_base = 17 if tier >= 1 else 14
        cycle = fr(13) + fr(13) + fr(16) + 18 + 28
        single = (
            sum(hit(b, res_amp) for b in j_bases)
            + hit(l_base, res_amp)
            + hit(k_base, res_amp, r_sk)
            + hit(res_base, res_amp, r_sk)
        ) * 60 / cycle
        sub = sum(hit(b, res_amp) for b in j_bases) * 60 / max(30, fr(13) + fr(13) + fr(18))
        wk = tier >= 4
        pack3 = 3 * (
            sum(hit(b, res_amp * 1.04, weakened=wk) for b in j_bases)
            + hit(l_base, res_amp, weakened=wk)
            + hit(k_base, res_amp * 1.10, r_sk, weakened=wk)
            + hit(res_base, res_amp * 1.10, r_sk, weakened=wk)
        ) * 60 / cycle
        miss10 = single * 0.90
        late6 = single * cycle / (cycle + 6)
    else:
        raise ValueError(cls)

    result.update(single=single, sub=sub, pack3=pack3, miss10=miss10, late6=late6)
    return result


def generate():
    rows = []
    for level in LEVELS:
        for forge in FORGE:
            for style in BUILDS:
                ref = evaluate('剑客', level, forge, style)
                for cls in CLASSES:
                    r = evaluate(cls, level, forge, style)
                    for key in ('single', 'sub', 'pack3', 'ehp', 'boss_seconds',
                                'elite_seconds', 'normal_seconds', 'boss_fast_seconds',
                                'miss10', 'late6'):
                        base = ref['single'] if key in ('sub', 'miss10', 'late6') else ref[key]
                        r[key + '_ratio'] = r[key] / base
                    rows.append(r)
    return rows


def cross_check_archer_script(rows):
    archer_path = Path(__file__).resolve().parent / 'archer-balance.py'
    spec = importlib.util.spec_from_file_location('archer_balance', archer_path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    ref_rows = mod.generate()
    lookup = {(r['school'], r['level'], r['forge'], r['build']): r for r in rows}
    checked = 0
    for rr in ref_rows:
        if rr['version'] in ('剑客', '逐月'):
            ours = lookup[(rr['version'], rr['level'], rr['forge'], rr['build'])]
            for field in ('attack', 'hp', 'armor'):
                assert ours[field] == rr[field], (rr['version'], rr['level'], field, ours[field], rr[field])
            for field in ('single', 'pack3', 'ehp', 'boss_seconds'):
                assert abs(ours[field] - rr[field]) < 1e-6, (
                    rr['version'], rr['level'], rr['forge'], rr['build'], field, ours[field], rr[field]
                )
            if rr['version'] == '逐月':
                assert abs(ours['late6'] - rr['late6']) < 1e-6, (
                    rr['level'], rr['forge'], rr['build'], ours['late6'], rr['late6']
                )
            checked += 1
    assert checked == 400
    print(f'Cross-check passed: {checked}/400 Swordsman & Archer rows match tools/archer-balance.py (incl. late6) exactly.')


def check_invariants(rows):
    assert len(rows) == len(LEVELS) * len(FORGE) * len(BUILDS) * len(CLASSES) == 1800
    ref60 = evaluate('剑客', 60, 0, '进攻')
    assert ref60['attack'] == 178 and abs(ref60['single'] - 611.75675) < 0.001
    assert calc_stats('剑客', 1, 0, [0] * 16)[:3] == (20, 100, 5)
    assert calc_stats('逐月', 200, 100, [0] * 16)[:3] == (772, 9990, 182)

    bounds = {
        '千丝引': {'single_ratio': (0.95, 1.16), 'pack3_ratio': (1.00, 1.30), 'ehp_ratio': (0.82, 0.90)},
        '逐月': {'single_ratio': (1.14, 1.34), 'pack3_ratio': (0.70, 1.05), 'ehp_ratio': (0.74, 0.84)},
        '惊澜': {'single_ratio': (1.08, 1.29), 'pack3_ratio': (0.99, 1.18), 'ehp_ratio': (0.85, 1.00)},
        '霜刃': {'single_ratio': (1.01, 1.27), 'pack3_ratio': (0.90, 1.16), 'ehp_ratio': (1.16, 1.40)},
        '听雨': {'single_ratio': (0.97, 1.15), 'pack3_ratio': (1.04, 1.21), 'ehp_ratio': (0.85, 0.95)},
        '青囊': {'single_ratio': (0.91, 1.04), 'pack3_ratio': (0.93, 1.07), 'ehp_ratio': (0.85, 0.98)},
        '撼山': {'single_ratio': (1.10, 1.31), 'pack3_ratio': (0.91, 1.06), 'ehp_ratio': (1.01, 1.15)},
        '清商': {'single_ratio': (0.93, 1.15), 'pack3_ratio': (0.98, 1.22), 'ehp_ratio': (0.80, 0.93)},
    }
    for cls, checks in bounds.items():
        subset = [r for r in rows if r['school'] == cls]
        for key, (lo, hi) in checks.items():
            vals = [r[key] for r in subset]
            assert lo <= min(vals) and max(vals) <= hi, (cls, key, min(vals), max(vals), (lo, hi))


if __name__ == '__main__':
    rows = generate()
    cross_check_archer_script(rows)
    check_invariants(rows)

    out = Path(__file__).resolve().parents[1] / 'docs' / 'classes' / 'balance.csv'
    fieldnames = list(dict.fromkeys(k for r in rows for k in r))
    with out.open('w', encoding='utf-8-sig', newline='') as f:
        writer = csv.DictWriter(f, lineterminator='\n', fieldnames=fieldnames)
        writer.writeheader()
        for r in rows:
            writer.writerow({
                k: round(float(v), 5) if isinstance(v, (float, np.floating)) else v
                for k, v in r.items()
            })

    print(f'\nWrote {len(rows)} rows to {out}')
    print('\n=== Ratios vs Swordsman (min / median / max across 200 configs) ===')
    for cls in CLASSES[1:]:
        print(f'[{cls}]')
        for key in ('single_ratio', 'sub_ratio', 'pack3_ratio', 'ehp_ratio',
                    'boss_seconds_ratio', 'miss10_ratio', 'late6_ratio'):
            data = [r[key] for r in rows if r['school'] == cls]
            lo, med, hi = (round(fn(data), 3) for fn in (min, median, max))
            print(f'  {key:<20}: {lo:.3f} / {med:.3f} / {hi:.3f}')

    lookup = {(r['school'], r['level'], r['forge'], r['build']): r for r in rows}
    print('\n=== Milestones: single / pack3 / boss_seconds (and extra) ===')
    for lv, fg, bd in MILESTONES:
        print(f'\n-- Lv.{lv} / +{fg} / {bd} --')
        for cls in CLASSES:
            r = lookup[(cls, lv, fg, bd)]
            extra = ''
            if cls == '青囊':
                extra = f' | mist_hps={r["mist_hps"]:.1f}'
            elif cls == '撼山':
                extra = f' | shield_cap={r["shield_cap"]:.0f}'
            print(f'  {cls}: atk={r["attack"]:>4} hp={r["hp"]:>5} arm={r["armor"]:>3} '
                  f'single={r["single"]:>7.1f} sub={r["sub"]:>7.1f} '
                  f'pack3={r["pack3"]:>7.1f} boss_s={r["boss_seconds"]:>5.1f} '
                  f'ehp={r["ehp"]:>8.1f}{extra}')

    print('\n=== Lv.100 / +50 across all 5 builds (single_ratio vs Swordsman) ===')
    for bd in BUILDS:
        vals = ' | '.join(f'{cls}:{lookup[(cls, 100, 50, bd)]["single_ratio"]:.3f}' for cls in CLASSES[1:])
        print(f'  {bd}: {vals}')

    print('\n=== Lv.200 / +100 / 空白 base stats (no qigong) ===')
    for cls in CLASSES:
        r = lookup[(cls, 200, 100, '空白')]
        print(f'  {cls}: atk={r["attack"]:>4} hp={r["hp"]:>5} arm={r["armor"]:>3} '
              f'crit={r["crit"]*100:>4.1f}% mult={r["crit_damage"]:.2f} dodge={r["dodge"]*100:>4.1f}% speed={r["speed"]:.2f}')
