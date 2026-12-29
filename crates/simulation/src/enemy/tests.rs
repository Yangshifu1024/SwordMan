use super::*;

impl Demon {
    pub(super) fn advance(&mut self, targets: &mut [Target<'_>], separation: Vec2) {
        self.advance_with(targets, || separation);
    }
}

fn target(id: u64, x: f32, combat: &mut Combat) -> Target<'_> {
    Target {
        id: CharacterId(id),
        pos: Vec3::X * x,
        combat,
    }
}

#[test]
fn reflected_lanes_hit_the_second_ray_and_keep_the_perpendicular_gap_open() {
    for kind in [Kind::MirrorBearer, Kind::TwinKites] {
        for hit in [false, true] {
            let mut m = Demon::new(0., 0., 100, 0);
            m.kind = kind;
            let mut c = Combat::default();
            let life = c.life;
            m.advance(&mut [target(1, 3., &mut c)], Vec2::ZERO);
            let dirs: Vec<_> = m.lane_directions().collect();
            assert_eq!(dirs.len(), 2);
            let goal = if hit { dirs[1] } else { Vec2::Y } * 3.8;
            assert!(!in_line(goal, dirs[0] * m.reach(), m.line_width().unwrap()));
            for _ in 0..m.charge() {
                let mut t = target(1, goal.x, &mut c);
                t.pos.z = goal.y;
                m.advance(&mut [t], Vec2::ZERO);
                assert_eq!(m.lane_directions().collect::<Vec<_>>(), dirs);
            }
            assert_eq!(c.life < life, hit, "{kind:?}");
        }
    }
}
#[test]
fn northerners_commit_the_bell_flag_and_shield_before_impact() {
    let mut m = Demon::new(0., 0., 100, 0);
    m.kind = Kind::BellCaster;
    m.strike_point = Vec2::X * 4.;
    assert_eq!(m.drop_zone(), Some((Vec2::X * 4., 1.35)));
    for kind in [Kind::BannerChief, Kind::IceGuard] {
        for immune in [true, false] {
            let mut m = Demon::new(0., 0., 100, 0);
            m.kind = kind;
            let mut c = Combat::default();
            if immune {
                c.invulnerable = 120;
            }
            let life = c.life;
            m.advance(&mut [target(1, 1.8, &mut c)], Vec2::ZERO);
            assert_eq!(m.windup, m.charge());
            for _ in 0..m.charge() {
                m.advance(&mut [target(1, 1.8, &mut c)], Vec2::ZERO);
            }
            assert_eq!(c.life == life, immune);
            assert_eq!(c.shove.x > 0., kind == Kind::IceGuard && !immune);
            assert_eq!(m.vel.x > 0., kind == Kind::BannerChief);
        }
    }
}

#[test]
fn sentries_hold_the_deck_and_hit_the_floor_but_miss_a_jump() {
    use crate::{scene::Region, terrain};
    let r = Region::Canyon;
    let mut arena = Arena::wild(r);
    let mut tested = 0;
    let mut sentries = 0;
    for m in &mut arena.mobs {
        if !m.home.is_some_and(Home::perched) {
            continue;
        }
        sentries += 1;
        assert_eq!(m.kind, Kind::CliffDart);
        let from = (m.pos - r.origin()).xz();
        let deck = terrain::height(r, from);
        assert!(deck > 1. && (m.pos.y - deck).abs() < 0.01);
        assert_eq!(m.pos, m.previous);
        let floor = (0..64)
            .map(|i| from + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 64.) * 8.2)
            .find(|&p| r.walkable(p) && terrain::height(r, p) < 0.05 && r.clear_line(from, p));
        let Some(p) = floor else { continue };
        tested += 1;
        let mut c = Combat::default();
        let mob = std::slice::from_mut(m);
        let pop = arena.wild.as_mut().unwrap();
        let mut actor = target(1, 0., &mut c);
        actor.pos = r.origin() + vec3(p.x, 0.003, p.y);
        let actors = std::slice::from_mut(&mut actor);
        pop.prepare(mob, actors);
        let m = &mut mob[0];
        assert!(m.can_target(actors[0].pos));
        m.rest = 0;
        let ground = actors[0].pos;
        actors[0].pos = m.pos + (ground - m.pos) * 1.4;
        m.advance(actors, Vec2::X);
        assert_eq!(m.vel.xz(), Vec2::ZERO);
        assert_eq!(m.windup, 0);
        for jump in [true, false] {
            actors[0].pos = ground;
            m.advance(actors, Vec2::ZERO);
            assert_eq!(m.windup, m.charge());
            if jump {
                actors[0].pos.y += 1.26;
            }
            let before = actors[0].combat.life;
            for _ in 0..m.charge() {
                m.advance(actors, Vec2::ZERO);
            }
            assert_eq!(before == actors[0].combat.life, jump);
            m.rest = 0;
        }
    }
    assert_eq!(sentries, 16, "two complete high camps");
    assert_eq!(
        tested, sentries,
        "every sentry needs a clear low-road target"
    );
}

#[test]
fn chase_uses_distance_then_character_id_until_windup_locks_the_victim() {
    let mut guard = Demon::new(0., 0., 96, 0);
    let (mut a, mut b) = (Combat::default(), Combat::default());
    let mut targets = [target(2, -3., &mut b), target(1, 3., &mut a)];
    guard.advance(&mut targets, Vec2::ZERO);
    assert_eq!(guard.face, Vec2::X);
    targets.swap(0, 1);
    guard.advance(&mut targets, Vec2::ZERO);
    assert_eq!(guard.face, Vec2::X);

    targets[1].pos = Vec3::NEG_X;
    guard.advance(&mut targets, Vec2::ZERO);
    assert_eq!(guard.face, Vec2::NEG_X);
    assert_eq!(guard.windup, guard.charge());
    targets.swap(0, 1);
    targets[1].pos = Vec3::NEG_X * 0.5;
    for _ in 0..guard.charge() {
        guard.advance(&mut targets, Vec2::ZERO);
    }
    assert_eq!((a.life, b.life), (100, 90));
}

#[test]
fn losing_a_target_does_not_transfer_the_telegraphed_attack() {
    let mut guard = Demon::new(0., 0., 96, 0);
    let (mut a, mut b) = (Combat::default(), Combat::default());
    let mut targets = [target(1, 1., &mut a), target(2, 1.2, &mut b)];
    guard.advance(&mut targets, Vec2::ZERO);
    for _ in 0..guard.charge() {
        guard.advance(&mut targets[1..], Vec2::ZERO);
    }
    assert_eq!(guard.slash, 10);
    assert_eq!(targets[1].combat.life, 100);
    for _ in 0..=guard.rest {
        guard.advance(&mut targets[1..], Vec2::ZERO);
    }
    assert_eq!(guard.windup_target, Some(CharacterId(2)));
}

#[test]
fn two_guards_finishing_on_the_same_tick_do_not_retarget_after_a_kill() {
    let mut guards = [Demon::new(0., 0., 96, 0), Demon::new(0., 0., 96, 0)];
    let (mut a, mut b) = (Combat::default(), Combat::default());
    a.life = 10;
    let mut targets = [target(1, 1., &mut a), target(2, 1.2, &mut b)];
    for _ in 0..=guards[0].charge() {
        for guard in &mut guards {
            guard.advance(&mut targets, Vec2::ZERO);
        }
    }
    assert_eq!((targets[0].combat.life, targets[1].combat.life), (0, 100));
    let mut fresh = Demon::new(0., 0., 96, 0);
    fresh.advance(&mut targets, Vec2::ZERO);
    assert_eq!(fresh.windup_target, Some(CharacterId(2)));
}

#[test]
fn threat_and_focus_hysteresis_prevent_equal_distance_thrashing_and_hold_ranged_aggro() {
    let mut guard = Demon::new(0., 0., 100, 0);
    let (mut a, mut b) = (Combat::default(), Combat::default());
    // Player 1 deals damage from 4.5m while Player 2 idles slightly closer at 3.8m.
    guard.add_threat(CharacterId(1), 60.);
    let mut targets = [target(2, -3.8, &mut b), target(1, 4.5, &mut a)];
    guard.advance(&mut targets, Vec2::ZERO);
    assert_eq!(guard.face, Vec2::X);
    // Slight position wobble around equidistant range does not flip-flop facing.
    targets[0].pos = Vec3::NEG_X * 3.6;
    guard.advance(&mut targets, Vec2::ZERO);
    assert_eq!(guard.face, Vec2::X);
}

#[test]
fn evading_field_mob_ignores_hits_and_regenerates_home() {
    let mut arena = Arena::wild(crate::scene::Region::Chama);
    let m = &mut arena.mobs[0];
    let origin = m.pos;
    m.pos += vec3(3.0, 0.0, 0.0);
    m.hp = m.max / 2;
    m.begin_evade();
    let hurt_before = m.hp;
    m.hit(Strike::Heavy, m.pos - Vec3::X, Vec2::X, 50, false);
    assert_eq!(m.hp, hurt_before);
    for _ in 0..180 {
        m.return_home();
        m.pos += m.vel / 60.;
        if m.home.unwrap().evading == 0 {
            break;
        }
    }
    assert_eq!(m.hp, m.max);
    assert_eq!(m.home.unwrap().evading, 0);
    assert!(m.pos.xz().distance(origin.xz()) < 0.05);
}

