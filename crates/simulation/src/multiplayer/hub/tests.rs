use super::*;

fn press(v: &PageView, label: &str, h: &mut Hall, n: &mut Network) {
    let c =
        v.0.iter()
            .find(|p| p.label == label)
            .unwrap_or_else(|| panic!("missing {label}"));
    h.click(c.action.clone().unwrap(), n);
}
#[test]
fn party_invites_from_proximity_and_switches_line_without_typing() {
    let mut h = Hall::default();
    let mut n = Network::default();
    h.open_panel(0, &mut n);
    h.click(Mode(1), &mut n);
    let mut v = PageView::default();
    v.team(&h, &n.social, &[("小雨".into(), 20, 4.)], true, |_| None);
    press(&v, "邀请", &mut h, &mut n);
    h.click(Mode(2), &mut n);
    let mut v = PageView::default();
    v.team(&h, &n.social, &[], true, |_| None);
    press(&v, "20 线", &mut h, &mut n);
    assert!(
        matches!(&n.operations[..],[Operation::Social(Social::Invite(name)),Operation::Social(Social::Line(20))] if name=="小雨")
    );
}
#[test]
fn contact_actions_stay_bound_to_the_displayed_person() {
    let mut h = Hall::default();
    let mut n = Network::default();
    h.open_panel(1, &mut n);
    h.click(Mode(1), &mut n);
    n.social
        .roster
        .contacts
        .push(("青岚".into(), "待确认".into()));
    let mut v = PageView::default();
    v.friends(&h, &n.social);
    n.social.roster.contacts[0].0 = "北溟".into();
    press(&v, "接受", &mut h, &mut n);
    assert!(
        matches!(&n.operations[..],[Operation::Social(Social::Directory(Dir::Accept,name))] if name=="青岚")
    );
}
#[test]
fn guild_controls_follow_role_and_dangerous_actions_can_be_cancelled() {
    let mut h = Hall::default();
    let mut n = Network::default();
    h.open_panel(2, &mut n);
    n.social.name = "甲".into();
    let r = &mut n.social.roster;
    r.guild = "青墨".into();
    r.members = vec![
        ("甲".into(), "成员 · 在线".into()),
        ("乙".into(), "管理 · 在线".into()),
    ];
    let mut v = PageView::default();
    v.guild(&h, &n.social);
    assert!(!v.0.iter().any(|c| c.label == "移交"));
    n.social.roster.members[0].1 = "会长 · 在线".into();
    let mut v = PageView::default();
    v.guild(&h, &n.social);
    press(&v, "移交", &mut h, &mut n);
    assert!(h.hub.confirm.is_some());
    h.back();
    assert!(h.hub.confirm.is_none() && n.operations.is_empty());
}
#[test]
fn market_uses_immutable_order_and_checks_nonce() {
    let mut h = Hall::default();
    let mut n = Network::default();
    h.open_panel(4, &mut n);
    n.social.nonce = 8;
    n.social.market = "第1页 · 待领0笔 · 买0仅竞价\n#78 拍卖 旧狼牙×2 12金 买21 66秒".into();
    h.click(Lot(78, 12), &mut n);
    let mut v = PageView::default();
    v.market(&h, &n.social, &Bag::default(), true);
    press(&v, "一口价买断", &mut h, &mut n);
    assert_eq!(n.operations.len(), 1);
    n.social.nonce = 9;
    h.click(Confirm, &mut n);
    assert_eq!(n.operations.len(), 1);
    let mut v = PageView::default();
    v.market(&h, &n.social, &Bag::default(), true);
    press(&v, "一口价买断", &mut h, &mut n);
    h.click(Confirm, &mut n);
    h.click(Confirm, &mut n);
    assert!(matches!(
        &n.operations[..],
        [
            Operation::Social(Social::Browse(0)),
            Operation::Social(Social::Market(9, Order::Buy(78)))
        ]
    ));
}
#[test]
fn offer_uses_inventory_and_separate_price_fields() {
    let f = market::Form {
        item: Some(Item::Sand),
        quantity: "2".into(),
        price: "30".into(),
        buyout: "20".into(),
        ..default()
    };
    assert!(f.offer(None, 2).is_none() && f.offer(Some("甲"), 1).is_none());
    assert!(matches!(
        f.offer(Some("甲"), 2),
        Some(Order::Offer {
            price: 30,
            buyout: 30,
            quantity: 2,
            ..
        })
    ));
}
#[test]
fn raid_and_host_are_gated_by_scene_and_character() {
    let mut h = Hall::default();
    let mut n = Network::default();
    let mut v = PageView::default();
    let mut hero = Hero::in_town(crate::town::SPAWN);
    hero.grounded = true;
    h.open_panel(3, &mut n);
    v.raid(&n.social, 199, true, &hero);
    assert!(!v.0.iter().any(|p| p.label.contains("报名并")));
    v.raid(&n.social, 200, true, &hero);
    press(&v, "报名并前往风雷原", &mut h, &mut n);
    assert!(n.operations.is_empty());
    h.click(Confirm, &mut n);
    assert!(matches!(
        n.operations.last(),
        Some(Operation::Social(Social::Raid))
    ));
    let mut v = PageView::default();
    n.social.remaining = 60;
    h.open_panel(5, &mut n);
    v.host(&n.social, &Bag::default(), &Visit::default(), &hero);
    assert!(!v.0.iter().any(|p| p.label == "开启托管"));
    n.social.hosting = true;
    v.host(&n.social, &Bag::default(), &Visit::default(), &hero);
    press(&v, "停止托管并接管", &mut h, &mut n);
    assert!(matches!(
        n.operations.last(),
        Some(Operation::Social(Social::Host(false)))
    ));
}

#[test]
fn invalid_numeric_input_cannot_turn_into_a_different_price() {
    let mut h = Hall::default();
    h.open_panel(4, &mut Network::default());
    h.hub.focus = Some(Field::Price);
    for price in ["1.5", "200金", "10000000001"] {
        h.form.price = price.into();
        h.form_filter();
        assert!(h.form.price.is_empty());
        assert!(!h.hub.hint.is_empty());
    }
}
#[test]
fn field_market_can_browse_but_cannot_order() {
    let mut h = Hall::default();
    let mut n = Network::default();
    h.open_panel(4, &mut n);
    n.social.market = "第2页 · 待领1笔 · 买0仅竞价\n#4 拍卖 淬锋砂×3 11金 买20 3秒".into();
    h.click(Lot(4, 11), &mut n);
    let mut v = PageView::default();
    v.market(&h, &n.social, &Bag::default(), false);
    assert!(
        !v.0.iter()
            .any(|p| matches!(p.action, Some(Ask(_, Social::Market(..)))))
    );
    press(&v, "刷新", &mut h, &mut n);
    assert!(matches!(
        n.operations.last(),
        Some(Operation::Social(Social::Browse(1)))
    ));
}

#[test]
fn a_replaced_invitation_needs_a_new_click() {
    let mut h = Hall::default();
    let mut n = Network::default();
    h.open_panel(0, &mut n);
    n.social.invite = Some((1, "长亭".into()));
    let mut v = PageView::default();
    v.team(&h, &n.social, &[], true, |_| None);
    n.social.invite = Some((2, "青岚".into()));
    press(&v, "加入", &mut h, &mut n);
    assert!(n.operations.is_empty());
}

#[test]
fn team_panel_warp_button_sends_warp_and_closes_panel() {
    let mut h = Hall::default();
    let mut n = Network::default();
    h.open_panel(0, &mut n);
    n.social.name = "隼".into();
    n.social.party = vec![(1, "隼".into()), (2, "听澜".into())];
    let mut v = PageView::default();
    v.team(&h, &n.social, &[], true, |who| {
        (who == "听澜").then(|| social::TeamInfo {
            id: 2,
            level: 30,
            ratio: 0.8,
            detail: "松烟岭".into(),
            can_warp: true,
        })
    });
    press(&v, "传送", &mut h, &mut n);
    assert!(matches!(
        &n.operations[..],
        [Operation::Social(Social::Warp(2))]
    ));
    assert!(!h.open);
    assert!(!h.team);
    assert!(!h.captures_input());
}

#[test]
fn hub_enter_covers_confirm_hosting_market_and_social_forms() {
    let mut h = Hall::default();
    let mut n = Network::default();
    let mut hero = Hero::in_town(crate::town::SPAWN);
    hero.grounded = true;
    let town = Visit::start();
    let field = Visit {
        scene: crate::scene::Scene::Field(crate::scene::Region::Pine),
        ..default()
    };
    let mut bag = Bag::default();
    bag.grant(
        0,
        &[crate::inventory::Stack {
            item: Item::Sand,
            count: 3,
        }],
    )
    .unwrap();

    // 1. Secondary confirm modal executes immediately on Enter.
    h.open_panel(5, &mut n);
    n.social.remaining = 600;
    let host_ask = h
        .hub_enter_action(&n.social, Some(&bag), &field, Some(&hero), 10, false)
        .expect("host start asks for confirmation");
    assert!(matches!(host_ask, Ask(_, Social::Host(true))));
    h.click(host_ask, &mut n);
    assert!(h.hub.confirm.is_some());
    let confirm = h
        .hub_enter_action(&n.social, Some(&bag), &field, Some(&hero), 10, false)
        .expect("confirm modal accepts Enter");
    assert!(matches!(confirm, Confirm));
    h.click(confirm, &mut n);
    assert!(matches!(
        n.operations.last(),
        Some(Operation::Social(Social::Host(true)))
    ));

    // Stop hosting on Enter when already hosting.
    h.open_panel(5, &mut n);
    n.social.hosting = true;
    let stop = h
        .hub_enter_action(&n.social, Some(&bag), &field, Some(&hero), 10, false)
        .expect("hosting stop on Enter");
    assert!(matches!(stop, Send(Social::Host(false))));
    n.social.hosting = false;

    // 2. Market buyout, bid from price field, and offer review.
    h.open_panel(4, &mut n);
    n.social.nonce = 3;
    n.social.market = "第1页 · 待领0笔 · 买0仅竞价\n#78 拍卖 淬锋砂×2 10金 买25 60秒".into();
    h.click(Lot(78, 12), &mut n);
    let buy = h
        .hub_enter_action(&n.social, Some(&bag), &town, Some(&hero), 10, false)
        .expect("buyout on Enter");
    assert!(matches!(buy, Ask(_, Social::Market(3, Order::Buy(78)))));
    h.form.price = "15".into();
    let bid = h
        .hub_enter_action(&n.social, Some(&bag), &town, Some(&hero), 10, true)
        .expect("bid on Enter from price field");
    assert!(matches!(bid, Ask(_, Social::Market(3, Order::Bid(78, 15)))));

    h.click(Mode(1), &mut n);
    h.click(Choose(Item::Sand), &mut n);
    h.form.price = "20".into();
    let offer = h
        .hub_enter_action(&n.social, Some(&bag), &town, Some(&hero), 10, false)
        .expect("auction offer review on Enter");
    assert!(matches!(offer, Ask(_, Social::Market(3, Order::Offer { .. }))));

    // 3. Party ready / invite, friend request, guild create / notice.
    h.open_panel(0, &mut n);
    n.social.name = "甲".into();
    h.hub.name = "听澜".into();
    assert!(matches!(
        h.hub_enter_action(&n.social, None, &town, None, 10, false),
        Some(Send(Social::Invite(ref who))) if who == "听澜"
    ));
    n.social.proposal = Some((9, crate::endgame::Trial::Ink, false));
    assert!(matches!(
        h.hub_enter_action(&n.social, None, &town, None, 10, false),
        Some(Send(Social::Ready(9, true)))
    ));

    h.open_panel(1, &mut n);
    h.hub.name = "归云".into();
    assert!(matches!(
        h.hub_enter_action(&n.social, None, &town, None, 10, false),
        Some(Send(Social::Directory(Dir::Request, ref who))) if who == "归云"
    ));

    h.open_panel(2, &mut n);
    h.click(Mode(1), &mut n);
    h.hub.name = "清风阁".into();
    assert!(matches!(
        h.hub_enter_action(&n.social, None, &town, None, 10, false),
        Some(Ask(_, Social::Directory(Dir::Found, ref name))) if name == "清风阁"
    ));
}
