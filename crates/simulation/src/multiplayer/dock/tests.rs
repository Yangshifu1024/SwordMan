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
