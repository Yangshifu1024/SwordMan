"""v0.5.2 steady-state design model. Run with Python 3 + numpy. No game saves are read."""
import csv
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
# Training.crit_damage in crates/simulation/src/character/swordsman.rs.
SWORD_CRIT_STEP = .05
ARCHER_CRIT_STEP = .042
VERSIONS = ('剑客', '初稿', '高攻草案', '逐月')
J3 = [15, 21, 21, 21, 21, 21, 21]
FULL = [39, 49, 49, 49, 49, 49, 49]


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


def stats(version, level, forge, q):
    n = level - 1
    if version in ('剑客', '初稿'):
        sword = version == '剑客'
        life = (100 + 12*n if sword else 90 + 11*n) + n*n//4
        armor = (5 if sword else 4) + n + 2*q[5]
        attack = 20 + 2*(n + q[0] + forge)
        c, dc, m, dm, d, dd, hp = .05, .01, 1.5, (SWORD_CRIT_STEP if sword else .02), .03, .01, 2
    elif version == '高攻草案':
        life = 80 + 9*n + n*n//4
        armor = 3 + 4*n//5 + q[5]
        attack = 26 + 5*n//2 + 3*q[0] + 2*forge
        c, dc, m, dm, d, dd, hp = .10, .015, 1.6, .03, .06, .012, 1.5
    else:
        life = 80 + 10*n + n*n//5
        armor = 3 + 9*n//10 + 2*q[5]
        attack = 25 + 5*(n + q[0] + forge)//2
        c, dc, m, dm, d, dd, hp = .09, .012, 1.6, ARCHER_CRIT_STEP, .06, .01, 2
    return (attack, int(life*(100+hp*q[4])//100), armor,
            F(c)+F(dc)*F(q[2]), F(m)+F(dm)*F(q[3]), F(d)+F(dd)*F(q[9]))


def rounded(x):
    return max(1, math.floor(float(x)+.5))


def run(version, level, forge, style):
    q = train(level, style)
    tier = min(6, level//30)
    attack, life, armor, crit, mult, dodge = stats(version, level, forge, q)
    defense = F(level)*(F(1)-F(.02)*F(q[1]))
    chain = F(1) + F(.001)*F(q[15])*F(10) if version in ('剑客', '初稿') else F(1)

    def hit(base, bonus=1., skill=1., weakened=False):
        a = defense if not weakened else F(level//2)*(F(1)-F(.02)*F(q[1]))
        raw = F(base)*F(attack)/F(20)
        scale = chain*F(skill)*F(bonus)
        def roll(factor):
            return rounded(raw*(scale*F(factor))*F(100)/(F(100)+a))
        return roll(1)*(1-float(crit)) + roll(mult)*float(crit)

    # Expected attempts to death. 30-step attacks lose one opportunity after a hit.
    result = dict(version=version, level=level, forge=forge, build=style,
                  points=sum(q), ranks='/'.join(map(str,q)), attack=attack, hp=life,
                  armor=armor, crit=float(crit), dodge=float(dodge))
    for key, raw in [('normal',5+level), ('elite',12+2*level), ('boss',40+3*level)]:
        loss = rounded(F(raw)*F(105)/F(100+armor))
        count = math.ceil(life/loss)
        attempts = count/(1-float(dodge))
        result[key+'_hit'] = loss
        result[key+'_seconds'] = attempts  # first hit at 1s
        result[key+'_fast_seconds'] = (attempts+count-1)/2
    result['ehp'] = life*(100+armor)/105/(1-float(dodge))
    if version == '剑客':
        center = 1.25 if tier else 1
        wave = F(1)+F(.01)*F(q[14])
        # Jump 1 tick, plunge 8 rising + 1 descent before landing, 22 recovery, 5 stop.
        def plunge(core, weak=False):
            return hit(36, center if core else 1, wave, weak)*60/37
        jjk = sum(math.ceil(t/(1+q[13]/100)) for t in (12,14))+6+42+5
        ground = (hit(10)+hit(14)+hit(26, center))*60/jjk
        main = plunge(True)
        result.update(center35=main*37/35,center40=main*37/40,ground=ground, edge=plunge(False), center=main,
                      pack3=3*plunge(True,tier>=4), single=main)
    else:
        final = version == '逐月'
        old = version == '初稿'
        stages = [12,14,J3[tier]] if final else [8,9,[13,14,14,15,15,16,17][tier]]
        speed = 1+q[13]*(.01 if final else .005 if old else .015)
        frame = lambda t: math.ceil(t/speed)
        period = max(30,2*frame(12)+frame(20))
        charge = [36,36,36,34,34,34,32][tier]+14
        full = FULL[tier] if final else 34
        skill = 1+q[14]*(.01 if old else .02 if not final else .01)
        def distance(m):
            fraction = max(0,min(1,(m-2)/6))
            return 1+fraction*(0 if old else .015*q[15] if not final else .0105*q[15])
        def volley(m, coefficient=1):
            return sum(hit(b, distance(m) * coefficient) for b in stages)
        def k(m, coefficient=1):
            return hit(full, distance(m) * coefficient, skill)
        def rotation(m):
            j = volley(m) * 60 / period
            charged = k(m) * 60 / charge
            mixed = (volley(m) + k(m)) * 60 / (2 * frame(12) + frame(8) + charge)
            return j, charged, mixed
        j, charged, mixed = rotation(6)
        cycle = 2 * frame(12) + frame(8) + charge
        if final:
            k_scales = (
                [1., 1., 1.]
                if tier >= 4
                else [1., 0.85 if tier >= 2 else 0.80, 0.85 if tier >= 2 else 0.80]
            )
            j_scales = [1., 0.55, 0.55]
            j_pack = sum(volley(m, s) for m, s in zip((4, 5, 6), j_scales)) * 60 / period
            k_pack = sum(k(m, s) for m, s in zip((4, 5, 6), k_scales)) * 60 / charge
            mix_pack = (
                sum(
                    volley(m, js) + k(m, ks)
                    for m, js, ks in zip((4, 5, 6), j_scales, k_scales)
                )
                * 60
                / cycle
            )
            pack = max(j_pack, k_pack, mix_pack)
        else:
            scales = [1, .8, .65 if tier >= 4 else .60]
            pack = sum(k(m, s) for m, s in zip((4, 5, 6), scales)) * 60 / charge
        # Extra server ticks holding a full draw, not round-trip latency.
        # Repeating JJJ into K. Misses leave the cycle time unchanged.
        result.update(late3=mixed*cycle/(cycle+3), late6=mixed*cycle/(cycle+6),
                      miss10=mixed*.90,miss20=mixed*.80,
                      partial=(volley(6)+k(6)*.8)*60/(2*frame(12)+frame(8)+charge),
                      j=j,k=charged,jjjk=mixed,near=max(rotation(2)),
                      far=max(rotation(8)),pack3=pack,single=max(j,charged,mixed))
    return result


def generate():
    rows = []
    for level in LEVELS:
        for forge in FORGE:
            for build in BUILDS:
                ref = run('剑客',level,forge,build)
                for v in VERSIONS:
                    r = run(v,level,forge,build)
                    for key in ('single','pack3','ehp','boss_seconds','elite_seconds',
                                'normal_seconds','boss_fast_seconds','near','far'):
                        if key in r:
                            baseline = ref['single' if key in ('near','far') else key]
                            r[key+'_ratio'] = r[key]/baseline
                    if v != '剑客':
                        for key in ('j','k','jjjk','miss10','miss20','partial','late3','late6'):
                            r[key+'_ratio'] = r[key]/ref['single']
                        r['exposure_limit'] = r['boss_seconds_ratio']
                    rows.append(r)
    return rows


if __name__ == '__main__':
    rows = generate()
    assert len(rows) == len(LEVELS)*len(FORGE)*len(BUILDS)*len(VERSIONS)
    assert train(200,'进攻')[0] == 20
    assert stats('剑客',1,0,[0]*16)[:3] == (20,100,5)
    assert stats('逐月',200,100,[0]*16)[:3] == (772,9990,182)
    assert abs(rows[0]['single']-(36*.95+53*.05)*60/37)<1e-5
    assert rows[0]['boss_hit']==43 and rows[3]['boss_hit']==44
    for r in rows:
        if r['version']=='逐月':
            assert 1.14 < r['single_ratio'] < 1.34
            assert .74 < r['ehp_ratio'] < .84
            assert .70 < r['pack3_ratio'] < 1.05
    # v0.5.2 Stats::damage, 60/0 attack build, eight ranks in crit damage.
    ref = run('剑客',60,0,'进攻')
    assert ref['attack'] == 178 and abs(ref['single'] - 611.75675) < .001
    out = Path(__file__).resolve().parents[1]/'docs'/'classes'/'archer'/'balance.csv'
    with out.open('w',encoding='utf-8-sig',newline='') as f:
        writer = csv.DictWriter(f,lineterminator='\n',fieldnames=list(dict.fromkeys(k for r in rows for k in r)))
        writer.writeheader()
        for r in rows:
            writer.writerow({k:round(float(v),5) if isinstance(v,(float,np.floating)) else v
                             for k,v in r.items()})
    for v in VERSIONS[1:]:
        for key in ('single','far','pack3','ehp','boss_seconds','late3','late6'):
            data = [r[key+'_ratio'] for r in rows if r['version']==v]
            print(v,key,*(round(fn(data),3) for fn in (min,median,max)))
