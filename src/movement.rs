//! World units are metres. Only Avian's static scenery participates in queries.
//! The controller sweeps its capsule at a fixed 60 Hz and renders between ticks.
use crate::{
    combat::{Combat, Strike},
    enemy::Arena,
};
use avian3d::prelude::*;
use bevy::{app::RunFixedMainLoopSystems, prelude::*};

pub const HALF_HEIGHT: f32 = 0.9;
pub const JUMP_SPEED: f32 = 9.25;
pub const SPEED: f32 = 5.4;
const GRACE: u8 = 5;
const BUFFER: u8 = 7;
const SKIN: f32 = 0.003;

pub struct Movement;
impl Plugin for Movement {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(60.))
            .init_resource::<Hero>()
            .init_resource::<crate::settings::Settings>()
            .init_resource::<crate::settings::Menu>()
            .init_resource::<crate::town::Visit>()
            .init_resource::<Arena>()
            .add_systems(
                RunFixedMainLoop,
                read_keys.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            )
            .add_systems(FixedUpdate, step);
    }
}

#[derive(Resource)]
pub struct Hero {
    shape: Collider,
    center: Vec3,
    previous: Vec3,
    pub(crate) velocity: Vec3,
    pub combat: Combat,
    aim: Vec2,
    grace: u8,
    air_jump: bool,
    buffered: u8,
    paused: bool,
    pub grounded: bool,
    pub yaw: f32,
    stride: f32,
    pub landing: u8,
    pub support_y: f32,
    pub reset: bool,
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
            aim: Vec2::ZERO,
            grace: GRACE,
            air_jump: true,
            buffered: 0,
            paused: false,
            grounded: true,
            yaw: -0.18,
            stride: 0.,
            landing: 0,
            support_y: 0.,
            reset: true,
            double_origin: None,
        }
    }
}

impl Hero {
    pub fn in_town(p: Vec2) -> Self {
        let mut h = Self::default();
        h.center += crate::town::ORIGIN + vec3(p.x, 0., p.y);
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

    fn steer(&mut self, dt: f32, arena: &Arena) {
        // Letting go in midair retains momentum. An explicit reversal has more authority.
        let acceleration = match (self.grounded, self.aim == Vec2::ZERO) {
            (true, false) => 48.,
            (true, true) => 60.,
            (false, false) => 25.,
            (false, true) => 3.2,
        };
        let speed = match self.combat.swing.map(|a| a.kind) {
            _ if self.combat.hang > 0 || self.combat.lifted() => 1.35,
            _ if !self.grounded => SPEED,
            Some(Strike::Heavy | Strike::Plunge) => 3.,
            Some(Strike::Light | Strike::Return | Strike::Rising)
                if arena.mobs.iter().any(|m| {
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
            None => SPEED,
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
        self.velocity.y = JUMP_SPEED;
        self.landing = 0;
        self.grounded = false;
    }
}

pub fn read_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut hero: ResMut<Hero>,
    settings: Res<crate::settings::Settings>,
    menu: Res<crate::settings::Menu>,
    loading: Option<Res<crate::loading::Loading>>,
    mut arena: ResMut<Arena>,
    windows: Query<&Window>,
    mut visit: ResMut<crate::town::Visit>,
    recording: Option<Res<crate::demo::Recording>>,
) {
    let [up, left, down, right, jump, chain, heavy, dash] = settings.keys;
    if loading.is_some() || menu.blocks_game() {
        hero.paused = true;
        hero.aim = Vec2::ZERO;
        hero.buffered = 0;
        hero.combat.release();
        return;
    }
    let unfocused = recording.is_none() && windows.iter().any(|w| !w.focused);
    if !unfocused {
        visit.travel(&keys, &settings.keys, &mut hero, &mut arena);
    }
    hero.paused = visit.map || unfocused;
    if hero.paused {
        hero.aim = Vec2::ZERO;
        hero.buffered = 0;
        hero.combat.release();
        return;
    }
    if hero.combat.life == 0 {
        return;
    }
    let axis =
        |positive, negative, prior: f32| match (keys.pressed(positive), keys.pressed(negative)) {
            (true, true) if keys.just_pressed(positive) != keys.just_pressed(negative) => {
                if keys.just_pressed(positive) { 1. } else { -1. }
            }
            (true, true) if prior == 0. => 0.,
            (true, true) => prior.signum(),
            (p, n) => (p as i8 - n as i8) as f32,
        };
    hero.aim =
        Vec2::new(axis(right, left, hero.aim.x), axis(down, up, hero.aim.y)).normalize_or_zero();
    if hero.aim != Vec2::ZERO {
        hero.combat.face = hero.aim;
        if hero.combat.swing.is_some() {
            hero.yaw = (-hero.aim.y).atan2(hero.aim.x);
        }
    }
    let air = !hero.grounded;
    hero.combat.read(&keys, air, [chain, heavy, dash]);
    if keys.just_pressed(jump) && !hero.combat.diving() {
        hero.buffered = BUFFER;
    }
}

fn step(
    mut hero: ResMut<Hero>,
    mut arena: ResMut<Arena>,
    visit: Res<crate::town::Visit>,
    slide: MoveAndSlide,
    time: Res<Time<Fixed>>,
) {
    let dt = time.delta_secs();
    let h = &mut *hero;
    h.previous = h.center;
    if h.combat.life == 0 || h.paused || h.combat.stop > 0 {
        for m in &mut arena.mobs {
            m.previous = m.pos;
        }
        if h.paused || h.combat.life == 0 {
            return;
        }
        h.combat.stop -= 1;
        return;
    }
    h.landing = h.landing.saturating_sub(1);
    h.double_origin = h
        .double_origin
        .and_then(|(pos, age)| (age < 16).then_some((pos, age + 1)));
    if !h.combat.diving() {
        h.jump();
    }
    h.combat.begin(!h.grounded);
    arena.advance(h.feet(1.), &mut h.combat, &slide, time.delta());
    if h.combat.life == 0 {
        return;
    }
    h.steer(dt, &arena);
    h.velocity.y = match h.combat.swing {
        Some(a) if a.diving() && a.t < 8 => (h.velocity.y - 0.5).clamp(0.35, 3.),
        Some(a) if a.diving() => -20.,
        _ if h.combat.hang > 0 => {
            h.combat.hang -= 1;
            0.
        }
        _ => (h.velocity.y - 30. * dt).max(-22.),
    };
    let mut sweep = h.velocity;
    let dash = h
        .combat
        .swing
        .is_some_and(|a| a.kind == Strike::Dash && (4..=11).contains(&a.t));
    if dash {
        sweep.x = h.combat.face.x * 9.;
        sweep.z = h.combat.face.y * 9.;
    }
    let mut supported = false;
    let out = slide.move_and_slide(
        &h.shape,
        h.center,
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
    h.resolve(&mut arena);
    if h.center.y < -5. {
        *h = if visit.town {
            Hero::in_town(crate::town::SPAWN)
        } else {
            Hero::default()
        };
    }
}
