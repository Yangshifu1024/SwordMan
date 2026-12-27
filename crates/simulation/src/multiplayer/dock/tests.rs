use super::*;

#[test]
fn player_actions_use_selected_name_and_trade_requires_confirmation() {
    let mut h = Hall::default();
    let mut n = Network::default();
    context(&mut h, &mut n, 1, "听澜".into());
    assert!(h.open && h.chat() && h.channel == 3 && !h.editing_target);
    h.text = "准备好了吗".into();
    h.act(14, &mut n);
    context(&mut h, &mut n, 2, "听澜".into());
    context(&mut h, &mut n, 4, "听澜".into());
    assert!(matches!(&n.operations[..], [
        Operation::Social(Social::Say(Channel::Direct(to),_)),
        Operation::Social(Social::Invite(who)),
        Operation::Social(Social::Browse(0))
    ] if to=="听澜" && who=="听澜"));
    assert_eq!(h.target, "听澜");
    assert!(h.open && h.tab == 4 && h.hub.confirm.is_none());
}

#[test]
fn context_menu_warp_targets_other_party_member() {
    let mut h = Hall::default();
    let mut n = Network::default();
    n.social.name = "隼".into();
    n.social.party = vec![(1, "隼".into()), (2, "听澜".into())];
    context(&mut h, &mut n, 6, "听澜".into());
    assert!(matches!(
        &n.operations[..],
        [Operation::Social(Social::Warp(2))]
    ));
    n.operations.clear();
    context(&mut h, &mut n, 6, "隼".into());
    assert!(n.operations.is_empty());
}

#[test]
fn hosting_is_the_only_rebindable_online_tile() {
    use crate::hud::{Ink, Rebind};
    let mut app = bevy::prelude::App::new();
    app.insert_resource(Ink {
        body: default(),
        serif: default(),
        dawn: default(),
        size: vec2(1920., 1080.),
    })
    .init_resource::<Assets<Image>>()
    .add_systems(Startup, setup);
    app.update();
    let world = app.world_mut();
    let (tile, binding) = world.query::<(&Tile, &Rebind)>().single(world).unwrap();
    assert!(matches!(tile, Tile::App(5)));
    assert_eq!(binding.0, 19);
}

#[test]
fn only_hosting_is_inactive_during_trials() {
    let trial = Scene::Trial(1, crate::endgame::Trial::Tower);
    for i in 0..TABS.len() {
        assert_eq!(inactive(i, trial), i == 5);
        assert!(!inactive(i, Scene::Town));
        assert!(!inactive(i, Scene::Court(0)));
    }
}
