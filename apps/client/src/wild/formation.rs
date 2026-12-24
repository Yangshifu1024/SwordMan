//! Authored sites, independent of arena storage order. Zone and level describe
//! a patrol; the (region, site id, slot) tuple identifies a fixed spawn.
use super::*;
use crate::inventory::EnemyRank;
use sites::Site;

impl Region {
    pub(crate) fn population(self) -> usize {
        sites::camps(self).len() * 8 + 1 + usize::from(self.boss_home().is_some())
    }
    pub(crate) const fn leader(self) -> (Kind, u16) {
        match self {
            Self::Chama => (MoonWolf, 14),
            Self::Pine => (RockBoar, 29),
            Self::Reed => (FloodDragon, 34),
            Self::Gorge => (InkApe, 47),
            Self::Canyon => (RedBlade, 69),
            Self::Dunes => (SandScorpion, 84),
            Self::Sun => (SunLion, 97),
            Self::Frost => (SnowBear, 114),
            Self::Lake => (IceTurtle, 124),
            Self::Mine => (IronGiant, 134),
            Self::Ridge => (SnowApe, 144),
            Self::Palace => (FrostSword, 149),
            Self::Skyway => (CloudEagle, 164),
            Self::Stars => (AstralDrake, 174),
            Self::Tombs => (SwordGhost, 184),
            Self::Citadel => (Censor, 194),
            Self::Empyrean => (SunCrane, 199),
        }
    }

    // Distribution is per slot. A guard is still a normal or enhanced life.
    fn roster(self) -> (Kind, usize, Kind) {
        match self {
            Self::Chama => (Armored, 20, Lieutenant),
            Self::Pine => (Tusk, 96, CoalDeputy),
            Self::Reed => (HookArmor, 12, ReefDeputy),
            Self::Gorge => (Stele, 66, StoneGuard),
            Self::Canyon => (RedArmor, 12, CliffDeputy),
            Self::Dunes => (SandRam, 160, DuneDeputy),
            Self::Sun => (SunMirror, 102, SealDeputy),
            Self::Frost => (FrostFang, 16, BoughDeputy),
            Self::Lake => (NetGuard, 11, HookDeputy),
            Self::Mine => (MineBeast, 102, ChainDeputy),
            Self::Ridge => (Ibex, 120, BannerDeputy),
            Self::Palace => (Golem, 102, BronzeDeputy),
            Self::Skyway => (CragApe, 48, RopeDart),
            Self::Stars => (WingLizard, 48, TwinKites),
            Self::Tombs => (BladeDoll, 48, TabletSlave),
            Self::Citadel => (RedMask, 48, Judge),
            Self::Empyrean => (GlassLion, 48, MirrorBearer),
        }
    }
}

fn road(site: &Site) -> (u16, &'static [Kind]) {
    let i = site.id as usize;
    match site.zone {
        0 => (
            if site.center.distance(vec2(-20., 50.)) < 4. {
                1
            } else {
                2 + (i % 2) as u16
            },
            &[Wolf],
        ),
        1 => (3 + (i % 3) as u16, &[Fox, Wolf, Fox]),
        2 => (
            if site.center.y > 98. {
                7
            } else {
                5 + (i % 2) as u16
            },
            &[Bandit],
        ),
        3 => (6 + (i % 4) as u16, &[Wolf, Bandit]),
        4 => (8 + (i % 3) as u16, &[Bandit, Bandit, Archer]),
        5 => (9 + (i % 4) as u16, &[Raider, Raider, Archer]),
        6 => (11 + (i % 4) as u16, &[Bandit, Bandit, Archer]),
        _ => (13 + (i % 3) as u16, &[Bandit, Archer, Bandit]),
    }
}

fn patrol(r: Region, site: &Site) -> (u16, &'static [Kind]) {
    if r == Region::Chama {
        return road(site);
    }
    let c = crate::terrain::camps(r)
        .unwrap()
        .iter()
        .filter(|c| c.count > 1 && !crate::terrain::perch(r, c.center))
        .min_by(|a, b| {
            site.center
                .distance_squared(a.center)
                .total_cmp(&site.center.distance_squared(b.center))
        })
        .unwrap();
    (c.level, c.kinds)
}

pub(crate) fn level(r: Region, site: &Site) -> u16 {
    patrol(r, site).0
}

fn officer(r: Region, s: &Site, level: u16) -> (Kind, u16) {
    let point = s.points[0];
    if r == Region::Chama {
        for (pos, kind, lv) in [
            (vec2(-78., 61.), WolfKing, 5),
            (vec2(59., 89.), Chief, 10),
            (vec2(5., 208.), Iron, 15),
        ] {
            if point.distance_squared(pos) < 1. {
                return (kind, lv);
            }
        }
        if matches!(s.zone, 0 | 1 | 3) {
            return (PackFang, level);
        }
    } else if let Some(c) = crate::terrain::camps(r)
        .unwrap()
        .iter()
        .find(|c| c.kinds[0].rank() == EnemyRank::Elite && c.center.distance_squared(point) < 1.)
    {
        return (c.kinds[0], c.level);
    }
    (r.roster().2, level)
}

fn regular(r: Region, site: &Site, i: usize, kinds: &[Kind]) -> Kind {
    let fallback = match r {
        Region::Pine => Charcoal,
        Region::Gorge => InkHound,
        Region::Dunes => Blowgun,
        Region::Sun => BronzeGuard,
        Region::Mine => Pickaxe,
        Region::Ridge => Pikeman,
        Region::Palace => IceGuard,
        _ => kinds[0],
    };
    let first = i + site.id as usize;
    (0..kinds.len())
        .map(|n| kinds[(first + n) % kinds.len()])
        .find(|k| k.rank() == EnemyRank::Normal)
        .unwrap_or(fallback)
}

pub(crate) fn populate(r: Region) -> Arena {
    let sites = sites::camps(r);
    let (enhanced, quota, _) = r.roster();
    let mut a = Arena::default();
    a.mobs.reserve(r.population());
    let mut candidates = Vec::new();
    let mut groups = sites.len();
    for site in sites {
        let (level, kinds) = patrol(r, site);
        for (i, &pos) in site.points.iter().enumerate() {
            let home = Home {
                region: r,
                pos,
                pack: site.id as usize,
                zone: site.zone,
                guarded: site.elite,
                leader: false,
                chase: false,
                active: false,
                wait: 0,
            };
            let (kind, lv) = if i == 0 && site.elite {
                officer(r, site, level)
            } else if crate::terrain::perch(r, pos) {
                let lv = crate::terrain::camps(r)
                    .unwrap()
                    .iter()
                    .filter(|c| crate::terrain::perch(r, c.center))
                    .min_by_key(|c| pos.distance_squared(c.center) as u32)
                    .unwrap()
                    .level;
                (CliffDart, lv)
            } else {
                // Alternate the armoured front ranks. Chama reserves heavy
                // bandits for the station. Never overwrite a fixed officer.
                if r != Region::Chama || site.zone >= 6 {
                    let turn = (i + 8 - site.id as usize % 8) % 8;
                    candidates.push((turn, site.id.wrapping_mul(40503), a.mobs.len()));
                }
                (regular(r, site, i, kinds), level)
            };
            a.mobs.push(home.spawn(pos, kind, lv, i as u8 * 6));
        }
    }
    candidates.sort_unstable();
    for &(_, _, idx) in &candidates[..quota] {
        let m = &mut a.mobs[idx];
        let h = m.home.unwrap();
        *m = h.spawn(h.pos, enhanced, m.level, (idx % 8) as u8 * 6);
    }
    let mut independent = |pos, kind, level| {
        let home = Home {
            region: r,
            pos,
            pack: groups,
            zone: u8::MAX,
            guarded: false,
            leader: kind == r.leader().0,
            chase: false,
            active: false,
            wait: 0,
        };
        a.mobs.push(home.spawn(pos, kind, level, 0));
        groups += 1;
    };
    let (kind, level) = r.leader();
    independent(sites::leader(r), kind, level);
    if let Some(center) = r.boss_home() {
        let c = crate::terrain::camps(r)
            .unwrap()
            .iter()
            .find(|c| c.kinds[0].is_boss())
            .unwrap();
        independent(center, c.kinds[0], c.level);
    }
    a.wild = Some(Population {
        region: r,
        alerts: vec![false; groups],
        full_ai: 0,
        visible: 0,
        tick: 0,
        seed: 0x7942_351d,
    });
    a
}
