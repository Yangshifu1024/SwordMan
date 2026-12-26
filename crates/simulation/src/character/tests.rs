use super::*;
use crate::{
    combat::{Combat, Strike::*},
    input::SlotInput,
    progression::{Progress, SKILL_LEVELS},
};
use std::collections::HashSet;

#[test]
fn legacy_ids_and_training_order_are_independent_of_presentation() {
    let school: School = serde_json::from_str(r#""Swordsman""#).unwrap();
    let weapon: Weapon = serde_json::from_str(r#"{"Daybreak":73}"#).unwrap();
    assert_eq!(school, School::Swordsman);
    assert_eq!(school.starter(WeaponId(73)), weapon);
    assert_eq!(serde_json::to_string(&school).unwrap(), r#""Swordsman""#);
    assert_eq!(
        serde_json::to_string(&weapon).unwrap(),
        r#"{"Daybreak":73}"#
    );
    assert!(school.accepts(weapon));
    assert!(!school.accepts(school.starter(WeaponId(0))));
    assert!(serde_json::from_str::<School>(r#""Unknown""#).is_err());
    assert!(serde_json::from_str::<Weapon>(r#"{"Unknown":73}"#).is_err());
    let def = school.definition();
    assert_eq!(
        def.qigong.join(" "),
        "力劈华山 破甲劲 凝神诀 贯虹劲 培元功 铁布衫 回春诀 长生诀 踏雪无痕 移形换影 燕子三抄水 流星赶月 横扫千军 举重若轻 剑荡八荒 万剑归宗"
    );
    assert!(def.traits.iter().all(|t| !t.is_empty()));
    assert_eq!(def.chapters.len() * 4, def.qigong.len());
}

#[test]
fn all_motion_and_icon_references_resolve_to_the_same_three_techniques() {
    let def = School::Swordsman.definition();
    assert_eq!(def.slots, [Light, Heavy, Dash]);
    assert_eq!(def.slots.map(|s| s.icon(false)), [0, 1, 2]);
    assert_eq!(def.slots.map(|s| s.icon(true)), [6, 7, 2]);
    let mut clips = HashSet::new();
    for strike in Strike::ALL {
        let motion = strike.data();
        assert!(!motion.clip.is_empty() && clips.insert(motion.clip));
        assert!(motion.start < motion.end && motion.end <= motion.length);
        assert!(motion.damage > 0 && motion.reach > 0.);
        assert_eq!(strike.skill(&Progress::default()).reach, motion.reach);
        assert_eq!(
            strike.technique().definition().ground,
            def.slots[strike.slot()]
        );
    }
    let combo = def.combo.as_ref().unwrap();
    assert_eq!(combo.ground[0], def.slots[0]);
    assert_eq!(combo.air[0], def.slots[0].technique().definition().airborne);
    for (i, (start, end)) in combo.windows.into_iter().enumerate() {
        let motion = combo.ground[i].data();
        assert!(motion.end <= start && start <= end && end < motion.length);
    }
}

#[test]
fn commands_and_preview_agree_for_all_twenty_one_ground_and_air_forms() {
    let actor = Character::swordsman(CharacterId(9), "听澜", WeaponId(97));
    let slots = actor.slots();
    let mut names = HashSet::new();
    for (tier, level) in SKILL_LEVELS.into_iter().enumerate() {
        let mut progress = Progress { level, ..default() };
        if tier > 0 {
            for index in [11, 12, 14] {
                progress.train(index).unwrap();
            }
        }
        for (slot, kind) in slots.into_iter().enumerate() {
            assert_eq!(kind.slot(), slot);
            assert!(names.insert(kind.skill(&progress).name));
            for air in [false, true] {
                let mut input = [SlotInput::default(); 3];
                input[slot].pressed = true;
                let mut combat = Combat::default();
                combat.read(input, air, slots);
                combat.begin_for(actor.school, air, &progress, true);
                let swing = combat.swing.as_ref().unwrap();
                let expected = if air {
                    [Air1, Plunge, Dash][slot]
                } else {
                    kind
                };
                assert_eq!(swing.kind, expected);
                assert_eq!(swing.skill.tier, tier);
                assert_eq!(swing.skill, expected.skill(&progress));
                assert_eq!(combat.cooldown[slot], 30);
            }
        }
    }
    assert_eq!(names.len(), 21);
}
#[test]
fn archer_school_isolated_from_legacy_saves_and_blade_forms() {
    let school = School::Archer;
    let actor = Character::new(school, CharacterId(2), "月", WeaponId(9));
    assert!(school.accepts(actor.weapon));
    assert!(!School::Swordsman.accepts(actor.weapon));
    assert!(!school.accepts(Weapon::Daybreak(WeaponId(9))));
    assert!(!school.accepts(school.starter(WeaponId(0))));
    let mut p = Progress {
        school,
        ..default()
    };
    let a = p.stats();
    assert_eq!((a.attack, a.max_life, a.defense), (25, 80, 3));
    p.enhancement = 1;
    assert_eq!(p.stats().attack, 27);
    p.level = 2;
    assert_eq!(p.stats().attack, 30);
    p.level = 200;
    p.enhancement = 100;
    let a = p.stats();
    assert_eq!((a.attack, a.max_life, a.defense), (772, 9990, 182));
    let mut names = HashSet::new();
    for level in SKILL_LEVELS {
        p.level = level;
        for (i, k) in actor.slots().into_iter().enumerate() {
            assert_eq!(k.slot(), i);
            assert_eq!(k.cooldown(), 30);
            assert!(names.insert(k.skill(&p).name));
            assert!(k.technique().definition().airborne.aerial());
        }
    }
    assert_eq!(names.len(), 21);
    let old = serde_json::to_string(&Progress::default()).unwrap();
    assert!(!old.contains("school"));
    assert_eq!(
        serde_json::from_str::<Progress>(&old).unwrap().school,
        School::Swordsman
    );
}

#[test]
fn archer_grades_training_and_blacksmith_rounding() {
    let mut p = crate::progression::Progress {
        school: School::Archer,
        ..default()
    };
    let [j, k, l] = p.school.definition().slots;
    for (tier, level) in [1, 30, 60, 90, 120, 150, 180].into_iter().enumerate() {
        p.level = level;
        for skill in [j, k, l] {
            assert_eq!(skill.skill(&p).tier, tier);
        }
        assert_eq!(crate::archery::cap(tier), [5, 6, 7, 8, 9, 10, 11][tier]);
        assert_eq!(
            crate::archery::full_at(tier),
            [36, 36, 36, 34, 34, 34, 32][tier]
        );
        if tier > 0 {
            p.level -= 1;
            assert_eq!(p.tier(), tier - 1);
        }
    }
    p.level = 200;
    for i in 0..16 {
        for r in 1..=20 {
            p.train(i).unwrap();
            assert_eq!(p.qigong[i], r);
            p.validate().unwrap();
        }
        assert!(p.train(i).is_err());
        assert_eq!(p.stats().chain_multiplier(100), 1.);
        let mut life = p.stats().max_life;
        let mut gold = u64::MAX;
        p.respec(&mut gold, &mut life).unwrap();
        assert_eq!(p.spent(), 0);
    }
    p.level = 1;
    for e in 0..=100 {
        p.enhancement = e;
        assert_eq!(p.stats().attack, 25 + 5 * i32::from(e) / 2);
    }
}

#[test]
fn milestone_notice_lists_all_three_evolved_skills_and_the_awarded_points() {
    use crate::progression::Progress;
    let actor = Character::swordsman(CharacterId(1), "听澜", WeaponId(1));
    let old = Progress {
        level: 29,
        ..default()
    };
    let mut current = old.clone();
    assert!(actor.level_notice(&old, &current).is_none());
    current.gain(old.needed());
    let notice = actor.level_notice(&old, &current).unwrap();
    for part in ["气功 +3", "拂柳三叠", "裂石斩", "追风步"] {
        assert!(notice.contains(part));
    }
}

#[test]
fn umbrella_all_forms_and_growth() {
    let school = School::Umbrella;
    let slots = school.definition().slots;
    let mut names = HashSet::new();
    for (tier, level) in SKILL_LEVELS.into_iter().enumerate() {
        let mut p = Progress {
            school,
            level,
            ..default()
        };
        for (i, k) in slots.iter().enumerate() {
            let skill = k.skill(&p);
            assert_eq!(skill.tier, tier);
            assert_eq!(k.slot(), i);
            assert!(names.insert(skill.name));
            for air in [false, true] {
                let mut combat = Combat::default();
                let mut input = [SlotInput::default(); 3];
                input[i].pressed = true;
                combat.read(input, air, slots);
                combat.begin_for(school, air, &p, true);
                let action = combat.rain.as_ref().unwrap().action.unwrap();
                assert_eq!((action.air, action.slot), (air, i as u8));
                assert_eq!(combat.cooldown[i], 30);
            }
        }
        for idx in 0..16 {
            let baseline = p.stats();
            for rank in [1, 20] {
                p.qigong[idx] = rank;
                assert_ne!(baseline, p.stats());
            }
            p.qigong[idx] = 0;
        }
    }
    assert_eq!(names.len(), 21);
    for level in 1..=200 {
        let p = Progress {
            school,
            level,
            enhancement: 50,
            ..default()
        };
        let n = i32::from(level - 1);
        let s = p.stats();
        assert_eq!(
            (s.attack, s.max_life, s.defense),
            (
                21 + 21 * (n + 50) / 10,
                90 + 11 * n + 9 * n * n / 40,
                4 + 19 * n / 20
            )
        );
    }
}

#[test]
fn umbrella_training_refunds_and_tier_boundaries() {
    let mut p = Progress {
        school: School::Umbrella,
        ..default()
    };
    let slots = p.school.definition().slots;
    for (tier, level) in SKILL_LEVELS.into_iter().enumerate() {
        for delta in [-1, 0, 1] {
            p.level = level.saturating_add_signed(delta).max(1);
            let expected = if delta < 0 {
                tier.saturating_sub(1)
            } else {
                tier
            };
            for strike in slots {
                let form = strike.technique().definition();
                assert_eq!(strike.skill(&p).name, form.grades[expected].name);
                assert_eq!(form.airborne.skill(&p).tier, expected);
                assert!(form.airborne.aerial());
                assert!(!strike.aerial());
            }
        }
    }
    p.level = 200;
    for slot in 0..16 {
        let points = p.points();
        for rank in 1..=20 {
            p.train(slot).unwrap();
            assert_eq!(p.qigong[slot], rank);
            p.validate().unwrap();
        }
        assert!(p.train(slot).is_err());
        let mut life = p.stats().max_life;
        let mut gold = p.respec_cost() - 1;
        let before = p.clone();
        assert!(p.respec(&mut gold, &mut life).is_err());
        assert_eq!(before, p);
        gold += 1;
        assert_eq!(p.respec(&mut gold, &mut life), Ok(20));
        assert_eq!(
            (gold, p.points(), p.spent(), life),
            (0, points, 0, p.stats().max_life)
        );
    }
    let (mut gold, mut sand) = (u64::MAX, u32::MAX);
    for step in 1..=100 {
        p.enhance(&mut gold, &mut sand).unwrap();
        assert_eq!(p.enhancement, step);
        assert_eq!(p.stats().attack, 21 + 21 * (199 + i32::from(step)) / 10);
    }
    assert!(p.enhance(&mut gold, &mut sand).is_err());
}
