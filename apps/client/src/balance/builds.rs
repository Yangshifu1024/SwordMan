//! Compare equal point budgets. Expected direct hits below do not include
//! cooldown, control, travel, pack size or player input.
use crate::{
    combat::Strike,
    progression::{MAX_RANK, Progress},
};

#[test]
fn specialization_preserves_each_builds_advantage_at_equal_cost() {
    let builds = [
        ("power", [0, 1]),
        ("critical", [2, 3]),
        ("defense", [4, 5]),
        ("reach", [12, 14]),
        ("combo", [15, 13]),
    ];
    for level in [40, 50, 100, 150, 200] {
        let mut result = Vec::new();
        for (label, pair) in builds {
            let mut p = Progress {
                level,
                enhancement: 20,
                ..Default::default()
            };
            for i in pair {
                for _ in 0..MAX_RANK {
                    p.train(i).unwrap();
                }
            }
            p.validate().unwrap();
            let stats = p.stats();
            let expected = |kind: Strike, n| {
                let form = kind.skill(&p);
                let bonus = form.bonus(kind, true, false);
                let hit = |crit| stats.damage(kind, level as i32, n, bonus, crit) as f32;
                (1. - stats.crit) * hit(false) + stats.crit * hit(true)
            };
            let single = expected(Strike::Light, 0);
            let chained = expected(Strike::Light, 10);
            let radius = Strike::Plunge.skill(&p).reach;
            let mitigation = stats.max_life as f32 * (100. + stats.defense as f32) / 105.;
            let wave = expected(Strike::Plunge, 0);
            eprintln!(
                "build Lv.{level} {label} points={} light={single:.1} chain={chained:.1} plunge={wave:.1} radius={radius:.2} ehp={mitigation:.1} crit={:.2}",
                p.spent(),
                stats.crit
            );
            result.push((single, chained, radius, mitigation, stats));
        }
        let [power, critical, defense, reach, combo] = result.as_slice() else {
            unreachable!()
        };
        assert!(power.0 > defense.0 && critical.0 > defense.0);
        assert!(critical.4.crit > power.4.crit && critical.4.crit_damage > power.4.crit_damage);
        assert!(defense.3 > power.3 && reach.2 > power.2);
        assert!(combo.1 > combo.0 && combo.4.attack_speed > power.4.attack_speed);
    }
}

#[test]
fn total_costs_and_level_boundaries_are_monotone() {
    let mut total = 0;
    let mut last = 0;
    for level in 1..crate::progression::MAX_LEVEL {
        let p = Progress {
            level,
            ..Default::default()
        };
        let xp = p.needed();
        assert!(xp > last);
        last = xp;
        total += xp;
        if [15, 50, 100, 150, 200].contains(&(level + 1)) {
            eprintln!("threshold level={} cumulative_xp={total}", level + 1);
        }
    }
    let mut p = Progress::default();
    let (mut gold, mut sand) = (0, 0);
    while let Some((g, s)) = p.enhance_cost() {
        gold += g;
        sand += s;
        p.enhancement += 1;
    }
    assert_eq!(p.enhancement, 100);
    eprintln!("forge max cost={gold} sand={sand}");
}
