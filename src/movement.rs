//! World units are metres. Only Avian's static scenery participates in queries.
//! The controller sweeps its capsule at a fixed 60 Hz and renders between ticks.
use crate::{
    character::{Character, CharacterId},
    combat::{Combat, Strike},
    enemy::{Demon, Target},
    input::{Actions, InputQueue, consume},
    scene::{Arenas, Scene},
    town::Visit,
};
use avian3d::prelude::*;
use bevy::prelude::*;

pub const HALF_HEIGHT: f32 = 0.9;
pub const JUMP_SPEED: f32 = 9.25;
pub const SPEED: f32 = 5.4;
const GRACE: u8 = 5;
const BUFFER: u8 = 7;
const SKIN: f32 = 0.003;

pub struct Movement;
impl Plugin for Movement {
    fn build(&self, app: &mut App) {
        crate::auto::simulation(app);
        app.insert_resource(Time::<Fixed>::from_hz(60.))
            .init_resource::<InputQueue>()
            .init_resource::<Arenas>()
            .add_systems(FixedUpdate, (consume, step, crate::loot::settle).chain());
    }
}

#[derive(Component)]
pub struct Hero {
    shape: Collider,
    center: Vec3,
    previous: Vec3,
    pub(crate) velocity: Vec3,
    pub combat: Combat,
    pub recall: crate::recall::Recall,
    pub medicine: bool,
    pub pickup: bool,
    stats: crate::progression::Stats,
    aim: Vec2,
    grace: u8,
    air_jump: bool,
    buffered: u8,
    pub grounded: bool,
    pub yaw: f32,
    stride: f32,
    pub landing: u8,
    pub support_y: f32,
    pub placement: u64,
    pub double_origin: Option<(Vec3, u8)>,
}

impl Default for Hero {
    fn default() -> Self {
        let center = Vec3::Y * (HALF_HEIGHT + SKIN);
        Self {
            shape: Collider::capsule(0.32, 1.16),
            center,
            previous: center,
            velocity: Vec3::ZERO,
            combat: Combat::default(),
            recall: default(),
            medicine: false,
            pickup: false,
            stats: default(),
            aim: Vec2::ZERO,
            grace: GRACE,
            air_jump: true,
            buffered: 0,
            grounded: true,
            yaw: -0.18,
            stride: 0.,
            landing: 0,
            support_y: 0.,
            placement: 0,
            double_origin: None,
        }
    }
}

impl Hero {
    pub fn field(region: crate::scene::Region, local: Vec2) -> Self {
        let mut h = Hero::default();
        h.center += region.origin() + vec3(local.x, 0., local.y);
        h.previous = h.center;
        h.yaw = -std::f32::consts::FRAC_PI_2;
        h.combat.face = Vec2::Y;
        h
    }
    pub fn in_town(p: Vec2) -> Self {
        Self::in_city(Scene::Town, p)
    }
    pub fn in_city(scene: Scene, p: Vec2) -> Self {
        debug_assert!(scene.is_city());
        let mut h = Self::default();
        h.center += scene.origin() + vec3(p.x, 0., p.y);
        h.previous = h.center;
        h.yaw = std::f32::consts::FRAC_PI_2;
        h.combat.face = Vec2::NEG_Y;
        h
    }

    pub fn feet(&self, alpha: f32) -> Vec3 {
        self.previous.lerp(self.center, alpha) - Vec3::Y * HALF_HEIGHT
    }

    pub fn jumps(&self) -> u8 {
        u8::from(self.grace > 0) + u8::from(self.air_jump)
    }

    pub fn vertical_speed(&self) -> f32 {
        self.velocity.y
    }

    // Sample the same point between physics poses as the rendered root.
    pub fn stride_at(&self, alpha: f32) -> f32 {
        self.stride - (1. - alpha) * (self.center - self.previous).xz().length()
    }

    pub fn running(&self) -> bool {
        self.grounded
            && ((self.center - self.previous).xz().length_squared() > 0.000004
                || self.combat.stop > 0 && self.velocity.xz().length() > 0.12)
    }

    pub fn launch(&mut self, speed: f32) {
        self.grace = 0;
        self.landing = 0;
        self.air_jump = true;
        self.grounded = false;
        self.velocity *= 0.25;
        self.velocity.y = speed;
    }

    fn steer(&mut self, dt: f32, mobs: &[Demon]) {
        // Letting go in midair retains momentum. An explicit reversal has more authority.
        let acceleration = match (self.grounded, self.aim == Vec2::ZERO) {
            (true, false) => 48.,
            (true, true) => 60.,
            (false, false) => 25.,
            (false, true) => 3.2,
        };
        let speed = match self.combat.swing.as_ref().map(|a| a.kind) {
            _ if self.combat.hang > 0 || self.combat.lifted() => 1.35,
            _ if !self.grounded => self.stats.speed * self.stats.air,
            Some(Strike::Heavy | Strike::Plunge) => 3.,
            Some(Strike::Light | Strike::Return | Strike::Rising)
                if mobs.iter().any(|m| {
                    let delta = m.pos - self.feet(1.);
                    m.hp > 0
                        && delta.y.abs() < 1.
                        && delta.xz().length() < 1.55
                        && delta.xz().dot(self.aim) > 0.
                }) =>
            {
                0.65
            }
            Some(_) => 4.,
            None => self.stats.speed,
        };
        let flat = self
            .velocity
            .xz()
            .move_towards(self.aim * speed, acceleration * dt);
        self.velocity.x = flat.x;
        self.velocity.z = flat.y;
        if self.aim != Vec2::ZERO {
            let target = (-self.aim.y).atan2(self.aim.x);
            let diff = target - self.yaw;
            self.yaw = if self.combat.swing.is_some() {
                target
            } else {
                self.yaw + diff.sin().atan2(diff.cos()).clamp(-24. * dt, 24. * dt)
            };
        }
    }

    fn jump(&mut self) {
        if self.buffered == 0 {
            return;
        }
        self.buffered -= 1;
        if self.grace > 0 {
            self.grace = 0;
        } else if self.air_jump {
            self.air_jump = false;
            self.double_origin = Some((self.feet(1.), 0));
        } else {
            return;
        }
        self.buffered = 0;
        self.combat.hang = 0;
        self.velocity.y = JUMP_SPEED * if self.air_jump { 1. } else { self.stats.air };
        self.landing = 0;
        self.grounded = false;
    }

    pub fn release_input(&mut self) {
        self.aim = Vec2::ZERO;
        self.buffered = 0;
        self.combat.release();
    }

    pub fn apply_input(&mut self, actions: &Actions, slots: [Strike; 3]) {
        self.aim = actions.direction.normalize_or_zero();
        if self.aim != Vec2::ZERO {
            self.combat.face = self.aim;
            if self.combat.swing.is_some() {
                self.yaw = (-self.aim.y).atan2(self.aim.x);
            }
        }
        self.combat.read(actions.slots, !self.grounded, slots);
        if actions.jump && !self.combat.diving() {
            self.buffered = BUFFER;
        }
    }

    // Ordinary travel cancels motion and transient effects but cannot heal
    // the character or make a cooling skill available.
    pub fn relocate(&mut self, mut destination: Self) {
        destination.combat.life = self.combat.life;
        destination.combat.cooldown = self.combat.cooldown;
        destination.combat.tick = self.combat.tick;
        self.reset_to(destination);
    }

    // Renderers observe this change without writing into simulation state.
    pub fn reset_to(&mut self, mut destination: Self) {
        destination.placement = self.placement + 1;
        *self = destination;
    }
}

struct Participant<'a> {
    scene: Scene,
    id: CharacterId,
    advancing: bool,
    hero: &'a mut Hero,
}

fn step(
    mut actors: Query<(&Character, &Visit, &mut Hero, &crate::progression::Progress)>,
    mut arenas: ResMut<Arenas>,
    input: Res<InputQueue>,
    slide: MoveAndSlide,
    time: Res<Time<Fixed>>,
) {
    // Keep stopped players targetable while a teammate is still moving.
    // If everyone in a court is stopped, freeze that court's guards too.
    let mut players = Vec::new();
    for (character, visit, hero, progress) in &mut actors {
        let h = hero.into_inner();
        h.stats = character.school.stats(progress);
        h.previous = h.center;
        let alive = !input.paused && h.combat.life > 0;
        let moving = alive && h.combat.stop == 0;
        if moving {
            h.landing = h.landing.saturating_sub(1);
            h.double_origin = h
                .double_origin
                .and_then(|(pos, age)| (age < 16).then_some((pos, age + 1)));
            if !h.combat.diving() {
                h.jump();
            }
            h.combat.begin_for(
                character.school,
                !h.grounded,
                progress,
                matches!(visit.scene, Scene::Field(_)),
            );
        } else if alive {
            h.combat.stop -= 1;
        }
        players.push(Participant {
            scene: visit.scene,
            id: character.id,
            advancing: moving,
            hero: h,
        });
    }

    // One simulation per occupied scene. Resolve simultaneous attacks in
    // stable character order, independent of the ECS storage layout.
    players.sort_unstable_by_key(|p| (p.scene, p.id));
    arenas.retain_occupied(|scene| players.binary_search_by_key(&scene, |p| p.scene).is_ok());
    if !input.paused {
        arenas.vacant(|s| players.binary_search_by_key(&s, |p| p.scene).is_ok());
    }
    for group in players.chunk_by_mut(|a, b| a.scene == b.scene) {
        let scene = group[0].scene;
        let arena = arenas.get_mut(scene);
        if !group.iter().any(|p| p.advancing) {
            for m in &mut arena.mobs {
                m.previous = m.pos;
            }
            continue;
        }
        if !arena.mobs.is_empty() {
            let mut targets: Vec<_> = group
                .iter_mut()
                .filter(|p| p.hero.combat.life > 0)
                .map(|p| Target {
                    id: p.id,
                    pos: p.hero.feet(1.),
                    combat: &mut p.hero.combat,
                })
                .collect();
            arena.advance(&mut targets, &slide, time.delta());
        }
        for player in group {
            let h = &mut *player.hero;
            if !player.advancing || h.combat.life == 0 {
                continue;
            }
            integrate(h, &mut arena.mobs, &slide, &time);
            if h.center.y < -5. {
                h.relocate(if let Scene::Field(r) = scene {
                    Hero::field(r, r.entry())
                } else if scene.is_city() {
                    Hero::in_city(scene, crate::town::SPAWN)
                } else {
                    Hero::default()
                });
            }
        }
    }
}

fn integrate(h: &mut Hero, mobs: &mut [Demon], slide: &MoveAndSlide, time: &Time<Fixed>) {
    let dt = time.delta_secs();
    h.steer(dt, mobs);
    h.velocity.y = match &h.combat.swing {
        Some(a) if a.diving() && a.t < 8 => (h.velocity.y - 0.5).clamp(0.35, 3.),
        Some(a) if a.diving() => -20.,
        _ if h.combat.hang > 0 => {
            h.combat.hang -= 1;
            0.
        }
        _ => (h.velocity.y - 30. * dt).max(-22.),
    };
    let mut sweep = h.velocity;
    let dash = h.combat.swing.as_ref().is_some_and(|a| a.traveling(a.t));
    if dash {
        let speed = h.combat.swing.as_ref().unwrap().dash_speed();
        sweep.x = h.combat.face.x * speed;
        sweep.z = h.combat.face.y * speed;
    }
    // A grazing capsule-floor contact can consume an entire fast sweep.
    // Start just clear and include that clearance in the downward travel.
    let lift = if dash && h.grounded && sweep.y <= 0. {
        SKIN * 2.
    } else {
        0.
    };
    sweep.y -= lift / dt;
    let mut supported = false;
    let out = slide.move_and_slide(
        &h.shape,
        h.center + Vec3::Y * lift,
        Quat::IDENTITY,
        sweep,
        time.delta(),
        &MoveAndSlideConfig {
            skin_width: SKIN,
            ..default()
        },
        &default(),
        |hit| {
            supported |= hit.normal.y > 0.78 && h.velocity.y <= 0.;
            MoveAndSlideHitResponse::Accept
        },
    );
    h.center = out.position;
    if supported {
        if !h.grounded && h.velocity.y < -2. {
            h.landing = 7;
        }
        h.combat.landed();
        h.grace = GRACE;
        h.air_jump = true;
        h.support_y = h.center.y - HALF_HEIGHT;
        h.stride += (h.center - h.previous).xz().length();
    } else {
        h.grace = h.grace.saturating_sub(1);
    }
    h.grounded = supported;
    if dash {
        h.velocity.y = out.projected_velocity.y;
    } else {
        h.velocity = out.projected_velocity;
    }
    // Contacts with a convex edge must never catapult the player upwards.
    h.velocity.y = if supported {
        0.
    } else {
        h.velocity.y.min((h.center.y - h.previous.y) / dt)
    };
    h.resolve(mobs);
}
