use super::*;
use crate::{
    character::{Character, LocalPlayer},
    enemy::Demon,
    input::{InputQueue, Travel},
    inventory::Bag,
    loot::Journal,
    movement::Hero,
    progression::Progress,
    quests::Quests,
    save::Session,
    scene::{Arenas, Scene},
    town::Visit,
    wild::Kind::{self, *},
};

pub(super) const LAMPS: [Vec2; 2] = [vec2(-5., 5.), vec2(5., 5.)];
pub(super) const GATES: [Vec2; 3] = [vec2(-5., 5.), vec2(5., 0.), vec2(-5., -5.)];
pub(super) const FIRES: [Vec2; 3] = [vec2(-4., 5.), vec2(4., 0.), vec2(-4., -5.)];
pub(super) const CAMPS: [Vec2; 3] = [vec2(-19., 10.), vec2(19., 10.), vec2(0., -21.)];
pub(super) const SEALS: [Vec2; 4] = [Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y, Vec2::X];

impl Trial {
    pub fn markers(self) -> Vec<Vec2> {
        match self {
            Ink => vec![LAMPS[0], LAMPS[1], vec2(0., -6.)],
            Flood => GATES.to_vec(),
            Snow => FIRES.to_vec(),
            Sword => SEALS.map(|s| s * 5.).to_vec(),
            Tower => vec![],
            Wind => CAMPS.to_vec(),
        }
    }
    pub fn surface(self, p: Vec2) -> u32 {
        if p.abs().max_element() > self.radius() {
            return 0x08202b;
        }
        if self == Ink && p.y.abs() < 3. {
            return if p.x.abs() > 2. { 0x15415b } else { 0xad8550 };
        }
        if self == Wind
            && CAMPS
                .iter()
                .any(|&c| p.distance(c * (p.dot(c) / c.length_squared()).clamp(0., 1.)) < 2.)
        {
            return 0xad8550;
        }
        0x415861
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Phase {
    #[default]
    Explore,
    Fight,
    Pay,
    Blocked,
    Cleared,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Run {
    pub(crate) shared: bool,
    pub(crate) raid: bool,
    pub(crate) contribution: u64,
    pub(crate) floor: u8,
    pub(crate) home: Vec2,
    pub(crate) phase: Phase,
    pub(super) stage: u8,
    pub(crate) tick: u32,
    pub(crate) cooldown: [u16; 3],
    pub(crate) route: u8,
    pub(super) ward: u16,
    pub(super) right: bool,
    pub(super) warning: u8,
}

pub fn enter(
    v: &mut Visit,
    h: &mut Hero,
    p: &Progress,
    arenas: &mut Arenas,
    t: Trial,
    floor: u8,
) -> Result<(), String> {
    if !(1..=20).contains(&floor) || (t != Tower && floor != 1) {
        return Err("层数无效".into());
    }
    if !v.in_town()
        || p.level != 200
        || h.combat.life == 0
        || !h.grounded
        || h.support_y.abs() > 0.15
    {
        return Err("请在城内平地站稳后进入（需 200 级）".into());
    }
    let home = v.position(h);
    v.court_origin = v.scene.home();
    v.scene = arenas.trial(t);
    v.reading = false;
    begin(v, h, p, arenas, t, home, floor);
    Ok(())
}

fn begin(
    v: &Visit,
    h: &mut Hero,
    p: &Progress,
    arenas: &mut Arenas,
    t: Trial,
    home: Vec2,
    floor: u8,
) {
    h.reset_to(Hero::at(v.scene, t.start()));
    h.combat.life = p.stats().max_life;
    let arena = arenas.get_mut(v.scene);
    arena.mobs.clear();
    let mut run = Run {
        home,
        floor,
        right: matches!(v.scene,Scene::Trial(n,_) if n%2==0),
        ..default()
    };
    if t == Tower {
        run.phase = Phase::Fight;
        let tier = (floor - 1) / 5;
        let kinds = [InkSpirit, BronzeGuard, FrostWolf, CloudLance];
        if floor.is_multiple_of(5) {
            spawn(
                &mut arena.mobs,
                t,
                [Boss, SunLord, Puppeteer, Arbiter][tier as usize],
                vec2(0., -4.),
                10_000 + 280 * i32::from(floor),
            );
        }
        let n = match tier {
            0 => 1,
            1 => 4,
            2 => 2,
            _ => 3,
        };
        for i in 0..n {
            let offset = (floor as usize - 1) % 5;
            let pos =
                [vec2(-4., 0.), vec2(4., 0.), vec2(-5., -4.), vec2(5., -4.)][(i + offset) % 4];
            let m = spawn(
                &mut arena.mobs,
                t,
                kinds[(tier as usize + i + offset) % 4],
                pos,
                440 + 30 * i32::from(floor),
            );
            m.air_ward = tier == 2;
        }
    }
    arena.trial = Some(run);
}

pub(crate) fn spawn(
    mobs: &mut Vec<Demon>,
    t: Trial,
    kind: Kind,
    local: Vec2,
    hp: i32,
) -> &mut Demon {
    let p = t.origin().xz() + local;
    // Keep elites and bosses at least as tough as their final-chapter counterparts.
    let hp = hp.max(kind.rank().life(crate::progression::MAX_LEVEL));
    let mut m = Demon::new(p.x, p.y, hp, 25);
    m.kind = kind;
    m.level = 200;
    m.armor = 160;
    if kind.is_boss() {
        m.plan_boss();
    }
    mobs.push(m);
    mobs.last_mut().unwrap()
}

pub fn travel(
    v: &mut Visit,
    t: Trial,
    key: Option<Travel>,
    h: &mut Hero,
    p: &Progress,
    arenas: &mut Arenas,
) {
    let Some(key) = key else { return };
    let arena = arenas.get_mut(v.scene);
    let Some(r) = arena.trial.as_mut() else {
        return;
    };
    let home = v.return_point.unwrap_or(r.home);
    if key == Travel::ReturnToTown {
        *v = Visit::in_city(v.home());
        h.reset_to(Hero::in_city(v.scene, home));
        h.combat.life = p.stats().max_life;
        return;
    }
    if !matches!(key, Travel::Interact | Travel::Restart) {
        return;
    }
    if r.phase == Phase::Blocked {
        r.phase = Phase::Pay;
        return;
    }
    // An individual retry must never reset another participant's room.
    if r.shared && (h.combat.life == 0 || r.phase == Phase::Cleared || key == Travel::Restart) {
        return;
    }
    if h.combat.life == 0 || r.phase == Phase::Cleared || key == Travel::Restart {
        let floor = if t == Tower && r.phase == Phase::Cleared {
            r.floor % 20 + 1
        } else {
            r.floor
        };
        begin(v, h, p, arenas, t, home, floor);
        return;
    }
    if !h.grounded || r.phase != Phase::Explore {
        return;
    }
    let pos = v.position(h);
    let near = |p: Vec2| pos.distance(p) <= 1.9;
    match t {
        Ink => {
            for (i, l) in LAMPS.into_iter().enumerate() {
                if near(l) {
                    r.stage |= 1 << i;
                }
            }
        }
        Flood if near(GATES[r.stage as usize]) => {
            r.stage += 1;
            if r.stage == 3 {
                r.fight();
                spawn(&mut arena.mobs, t, SunLord, vec2(0., -6.), 13_200);
            } else {
                spawn(
                    &mut arena.mobs,
                    t,
                    BronzeGuard,
                    vec2(0., 3. - 4. * r.stage as f32),
                    900,
                );
            }
        }
        Snow => {
            let fire = FIRES[r.stage as usize];
            if near(r.flag()) {
                r.fight();
                r.ward = 900;
                spawn(&mut arena.mobs, t, IceThief, fire + vec2(0., -4.), 850);
                spawn(
                    &mut arena.mobs,
                    t,
                    if r.stage == 2 { NetGuard } else { FlagGuard },
                    fire + vec2(3., -2.),
                    if r.stage == 2 { 2200 } else { 950 },
                );
            } else if near(fire * 2. - r.flag()) {
                h.combat.hurt(3000);
                r.warning = 90;
            }
        }
        Sword if r.in_sector(pos) && near(r.seal()) => {
            r.stage += 1;
            r.tick = 0;
            if r.stage == 3 {
                r.fight();
                spawn(&mut arena.mobs, t, Arbiter, Vec2::ZERO, 16_000);
            }
        }
        Wind if near(Vec2::ZERO) => {
            *v = Visit::in_city(v.home());
            h.relocate(Hero::in_city(v.scene, home));
        }
        _ => {}
    }
}

impl Run {
    fn fight(&mut self) {
        self.phase = Phase::Fight;
        self.tick = 0;
    }
    pub(super) fn exploring(&self) -> bool {
        self.phase == Phase::Explore
    }
    pub(super) fn fighting(&self) -> bool {
        self.phase == Phase::Fight
    }
    pub(super) fn flag(&self) -> Vec2 {
        FIRES[self.stage as usize] + Vec2::X * if self.right { 2.3 } else { -2.3 }
    }
    pub(super) fn tide(&self) -> bool {
        self.tick % 420 < 180
    }
    pub(super) fn lane(&self) -> f32 {
        [-5., 0., 5., 0.][(self.tick / 160 % 4) as usize]
    }
    pub(super) fn seal(&self) -> Vec2 {
        SEALS[((self.tick / 240 + u32::from(self.stage)) % 4) as usize] * 5.
    }
    fn in_sector(&self, pos: Vec2) -> bool {
        pos.normalize_or_zero().dot(self.seal() / 5.) > std::f32::consts::FRAC_1_SQRT_2
    }
    pub(super) fn lanes(&self, t: Trial) -> bool {
        t == Flood || (t == Tower && (self.floor <= 5 || self.floor > 15))
    }
    pub fn subtitle(&self, t: Trial) -> String {
        if self.raid {
            return format!("世界首领 · 天衡执令使    贡献 {}", self.contribution);
        }
        match t {
            Tower => format!("试炼塔   ·   第 {} 层", self.floor),
            Wind => format!(
                "风雷原   ·   西 {}   东 {}   北 {}",
                self.camp(0),
                self.camp(1),
                self.camp(2)
            ),
            _ => t.name().into(),
        }
    }
    fn camp(&self, i: usize) -> String {
        if self.cooldown[i] == 0 {
            "可战".into()
        } else {
            format!("{}秒", self.cooldown[i].div_ceil(60))
        }
    }
    pub fn result(&self, t: Trial, dead: bool, e: &str, back: &str) -> String {
        if self.shared && (dead || self.phase == Phase::Cleared) {
            return format!(
                "{}       {back}  回镇",
                if dead { "败北" } else { "挑战结束" }
            );
        }
        let status = match self.phase {
            Phase::Blocked => "未能保存 · 重试结算",
            _ if dead => "败北 · 重试",
            Phase::Cleared if t == Tower && self.floor < 20 => "过关 · 下一层",
            Phase::Cleared => "通关 · 再战",
            _ => return String::new(),
        };
        format!("{e}  {status}       {back}  回镇")
    }
    pub fn hint(&self, t: Trial, e: &str) -> String {
        if self.raid {
            return "参与击败天衡执令使 · 存活并靠近首领可领奖".into();
        }
        if !self.exploring() && !self.fighting() {
            return String::new();
        }
        match t {
            Ink if self.fighting() => "击退桥北的墨灯灵与护卫".into(),
            Ink if self.stage != 3 => format!("{e}  拆除东西墨灯   {}/2", self.stage.count_ones()),
            Ink if self.tide() => "涨潮 · 在南岸等水退".into(),
            Ink => format!(
                "退潮 · 沿浮桥向北过河   {:.1} 秒",
                (420 - self.tick % 420) as f32 / 60.
            ),
            Flood if self.fighting() => "避开冲水 · 趁闸主收势反击".into(),
            Flood => format!(
                "{e}  开第 {} 道旁闸 · {}   避开水线",
                self.stage + 1,
                ["西南", "正东", "西北"][self.stage as usize]
            ),
            Snow if self.warning > 0 => "误触假旗 · 寻找亮着暖光的旗".into(),
            Snow if self.fighting() => {
                format!("坚守烽火 · 别离开金圈   火势 {}%", self.ward.div_ceil(9))
            }
            Snow => format!("{e}  举起第 {} 座烽台的明旗 · 暗旗有诈", self.stage + 1),
            Sword if self.fighting() => "掌阵人 · 留意变招与红色预警".into(),
            Sword => format!(
                "{e}  进入青色扇区破阵   {}/3    {:.1} 秒后转阵",
                self.stage,
                (240 - self.tick % 240) as f32 / 60.
            ),
            Tower => [
                "离开红线再出剑",
                "聚敌后用横扫",
                "敌有护盾 · 空连破盾",
                "先分散护卫再破阵",
            ][(self.floor as usize - 1) / 5]
                .into(),
            Wind if self.fighting() => "消灭此路敌群 · 清场后计入见闻".into(),
            Wind => format!("沿路出击 · 东西巡哨，北路精英   驿站 {e} 回镇"),
        }
    }

    pub(crate) fn step_actor(
        &mut self,
        scene: Scene,
        h: &mut Hero,
        mobs: &mut Vec<Demon>,
        first: bool,
    ) {
        let Scene::Trial(_, t) = scene else { return };
        if h.combat.life <= 0 || (!self.exploring() && !self.fighting()) {
            return;
        }
        if first {
            self.tick = self.tick.wrapping_add(1);
            self.warning = self.warning.saturating_sub(1);
        }
        let pos = h.feet(1.).xz() - t.origin().xz();
        if first && self.fighting() && mobs.iter().all(|m| m.hp == 0) {
            if t == Snow && self.stage < 2 {
                self.phase = Phase::Explore;
                self.stage += 1;
                self.right = !self.right;
            } else {
                self.phase = Phase::Pay;
            }
            return;
        }
        if self.lanes(t)
            && self.tick % 160 == 120
            && (pos.x - self.lane()).abs() <= 1.35
            && h.feet(1.).y < 1.
        {
            h.combat.hurt(3600);
        }
        match t {
            Ink if self.exploring() && pos.y < 3. => {
                if self.stage != 3 || (pos.y >= -3. && (self.tide() || pos.x.abs() > 2.)) {
                    // Relocate to the same instance without losing the lamp switches.
                    h.combat.hurt(2100);
                    h.relocate(Hero::at(scene, t.start()));
                } else if pos.y < -3. {
                    self.fight();
                    spawn(mobs, t, InkSpirit, vec2(-3., -7.), 1300);
                    spawn(mobs, t, Stele, vec2(3., -7.), 1750);
                }
            }
            Snow if self.fighting() && pos.distance(FIRES[self.stage as usize]) > 4. => {
                self.ward = self.ward.saturating_sub(1);
                if self.ward == 0 {
                    h.combat.life = 0;
                }
            }
            Sword if self.exploring() && self.tick % 240 == 210 && !self.in_sector(pos) => {
                h.combat.hurt(4800)
            }
            Wind => {
                for c in &mut self.cooldown {
                    *c = c.saturating_sub(1);
                }
                if self.exploring() {
                    for (i, c) in CAMPS.into_iter().enumerate() {
                        if self.cooldown[i] == 0 && pos.distance(c) < 7. {
                            self.route = i as u8;
                            self.fight();
                            mobs.clear();
                            spawn(
                                mobs,
                                t,
                                [FrostWolf, CloudLance, StoneGuard][i],
                                c,
                                if i == 2 { 2450 } else { 850 },
                            );
                            spawn(
                                mobs,
                                t,
                                [IceThief, InkSpirit, NetGuard][i],
                                c + Vec2::X * 2.,
                                1050,
                            );
                            break;
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

type Player<'a> = (
    &'a Character,
    &'a Visit,
    &'a mut Hero,
    &'a mut Progress,
    &'a mut Bag,
    &'a Quests,
    &'a mut Journal,
);

pub fn advance(
    queue: Res<InputQueue>,
    mut arenas: ResMut<Arenas>,
    mut session: Option<ResMut<Session>>,
    mut actors: Query<Player, With<LocalPlayer>>,
) {
    if queue.paused {
        return;
    }
    for (c, v, mut h, mut p, mut b, q, mut log) in &mut actors {
        let Scene::Trial(_, t) = v.scene else {
            continue;
        };
        let arena = arenas.get_mut(v.scene);
        let Some(r) = &mut arena.trial else { continue };
        h.combat.kills.clear();
        r.step_actor(v.scene, &mut h, &mut arena.mobs, true);
        if r.phase != Phase::Pay {
            continue;
        }
        let Some(s) = session.as_deref_mut() else {
            r.phase = Phase::Blocked;
            continue;
        };
        let mut data = crate::services::snapshot(c, &h, v, &p, &b, q, Some(s));
        data.safe = r.home.to_array();
        let result = rewards::award(&mut data, t, r.floor, r.route)
            .and_then(|msg| s.write(data).map(|_| msg));
        match result {
            Ok(message) => {
                let saved = s.snapshot();
                *p = saved.progress;
                *b = saved.bag;
                log.note(message);
                if t == Wind {
                    r.cooldown[r.route as usize] = 900;
                    r.phase = Phase::Explore;
                } else {
                    r.phase = Phase::Cleared;
                }
            }
            Err(e) => {
                log.note(e);
                r.phase = Phase::Blocked;
            }
        }
    }
}

#[cfg(test)]
impl Run {
    /// Waypoints only. The harness still has to walk, interact and win combat.
    pub(crate) fn objective(&self, t: Trial, p: Vec2, routes: u8) -> Option<Vec2> {
        if !self.exploring() {
            return None;
        }
        Some(match t {
            Ink if self.stage != 3 => LAMPS[usize::from(self.stage & 1 != 0)],
            Ink if p.y > 3. && (p.x.abs() > 0.6 || self.tide() || self.tick % 420 > 320) => {
                vec2(0., 5.)
            }
            Ink => vec2(0., -5.),
            Flood => GATES[self.stage as usize],
            Snow => self.flag(),
            Sword => self.seal(),
            Wind => CAMPS[(0..3).find(|&i| routes & (1 << i) == 0).unwrap_or(0)],
            Tower => return None,
        })
    }
}
