//! Isolated tour of Beiming. The same gates, E interactions, investigation
//! radii and combat clock as a live character, without opening a save slot.
use super::*;
use crate::{
    quests::{Quest::*, Quests, Stage},
    scene::City::Beiming,
    wild::{Kind, PALACE_HOME},
};

pub(super) const FIRST_FIELD: u32 = 125;
pub(super) const TOUR: Tour = Tour {
    cuts: &[
        (FIRST_FIELD, Frost, 0., 5., 101),
        (140, Frost, -10., 38., 101),
        (155, Frost, -34., 61., 103),
        (171, Frost, 14., 106., 108),
        (187, Frost, -77., 135., 115),
        (202, Frost, -34., 221., 114),
        (218, Lake, 12., 37., 110),
        (234, Lake, -27., 103., 114),
        (250, Lake, -27., 121., 116),
        (266, Lake, -7., 142., 117),
        (282, Lake, -72., 180., 125),
        (298, Lake, -7., 217., 124),
        (314, Mine, 0., 36., 120),
        (330, Mine, -24., 73., 123),
        (346, Mine, 54., 60., 127),
        (362, Mine, 22., 124., 128),
        (378, Mine, -32., 150., 130),
        (394, Mine, -71., 132., 135),
        (410, Mine, 36., 223., 134),
        (426, Ridge, 0., 36., 130),
        (442, Ridge, -18., 53., 131),
        (458, Ridge, 26., 113., 137),
        (474, Ridge, -18., 177., 140),
        (490, Ridge, -67., 151., 145),
        (516, Ridge, 50., 224., 144),
        (532, Palace, 0., 37., 140),
        (548, Palace, -30., 102., 145),
        (564, Palace, -30., 126., 146),
        (589, Palace, 40., 185., 150),
        (605, Palace, 0., 180., 150),
        (621, Palace, 0., 198., 150),
        (637, Palace, PALACE_HOME.x - 2.1, PALACE_HOME.y - 1., 150),
    ],
    buttons: &[
        (10, 10, KeyCode::KeyM),
        (18, 18, KeyCode::Tab),
        (26, 26, KeyCode::KeyM),
        (31, 31, KeyCode::KeyE),
        (34, 34, KeyCode::KeyE),
        (37, 37, KeyCode::KeyE),
        (96, 96, KeyCode::KeyE),
        (111, 111, KeyCode::Tab),
        (158, 158, KeyCode::KeyE),
        (174, 180, KeyCode::KeyJ),
        (253, 253, KeyCode::KeyE),
        (269, 275, KeyCode::KeyJ),
        (333, 333, KeyCode::KeyE),
        (365, 371, KeyCode::KeyJ),
        (445, 445, KeyCode::KeyE),
        (461, 461, KeyCode::KeyE),
        (477, 477, KeyCode::KeyE),
        (505, 505, KeyCode::KeyE),
        (551, 557, KeyCode::KeyJ),
        (567, 567, KeyCode::KeyE),
        (571, 571, KeyCode::KeyE),
        (575, 575, KeyCode::KeyE),
        (624, 624, KeyCode::KeyM),
        (634, 634, KeyCode::KeyM),
    ],
    shots: &[
        (8, "north-relay"),
        (16, "north-town-map"),
        (24, "north-world-map"),
        (43, "north-mail"),
        (57, "north-pharmacy"),
        (73, "north-pass"),
        (91, "north-school"),
        (105, "north-drill"),
        (119, "north-return"),
        (134, "north-frost-entry"),
        (149, "north-frost-wolves"),
        (165, "north-frost-tracks"),
        (181, "north-frost-pack"),
        (196, "north-frost-axe"),
        (211, "north-frost-far"),
        (227, "north-lake-otter"),
        (243, "north-lake-bridge"),
        (260, "north-lake-seal"),
        (276, "north-lake-pack"),
        (291, "north-lake-hooks"),
        (307, "north-lake-far"),
        (323, "north-mine-beast"),
        (340, "north-mine-ledger"),
        (355, "north-mine-hoist"),
        (372, "north-mine-pack"),
        (387, "north-mine-rail"),
        (403, "north-mine-chains"),
        (419, "north-mine-far"),
        (435, "north-ridge-ibex"),
        (452, "north-ridge-first"),
        (468, "north-ridge-second"),
        (484, "north-ridge-third"),
        (499, "north-ridge-banner"),
        (511, "north-ridge-order"),
        (525, "north-ridge-far"),
        (541, "north-palace-guards"),
        (558, "north-palace-pack"),
        (570, "north-palace-bell"),
        (582, "north-palace-bells"),
        (598, "north-palace-far"),
        (614, "north-palace-giant"),
        (631, "north-palace-map"),
        (645, "north-palace-boss"),
    ],
};

pub(super) fn stage(
    frame: Res<Frame>,
    mut arenas: ResMut<Arenas>,
    actor: Single<(&mut Hero, &mut Visit, &mut Progress, &mut Quests), With<LocalPlayer>>,
) {
    let (mut hero, mut visit, mut progress, mut book) = actor.into_inner();
    let city = match frame.0 {
        1 => Some(vec2(-5.8, -4.2)),
        28 => Some(vec2(-14., -4.)),
        48 => Some(vec2(43., -2.)),
        64 => Some(vec2(0., -46.)),
        80 => Some(crate::town::COURT),
        _ => None,
    };
    if let Some(at) = city {
        *visit = Visit::in_city(Beiming);
        *progress = Progress {
            level: 100,
            enhancement: 50,
            ..default()
        };
        hero.reset_to(Hero::in_city(Scene::Beiming, at));
        hero.combat.life = progress.stats().max_life;
        book.refresh_at(Beiming, progress.level);
    }
    match frame.0 {
        105 => {
            assert!(matches!(visit.scene, Scene::Court(_)));
            assert_eq!(visit.home(), Beiming);
        }
        119 => assert_eq!(visit.scene, Scene::Beiming),
        459 => assert_eq!(book.stage(Beacons, progress.level), Stage::Active(1)),
        475 => assert_eq!(book.stage(Beacons, progress.level), Stage::Active(2)),
        502 => {
            // The order only becomes legible after the guard's defeat.
            let guard = arenas
                .get_mut(visit.scene)
                .mobs
                .iter_mut()
                .find(|m| m.kind == Kind::BannerChief)
                .unwrap();
            guard.hp = 0;
            book.kill(Ridge, Kind::BannerChief);
        }
        570 => assert_eq!(book.stage(BronzeBells, progress.level), Stage::Active(1)),
        574 => assert_eq!(book.stage(BronzeBells, progress.level), Stage::Active(2)),
        645 => assert_eq!(book.stage(NorthernFire, progress.level), Stage::Active(0)),
        _ => {}
    }
    // Skip the repeat hunts and rides back between cuts. A delivery still
    // fails if any of the filmed investigations missed its interaction.
    let (quest, hunt) = match frame.0 {
        46 => (EmptyBags, None),
        214 => (SnowTracks, Some((Frost, Kind::Lumberjack, 8))),
        310 => (MirrorSeal, Some((Lake, Kind::Netter, 6))),
        422 => (SwordLedger, Some((Mine, Kind::ChainChief, 1))),
        486 => (Beacons, None),
        513 => (FalseOrder, None),
        617 => (BronzeBells, Some((Palace, Kind::BronzeGiant, 1))),
        _ => return,
    };
    if let Some((r, kind, count)) = hunt {
        for _ in 0..count {
            book.kill(r, kind);
        }
    }
    let mut stand_in = Progress {
        level: 150,
        ..default()
    };
    book.deliver_at(
        Beiming,
        quest,
        quest.details().npc,
        &mut stand_in,
        &mut default(),
    )
    .unwrap();
}
