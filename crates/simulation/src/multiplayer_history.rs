const PEER_BUFFER_DEFAULT: f32 = 0.085;
const PEER_BUFFER_MIN: f32 = 0.075;
const PEER_BUFFER_MAX: f32 = 0.200;
const PEER_EXTRAPOLATE_MAX: f32 = 0.100;

pub(crate) struct PeerClock {
    initialized: bool,
    est_tick: f64,
    pub(crate) buffer_secs: f32,
    target_buffer_secs: f32,
    last_peer_arrival: Option<f64>,
    intervals: std::collections::VecDeque<f32>,
}

impl Default for PeerClock {
    fn default() -> Self {
        Self {
            initialized: false,
            est_tick: 0.,
            buffer_secs: PEER_BUFFER_DEFAULT,
            target_buffer_secs: PEER_BUFFER_DEFAULT,
            last_peer_arrival: None,
            intervals: std::collections::VecDeque::new(),
        }
    }
}

impl PeerClock {
    fn observe(&mut self, tick: u64, now: f64, distinct_peer_step: bool, same_line: bool) {
        if !self.initialized || !same_line || (tick as f64 - self.est_tick).abs() > 30. {
            self.initialized = true;
            self.est_tick = tick as f64;
            self.last_peer_arrival = Some(now);
            if !same_line {
                self.intervals.clear();
                self.buffer_secs = PEER_BUFFER_DEFAULT;
                self.target_buffer_secs = PEER_BUFFER_DEFAULT;
            }
            return;
        }
        let drift = tick as f64 - self.est_tick;
        self.est_tick += drift * if drift > 0. { 0.25 } else { 0.05 };
        if distinct_peer_step {
            if let Some(prev) = self.last_peer_arrival {
                let dt = (now - prev) as f32;
                if (0.015..=0.50).contains(&dt) {
                    if self.intervals.len() == 32 {
                        self.intervals.pop_front();
                    }
                    self.intervals.push_back(dt);
                    if self.intervals.len() >= 4 {
                        let mut sorted: Vec<f32> = self.intervals.iter().copied().collect();
                        sorted.sort_unstable_by(f32::total_cmp);
                        let p95 = sorted[(sorted.len() * 95).div_ceil(100) - 1];
                        self.target_buffer_secs =
                            (p95 * 1.15).clamp(PEER_BUFFER_MIN, PEER_BUFFER_MAX);
                    }
                }
            }
            self.last_peer_arrival = Some(now);
        }
    }

    fn advance(&mut self, dt: f32) {
        if !self.initialized {
            return;
        }
        self.est_tick += f64::from(dt) * f64::from(game_core::TICK_HZ);
        let rate = if self.target_buffer_secs > self.buffer_secs {
            8.
        } else {
            1.5
        };
        self.buffer_secs +=
            (self.target_buffer_secs - self.buffer_secs) * (1. - (-rate * dt).exp());
        self.buffer_secs = self.buffer_secs.clamp(PEER_BUFFER_MIN, PEER_BUFFER_MAX);
    }

    pub(crate) fn render_tick(&self) -> f64 {
        self.est_tick - f64::from(self.buffer_secs) * f64::from(game_core::TICK_HZ)
    }
}

struct PeerSample {
    tick: u64,
    feet: Vec3,
    velocity: Vec3,
    yaw: f32,
    stride: f32,
    hero: Hero,
}

#[derive(Default)]
pub(crate) struct PeerTimeline {
    samples: std::collections::VecDeque<PeerSample>,
    catchup_offset: Vec3,
    applied_tick: Option<u64>,
}

impl PeerTimeline {
    fn is_reused_block(&self, hero: &Hero) -> bool {
        let Some(last) = self.samples.back() else {
            return false;
        };
        last.hero.combat.life > 0
            && hero.combat.life > 0
            && (hero.combat.tick, hero.combat.stop, hero.placement)
                == (
                    last.hero.combat.tick,
                    last.hero.combat.stop,
                    last.hero.placement,
                )
    }

    fn push(
        &mut self,
        tick: u64,
        hero: Hero,
        same_line: bool,
        current_visible: Vec3,
        render_tick: f64,
    ) -> bool {
        let feet = hero.feet(1.);
        let reset = !same_line
            || self.samples.back().is_some_and(|last| {
                last.hero.placement != hero.placement
                    || (last.hero.combat.life == 0 && hero.combat.life > 0)
                    || last.feet.distance_squared(feet) > 36.
            });
        if reset {
            self.samples.clear();
            self.catchup_offset = Vec3::ZERO;
            self.applied_tick = None;
        } else if self.is_reused_block(&hero)
            || self.samples.back().is_some_and(|last| tick <= last.tick)
        {
            return false;
        }
        let was_extrapolating = self
            .samples
            .back()
            .is_some_and(|last| render_tick > last.tick as f64);
        self.samples.push_back(PeerSample {
            tick,
            feet,
            velocity: hero.velocity,
            yaw: hero.yaw,
            stride: hero.stride,
            hero,
        });
        while self.samples.len() > 2 && self.samples[1].tick as f64 <= render_tick {
            self.samples.pop_front();
        }
        while self.samples.len() > 16 {
            self.samples.pop_front();
        }
        if was_extrapolating
            && let Some((_, _, _, raw_feet, ..)) = self.evaluate_ref(render_tick, Vec3::ZERO)
            && current_visible.distance_squared(raw_feet) < 2.25
        {
            self.catchup_offset = current_visible - raw_feet;
        }
        true
    }

    #[allow(clippy::type_complexity)]
    fn evaluate_ref(
        &self,
        render_tick: f64,
        catchup_offset: Vec3,
    ) -> Option<(
        u64,
        &Hero,
        Option<u8>,
        Vec3,
        f32,
        f32,
        Option<Vec2>,
        crate::movement::CombatPose,
    )> {
        let first = self.samples.front()?;
        if render_tick <= first.tick as f64 {
            let combat = crate::movement::CombatPose::from_hero(&first.hero);
            return Some((
                first.tick,
                &first.hero,
                None,
                first.feet,
                first.yaw,
                first.stride,
                None,
                combat,
            ));
        }
        for pair in self.samples.iter().zip(self.samples.iter().skip(1)) {
            let (a, b) = pair;
            if render_tick <= b.tick as f64 {
                let span = (b.tick - a.tick).max(1) as f64;
                let t = ((render_tick - a.tick as f64) / span).clamp(0., 1.) as f32;
                let raw_feet = a.feet.lerp(b.feet, t);
                let diff = b.yaw - a.yaw;
                let yaw = a.yaw + diff.sin().atan2(diff.cos()) * t;
                let stride = a.stride + (b.stride - a.stride) * t;
                let flat_delta = (b.feet - a.feet).xz();
                let moving_dir =
                    (flat_delta.length_squared() > 4e-6).then(|| flat_delta.normalize());
                let hand_offset = Vec3::Y * crate::movement::HALF_HEIGHT;
                let combat = crate::movement::CombatPose::interpolate(
                    crate::movement::CombatPose::from_hero(&a.hero),
                    crate::movement::CombatPose::from_hero(&b.hero),
                    crate::movement::PoseSpan {
                        a_tick: a.tick,
                        b_tick: b.tick,
                        a_hand: a.feet + hand_offset,
                        b_hand: b.feet + hand_offset,
                        hand: raw_feet + catchup_offset + hand_offset,
                        t,
                    },
                );
                let (sample_tick, base_hero) = if t < 1. {
                    (a.tick, &a.hero)
                } else {
                    (b.tick, &b.hero)
                };
                let swing_frame = if let (Some(sa), Some(sb)) =
                    (&a.hero.combat.swing, &b.hero.combat.swing)
                    && sa.started_at == sb.started_at
                    && sa.kind == sb.kind
                {
                    let f =
                        f32::from(sa.frame()) + (f32::from(sb.frame()) - f32::from(sa.frame())) * t;
                    Some(f.round() as u8)
                } else {
                    None
                };
                return Some((
                    sample_tick,
                    base_hero,
                    swing_frame,
                    raw_feet,
                    yaw,
                    stride,
                    moving_dir,
                    combat,
                ));
            }
        }
        let last = self.samples.back()?;
        let over_secs = (((render_tick - last.tick as f64) / f64::from(game_core::TICK_HZ)).max(0.)
            as f32)
            .min(PEER_EXTRAPOLATE_MAX);
        let can_extrapolate =
            last.hero.combat.life > 0 && last.hero.combat.stop == 0 && last.hero.recall.ticks == 0;
        let raw_feet = if can_extrapolate {
            if last.hero.grounded {
                last.feet + vec3(last.velocity.x, 0., last.velocity.z) * over_secs
            } else {
                let mut p = last.feet
                    + last.velocity * over_secs
                    + Vec3::NEG_Y * (0.5 * 30. * over_secs * over_secs);
                p.y = p.y.max(last.hero.support_y);
                p
            }
        } else {
            last.feet
        };
        let stride = last.stride
            + if can_extrapolate {
                last.velocity.xz().length() * over_secs
            } else {
                0.
            };
        let moving_dir = (can_extrapolate
            && over_secs < PEER_EXTRAPOLATE_MAX
            && last.velocity.xz().length_squared() > 0.02)
            .then(|| last.velocity.xz().normalize());
        let combat = crate::movement::CombatPose::from_hero(&last.hero);
        Some((
            last.tick,
            &last.hero,
            None,
            raw_feet,
            last.yaw,
            stride,
            moving_dir,
            combat,
        ))
    }

    fn sample_into(&mut self, out: &mut Hero, render_tick: f64, dt: f32) {
        self.catchup_offset *= (-16. * dt).exp();
        if self.catchup_offset.length_squared() < 1e-6 {
            self.catchup_offset = Vec3::ZERO;
        }
        let Some(first_tick) = self.samples.front().map(|f| f.tick) else {
            return;
        };
        if render_tick <= first_tick as f64 {
            self.catchup_offset = Vec3::ZERO;
        }
        let catchup = self.catchup_offset;
        let applied_tick = self.applied_tick;
        let Some((sample_tick, base_hero, swing_frame, raw_feet, yaw, stride, moving_dir, combat)) =
            self.evaluate_ref(render_tick, catchup)
        else {
            return;
        };
        if applied_tick != Some(sample_tick) {
            out.clone_from(base_hero);
        } else if swing_frame.is_none() {
            out.combat.swing.clone_from(&base_hero.combat.swing);
        }
        if let Some(frame) = swing_frame {
            if let Some(out_s) = out.combat.swing.as_mut() {
                out_s.set_frame(frame);
            } else {
                out.combat.swing.clone_from(&base_hero.combat.swing);
                if let Some(out_s) = out.combat.swing.as_mut() {
                    out_s.set_frame(frame);
                }
            }
        }
        self.applied_tick = Some(sample_tick);
        out.yaw = yaw;
        out.stride = stride;
        out.set_remote_feet(raw_feet + catchup, moving_dir, Some(combat));
    }
}

fn animate(
    time: Res<Time<Real>>,
    mut net: ResMut<Network>,
    pilot: Single<&crate::auto::Pilot, With<LocalPlayer>>,
    mut local: Single<&mut Hero, With<LocalPlayer>>,
    mut peers: Query<&mut Other>,
) {
    if net.epoch == 0 {
        return;
    }
    let dt = time.delta_secs();
    net.motion.advance(dt);
    if net.social.hosting || pilot.enabled() {
        net.motion.show_local(&mut local);
    } else if net.predict && net.synced {
        local.decay_visual_offset(dt);
    } else {
        let [x, z] = net.previous.0;
        let dir = vec2(x as f32, z as f32).normalize_or_zero();
        local.animate_network(dt, Some(dir));
    }
    if net.peer_timeline {
        net.peer_clock.advance(dt);
        let render_tick = net.peer_clock.render_tick();
        for mut peer in &mut peers {
            let other = &mut *peer;
            other.timeline.sample_into(&mut other.hero, render_tick, dt);
        }
    } else {
        for mut peer in &mut peers {
            peer.hero.animate_network(dt, None);
        }
    }
}

impl Network {
    pub fn restock_pending(&self) -> bool {
        self.refill.is_some() || self.waiting.is_some()
    }
    pub fn restock(&mut self, order: Order, gold: u64) {
        self.refill = Some((order, gold));
    }
}

impl Network {
    fn ingest(
        &mut self,
        s: &Community,
        j: &Journal,
        notifications: crate::settings::Notifications,
    ) -> Option<String> {
        if self.social.party.first() != s.party.first() {
            self.logs[2].clear();
            self.arrivals[2] = 0;
        }
        if self.social.roster.guild != s.roster.guild {
            self.logs[4].clear();
            self.arrivals[4] = 0;
        }
        let count = if s.serial < self.social.serial {
            s.serial
        } else {
            s.serial - self.social.serial
        };
        for line in s.messages.iter().rev().take(count as usize).rev() {
            let Some(channel) = ["〔附近", "〔世界", "〔队伍", "〔私聊", "〔公会"]
                .iter()
                .position(|tag| line.starts_with(tag))
            else {
                continue;
            };
            if channel == 2 && s.party.is_empty() {
                continue;
            }
            self.logs[channel].push_back(line.clone());
            self.arrivals[channel] += 1;
        }
        let count = if j.serial < self.seen_info {
            j.serial
        } else {
            j.serial - self.seen_info
        };
        let newest = j.lines.iter().rev().take(count as usize);
        self.arrivals[5] += newest.len() as u64;
        self.logs[5].extend(newest.rev().cloned());
        self.seen_info = j.serial;
        // 首帧只建立基线。关闭通知时仍由 receive 接收最新名册，重新开启不补报。
        let mut notice = None;
        if self.synced {
            let alerts = presence::arrivals(&self.social.roster, &s.roster, &s.name, notifications);
            notice = match alerts.as_slice() {
                [] => None,
                [one] => Some(one.clone()),
                many => Some(format!("{} 人上线了，详见「信息」频道", many.len())),
            };
            self.arrivals[5] += alerts.len() as u64;
            self.logs[5].extend(alerts);
        }
        for log in &mut self.logs {
            while log.len() > 100 {
                log.pop_front();
            }
        }
        notice
    }
    pub(crate) fn hosting(&self) -> bool {
        self.social.hosting
    }
    pub(crate) fn hosting_panel(&mut self) {
        self.show_host = true;
    }
}
