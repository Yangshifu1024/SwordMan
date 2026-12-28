use super::*;
use crate::progression::Progress;

#[test]
fn puppeteer_keeps_committed_areas_and_has_walkable_gaps() {
    use Pattern::*;
    for (life, plan) in [
        (3600, &[FlagLine][..]),
        (1900, &[BellLeft, BellRight][..]),
        (900, &[Wheel, Outside][..]),
    ] {
        let (mut b, mut c) = duel(150);
        b.kind = Kind::Puppeteer;
        b.hp = life;
        b.level = 150;
        for &pattern in plan {
            for _ in 0..=b.rest {
                frame(&mut b, &mut c, Vec2::X * 2.5);
            }
            assert_eq!(b.sequence.pattern, pattern);
            let face = b.face;
            let safe = match pattern {
                Wheel => Vec2::X * 4.,
                Outside => Vec2::X,
                _ => Vec2::Y * 2.,
            };
            let before = c.life;
            b.hp = 1;
            for _ in 0..b.charge() {
                frame(&mut b, &mut c, safe);
                assert_eq!(b.face, face);
                assert_eq!(b.sequence.pattern, pattern);
            }
            assert_eq!(c.life, before);
            assert!(b.rest >= pattern.attack().recovery);
            b.hp = life;
        }
    }
}
#[test]
fn arbiter_keeps_committed_areas_and_has_walkable_gaps() {
    use Pattern::*;
    for (life, plan) in [
        (3600, &[Decree][..]),
        (1900, &[ScaleLeft, ScaleRight][..]),
        (900, &[OuterSky, InnerSky][..]),
    ] {
        let (mut b, mut c) = duel(200);
        b.kind = Kind::Arbiter;
        b.hp = life;
        b.level = 200;
        for &pattern in plan {
            for _ in 0..=b.rest {
                frame(&mut b, &mut c, Vec2::X * 2.5);
            }
            assert_eq!(b.sequence.pattern, pattern);
            let face = b.face;
            let safe = match pattern {
                InnerSky => Vec2::X * 4.,
                OuterSky => Vec2::X,
                _ => Vec2::Y * 2.,
            };
            let before = c.life;
            b.hp = 1;
            for _ in 0..b.charge() {
                frame(&mut b, &mut c, safe);
                assert_eq!(b.face, face);
                assert_eq!(b.sequence.pattern, pattern);
            }
            assert_eq!(c.life, before);
            assert!(b.rest >= pattern.attack().recovery);
            b.hp = life;
        }
    }
}
fn duel(level: u16) -> (Demon, Combat) {
    let mut monster = Demon::new(0., 0., 3600, 0);
    monster.kind = Kind::Boss;
    monster.level = 50;
    let mut combat = Combat::default();
    let progress = Progress { level, ..default() };
    combat.begin(false, &progress, false);
    combat.life = progress.stats().max_life;
    (monster, combat)
}
fn frame(b: &mut Demon, c: &mut Combat, p: Vec2) {
    b.advance(
        &mut [Target {
            id: CharacterId(1),
            pos: vec3(p.x, 0., p.y),
            combat: c,
        }],
        Vec2::ZERO,
    );
}
#[test]
fn approach_dodge_and_miss_leave_a_counter_window_at_all_three_levels() {
    for level in [30, 40, 50] {
        for (hp, pattern, evade) in [
            (3600, Pattern::Split, vec2(1., 1.6)),
            (2100, Pattern::Tide, Vec2::X),
            (900, Pattern::Cross, Vec2::NEG_X),
        ] {
            for dodge in [true, false] {
                let (mut b, mut c) = duel(level);

                let before = c.life;
                b.hp = hp;
                frame(&mut b, &mut c, Vec2::X * 7.);
                assert_eq!(b.windup, 0);
                frame(&mut b, &mut c, Vec2::X * 2.35);
                assert_eq!(b.sequence.pattern, pattern);
                let active = b.charge();
                b.hp = 800;
                for _ in 0..active {
                    frame(&mut b, &mut c, if dodge { evade } else { Vec2::X * 2.35 });
                    assert_eq!(b.sequence.pattern, pattern);
                }
                assert_eq!(c.life == before, dodge, "{level} {pattern:?}");
                assert!(b.rest >= pattern.attack().recovery);
            }
        }
    }
}
#[test]
fn gates_follow_the_committed_warning_through_phase_changes() {
    use Pattern::*;
    for (life, pattern, evade) in [
        (3600, Gate, Vec2::NEG_X),
        (2100, Wave, Vec2::X),
        (1000, Ratchet, Vec2::NEG_X),
    ] {
        for dodge in [false, true] {
            let (mut b, mut c) = duel(100);
            b.kind = Kind::SunLord;
            b.level = 100;
            b.hp = life;
            let before = c.life;
            frame(&mut b, &mut c, Vec2::X * 2.52);
            assert_eq!(b.sequence.pattern, pattern);
            assert_eq!(b.windup, pattern.attack().charge);
            let face = b.face;
            b.hp = 620;
            for _ in 0..b.charge() {
                frame(&mut b, &mut c, if dodge { evade } else { Vec2::X * 2.52 });
                assert_eq!(b.sequence.pattern, pattern);
                assert_eq!(b.face, face);
            }
            assert_eq!(before == c.life, dodge, "{pattern:?}");
            assert_eq!(b.rest, pattern.attack().recovery);
        }
    }
}

#[test]
fn gate_sequences_alternate_reachable_attacks_and_reward_side_steps() {
    use Pattern::*;
    for (life, plan) in [
        (3600, &[Gate, Ray][..]),
        (2100, &[Wave, Ray, Gate][..]),
        (1000, &[Ratchet, Seal, Wave, Gate][..]),
    ] {
        let (mut b, mut c) = duel(100);
        b.kind = Kind::SunLord;
        b.level = 100;
        b.hp = life;
        let before = c.life;
        for &pattern in plan.iter().chain(&plan[..1]) {
            for _ in 0..=b.rest {
                frame(&mut b, &mut c, Vec2::X * 2.52);
            }
            assert_eq!(b.sequence.pattern, pattern);
            let safe = match pattern.attack().area {
                Area::Sector(_) => Vec2::NEG_X,
                Area::Ring(_) => Vec2::X,
                Area::Drop(_) | Area::Lane(_) => Vec2::Y * 1.75,
            };
            for _ in 0..b.charge() {
                frame(&mut b, &mut c, safe);
            }
            assert_eq!(c.life, before);
            if pattern == Seal {
                assert!(b.rest >= 100);
            }
        }
    }
}

#[test]
fn combo_locks_its_second_warning_and_then_exposes_the_boss() {
    let (mut b, mut c) = duel(50);
    b.hp = 720;
    frame(&mut b, &mut c, Vec2::X);
    for _ in 0..b.charge() {
        frame(&mut b, &mut c, Vec2::NEG_X);
    }
    for _ in 0..=b.rest {
        frame(&mut b, &mut c, Vec2::X);
    }
    assert_eq!(b.sequence.pattern, Pattern::Finish);
    for _ in 0..b.charge() {
        frame(&mut b, &mut c, Vec2::Y);
    }
    assert!(b.rest >= 90);
    assert_eq!(
        c.life,
        Progress {
            level: 50,
            ..default()
        }
        .stats()
        .max_life
    );
}
#[test]
fn unguarded_last_hit_defeats_the_player() {
    for level in [30, 40, 50] {
        let (mut b, mut c) = duel(level);
        c.life = 1;

        frame(&mut b, &mut c, Vec2::X);
        for _ in 0..b.charge() {
            frame(&mut b, &mut c, Vec2::X);
        }
        assert_eq!(c.life, 0);
    }
}

#[test]
fn bosses_keep_committed_windups_and_hits_never_shorten_recovery_windows() {
    for kind in [Kind::Boss, Kind::SunLord, Kind::Puppeteer, Kind::Arbiter] {
        let (mut b, mut c) = duel(200);
        b.kind = kind;
        b.level = 200;
        b.hp = 5000;
        for _ in 0..=b.rest {
            frame(&mut b, &mut c, Vec2::X * 2.3);
        }
        let windup = b.windup;
        let vel = b.vel;
        assert!(windup > 20, "{kind:?} expected telegraphed windup");
        for strike in [
            Strike::Heavy,
            Strike::Rising,
            Strike::Plunge,
            Strike::Air1,
        ] {
            b.hit(strike, Vec3::X, Vec2::NEG_X, 50, false);
            assert_eq!(b.windup, windup, "{kind:?} interrupted by {strike:?}");
            assert!(b.grounded && b.hang == 0 && b.vel == vel);
        }
    }

    let mut normal = Demon::new(0., 0., 1200, 0);
    normal.rest = 90;
    for strike in [Strike::Heavy, Strike::Rising, Strike::Air1] {
        normal.hit(strike, Vec3::X, Vec2::NEG_X, 40, false);
        assert!(
            normal.rest >= 90,
            "{strike:?} shortened recovery to {}",
            normal.rest
        );
    }
}
