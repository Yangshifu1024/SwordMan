use super::*;

#[test]
fn indexed_ribbon_preserves_gradient_winding_and_neighboring_layers() {
    let mut paint = Paint::default();
    let [a, b, c, d] = [Vec3::ZERO, Vec3::X, Vec3::ONE, Vec3::Y];
    let from = fade(CYAN, 0.04);
    let to = fade(CYAN, 0.68);
    paint.tri([a, c, d], GOLD);
    paint.ribbon([a, b, c, d], from, to);
    paint.quad([d, c, b, a], WHITE);
    assert_eq!(paint.positions.len(), 3 + 4 + 4);
    assert_eq!(
        paint.expanded().collect::<Vec<_>>(),
        vec![
            (a, GOLD),
            (c, GOLD),
            (d, GOLD),
            (a, from),
            (b, from),
            (c, to),
            (a, from),
            (c, to),
            (d, to),
            (d, WHITE),
            (c, WHITE),
            (b, WHITE),
            (d, WHITE),
            (b, WHITE),
            (a, WHITE),
        ]
    );
}

#[test]
fn trail_uses_each_poses_actual_tip_and_breaks_on_turn_or_travel() {
    use crate::input::SlotInput;
    for detail in [false, true] {
        let mut hero = Hero::default();
        let mut input = [SlotInput::default(); 3];
        input[0].pressed = true;
        hero.combat.read(input, false, [Strike::Light; 3]);
        let mut p = Progress::default();
        for _ in 0..5 {
            hero.combat.begin(false, &p, false);
            hero.resolve(&mut []);
        }
        let origin = Vec3::Y * 8.;
        let mut trail = Trail::default();
        let mut draw = |hero: &Hero, p: &Progress, angle: f32| {
            let grip = GlobalTransform::from(
                Transform::from_translation(origin).with_rotation(Quat::from_rotation_y(angle)),
            );
            let mut b = Paint {
                detail,
                ..default()
            };
            b.sword(
                hero,
                Scene::default(),
                hero.feet(1.),
                &mut trail,
                Some(&grip),
                p,
            );
            b.expanded()
                .map(|(p, _)| p)
                .filter(|v| v.y > 5.)
                .collect::<Vec<_>>()
        };
        assert!(draw(&hero, &p, 0.).is_empty());
        let first = origin + Vec3::X * crate::outfit::tip(p.look());
        p.level = 200;
        hero.combat.begin(false, &p, false);
        hero.resolve(&mut []);
        let a = 0.63;
        let points = draw(&hero, &p, a);
        let last = origin + Quat::from_rotation_y(a) * Vec3::X * crate::outfit::tip(p.look());
        for edge in [first, last] {
            assert!(points.iter().any(|v| v.distance(edge) < 1e-4));
        }
        hero.combat.face = Vec2::NEG_X;
        assert!(draw(&hero, &p, 2.).is_empty());
        hero.combat.begin(false, &p, false);
        hero.resolve(&mut []);
        hero.placement += 1;
        assert!(draw(&hero, &p, 3.).is_empty());
    }
}

#[test]
fn every_cut_stays_inside_its_sector_on_both_sides_of_every_grade() {
    use crate::{combat::in_sector, input::SlotInput};
    let face = Vec2::from_angle(0.73);
    for threshold in crate::progression::SKILL_LEVELS.into_iter().skip(1) {
        for level in [threshold - 1, threshold] {
            let p = Progress { level, ..default() };
            for kind in Strike::ALL.into_iter().filter(|k| *k != Strike::Plunge) {
                // Isolate each individual clip, including the middle cuts.
                // The integration preview tests the real combo transitions.
                let mut hero = Hero::default();
                hero.combat.face = face;
                let mut keys = [SlotInput::default(); 3];
                keys[kind.slot()].pressed = true;
                hero.combat.read(keys, false, [kind; 3]);
                hero.combat.begin(false, &p, false);
                let skill = kind.skill(&p);
                for frame in 0..kind.data().end + 4 {
                    hero.resolve(&mut []);
                    let s = hero.combat.swing.as_ref().unwrap();
                    assert_eq!((s.kind, s.frame(), s.skill), (kind, frame, skill));
                    for detail in [false, true] {
                        let mut b = Paint {
                            detail,
                            ..default()
                        };
                        b.sector(s, Vec3::ZERO, face);
                        if kind == Strike::Dash && skill.tier > 0 && frame < DASH_END {
                            assert!(b.positions.is_empty());
                            continue;
                        }
                        assert_eq!(b.positions.len(), b.colors.len());
                        let mut farthest = 0.0_f32;
                        for (v, _) in b.expanded() {
                            assert!(v.is_finite());
                            assert!(
                                in_sector(v.xz(), face, skill.reach + 1e-4, skill.degrees),
                                "Lv.{level} {kind:?} frame {frame} at {v:?}"
                            );
                            farthest = farthest.max(v.xz().length());
                        }
                        assert!((farthest - skill.reach).abs() < 1e-4);
                    }
                }
            }
        }
    }
}

#[test]
fn path_stops_at_landing_even_with_a_zero_length_or_vertical_sweep() {
    for i in 0..8 {
        let dir = Vec2::from_angle(i as f32 * TAU / 8.);
        let end = flat(dir) * 0.28;
        let mut b = Paint::default();
        b.slipstream(&[Vec3::ZERO, end, end, end + Vec3::Y], 6, DASH_END);
        assert!(!b.positions.is_empty());
        assert_eq!(b.positions.len(), b.colors.len());
        for (p, _) in b.expanded() {
            assert!(p.is_finite());
            assert!((-0.0001..=0.2801).contains(&p.xz().dot(dir)));
            assert!(p.xz().perp_dot(dir).abs() <= PATH_HALF_WIDTH + 0.0001);
        }
    }
}

#[test]
fn the_visible_wave_uses_the_frozen_radius_for_its_entire_lifetime() {
    for level in crate::progression::SKILL_LEVELS {
        let mut progress = Progress { level, ..default() };
        if level > 1 {
            progress.qigong[14] = 20;
        }
        let skill = Strike::Plunge.skill(&progress);
        let impact = Impact {
            origin: vec3(-4., 2., 8.),
            skill,
            center_bonus: skill.tier == 6,
        };
        for detail in [false, true] {
            for age in 0..28 {
                let mut b = Paint {
                    detail,
                    ..default()
                };
                b.shock(impact, age);
                assert_eq!(b.positions.len(), b.colors.len());
                let mut farthest = 0.0_f32;
                for (p, _) in b.expanded() {
                    assert!(p.is_finite());
                    farthest = farthest.max((p - impact.origin).xz().length());
                }
                assert!((farthest - skill.reach).abs() < 0.0001);
            }
        }
    }
}
