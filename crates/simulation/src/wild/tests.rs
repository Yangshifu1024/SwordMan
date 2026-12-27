use super::*;
use crate::{character::CharacterId, combat::Combat};
use std::collections::HashSet;
use std::f32::consts::TAU;

impl Home {
    fn choose(self, actors: &[Target<'_>], mobs: &[Demon], phase: f32) -> Option<Vec2> {
        // A blocked point stays pending. Never replace another life or warp a
        // player just to satisfy the nominal population count.
        (0..25)
            .map(|i| {
                let radius = 1.45 * ((i + 7) / 8) as f32;
                self.pos + Vec2::from_angle(phase + i as f32 * TAU / 8.) * radius
            })
            .find(|&candidate| self.valid(candidate, actors, mobs))
    }
}

impl Arena {
    pub(super) fn legacy(region: Region) -> Self {
        let mut arena = Arena::default();
        let mut alerts = Vec::new();
        let mut pack = |zone: u8, x: f32, z: f32, level: u16, count: usize, kinds: &[Kind]| {
            let group = alerts.len();
            alerts.push(false);
            for i in 0..count {
                let dir = Vec2::from_angle(i as f32 * TAU / count as f32);
                let radius = if count == 1 {
                    0.
                } else {
                    1.3 + count as f32 * 0.3
                };
                let mut home = Home {
                    region,
                    pos: vec2(x, z) + dir * radius,
                    pack: group,
                    zone,
                    chase: false,
                    guarded: false,
                    leader: false,
                    active: false,
                    wait: 0,
                };
                home.pos = home
                    .choose(&[], &arena.mobs, 0.)
                    .expect("invalid field spawn point");
                arena
                    .mobs
                    .push(home.spawn(home.pos, kinds[i % kinds.len()], level, i as u8 * 6));
            }
        };
        if region == Region::Chama {
            // 10 slope, 12 tea, 12 shed, 14 pines, 10 bridge, 12 reeds,
            // 12 outside the station, 8 inside. Elites have separate homes.
            pack(0, -20., 50., 1, 2, &[Wolf]);
            pack(0, -32., 41., 2, 3, &[Wolf]);
            pack(0, -9., 62., 3, 5, &[Wolf]);
            pack(1, -56., 59., 3, 3, &[Wolf]);
            pack(1, -68., 72., 4, 5, &[Fox, Wolf]);
            pack(1, -52., 81., 5, 4, &[Wolf, Fox]);
            pack(2, 15., 90., 5, 2, &[Bandit]);
            pack(2, 2., 77., 6, 5, &[Bandit]);
            pack(2, 7., 104., 7, 5, &[Bandit]);
            pack(3, 39., 73., 6, 4, &[Wolf, Bandit]);
            pack(3, 47., 88., 7, 5, &[Wolf, Bandit]);
            pack(3, 38., 104., 9, 5, &[Wolf, Bandit]);
            pack(4, -25., 135., 9, 3, &[Bandit, Bandit, Archer]);
            pack(4, -17., 120., 8, 4, &[Archer, Bandit]);
            pack(4, -35., 127., 10, 3, &[Bandit, Archer]);
            pack(5, 65., 128., 10, 2, &[Archer, Raider]);
            pack(5, 53., 118., 9, 5, &[Raider, Archer]);
            pack(5, 77., 134., 12, 5, &[Raider, Raider, Archer]);
            pack(6, -8., 174., 11, 6, &[Armored, Bandit, Bandit]);
            pack(6, 27., 178., 14, 6, &[Bandit, Armored, Bandit]);
            pack(7, 5., 194., 13, 4, &[Bandit, Archer]);
            pack(7, 5., 203., 15, 4, &[Armored, Archer, Bandit]);
            pack(1, -78., 61., 5, 1, &[WolfKing]);
            pack(3, 59., 89., 10, 1, &[Chief]);
            pack(7, 5., 208., 15, 1, &[Iron]);
        } else {
            let camps = crate::terrain::camps(region).expect("missing field camps");
            for (zone, camp) in camps.iter().enumerate() {
                pack(
                    zone as u8,
                    camp.center.x,
                    camp.center.y,
                    camp.level,
                    camp.count,
                    camp.kinds,
                );
            }
        }
        arena.wild = Some(Population {
            region,
            alerts,
            full_ai: 0,
            visible: 0,
            tick: 0,
            seed: 0x7942_351d,
        });
        arena
    }
}

fn target(combat: &mut Combat, pos: Vec3) -> Target<'_> {
    Target {
        id: CharacterId(1),
        pos,
        combat,
    }
}

#[test]
fn capacity_uses_live_unique_unobstructed_bandits_including_beyond_melee_range() {
    let origin = Region::Chama.origin();
    let player = origin + vec3(STATION.x, 0., STATION.y);
    let mut combat = Combat::default();
    let mut full = capacity(CAPACITY_LIMIT);
    for count in [0, 1, 8, 93, CAPACITY_LIMIT] {
        let mut arena = capacity(count);
        assert_eq!(arena.mobs.len(), count);
        let population = arena.wild.as_mut().unwrap();
        population.prepare(&mut arena.mobs, &[target(&mut combat, player)]);
        assert_eq!(population.full_ai, count);
        let mut ids = HashSet::new();
        for (index, mob) in arena.mobs.iter().enumerate() {
            assert_eq!(mob.pos, full.mobs[index].pos);
            assert!(ids.insert(mob.id()));
            assert_eq!(
                (mob.kind, mob.level, mob.defense(), mob.strike_damage()),
                (Bandit, 13, 13, 18)
            );
            assert_eq!((mob.hp, mob.max), (1_000_000, 1_000_000));
            assert!(mob.home.unwrap().active && mob.can_target(player));
            assert!(mob.pos.xz().distance(player.xz()) >= 1.559);
            for other in &arena.mobs[..index] {
                assert!(mob.pos.xz().distance(other.pos.xz()) >= 1.559);
            }
        }
    }
    let distant = full.mobs.last().unwrap();
    assert!(distant.pos.xz().distance(player.xz()) > distant.reach());
    full.wild
        .as_mut()
        .unwrap()
        .prepare(&mut full.mobs, &[target(&mut combat, player)]);
    assert!(full.mobs.last().unwrap().can_target(player));
    assert!(!full.mobs.last().unwrap().can_target(player + Vec3::Z * 32.));
}

#[test]
fn pressure_preserves_the_original_prefix_then_adds_ordered_opposite_pairs() {
    let full = capacity(PRESSURE_LIMIT);
    assert_eq!(full.mobs.len(), 926);
    for count in [
        CAPACITY_LIMIT,
        CAPACITY_LIMIT + 1,
        CAPACITY_LIMIT + 2,
        384,
        512,
        768,
        PRESSURE_LIMIT - 1,
    ] {
        let partial = capacity(count);
        assert_eq!(partial.mobs.len(), count);
        for (a, b) in partial.mobs.iter().zip(&full.mobs) {
            assert_eq!((a.pos, a.face), (b.pos, b.face));
        }
    }
    let center = Region::Chama.origin().xz() + STATION;
    let mut previous = 0;
    let (pairs, rest) = full.mobs[CAPACITY_LIMIT..].as_chunks::<2>();
    assert!(rest.is_empty());
    for [a, b] in pairs {
        let d = a.pos.xz() - center;
        let opposite = b.pos.xz() - center;
        assert!((d + opposite).length() < 0.0001);
        let x = (d.x / 0.39).round() as i32;
        let row = (d.y / (0.39 * 3_f32.sqrt())).round() as i32;
        let radius = x * x + 3 * row * row;
        assert!(radius >= previous);
        previous = radius;
    }
}

#[test]
fn pressure_only_uses_clear_unique_midpoints_and_the_normal_shared_alert() {
    let region = Region::Chama;
    let player = region.origin() + vec3(STATION.x, 0., STATION.y);
    let mut arena = capacity(PRESSURE_LIMIT);
    let mut combat = Combat::default();
    let pop = arena.wild.as_mut().unwrap();
    pop.prepare(&mut arena.mobs, &[target(&mut combat, player)]);
    assert_eq!(pop.full_ai, PRESSURE_LIMIT);
    let mut ids = HashSet::new();
    for (i, m) in arena.mobs.iter().enumerate() {
        let pos = m.pos.xz();
        let local = pos - region.origin().xz();
        assert!(region.spawnable(local) && region.clear_line(local, STATION));
        assert!(ids.insert(m.id()) && m.can_target(player));
        assert_eq!((m.kind, m.level, m.hp), (Bandit, 13, 1_000_000));
        assert!(pos.distance(player.xz()) >= 0.7799);
        assert!(
            arena.mobs[..i]
                .iter()
                .all(|other| pos.distance(other.pos.xz()) >= 0.7799)
        );
        if i >= CAPACITY_LIMIT {
            // Two original neighbours at half spacing, no extrapolation.
            let ends = arena.mobs[..CAPACITY_LIMIT]
                .iter()
                .map(|a| a.pos.xz())
                .chain([player.xz()])
                .filter(|&p| pos.distance(p) < 0.7801)
                .count();
            assert_eq!(ends, 2);
        }
    }
}

#[test]
#[should_panic(expected = "not enough free station cells")]
fn capacity_never_stacks_overflow_or_substitutes_a_lower_count() {
    capacity(PRESSURE_LIMIT + 1);
}

#[test]
fn legacy_chama_had_ninety_ordinary_and_three_elite_homes() {
    let arena = Arena::legacy(Region::Chama);
    let mut counts = [0; 8];
    let mut elites = Vec::new();
    for m in &arena.mobs {
        let home = m.home.unwrap();
        assert!(home.in_bounds(home.pos));
        assert!(home.region.walkable(home.pos));
        assert!(home.pos.y >= 18. && !(144. ..=156.).contains(&home.pos.y));
        assert!(home.pos.y < 214.);
        if m.elite() {
            elites.push((m.kind, m.level));
        } else {
            counts[usize::from(home.zone)] += 1;
        }
    }
    assert_eq!(counts, [10, 12, 12, 14, 10, 12, 12, 8]);
    assert_eq!(elites, [(WolfKing, 5), (Chief, 10), (Iron, 15)]);
    assert_eq!(
        arena
            .mobs
            .iter()
            .map(Demon::id)
            .collect::<HashSet<_>>()
            .len(),
        93
    );
}

#[test]
fn each_outdoor_route_has_walkable_encounters_within_its_level_band() {
    for (region, low, high) in [
        (Region::Pine, 12, 30),
        (Region::Reed, 15, 35),
        (Region::Gorge, 30, 50),
        (Region::Sun, 80, 100),
        (Region::Dunes, 65, 85),
        (Region::Canyon, 51, 70),
    ] {
        let arena = Arena::wild(region);
        assert_eq!(
            arena.mobs.iter().map(|m| m.level).min(),
            Some(low),
            "{region:?}"
        );
        assert_eq!(
            arena.mobs.iter().map(|m| m.level).max(),
            Some(high),
            "{region:?}"
        );
        assert!(arena.mobs.iter().all(|m| {
            (low..=high).contains(&m.level) && region.walkable((m.pos - region.origin()).xz())
        }));
    }
}

#[test]
fn ridge_camps_use_the_same_road_and_marker_data_and_release_at_the_gate() {
    let region = Region::Pine;
    let mut arena = Arena::wild(region);
    let chief = arena.mobs.iter().find(|m| m.kind == AxeChief).unwrap();
    let &(label, marker) = crate::terrain::stops(region).last().unwrap();
    assert_eq!(label, chief.kind.name());
    assert!(marker.distance((chief.pos - region.origin()).xz()) < 0.01);
    let mut combat = Combat::default();
    let pop = arena.wild.as_mut().unwrap();
    let first = arena.mobs[0].pos;
    pop.prepare(&mut arena.mobs, &[target(&mut combat, first)]);
    let chasing = |mob: &&Demon| mob.home.unwrap().chase;
    assert_eq!(arena.mobs.iter().filter(chasing).count(), 8);
    let safe = region.origin() + vec3(0., 0., region.entry().y);
    pop.prepare(&mut arena.mobs, &[target(&mut combat, safe)]);
    assert_eq!(arena.mobs.iter().filter(chasing).count(), 0);
}

#[test]
fn packs_alert_locally_and_release_targets_past_the_leash() {
    let mut arena = Arena::wild(Region::Chama);
    let pop = arena.wild.as_mut().unwrap();
    let mut c = Combat::default();
    let origin = pop.region.origin();
    let mut hero = target(&mut c, origin + vec3(-20., 0., 50.));
    pop.prepare(&mut arena.mobs, std::slice::from_ref(&hero));
    assert_eq!(
        arena.mobs.iter().filter(|m| m.can_target(hero.pos)).count(),
        8
    );
    assert!((8..289).contains(&pop.full_ai));
    assert!(pop.visible >= 8 && pop.visible <= pop.full_ai);
    let before = arena.mobs[0].pos;
    arena.mobs[0].pos.x += 3.;
    hero.pos = origin + vec3(65., 0., 128.);
    pop.prepare(&mut arena.mobs, std::slice::from_ref(&hero));
    assert!(!arena.mobs[0].can_target(hero.pos));
    arena.mobs[0].return_home();
    assert!(arena.mobs[0].vel.x < 0. && arena.mobs[0].pos.x > before.x);
    assert!(
        arena
            .mobs
            .iter()
            .filter(|m| m.can_target(hero.pos))
            .all(|m| m.home.unwrap().zone == 5)
    );
    hero.pos = origin + vec3(65., 0., 150.);
    pop.prepare(&mut arena.mobs, std::slice::from_ref(&hero));
    assert!(arena.mobs.iter().all(|m| !m.can_target(hero.pos)));
}

#[test]
fn blocked_respawn_retries_then_assigns_a_new_life_independent_of_storage_order() {
    let mut arena = Arena::wild(Region::Chama);
    let old = arena.mobs[0].id();
    let max_hp = arena.mobs[0].max;
    let point = arena.mobs[0].pos;
    arena.mobs[0].hp = 0;
    arena.vacant_tick();
    let delay = arena.mobs[0].home.unwrap().wait;
    assert!((599..=899).contains(&delay));
    arena.mobs.reverse();
    for _ in 1..delay {
        arena.vacant_tick();
    }
    let mut actors = [
        Combat::default(),
        Combat::default(),
        Combat::default(),
        Combat::default(),
    ];
    let targets: Vec<_> = actors
        .iter_mut()
        .enumerate()
        .map(|(i, c)| {
            target(
                c,
                point
                    + vec3(
                        if i % 2 == 0 { 2. } else { -2. },
                        0.,
                        if i < 2 { 2. } else { -2. },
                    ),
            )
        })
        .collect();
    arena
        .wild
        .as_mut()
        .unwrap()
        .respawn(&mut arena.mobs, &targets);
    let m = arena.mobs.last().unwrap();
    assert_eq!((m.id(), m.hp, m.home.unwrap().wait), (old, 0, 60));
    for _ in 0..60 {
        arena.vacant_tick();
    }
    let m = arena.mobs.last().unwrap();
    assert_ne!(old, m.id());
    assert_eq!((m.hp, m.max), (max_hp, max_hp));
    assert_eq!(arena.remaining(), 289);
}

#[test]
fn a_boss_requires_an_explicit_restart_and_cannot_be_reset_while_alive() {
    for (r, kind) in [
        (Region::Gorge, Boss),
        (Region::Sun, SunLord),
        (Region::Palace, Puppeteer),
        (Region::Empyrean, Arbiter),
    ] {
        let mut arena = Arena::wild(r);
        assert!(!arena.reset_boss());
        let boss = arena.mobs.last_mut().unwrap();
        assert_eq!(boss.kind, kind);
        let old = boss.id();
        boss.hp = 0;
        for _ in 0..18_001 {
            arena.vacant_tick();
        }
        assert_eq!(arena.mobs.last().unwrap().hp, 0);
        assert!(arena.reset_boss());
        assert_ne!(arena.mobs.last().unwrap().id(), old);
        assert!(!arena.reset_boss());
    }
}
