use super::*;

#[test]
fn rates_and_limits_follow_the_character() {
    let ops = Operations::default();
    let mut rules = Rules {
        base: [2, 3, 1],
        ..Rules::default()
    };
    rules.bonuses.insert(1, [4, 2, 5]);
    rules
        .limits
        .insert(7, vec![(Some(1), "mute_world".into(), "禁言".into())]);
    rules.trials.insert(1, [3, 1, 4]);
    rules.bosses.insert(1, [2, 1, 3]);
    ops.update(rules);
    assert_eq!(ops.trial_rates(1, false), [3, 1, 4]);
    assert_eq!(ops.trial_rates(1, true), [2, 1, 3]);
    assert_eq!(ops.trial_rates(2, true), [1; 3]);
    assert!(!ops.watching(1));
    ops.map(1);
    assert!(ops.watching(1));
    assert!(!ops.watching(2));
    assert_eq!(ops.rates(1), [4, 3, 5]);
    assert_eq!(ops.rates(2), [2, 3, 1]);
    let chat = Social::Say(Channel::World, "消息".into());
    assert!(ops.blocked(7, 1, &chat).is_some());
    assert!(ops.blocked(7, 2, &chat).is_none());
    assert!(
        ops.blocked(7, 1, &Social::Say(Channel::Team, "同队".into()))
            .is_none()
    );
}

#[test]
fn failed_edit_is_atomic_and_mail_cannot_remove_assets() {
    let mut saved = Save {
        school: "Swordsman".into(),
        profile: String::new(),
        level: 1,
        xp: 0,
        gold: 20,
    };
    let edit = Adjustment {
        gold: 15,
        ..default()
    };
    adjust_saved(19, "杏花", &mut saved, &edit).unwrap();
    assert_eq!(saved.gold, 35);
    let prior = saved.clone();
    let removal = Adjustment {
        gold: -50,
        ..default()
    };
    assert!(removal.validate_reward().is_err());
    assert!(adjust_saved(19, "杏花", &mut saved, &removal).is_err());
    assert!(adjust_saved(20, "杏花", &mut saved, &edit).is_err());
    assert_eq!(prior, saved);
}

#[test]
fn manual_spawns_are_distinct_and_rewards_require_explicit_opt_in() {
    let mut arena = crate::enemy::Arena::wild(crate::scene::Region::Chama);
    let id = arena.mobs[0].id().number();
    arena.manage_mob(id, "spawn").unwrap();
    let manual = arena.mobs.last().unwrap();
    assert_ne!(manual.id().number(), id);
    assert_eq!(manual.manual_reward, Some(false));
    let temporary = manual.id().number();
    arena.manage_mob(temporary, "despawn").unwrap();
    assert!(arena.manage_mob(temporary, "extra_spawn").is_err());
    arena.manage_mob(id, "extra_spawn").unwrap();
    assert_eq!(arena.mobs.last().unwrap().manual_reward, Some(true));
}
