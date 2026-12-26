use super::*;

#[test]
#[ignore = "Fixed-step replay equivalence only. No window, never a capacity result."]
fn compare_replay() {
    use crate::character::{CharacterId, WeaponId};
    use std::io::{BufWriter, Write as _};
    let mut app = crate::tests::simulation();
    app.add_systems(
        Startup,
        (crate::town::simulation_colliders, crate::terrain::colliders),
    )
    .edit_schedule(FixedUpdate, |s| {
        s.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
    });
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    let w = app.world_mut();
    let id = CharacterId(1);
    let player = w.spawn(Character::swordsman(id, "试剑", WeaponId(1))).id();
    std::fs::create_dir_all("target/perf").unwrap();
    let mut out = BufWriter::new(std::fs::File::create("target/perf/fight-state.bin").unwrap());
    for n in [0, 1, 36, 93, 144, wild::CAPACITY_LIMIT] {
        let p = Progress {
            level: 100,
            enhancement: 50,
            ..default()
        };
        let mut h = Hero::field(Chama, wild::STATION);
        h.combat.life = p.stats().max_life;
        let initial = h.combat.life;
        w.entity_mut(player).insert((
            h,
            p,
            Visit {
                scene: FIELD,
                ..default()
            },
            InputCursor::default(),
        ));
        *w.resource_mut::<Arenas>().get_mut(FIELD) = wild::capacity(n);
        let mut elapsed = std::time::Duration::ZERO;
        let mut states = Vec::<u32>::with_capacity((n + 1) * 8 * END as usize);
        for tick in 0..END {
            w.resource_mut::<InputQueue>().submit(PlayerCommand {
                actor: id,
                sequence: tick + 1,
                actions: replay(tick),
            });
            let mut clock = w.resource_mut::<Time<Fixed>>();
            let dt = clock.timestep();
            clock.advance_by(dt);
            let now = Instant::now();
            w.run_schedule(FixedUpdate);
            if tick >= WARM {
                elapsed += now.elapsed();
            }
            let h = w.get::<Hero>(player).unwrap();
            states.extend(h.feet(1.).to_array().map(f32::to_bits));
            states.extend([
                h.combat.life as u32,
                h.combat.tick as u32,
                h.combat.stop.into(),
                h.combat.chain.into(),
            ]);
            let arena = w.resource::<Arenas>().get(FIELD);
            assert_eq!(arena.remaining(), n);
            for m in &arena.mobs {
                states.extend(m.pos.to_array().map(f32::to_bits));
                states.extend(m.face.to_array().map(f32::to_bits));
                states.extend([
                    m.hp as u32,
                    m.windup.into(),
                    m.flash.into(),
                    m.slash.into(),
                    m.stagger.into(),
                ]);
            }
        }
        let hero = w.get::<Hero>(player).unwrap();
        let incoming = initial - hero.combat.life;
        let arena = w.resource::<Arenas>().get(FIELD);
        let damage: i32 = arena.mobs.iter().map(|m| m.max - m.hp).sum();
        eprintln!(
            "replay N={n} total_us={} damage={damage} life_loss={incoming}",
            elapsed.as_micros()
        );
        assert!(n == 0 || damage > 0 && incoming > 0);
        for value in states {
            out.write_all(&value.to_le_bytes()).unwrap();
        }
    }
    out.flush().unwrap();
}
