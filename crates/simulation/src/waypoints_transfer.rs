type Passenger<'a> = (
    &'a Character,
    &'a mut Hero,
    &'a mut Visit,
    &'a Progress,
    &'a Bag,
    &'a Quests,
    &'a mut Pilot,
);
fn transfer(
    mut net: Option<ResMut<crate::multiplayer::Network>>,
    mut t: ResMut<Travel>,
    actor: Single<Passenger, With<LocalPlayer>>,
    mut arenas: ResMut<Arenas>,
    mut session: Option<ResMut<Session>>,
    mut panels: ResMut<Panels>,
    menu: Res<crate::settings::Menu>,
) {
    let Some(s) = t.request else { return };
    let (c, mut h, mut v, p, b, q, mut pilot) = actor.into_inner();
    if !v.map || panels.blocks() || menu.blocks_game() {
        t.cancel();
        return;
    }
    if matches!(s, Scene::Field(_)) && t.prepared != Some(s) {
        return;
    }
    t.cancel();
    let point = match destination(&t, s, (&h, &v, q, p), pilot.enabled(), &mut arenas) {
        Ok(point) => point,
        Err(error) => {
            panels.notify_map(error.into());
            return;
        }
    };
    if let Some(net) = net.as_deref_mut() {
        net.operations
            .push(crate::multiplayer::Operation::Waypoint(s));
        v.map = false;
        return;
    }
    let city = s.home();
    let region = if let Scene::Field(r) = s {
        Some(r)
    } else {
        None
    };
    if let Some(session) = session.as_deref_mut() {
        let mut next = crate::services::snapshot(c, &h, &v, p, b, q, Some(session));
        next.leader_waits = arenas.leader_waits();
        next.discovery = t.discovery.clone();
        next.auto = pilot.history();
        next.city = city;
        next.safe = city.arrival().to_array();
        next.region = region;
        if let Err(error) = session.write(next) {
            panels.notify_map(error);
            return;
        }
    }
    // Stop an ongoing patrol only after a successful tour transfer. Relocation
    // also clears the old attack and recall without resetting life or cooldowns.
    if t.tour && pilot.enabled() {
        pilot.stop("巡览传送，已停止挂机");
    }
    arrive(&mut t, &mut h, &mut v, point);
    panels.notify(format!("抵达    {}", point.name));
}
