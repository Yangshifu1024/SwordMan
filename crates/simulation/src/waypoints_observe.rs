pub(crate) fn install(app: &mut App) {
    app.init_resource::<Travel>()
        .add_systems(FixedUpdate, observe.after(crate::loot::settle))
        .add_systems(PreUpdate, transfer.after(crate::compass::navigate));
}

type Watch<'a> = (&'a Hero, &'a Visit, &'a Quests, &'a Progress, &'a Pilot);
fn observe(
    mut travel: ResMut<Travel>,
    local: Single<Watch, With<LocalPlayer>>,
    queue: Res<InputQueue>,
    arenas: Res<Arenas>,
    mut panels: ResMut<Panels>,
    loading: Option<Res<crate::loading::Loading>>,
    login: Option<Res<crate::login::Login>>,
) {
    if queue.paused || loading.is_some() || login.is_some() {
        return;
    }
    let (h, v, q, p, pilot) = *local;
    observe_actor(&mut travel, (h, v, q, p), pilot.enabled(), &arenas, |msg| {
        panels.notify(msg)
    });
}
