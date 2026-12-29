//! World units are metres. Only Avian's static scenery participates in queries.
//! The controller sweeps its capsule at a fixed 60 Hz and renders between ticks.
use crate::{
    character::{Character, CharacterId},
    combat::{Combat, Strike, Swing},
    enemy::{Demon, Target},
    input::{Actions, InputQueue},
    scene::{Arenas, Scene},
    town::Visit,
};
use avian3d::prelude::*;
use bevy::prelude::*;

mod presentation;
pub(crate) use presentation::{BowPose, CombatPose, PoseSpan, RainPose};

pub const HALF_HEIGHT: f32 = 0.9;
pub const JUMP_SPEED: f32 = 9.25;
pub use game_core::SPEED;
pub(crate) const MAX_JUMPS: u8 = 3;
pub(crate) const FLIP_TICKS: u8 = 24;
const FLIP_DISTANCE: f32 = 3.;
const FLIP_LIFT: f32 = 8.;
const GRACE: u8 = 5;
const BUFFER: u8 = 7;
const SKIN: f32 = 0.003;
const SLOPE_SNAP: f32 = 0.22;

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Flip {
    direction: Vec2,
    elapsed: u8,
}

#[derive(Component, Clone, serde::Serialize, serde::Deserialize)]
pub struct Hero {
    #[serde(skip)]
    presentation: Option<Motion>,
    #[serde(skip)]
    visual_offset: Vec3,
    #[serde(skip, default = "hero_shape")]
    shape: Collider,
    center: Vec3,
    previous: Vec3,
    pub(crate) velocity: Vec3,
    pub combat: Combat,
    pub recall: crate::recall::Recall,
    pub medicine: bool,
    pub pickup: bool,
    pub(crate) stats: crate::progression::Stats,
    aim: Vec2,
    grace: u8,
    air_jumps: u8,
    flip: Option<Flip>,
    buffered: u8,
    jump_face: Vec2,
    pub grounded: bool,
    pub yaw: f32,
    pub(crate) stride: f32,
    pub landing: u8,
    pub support_y: f32,
    pub placement: u64,
    pub air_step_origin: Option<(Vec3, u8)>,
    /// Last successful jump (simulation tick, stage), independent of buffered inputs and launches.
    pub(crate) takeoff: Option<(u64, u8)>,
    #[serde(skip)]
    pub(crate) turn_to_face: bool,
    #[serde(skip)]
    safe_ground: Option<(Scene, Vec3)>,
    #[serde(skip)]
    last_sweep: crate::simulation::SweepMemo<(MoveAndSlideOutput, bool)>,
}

fn hero_shape() -> Collider {
    Collider::capsule(0.32, 1.16)
}
impl Default for Hero {
    fn default() -> Self {
        let center = Vec3::Y * (HALF_HEIGHT + SKIN);
        Self {
            shape: hero_shape(),
            presentation: None,
            visual_offset: Vec3::ZERO,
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
            air_jumps: MAX_JUMPS - 1,
            flip: None,
            buffered: 0,
            jump_face: Vec2::X,
            grounded: true,
            yaw: -0.18,
            stride: 0.,
            landing: 0,
            support_y: 0.,
            placement: 0,
            air_step_origin: None,
            takeoff: None,
            turn_to_face: false,
            safe_ground: None,
            last_sweep: default(),
        }
    }
}

pub(crate) const SNAP_DISTANCE: f32 = 2.8;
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
        Self::at(scene, p)
    }
    pub(crate) fn at(scene: Scene, p: Vec2) -> Self {
        let mut h = Self::default();
        h.center += scene.origin() + vec3(p.x, 0., p.y);
        h.previous = h.center;
        h.yaw = std::f32::consts::FRAC_PI_2;
        h.combat.face = Vec2::NEG_Y;
        h
    }

    #[cfg(any(test, headless))]
    pub(crate) fn restore_height(&mut self, height: f32) {
        self.center.y = height + HALF_HEIGHT;
        self.previous = self.center;
        self.grounded = false;
        self.grace = 0;
    }
    #[cfg(any(test, headless))]
    pub(crate) fn lift_to(&mut self, y: f32) {
        self.center.y += y;
        self.previous.y = self.center.y;
        self.support_y = y;
    }
    // Smooth sub-millimetre contact jitter in the dense crowd animation
    // copy only. The current position, orientation and combat data stay exact.
    #[cfg(any(test, headless))]
    pub(crate) fn compact_peer_motion(&mut self) {
        let running = self.running();
        let previous = self.previous;
        let velocity = self.velocity;
        self.velocity = (velocity * 1024.).round() / 1024.;
        self.previous = self.center + ((previous - self.center) * 4096.).round() / 4096.;
        if self.running() != running {
            self.previous = previous;
            self.velocity = velocity;
        }
        self.stride = (self.stride * 4096.).round() / 4096.;
        self.support_y = (self.support_y * 4096.).round() / 4096.;
    }
    pub fn feet(&self, alpha: f32) -> Vec3 {
        // Avoid a one-ULP wobble on distant maps when both poses coincide.
        let center = if self.previous == self.center {
            self.center
        } else {
            self.previous.lerp(self.center, alpha)
        };
        center - Vec3::Y * HALF_HEIGHT
    }

    pub fn has_grace(&self) -> bool {
        self.grace > 0
    }

    fn attacks_in_air(&self) -> bool {
        !self.grounded && self.grace == 0
    }

    pub fn jumps(&self) -> u8 {
        u8::from(self.grace > 0) + self.air_jumps
    }

    pub fn can_flip(&self) -> bool {
        self.jumps() == 1 && !self.combat.diving() && self.combat.life > 0
    }

    // Sword trails and the animation graph must agree on which pose owns the grip.
    pub fn visible_swing(&self) -> Option<&Swing> {
        self.combat.swing.as_ref().filter(|_| self.flip.is_none())
    }

    pub fn flip_at(&self, alpha: f32) -> Option<f32> {
        let flip = self.flip.as_ref()?;
        if self.combat.life == 0 {
            return None;
        }
        let alpha = if self.previous == self.center {
            1.
        } else {
            alpha
        };
        Some(f32::from(flip.elapsed - 1) + alpha)
    }

    pub fn vertical_speed(&self) -> f32 {
        self.velocity.y
    }

    // Sample the same point between physics poses as the rendered root.
    pub fn stride_at(&self, alpha: f32) -> f32 {
        if let Some(pose) = self.presentation.and_then(|m| m.autoplay) {
            return pose.stride;
        }
        self.stride - (1. - alpha) * (self.center - self.previous).xz().length()
    }

    pub fn running(&self) -> bool {
        if let Some(pose) = self.presentation.and_then(|m| m.autoplay) {
            return self.grounded && pose.moving;
        }
        self.grounded
            && ((self.center - self.previous).xz().length_squared() > 0.000004
                || self.combat.stop > 0 && self.velocity.xz().length() > 0.12)
    }

    pub fn launch(&mut self, speed: f32) {
        self.grace = 0;
        self.landing = 0;
        self.air_jumps = MAX_JUMPS - 1;
        self.flip = None;
        self.grounded = false;
        self.velocity *= 0.25;
        self.velocity.y = speed;
    }

    fn air_speed(&self) -> f32 {
        self.stats.speed * self.stats.air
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
            _ if !self.grounded => self.air_speed(),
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
        let flat = self.velocity.xz().move_towards(
            self.aim
                * speed
                * self.combat.silk.as_ref().map_or(1., |s| s.speed())
                * self.combat.rain.as_ref().map_or(1., |r| r.speed())
                * self.combat.bow.as_ref().map_or(1., |b| b.speed()),
            acceleration * dt,
        );
        self.velocity.x = flat.x;
        self.velocity.z = flat.y;
        if self.flip.is_none() && (self.aim != Vec2::ZERO || self.turn_to_face) {
            let dir = if self.aim != Vec2::ZERO {
                self.aim
            } else {
                self.combat.face
            };
            if dir != Vec2::ZERO {
                let target = (-dir.y).atan2(dir.x);
                let diff = target - self.yaw;
                let angle = diff.sin().atan2(diff.cos());
                if self.combat.swing.is_some() || angle.abs() <= 24. * dt {
                    self.yaw = target;
                    self.turn_to_face = false;
                } else {
                    self.yaw += angle.clamp(-24. * dt, 24. * dt);
                }
            } else {
                self.turn_to_face = false;
            }
        }
    }

    fn jump(&mut self, speed: f32) {
        if self.grace > 0 {
            self.grace = 0;
        } else {
            self.air_jumps -= 1;
            self.air_step_origin = Some((self.feet(1.), 0));
        }
        self.takeoff = Some((self.combat.tick, MAX_JUMPS - self.jumps()));
        self.buffered = 0;
        self.combat.hang = 0;
        self.velocity.y = speed;
        self.landing = 0;
        self.grounded = false;
    }

    // A strike keeps its startup and damage window. Its recovery can overlap a
    // flip, and a new attack can take over without stacking two movement bursts.
    fn update_flip(&mut self) {
        if self.flip.is_none() && self.buffered == 0 {
            return;
        }
        if self
            .combat
            .swing
            .as_ref()
            .is_some_and(|a| a.t < a.kind.data().end)
        {
            self.flip = None;
        } else if self.buffered > 0 && self.can_flip() {
            if let Some(b) = &mut self.combat.bow {
                b.cancel();
                b.draw = None;
            }
            self.jump(FLIP_LIFT);
            self.velocity.x = 0.;
            self.velocity.z = 0.;
            self.yaw = (-self.jump_face.y).atan2(self.jump_face.x);
            self.turn_to_face = false;
            self.flip = Some(Flip {
                direction: self.jump_face,
                elapsed: 1,
            });
        } else if let Some(flip) = &mut self.flip {
            if flip.elapsed == FLIP_TICKS {
                self.flip = None;
            } else {
                flip.elapsed += 1;
            }
        }
    }

    pub fn release_input(&mut self) {
        self.aim = Vec2::ZERO;
        self.buffered = 0;
        self.combat.release();
    }

    #[cfg(any(headless, test))]
    pub fn release_stale_input(&mut self) {
        self.aim = Vec2::ZERO;
        self.buffered = 0;
        self.combat.release_stale();
    }

    pub fn apply_input(&mut self, actions: &Actions, slots: [Strike; 3]) {
        if actions.cancel {
            self.release_input();
            return;
        }
        self.aim = actions.heading();
        if self.aim != Vec2::ZERO {
            self.combat.face = self.aim;
            self.turn_to_face = true;
            if self.combat.swing.is_some() && self.flip.is_none() {
                self.yaw = (-self.aim.y).atan2(self.aim.x);
                self.turn_to_face = false;
            }
        }
        self.combat
            .read(actions.slots, self.attacks_in_air(), slots);
        if actions.direction != Vec2::ZERO
            && actions.slots[1].pressed
            && let Some(b) = &mut self.combat.bow
        {
            b.target = None;
        }
        if actions.released & 2 != 0
            && let Some(b) = &mut self.combat.bow
        {
            b.release_k();
        }
        if actions.jump {
            self.buffered = BUFFER;
            // A release or turn can arrive before the next non-frozen step.
            self.jump_face = self.combat.face;
        }
    }

    fn recover_fall(&mut self, scene: Scene) {
        if let Some((saved_scene, center)) = self.safe_ground
            && saved_scene == scene
        {
            let mut recovered = Self {
                center,
                previous: center,
                support_y: center.y - HALF_HEIGHT,
                yaw: self.yaw,
                ..Self::default()
            };
            recovered.combat.face = self.combat.face;
            self.relocate(recovered);
            self.safe_ground = Some((scene, center));
            return;
        }
        self.relocate(if let Scene::Field(r) = scene {
            Self::field(r, r.entry())
        } else if let Scene::Trial(_, trial) = scene {
            Self::at(scene, trial.start())
        } else if scene.is_city() {
            Self::in_city(scene, crate::town::SPAWN)
        } else {
            Self::default()
        });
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

pub(crate) fn step(
    mut actors: Query<(&Character, &Visit, &mut Hero, &crate::progression::Progress)>,
    mut arenas: ResMut<Arenas>,
    (input, shared): (Res<InputQueue>, Option<Res<crate::auto::SharedSimulation>>),
    mut costs: Option<ResMut<crate::simulation::Costs>>,
    collider_epoch: Option<Res<crate::simulation::ColliderEpoch>>,
    slide: MoveAndSlide,
    time: Res<Time<Fixed>>,
) {
    let start = std::time::Instant::now();
    let shared_world = shared.is_some();
    let epoch = collider_epoch.map_or(0, |e| e.0);
    let mut ai = 0;
    // Keep stopped players targetable while a teammate is still moving.
    // If everyone in a court is stopped, freeze that court's guards too.
    let mut players = Vec::new();
    for (character, visit, hero, progress) in &mut actors {
        let h = hero.into_inner();
        h.stats = character.school.stats(progress);
        h.combat.damage_log.clear();
        h.previous = h.center;
        let alive = !input.paused && h.combat.life > 0;
        let moving = alive && h.combat.stop == 0;
        if moving {
            h.landing = h.landing.saturating_sub(1);
            h.air_step_origin = h
                .air_step_origin
                .and_then(|(pos, age)| (age < 16).then_some((pos, age + 1)));
            // Resolve takeoff before selecting ground/air attacks. The third
            // jump is always airborne, so it can yield to a simultaneous strike.
            if h.buffered > 0 && !h.combat.diving() && h.jumps() > 1 {
                h.jump(JUMP_SPEED * if h.grace > 0 { 1. } else { h.stats.air });
            }
            h.combat.begin_for(
                character.school,
                h.attacks_in_air(),
                progress,
                matches!(visit.scene, Scene::Field(_) | Scene::Trial(..)),
            );
            h.update_flip();
            h.buffered = h.buffered.saturating_sub(1);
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
    let combat = start.elapsed().as_micros() as u64;
    for group in players.chunk_by_mut(|a, b| a.scene == b.scene) {
        let scene = group[0].scene;
        let single_offline = !shared_world && group.len() == 1;
        let arena = arenas.get_mut(scene);
        arena.flashes.retain_mut(|(f, t)| {
            *t = t.saturating_sub(1);
            *t > 0
                && group
                    .binary_search_by_key(&f.anchor.0, |p| p.id)
                    .is_ok_and(|i| {
                        let p = &group[i];
                        p.hero.placement == f.anchor.1 && p.hero.combat.life > 0
                    })
        });
        arena.arrows.retain(|a| {
            group
                .binary_search_by_key(&a.owner, |p| p.id)
                .is_ok_and(|i| {
                    let p = &group[i];
                    p.hero.placement == a.placement && p.hero.combat.life > 0
                })
        });
        let active_scene = if single_offline {
            group.iter().any(|p| p.advancing)
        } else {
            !input.paused && group.iter().any(|p| p.hero.combat.life > 0)
        };
        if !active_scene {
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
            let t = std::time::Instant::now();
            arena.advance(&mut targets, &slide, time.delta(), epoch);
            ai += t.elapsed().as_micros() as u64;
        }
        // 同一固定步、同一场景只查询静态地形。只共享完全相同的胶囊扫掠，
        // 保持角色的碰撞响应、攻击结算及对怪物的修改按角色顺序执行。
        let mut sweeps = (group.len() >= 8).then(|| Sweeps::with_capacity(group.len()));
        for player in group.iter_mut() {
            let h = &mut *player.hero;
            if !player.advancing || h.combat.life == 0 {
                continue;
            }
            integrate_motion(h, &arena.mobs, &slide, &time, sweeps.as_mut(), epoch);
            if h.grounded && h.center.y >= -2. {
                h.safe_ground = Some((scene, h.center));
            }
            h.resolve_with(&mut arena.mobs, Some(&slide), single_offline);
            crate::rain::step(h, &mut arena.mobs, &slide);
            crate::silk::step(h, &mut arena.mobs, &slide);
            if let Some(arrow) = crate::archery::shoot(h, player.id, &arena.mobs, &slide) {
                arena.arrows.push(arrow);
            }
            if h.center.y < -5. {
                h.recover_fall(scene);
            }
        }
        arena.arrows.sort_by_key(|a| (a.owner, a.start));
        arena.arrows.retain_mut(|arrow| {
            let Ok(i) = group.binary_search_by_key(&arrow.owner, |p| p.id) else {
                return false;
            };
            let h = &mut group[i].hero;
            let alive = arrow.step(h, &mut arena.mobs, &slide);
            if !alive
                && h.combat.life > 0
                && h.placement == arrow.placement
                && h.combat.tick.saturating_sub(arrow.start) < 3
                && let Some(pic) = arrow.picture(true)
            {
                arena.flashes.push((pic, 3));
            }
            alive
        });
        if !arena.mobs.is_empty() {
            for p in group.iter() {
                for &(mob_id, dealt) in &p.hero.combat.damage_log {
                    if let Some(m) = arena.mobs.iter_mut().find(|m| m.id() == mob_id) {
                        m.add_threat(p.id, dealt as f32);
                    }
                }
            }
        }
    }
    if let Some(ref mut c) = costs {
        c.0[2] = ai;
        c.0[3] = combat;
        c.0[4] = (start.elapsed().as_micros() as u64).saturating_sub(ai + combat);
    }
}

// Hero 的胶囊尺寸、扫掠参数、旋转和步长在同一组内恒定。位级比较避免量化误差。
type Sweeps = std::collections::HashMap<([[u32; 3]; 2], bool), (MoveAndSlideOutput, bool)>;

fn sweep_key(start: Vec3, velocity: Vec3, can_snap: bool) -> ([[u32; 3]; 2], bool) {
    (
        [start, velocity].map(|v| v.to_array().map(f32::to_bits)),
        can_snap,
    )
}

fn memo_key(
    epoch: u32,
    dt: std::time::Duration,
    start: Vec3,
    velocity: Vec3,
    can_snap: bool,
) -> [u32; 8] {
    [
        epoch,
        (dt.subsec_nanos() << 1) | u32::from(can_snap),
        start.x.to_bits(),
        start.y.to_bits(),
        start.z.to_bits(),
        velocity.x.to_bits(),
        velocity.y.to_bits(),
        velocity.z.to_bits(),
    ]
}

fn integrate_motion(
    h: &mut Hero,
    mobs: &[Demon],
    slide: &MoveAndSlide,
    time: &Time<Fixed>,
    sweeps: Option<&mut Sweeps>,
    epoch: u32,
) {
    let dt = time.delta_secs();
    h.steer(dt, mobs);
    h.velocity.y = match &h.combat.swing {
        Some(a) if a.diving() && a.t < 8 => (h.velocity.y - 0.5).clamp(0.35, 3.),
        Some(a) if a.diving() => -20.,
        _ if h.combat.hang > 0 => {
            h.combat.hang -= 1;
            0.
        }
        _ if !h.grounded
            && h.velocity.y <= 0.
            && h.combat.rain.as_ref().is_some_and(|r| r.glide()) =>
        {
            (h.velocity.y - 15. * dt).max(-6.)
        }
        _ => (h.velocity.y - 30. * dt).max(-22.),
    };
    let mut sweep = h.velocity;
    let dash = h.combat.swing.as_ref().is_some_and(|a| a.traveling(a.t));
    let breeze = h
        .combat
        .rain
        .as_ref()
        .and_then(|r| r.slide())
        .or_else(|| h.combat.silk.as_ref().and_then(|s| s.slide()));
    let retreat = h.combat.bow.as_ref().and_then(|b| b.retreat(h.combat.tick));
    if let Some(delta) = retreat {
        let pos = h.feet(1.);
        let dir = delta.normalize_or_zero();
        let mut length = delta.length();
        for m in mobs
            .iter()
            .filter(|m| m.hp > 0 && (m.pos.y - pos.y).abs() < 1.35)
        {
            let v = (m.pos - pos).xz();
            let along = v.dot(dir);
            let radius = 0.32 + 0.33 * m.scale();
            let disc = radius * radius - v.perp_dot(dir).powi(2);
            if along > 0. && disc > 0. {
                length = length.min((along - disc.sqrt()).max(0.));
            }
        }
        let speed = dir * length / dt;
        sweep.x = speed.x;
        sweep.z = speed.y;
        h.velocity.x = 0.;
        h.velocity.z = 0.;
    } else if let Some(v) = breeze {
        sweep.x = v.x / dt;
        sweep.z = v.y / dt;
        h.velocity.x = 0.;
        h.velocity.z = 0.;
    } else if dash {
        let speed = h.combat.swing.as_ref().unwrap().dash_speed();
        sweep.x = h.combat.face.x * speed;
        sweep.z = h.combat.face.y * speed;
    } else if let Some(flip) = &h.flip {
        let speed = FLIP_DISTANCE / (f32::from(FLIP_TICKS) * dt);
        sweep.x = flip.direction.x * speed;
        sweep.z = flip.direction.y * speed;
    }
    // A successful shield shove is consumed through the capsule sweep,
    // never by teleporting or adding to the player's input velocity.
    let shove = h.combat.shove.clamp_length_max(0.085);
    h.combat.shove -= shove;
    sweep += vec3(shove.x, 0., shove.y) / dt;
    // A grazing capsule-floor contact can consume an entire fast sweep.
    // Start just clear and include that clearance in the downward travel.
    let lift = if (dash || retreat.is_some() || breeze.is_some()) && h.grounded && sweep.y <= 0. {
        SKIN * 2.
    } else {
        0.
    };
    sweep.y -= lift / dt;
    let start = h.center + Vec3::Y * lift;
    let can_snap = h.grounded
        && h.velocity.y <= 0.
        && h.flip.is_none()
        && shove == Vec2::ZERO
        && !h.combat.diving()
        && h.combat.hang == 0;
    let mkey = (epoch != 0).then(|| memo_key(epoch, time.delta(), start, sweep, can_snap));
    let (out, floor) = if let Some(key) = mkey
        && let Some((out, floor)) = h.last_sweep.get(&key)
    {
        (out, floor)
    } else {
        let query = || {
            let mut floor = false;
            let mut out = slide.move_and_slide(
                &h.shape,
                start,
                Quat::IDENTITY,
                sweep,
                time.delta(),
                &MoveAndSlideConfig {
                    skin_width: SKIN,
                    ..default()
                },
                &default(),
                |hit| {
                    floor |= hit.normal.y > 0.78;
                    MoveAndSlideHitResponse::Accept
                },
            );
            if !floor && can_snap {
                let mut snap_floor = false;
                let snap_out = slide.move_and_slide(
                    &h.shape,
                    out.position,
                    Quat::IDENTITY,
                    Vec3::NEG_Y * (SLOPE_SNAP / dt),
                    time.delta(),
                    &MoveAndSlideConfig {
                        skin_width: SKIN,
                        ..default()
                    },
                    &default(),
                    |hit| {
                        snap_floor |= hit.normal.y > 0.78;
                        MoveAndSlideHitResponse::Accept
                    },
                );
                if snap_floor {
                    out.position = snap_out.position;
                    floor = true;
                }
            }
            (out, floor)
        };
        let result = match sweeps {
            Some(cache) => *cache
                .entry(sweep_key(start, sweep, can_snap))
                .or_insert_with(query),
            None => query(),
        };
        if let Some(key) = mkey {
            h.last_sweep.insert(key, result);
        }
        result
    };
    let supported = floor && h.velocity.y <= 0.;
    h.center = out.position;
    let burst =
        retreat.is_some() || breeze.is_some() || dash || h.flip.is_some() || shove != Vec2::ZERO;
    if supported {
        if !h.grounded && h.velocity.y < -2. {
            h.landing = 7;
        }
        h.combat.landed();
        h.grace = GRACE;
        h.air_jumps = MAX_JUMPS - 1;
        h.flip = None;
        h.support_y = h.center.y - HALF_HEIGHT;
        h.stride += (h.center - h.previous).xz().length();
    } else {
        h.grace = h.grace.saturating_sub(1);
    }
    h.grounded = supported;
    if h.aim == Vec2::ZERO && h.flip.as_ref().is_some_and(|f| f.elapsed == FLIP_TICKS) {
        // Hand the last airborne sweep back to normal steering at air speed.
        // Scale the projected vector so walls remove momentum into the wall.
        let carry = (h.air_speed() / sweep.xz().length()).min(1.);
        h.velocity = out.projected_velocity * vec3(carry, 1., carry);
    } else if burst {
        h.velocity.y = out.projected_velocity.y;
    } else {
        h.velocity = out.projected_velocity;
    }
    // Contacts with a convex edge must never catapult the player upwards.
    h.velocity.y = if supported {
        0.
    } else {
        let projected = h.velocity.y.min((h.center.y - h.previous.y) / dt);
        // 大坐标下位置差分有舍入误差，投影后仍须保持缓降限速。
        if h.combat.rain.as_ref().is_some_and(|r| r.glide()) {
            projected.max(-6.)
        } else {
            projected
        }
    };
}
// Presentation only. The server keeps exclusive ownership of collision,
// targeting, travel and damage. All of these still read Hero::feet.
#[derive(Clone, Copy)]
struct Motion {
    from: Vec3,
    visible: Vec3,
    age: f32,
    span: f32,
    autoplay: Option<WalkPose>,
    combat: Option<CombatPose>,
}

#[derive(Clone, Copy)]
struct WalkPose {
    yaw: f32,
    stride: f32,
    moving: bool,
}
impl Hero {
    pub(crate) fn step_predicted(
        &mut self,
        character: &Character,
        visit: &Visit,
        progress: &crate::progression::Progress,
        mobs: &[Demon],
        slide: &MoveAndSlide,
        time: &Time<Fixed>,
    ) {
        self.stats = character.school.stats(progress);
        self.combat.damage_log.clear();
        self.previous = self.center;
        // On the server input.paused is always false, so airborne heroes keep
        // falling even when the client opens the map or menu.
        let alive = self.combat.life > 0;
        let moving = alive && self.combat.stop == 0;
        if moving {
            self.landing = self.landing.saturating_sub(1);
            self.air_step_origin = self
                .air_step_origin
                .and_then(|(pos, age)| (age < 16).then_some((pos, age + 1)));
            if self.buffered > 0 && !self.combat.diving() && self.jumps() > 1 {
                self.jump(JUMP_SPEED * if self.grace > 0 { 1. } else { self.stats.air });
            }
            self.combat.begin_for(
                character.school,
                self.attacks_in_air(),
                progress,
                matches!(visit.scene, Scene::Field(_) | Scene::Trial(..)),
            );
            self.update_flip();
            self.buffered = self.buffered.saturating_sub(1);
            integrate_motion(self, mobs, slide, time, None, 0);
            if self.grounded && self.center.y >= -2. {
                self.safe_ground = Some((visit.scene, self.center));
            }
            self.predict_swing(mobs, slide);
            crate::rain::step(self, &mut [], slide);
            crate::silk::predict(self, mobs, slide);
            #[cfg(not(headless))]
            if let Some(mut arrow) = crate::archery::shoot(self, character.id, mobs, slide) {
                let step = (arrow.speed / 60.).min(arrow.remaining);
                for bolt in &mut arrow.bolts {
                    bolt.pos += bolt.direction * step;
                }
                arrow.distance = step;
                let b = self.combat.bow.as_mut().unwrap();
                b.ghost = arrow.picture(true);
            }
            if self.center.y < -5. {
                self.recover_fall(visit.scene);
            }
        } else if alive {
            self.combat.stop -= 1;
        }
        self.recall.landing = self.recall.landing.saturating_sub(1);
        if self.recall.ticks > 0 {
            if !self.grounded || self.combat.stop > 0 || self.combat.busy() {
                self.recall.ticks = 0;
            } else if self.recall.ticks < crate::recall::TICKS - 1 {
                self.recall.ticks += 1;
            }
        }
    }
    pub(crate) fn display_feet(&self, alpha: f32) -> Vec3 {
        self.presentation
            .as_ref()
            .map_or_else(|| self.feet(alpha), |m| m.visible)
            + self.visual_offset
    }
    pub(crate) fn reconcile_predicted(&mut self, old: &Self, alpha: f32) -> f32 {
        // Keep the sword ribbon continuous across minor reconciliation ticks.
        if let (Some(old_s), Some(new_s)) = (&old.combat.swing, &mut self.combat.swing)
            && new_s.kind == old_s.kind
            && new_s.t.abs_diff(old_s.t) <= 6
        {
            new_s.started_at = old_s.started_at;
        }
        let old_visible = old.display_feet(alpha);
        let delta = old_visible - self.feet(alpha);
        let err = delta.length();
        self.presentation = None;
        if self.placement == old.placement
            && self.combat.life > 0
            && old.combat.life > 0
            && err < SNAP_DISTANCE
        {
            self.visual_offset = if err >= 0.0005 { delta } else { Vec3::ZERO };
        } else {
            self.visual_offset = Vec3::ZERO;
        }
        err
    }
    pub(crate) fn decay_visual_offset(&mut self, dt: f32) {
        // Larger high-RTT corrections converge crisply; medium corrections stay
        // gentle enough not to overpower a walking step.
        let sq = self.visual_offset.length_squared();
        let rate = if sq > 1.0 {
            14.
        } else if sq > 0.15 * 0.15 {
            10.
        } else {
            22.
        };
        self.visual_offset *= (-rate * dt).exp();
        if self.visual_offset.length_squared() < 1e-6 {
            self.visual_offset = Vec3::ZERO;
        }
    }
    pub(crate) fn display_combat(&self) -> CombatPose {
        self.presentation
            .as_ref()
            .and_then(|m| m.combat)
            .unwrap_or_else(|| CombatPose::from_hero(self))
    }
    pub(crate) fn display_rain(&self) -> Option<RainPose> {
        self.display_combat().rain
    }
    pub(crate) fn display_bow(&self) -> Option<BowPose> {
        self.display_combat().bow
    }
    pub(crate) fn display_tick(&self) -> f64 {
        self.display_combat().tick
    }
    pub(crate) fn show_autoplay(
        &mut self,
        visible: Vec3,
        yaw: f32,
        stride: f32,
        moving: bool,
        combat: CombatPose,
    ) {
        // Unlike a remote peer, this Hero also drives local targeting and
        // navigation. Leave its simulation state, including previous, intact.
        self.visual_offset = Vec3::ZERO;
        self.presentation = Some(Motion {
            from: visible,
            visible,
            age: 0.,
            span: 0.05,
            autoplay: Some(WalkPose {
                yaw,
                stride,
                moving,
            }),
            combat: Some(combat),
        });
    }
    pub(crate) fn display_yaw(&self) -> f32 {
        self.presentation
            .and_then(|m| m.autoplay)
            .map_or(self.yaw, |pose| pose.yaw)
    }
    pub(crate) fn resume_prediction(&mut self) {
        if let Some(m) = self.presentation.take() {
            let offset = m.visible - self.feet(1.);
            self.visual_offset = if offset.length_squared() < SNAP_DISTANCE * SNAP_DISTANCE {
                offset
            } else {
                Vec3::ZERO
            };
        }
    }
    pub(crate) fn set_remote_feet(
        &mut self,
        visible: Vec3,
        moving_dir: Option<Vec2>,
        combat: Option<CombatPose>,
    ) {
        self.visual_offset = Vec3::ZERO;
        self.presentation = Some(Motion {
            from: visible,
            visible,
            age: 0.,
            span: 0.05,
            autoplay: None,
            combat,
        });
        // Keep Hero::running() and stride_at(alpha) aligned with the interpolated
        // timeline rather than the raw 20 Hz snapshot pair.
        self.previous = match moving_dir {
            Some(d) => self.center - vec3(d.x, 0., d.y) * 0.003,
            None => self.center,
        };
    }
    pub(crate) fn reconcile(&mut self, old: &Self) {
        let from = old.display_feet(1.);
        if self.placement == old.placement
            && self.combat.life > 0
            && old.combat.life > 0
            && from.distance_squared(self.feet(1.)) < 2.25
        {
            self.presentation = Some(Motion {
                from,
                visible: from,
                age: 0.,
                span: 0.05,
                autoplay: None,
                combat: None,
            });
        }
    }
    /// Absorb irregular delivery on remote models only. Keep the local
    /// response curve and all authoritative positions untouched. Never project
    /// another player beyond the last confirmed point.
    pub(crate) fn reconcile_peer(&mut self, old: &Self) {
        self.reconcile(old);
        if let (Some(previous), Some(next)) = (&old.presentation, &mut self.presentation)
            && previous.age < 0.15
            && self.combat.stop == 0
            && self.combat.swing.is_none()
        {
            // Ignore sub-frame noise. A late picture widens the interpolation
            // window, which decays back to one normal snapshot interval.
            let late = (previous.age - 0.055).clamp(0., 0.025);
            next.span = 0.05 + late.max((previous.span - 0.05) * 0.75);
        }
    }
    pub(crate) fn animate_network(&mut self, dt: f32, heading: Option<Vec2>) {
        let target = self.feet(1.);
        let Some(m) = &mut self.presentation else {
            return;
        };
        m.age += dt;
        let mut lead = Vec3::ZERO;
        if let Some(dir) = heading
            && self.grounded
            && self.combat.swing.is_none()
            && self.combat.stop == 0
            && self.recall.ticks == 0
            && self.combat.life > 0
        {
            // One replaceable picture spans three fixed ticks. Ease back
            // when updates stop or the server has resolved a wall collision.
            let horizon = (0.15 - m.age).clamp(0., 0.05);
            let desired = dir * self.stats.speed;
            let v = self.velocity.xz().move_towards(desired, 48. * horizon);
            let predicted = if self.aim == dir {
                self.velocity.xz()
            } else {
                v
            };
            lead = (predicted * horizon)
                .clamp_length_max(0.35)
                .extend(0.)
                .xzy();
        }
        let t = (m.age / m.span).min(1.);
        m.visible = m.from.lerp(target + lead, t);
    }
}

#[cfg(test)]
mod online_motion_tests;
