//! Paired mobile packs. Only the initial loadout and spawn layout are scripted.
//! No potion, movement or attack commands are injected after starting the pilot.
use super::*;
use crate::{
    character::School,
    enemy::{Arena, Demon},
    wild::Kind,
};
use std::{collections::BTreeSet, fmt::Write};

#[test]
#[ignore = "720 live field encounters at 60 Hz"]
fn archer_field_comparison() {
    let region = Region::Chama;
    let spawn = vec2(0., 14.);
    let mut rows = String::from(
        "school,level,forge,layout,repeat,ticks,kills,strikes,hits,net_hp_lost,doses,xp,cleared\n",
    );
    for school in [
        School::Swordsman,
        School::Archer,
        School::Umbrella,
        School::Embroiderer,
    ] {
        let (mut profile, _, _) = super::super::auto_long::setup(region, 10);
        profile.school = school;
        profile.progress.school = school;
        profile.weapon = school.starter(WeaponId(1));
        profile.life = profile.progress.stats().max_life;
        let mut run = Hunt::from_profile(&format!("paired-{school:?}"), profile, spawn);
        for level in [1, 30, 60, 100, 150, 200] {
            let enhancement = (level / 2) as u8;
            let mut progress = Progress {
                school,
                level,
                enhancement,
                ..default()
            };
            for group in [[0, 2, 4, 5, 9, 13, 14, 15].as_slice(), &[1, 3, 6, 8]] {
                for _ in 0..20 {
                    for &index in group {
                        if progress.points() > 0 {
                            progress.train(index).unwrap();
                        }
                    }
                }
            }
            assert_eq!(progress.points(), 0);
            for (name, offsets) in [
                ("one", [vec2(0., 6.)].as_slice()),
                ("line", &[vec2(0., 4.), vec2(0., 5.), vec2(0., 6.)]),
                ("fan", &[vec2(-3., 4.), vec2(0., 6.), vec2(3., 4.)]),
            ] {
                for repeat in 0..10 {
                    let mut hero = Hero::field(region, spawn);
                    hero.combat.life = progress.stats().max_life;
                    for _ in 0..repeat * 7 {
                        hero.combat.roll(0.);
                    }
                    let quick = crate::balance::medicine(level);
                    let mut bag = Bag {
                        auto: 50,
                        quick,
                        ..default()
                    };
                    bag.grant(0, &[Stack::new(quick, 10)]).unwrap();
                    let mut pilot = Pilot::default();
                    pilot.toggle();
                    run.app.world_mut().entity_mut(run.player).insert((
                        hero,
                        progress.clone(),
                        bag,
                        pilot,
                        Journal::default(),
                    ));
                    let mut arena = Arena::default();
                    for delta in offsets {
                        let pos = region.origin().xz() + spawn + *delta;
                        let mut mob = Demon::new(pos.x, pos.y, Kind::Wolf.rank().life(level), 0);
                        mob.kind = Kind::Wolf;
                        mob.level = level;
                        mob.armor = i32::from(level);
                        arena.mobs.push(mob);
                    }
                    *run.app
                        .world_mut()
                        .resource_mut::<Arenas>()
                        .get_mut(Scene::Field(region)) = arena;
                    let mut launches = BTreeSet::new();
                    let mut landed = BTreeSet::new();
                    let mut lost = 0;
                    for _ in 0..1200 {
                        let before = run.get::<Hero>().combat.life;
                        run.step();
                        let c = &run.get::<Hero>().combat;
                        lost += (before - c.life).max(0);
                        if let Some(b) = &c.bow
                            && b.last_shot > 0
                        {
                            launches.insert(b.last_shot);
                        }
                        if let Some(a) = c.silk.as_ref().and_then(|s| s.action) {
                            let start = c.tick - u64::from(a.age);
                            launches.insert(start);
                            if !c.damage_log.is_empty() {
                                landed.insert(start);
                            }
                        }
                        if let Some(r) = &c.rain {
                            if let Some(a) = r.action {
                                let start = c.tick - u64::from(a.age);
                                launches.insert(start);
                                if a.slot != 1 && !c.damage_log.is_empty() {
                                    landed.insert(start);
                                }
                            }
                            if let Some(f) = &r.flight
                                && !c.damage_log.is_empty()
                            {
                                landed.insert(f.start - 8);
                            }
                        }
                        if let Some(s) = &c.swing {
                            launches.insert(s.started_at);
                            if s.has_hit() {
                                landed.insert(s.started_at);
                            }
                        }
                        if run.pilot().stats.kills == offsets.len() as u64
                            || c.life <= 0
                            || !run.pilot().enabled()
                        {
                            break;
                        }
                    }
                    let s = run.pilot().stats;
                    let hits = run
                        .get::<Hero>()
                        .combat
                        .bow
                        .as_ref()
                        .map_or(landed.len(), |b| b.hits as usize);
                    let cleared = s.kills == offsets.len() as u64;
                    writeln!(rows,"{school:?},{level},{enhancement},{name},{repeat},{},{},{},{hits},{lost},{},{},{cleared}",s.ticks,s.kills,launches.len(),s.doses,s.xp).unwrap();
                    assert!(
                        cleared && s.ticks > 0 && hits <= launches.len() && !launches.is_empty(),
                        "{school:?} {level} {name} {}",
                        run.pilot().status()
                    );
                }
            }
        }
    }
    if let Some(dir) = std::env::var_os("SWORDMAN_RECORD_ARCHER") {
        std::fs::write(std::path::Path::new(&dir).join("encounters.csv"), rows).unwrap();
    }
}
