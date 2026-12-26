/// Optional client adapter. The fixed simulation can run without any local player.
pub struct LocalControls;
impl Plugin for LocalControls {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settings>()
            .init_resource::<Menu>()
            .init_resource::<Controls>()
            .init_resource::<crate::pacing::WakeGuard>()
            .add_systems(
                First,
                crate::pacing::skip_sleep.after(bevy::time::TimeSystems),
            )
            .add_systems(
                RunFixedMainLoop,
                read_keys.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            );
        app.world_mut().spawn((
            LocalPlayer,
            Character::swordsman(CharacterId(1), "隼", WeaponId(1)),
        ));
    }
}

/// HUD requests share the keyboard's pause, focus and takeover rules.
#[derive(Resource, Default)]
pub(crate) struct Controls {
    toggle: bool,
    // One HUD edge, visible to the menu and panels before read_keys consumes it.
    pub shortcut: Option<KeyCode>,
    /// Capture by slot until button-up, even if the pointer leaves the icon.
    pub held_slot: Option<usize>,
    /// Right-click opens the existing remap editor for this binding.
    pub edit_binding: Option<usize>,
}
impl Controls {
    pub(crate) fn toggle(&mut self) {
        self.toggle = true;
    }
}

pub fn start_in_town(app: &mut App) {
    let local = app.world().resource_entity::<LocalPlayer>().unwrap();
    app.world_mut()
        .entity_mut(local)
        .insert((Visit::start(), Hero::in_town(crate::town::SPAWN)));
}
