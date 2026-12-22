use super::*;
use std::{hint::black_box, time::Instant};

// Preserve the original ordering of history checks, geometry and insertion.
fn previous(a: &mut Swing, m: &Demon, delta: Vec3, face: Vec2) -> Option<Contact> {
    let was = a.hits.get(&m.id()).copied();
    if m.hp == 0 || was == Some(Contact::Strike) || !a.connects(delta, face, m) {
        return None;
    }
    a.hits.insert(m.id(), Contact::Strike);
    Some(was.unwrap_or(Contact::Strike))
}

fn swing(kind: Strike, level: u16) -> Swing {
    let mut c = Combat::default();
    let p = Progress { level, ..default() };
    let mut input = [SlotInput::default(); 3];
    input[Light.slot()].pressed = true;
    c.read(input, false, [Light, Heavy, Dash]);
    c.begin(false, &p, false);
    let mut a = c.swing.unwrap();
    a.kind = kind;
    a.skill = kind.skill(&p);
    a.t = if kind == Dash && a.skill.tier > 0 {
        DASH_END
    } else {
        kind.data().start
    };
    a
}

#[test]
fn strike_history_matches_linear_decisions_across_all_forms_and_lives() {
    for kind in Strike::ALL {
        for level in [1, 30, 60, 90, 120, 150, 180] {
            let mut a = swing(kind, level);
            let mut reference = swing(kind, level);
            let mut mobs: Vec<_> = (0..257)
                .map(|i| {
                    let p = Vec2::from_angle(i as f32 * 0.0723) * (i % 23) as f32 * 0.22;
                    let mut m = Demon::new(p.x, p.y, 100, 0);
                    m.pos.y = (i % 8) as f32 * 0.4 - 1.2;
                    if i % 17 == 0 {
                        m.hp = 0;
                    }
                    if kind == Dash && i % 3 == 0 {
                        a.hits.insert(m.id(), Contact::Path);
                        reference.hits.insert(m.id(), Contact::Path);
                    }
                    m
                })
                .collect();
            for frame in a.t..kind.data().end {
                a.t = frame;
                reference.t = frame;
                let face = Vec2::from_angle(frame as f32 * 0.33);
                for m in &mobs {
                    assert_eq!(
                        a.strike(m, m.pos, face),
                        previous(&mut reference, m, m.pos, face)
                    );
                }
                assert_eq!(a.hits, reference.hits);
                mobs.reverse();
                mobs[3] = Demon::new(face.x, face.y, 100, 0);
            }
        }
    }
}

#[test]
fn first_air_contact_slows_once_and_reordering_never_repeats_the_hit() {
    let mut h = Hero::default();
    h.combat.swing = Some(swing(Air1, 90));
    h.velocity = vec3(10., 5., 0.);
    let mut mobs: Vec<_> = (0..257).map(|_| Demon::new(1., 0., 99999, 0)).collect();
    h.resolve(&mut mobs);
    assert_eq!(h.velocity, vec3(3.5, 0., 0.));
    assert_eq!(
        (h.combat.chain, h.combat.hang, h.combat.stop),
        (257, HANG, 2)
    );
    let hp = mobs[0].hp;
    assert!(hp < 99999);
    mobs.reverse();
    h.resolve(&mut mobs);
    assert_eq!(h.combat.chain, 257);
    assert!(mobs.iter().all(|m| m.hp == hp));
}

// Time only candidate filtering and contact history across a full window,
// including repeated active frames. Movement, damage and rendering are excluded.
#[test]
#[ignore = "Release-only microbenchmark, not in-game capacity"]
fn contact_cost() {
    fn measure(
        mut a: Swing,
        mobs: &[Demon],
        repeats: u32,
        hit: impl Fn(&mut Swing, &Demon, Vec3, Vec2) -> Option<Contact>,
    ) -> (usize, f64) {
        let mut hits = 0;
        let start = Instant::now();
        for _ in 0..repeats {
            a.hits.clear();
            for frame in Light.data().start..Light.data().end {
                a.t = frame;
                for m in black_box(mobs) {
                    hits += usize::from(hit(&mut a, m, m.pos, Vec2::X).is_some());
                }
            }
        }
        (
            black_box(hits),
            start.elapsed().as_secs_f64() * 1e9 / repeats as f64,
        )
    }
    for (size, repeats) in [(93, 5000), (4096, 100)] {
        for stride in [1, 53] {
            let mobs: Vec<_> = (0..size)
                .map(|i| {
                    let x = if i % stride == 0 { 1. } else { 12. };
                    Demon::new(x, 0., 100, 0)
                })
                .collect();
            let (old, before) = measure(swing(Light, 90), &mobs, repeats, previous);
            let (new, after) = measure(swing(Light, 90), &mobs, repeats, Swing::strike);
            assert_eq!(old, new);
            println!(
                "headless contacts mobs={size} stride={stride} hits={} repeats={repeats} old_ns={before:.1} new_ns={after:.1} ratio={:.2}",
                new / repeats as usize,
                before / after
            );
        }
    }
}
