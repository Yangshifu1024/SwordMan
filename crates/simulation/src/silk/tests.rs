use super::*;
use crate::character::School;
fn wave() -> Vec<Demon> {
    [(-1.6, 2.), (1.4, 2.), (-2., 4.)]
        .into_iter()
        .map(|(x, z)| Demon::new(x, z, 500, 240))
        .collect()
}
fn run(s: &mut Silk, c: &mut Combat, mobs: &mut [Demon], at: Vec3, slot: usize, steps: usize) {
    let progress = Progress {
        school: School::Embroiderer,
        ..default()
    };
    for i in 0..steps {
        let mut keys = [SlotInput::default(); 3];
        keys[slot].pressed = i == 0;
        keys[slot].held = slot == 0;
        s.read(keys, Vec2::ONE.normalize());
        c.tick += 1;
        for cd in &mut c.cooldown {
            *cd = cd.saturating_sub(1);
        }
        c.face = Vec2::ONE.normalize();
        s.begin(c, false, &progress);
        if let Some(a) = s.action {
            a.strike(c, s, at, mobs, &|_, _| true);
        }
    }
}
#[test]
fn three_stitches_crossing_picks_up_exactly_one_extra_life() {
    for crossed in [false, true] {
        let (mut s, mut c) = (Silk::default(), Combat::default());
        let start = vec3(-2., 0., 0.);
        let mut mobs = wave();
        let ids = mobs.iter().map(Demon::id).collect::<Vec<_>>();
        mobs.reverse();
        run(&mut s, &mut c, &mut mobs, start, 0, 42);
        assert_eq!(s.pins.iter().map(|p| p.0).collect::<Vec<_>>(), ids);
        mobs.push(Demon::new(0.25, 1., 500, 240));
        let end = if crossed { vec3(1., 0., 0.) } else { start };
        if crossed {
            run(&mut s, &mut c, &mut mobs, end, 1, 16);
            assert_eq!(s.pins.len(), 3);
        }
        c.damage_log.clear();
        run(&mut s, &mut c, &mut mobs, end, 2, 8);
        assert_eq!(c.damage_log.len(), if crossed { 4 } else { 3 });
        assert_eq!(s.flower.is_some(), crossed);
        assert!(s.pins.is_empty());
        assert_eq!(mobs[3].hp < 500, crossed);
        if let Some((p, _)) = s.flower {
            assert!(p.xz().distance(vec2(-0.5, 2.)) < 0.001);
        }
    }
}
#[test]
fn no_phantom_flowers_at_tangencies_or_other_floors() {
    for points in [
        [Vec3::ZERO, Vec3::X, Vec3::X, Vec3::Z],
        [Vec3::ZERO, Vec3::X, Vec3::X * 2., Vec3::X * 3.],
        [Vec3::ZERO, Vec3::ZERO, Vec3::X, Vec3::Y],
        [-Vec3::X, Vec3::X, Vec3::Y - Vec3::Z, Vec3::Y + Vec3::Z],
    ] {
        assert!(knot(&points).is_none());
    }
    assert!(near(&[Vec3::ZERO, Vec3::X], Vec3::Y * 2., 0.5, |_, _| true).is_none());
    assert!(near(&[Vec3::ZERO, Vec3::X], Vec3::X * 0.5, 0.5, |_, _| false).is_none());
}
#[test]
fn single_target_ownership_overflow_and_respawn() {
    let mut mob = [Demon::new(2., 2., 1000, 200)];
    let (mut s, mut c) = (Silk::default(), Combat::default());
    run(&mut s, &mut c, &mut mob, Vec3::ZERO, 2, 1);
    assert_eq!(c.cooldown[2], 0);
    run(&mut s, &mut c, &mut mob, Vec3::ZERO, 0, 54);
    assert_eq!(s.pins.len(), 3);
    assert_eq!(s.pins[0].1, 20 + LIFE);
    let mut other = s.clone();
    c.damage_log.clear();
    run(&mut s, &mut c, &mut mob, Vec3::ZERO, 2, 8);
    assert_eq!(c.damage_log.len(), 1);
    assert!(s.pins.is_empty());
    assert_eq!(other.pins.len(), 3);
    mob[0] = Demon::new(2., 2., 1000, 200);
    other.trim(Vec3::ZERO, false, &mob, &|_, _| true);
    assert!(other.pins.is_empty());
}
#[test]
fn cuts_are_bounded_even_on_the_knot() {
    let mut mobs = wave();
    let (mut s, mut c) = (Silk::default(), Combat::default());
    for m in &mobs {
        s.pin(m.id(), 0);
    }
    for _ in 0..50 {
        mobs.push(Demon::new(-0.5, 2., 100, 0));
    }
    run(&mut s, &mut c, &mut mobs, Vec3::X, 2, 8);
    let ids: std::collections::HashSet<_> = c.damage_log.iter().map(|p| p.0).collect();
    assert_eq!(ids.len(), 6);
    assert_eq!(c.damage_log.len(), 6);
}
#[test]
fn ground_air_and_progression_share_identity() {
    let school = School::Embroiderer;
    let mut names = std::collections::HashSet::new();
    for level in crate::progression::SKILL_LEVELS {
        let p = Progress {
            school,
            level,
            ..default()
        };
        for (i, k) in school.definition().slots.iter().enumerate() {
            let air = k.technique().definition().airborne;
            assert!(air.aerial());
            assert_eq!(i, air.slot());
            assert_eq!(k.skill(&p), air.skill(&p));
            assert!(names.insert(k.skill(&p).name));
        }
    }
    assert_eq!(names.len(), 21);
}
#[test]
fn wall_severs_far_side_and_interrupt_does_not_extend_pins() {
    let mobs = wave();
    let mut s = Silk::default();
    for m in &mobs {
        s.pin(m.id(), 0);
    }
    s.trim(Vec3::ZERO, false, &mobs, &|a, b| !(a.x > 0. && b.x < 0.));
    assert_eq!(s.pins, vec![(mobs[2].id(), LIFE)]);
    let mut c = Combat::default();
    c.tick = LIFE - 1;
    let p = Progress {
        school: School::Embroiderer,
        ..default()
    };
    let mut keys = [SlotInput::default(); 3];
    keys[2].pressed = true;
    s.read(keys, Vec2::X);
    s.begin(&mut c, false, &p);
    assert!(s.action.is_some());
    s.interrupt(LIFE + 1);
    assert!(s.action.is_none() && s.pins.is_empty());
    assert_eq!(c.cooldown[2], 30);
}

#[test]
fn one_stitch_cannot_claim_more_than_three_bystanders() {
    let mut mobs: Vec<_> = (0..8)
        .map(|i| Demon::new(2. + i as f32 * 0.3, 0., 500, 200))
        .collect();
    let (mut s, mut c) = (Silk::default(), Combat::default());
    s.pin(mobs.last().unwrap().id(), 0);
    run(&mut s, &mut c, &mut mobs, Vec3::ZERO, 2, 8);
    assert_eq!(c.damage_log.len(), 4);
    assert!(mobs.last().unwrap().hp < 500);
    assert_eq!(mobs.iter().filter(|m| m.hp < 500).count(), 4);
}

#[test]
fn buffered_cut_wins_over_held_needle_and_freezes_only_expiry() {
    let (mut s, mut c) = (Silk::default(), Combat::default());
    let mut mobs = wave();
    run(&mut s, &mut c, &mut mobs, vec3(-2., 0., 0.), 0, 8);
    assert_eq!(s.pins.len(), 1);
    let p = Progress {
        school: School::Embroiderer,
        ..default()
    };
    let mut keys = [SlotInput::default(); 3];
    keys[0].held = true;
    keys[1].pressed = true;
    keys[2].pressed = true;
    s.read(keys, Vec2::X);
    s.pins[0].1 = c.tick + 6;
    for _ in 0..5 {
        c.tick += 1;
        s.begin(&mut c, false, &p);
    }
    assert_eq!(s.action.unwrap().slot, 2);
    assert_eq!(c.cooldown[1], 0);
    let mut leveled = p.clone();
    leveled.level = 180;
    for _ in 0..7 {
        c.tick += 1;
        s.begin(&mut c, false, &leveled);
    }
    assert_eq!(s.pins.len(), 1);
    assert_eq!(s.action.unwrap().tier, 0);
    mobs[0].hp = 0;
    s.trim(Vec3::ZERO, false, &mobs, &|_, _| true);
    assert!(s.pins.is_empty());
    c.damage_log.clear();
    s.action
        .unwrap()
        .strike(&mut c, &mut s, Vec3::ZERO, &mut mobs, &|_, _| true);
    assert!(c.damage_log.is_empty());
    assert!(s.flower.is_none());
}

#[test]
fn air_limits_are_reset_only_on_landing() {
    let p = Progress {
        school: School::Embroiderer,
        ..default()
    };
    let (mut s, mut c) = (Silk::default(), Combat::default());
    let mut starts = Vec::new();
    for t in 0..=140 {
        let mut keys = [SlotInput::default(); 3];
        keys[0].held = t < 60;
        keys[1].pressed = matches!(t, 60 | 96 | 140);
        s.read(keys, Vec2::X);
        c.tick += 1;
        for cd in &mut c.cooldown {
            *cd = cd.saturating_sub(1);
        }
        s.begin(&mut c, t < 140, &p);
        if let Some(a) = s.action
            && a.age == 0
        {
            starts.push((t, a.slot, a.index, a.air));
        }
    }
    assert_eq!(
        starts,
        [
            (0, 0, 0, true),
            (12, 0, 1, true),
            (25, 0, 2, true),
            (60, 1, 0, true),
            (140, 1, 0, false)
        ]
    );
}

#[test]
fn line_width_and_height_have_closed_edges_and_crossings_need_clearance() {
    let points = [Vec3::ZERO, Vec3::X * 3.];
    for (y, z, hit) in [(1.2, 0.45, true), (1.21, 0.45, false), (1.2, 0.451, false)] {
        assert_eq!(
            near(&points, vec3(1., y, z), 0.45, |_, _| true).is_some(),
            hit
        );
    }
    assert!(near(&points, Vec3::X, 0.45, |_, _| false).is_none());
}
