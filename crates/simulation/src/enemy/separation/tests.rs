use super::*;
use crate::{character::CharacterId, combat::Combat, enemy::Target};
use std::{hint::black_box, time::Instant};

// The pre-index algorithm, including its precise floating-point order.
fn original(mobs: &[Demon], i: usize) -> Vec2 {
    let m = &mobs[i];
    let mut separation = Vec2::ZERO;
    for other in mobs {
        if other.hp == 0 || (other.pos.y - m.pos.y).abs() > 1. {
            continue;
        }
        let v = (m.pos - other.pos).xz();
        separation += v.normalize_or_zero() * (1.56 - v.length()).max(0.) * 5.;
    }
    separation
}

fn bits(v: Vec2) -> [u32; 2] {
    v.to_array().map(f32::to_bits)
}

// Keep local density independent of population. Jitter creates contacts and
// deliberately leaves actors on both sides of negative cell boundaries.
fn actors(n: usize) -> Vec<Demon> {
    let width = n.isqrt().max(1);
    (0..n)
        .map(|i| {
            let x = (i % width) as f32 - 0.5 * width as f32;
            let z = (i / width) as f32 - 0.5 * width as f32;
            let jitter = ((i * 37 % 17) as f32 - 8.) * 0.013;
            Demon::new(x * 1.35 + jitter, z * 1.35 - jitter, 100, 0)
        })
        .collect()
}

#[test]
fn ordered_forces_match_after_relocation_respawn_and_reordering() {
    let mut grid = Neighbors::default();
    for n in [4, DIRECT, DIRECT + 1, 93, 246, 1000, 9300, 17] {
        let mut mobs = actors(n);
        for (i, m) in mobs.iter_mut().enumerate() {
            if i % 11 == 0 {
                m.hp = 0;
            }
            if i % 13 == 0 {
                m.pos.y = 1.75;
            }
            if i % 5 == 0 {
                m.pos.x += 256.;
            } // distant actors can hash to the same cell
        }
        for pass in 0..2 {
            if pass == 1 {
                mobs.reverse();
                mobs[0] = Demon::new(-2., -2., 100, 0);
            }
            grid.rebuild(&mobs);
            for i in 0..n {
                if mobs[i].hp == 0 {
                    continue;
                }
                // Full comparison up to 1000. Sample the large table in
                // routine tests and check every actor in the opt-in timing run.
                if n <= 1000 || i % 101 == 0 {
                    assert_eq!(
                        bits(grid.force(i)),
                        bits(original(&mobs, i)),
                        "n={n} pass={pass} i={i}"
                    );
                }
                let pos = mobs[i].pos + vec3(2.03, if i % 7 == 0 { 1.1 } else { 0. }, -0.04);
                mobs[i].pos = pos;
                grid.moved(i, pos);
            }
        }
    }
}

#[test]
fn exact_height_radius_overlap_and_inactive_neighbors_follow_the_old_rules() {
    let mut mobs = crate::enemy::Arena::wild(crate::scene::Region::Chama).mobs;
    assert!(mobs.len() > DIRECT);
    for m in &mut mobs {
        m.hp = 0;
    }
    let anchor = vec3(-2., 0., -2.);
    mobs[0].pos = anchor;
    mobs[0].hp = 1;
    mobs[1].hp = 1;
    mobs[1].home.as_mut().unwrap().active = false;
    let mut grid = Neighbors::default();
    grid.rebuild(&mobs);
    for delta in [
        Vec3::ZERO,
        vec3(0.3, 1., 0.),
        vec3(0.3, 1_f32.next_up(), 0.),
        Vec3::X * RADIUS.next_down(),
        Vec3::X * RADIUS,
        Vec3::X * RADIUS.next_up(),
        vec3(-0.31, -1., -0.13),
        vec3(-0.31, -1_f32.next_up(), -0.13),
    ] {
        mobs[1].pos = anchor + delta;
        grid.moved(1, mobs[1].pos);
        assert_eq!(bits(grid.force(0)), bits(original(&mobs, 0)), "{delta:?}");
    }
}

#[test]
fn pursuit_velocity_is_bit_exact_for_ground_air_and_control_states() {
    let make = || {
        let mut mobs = actors(246);
        for (i, m) in mobs.iter_mut().enumerate() {
            m.pos *= 0.36;
            match i % 11 {
                0 => m.hp = 0,
                1 => m.stagger = 7,
                2 => m.hang = 3,
                3 => m.windup = 8,
                4 => m.grounded = false,
                5 => m.rest = 4,
                6 => m.slow = 10,
                _ => (),
            }
        }
        mobs
    };
    let (mut old, mut new) = (make(), make());
    let mut combat = Combat::default();
    let mut targets = [Target {
        id: CharacterId(1),
        pos: vec3(14., 0., 8.),
        combat: &mut combat,
    }];
    let mut grid = Neighbors::default();
    let mut changed = 0;
    for _ in 0..8 {
        grid.rebuild(&new);
        for i in 0..old.len() {
            let force = original(&old, i);
            old[i].advance(&mut targets, force);
            new[i].advance_with(&mut targets, || grid.force(i));
            assert_eq!(
                old[i].vel.to_array().map(f32::to_bits),
                new[i].vel.to_array().map(f32::to_bits),
                "i={i}"
            );
            if old[i].hp == 0 {
                continue;
            }
            changed += usize::from(old[i].vel.xz() != Vec2::ZERO);
            for m in [&mut old[i], &mut new[i]] {
                m.pos += m.vel / 60.;
            }
            grid.moved(i, new[i].pos);
        }
    }
    assert!(changed > 0);
}

// No rendering, attack resolution, Avian sweeps or sleeping actors. This
// measures only one ordered neighborhood sweep and position maintenance;
// it cannot establish a game capacity or a frame-time budget.
#[test]
#[ignore = "isolated neighbor CPU timing, use --release --nocapture --test-threads=1"]
fn neighborhood_benchmark() {
    println!("actors,sweeps_per_sample,legacy_us,optimized_us,local_speedup");
    for n in [4, 93, 246, 1000, 9300] {
        let mut mobs = actors(n);
        let first: Vec<_> = mobs.iter().map(|m| m.pos).collect();
        let second: Vec<_> = first
            .iter()
            .enumerate()
            .map(|(i, &p)| p + vec3(if i % 2 == 0 { 0.04 } else { -0.04 }, 0., 0.025))
            .collect();
        let mut grid = Neighbors::default();
        grid.rebuild(&mobs);
        for i in 0..n {
            assert_eq!(bits(grid.force(i)), bits(original(&mobs, i)));
            grid.moved(i, second[i]);
            mobs[i].pos = second[i];
        }
        let rounds = (4_000_000usize / (n * n)).clamp(1, 2000);
        let mut measure = |indexed: bool| {
            for (m, &p) in mobs.iter_mut().zip(&first) {
                m.pos = p;
            }
            let start = Instant::now();
            for frame in 0..rounds {
                let dest = if frame % 2 == 0 { &second } else { &first };
                if indexed {
                    grid.rebuild(&mobs);
                    for i in 0..n {
                        black_box(grid.force(i));
                        mobs[i].pos = dest[i];
                        grid.moved(i, dest[i]);
                    }
                } else {
                    for i in 0..n {
                        black_box(original(&mobs, i));
                        mobs[i].pos = dest[i];
                    }
                }
            }
            black_box(&mobs);
            start.elapsed().as_secs_f64() * 1e6 / rounds as f64
        };
        let mut baseline = [0.; 3];
        let mut optimized = [0.; 3];
        for k in 0..3 {
            baseline[k] = measure(false);
            optimized[k] = measure(true);
        }
        baseline.sort_by(f64::total_cmp);
        optimized.sort_by(f64::total_cmp);
        println!(
            "{n},{rounds},{:.3},{:.3},{:.2}",
            baseline[1],
            optimized[1],
            baseline[1] / optimized[1]
        );
    }
}
