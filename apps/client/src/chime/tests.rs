use super::*;

#[test]
fn no_window_leaves_simulation_and_device_untouched() {
    let mut app = App::new();
    install(&mut app);
    let log = Journal {
        sand_chime: true,
        ..default()
    };
    let actor = app.world_mut().spawn((LocalPlayer, log)).id();
    app.update();
    assert!(app.world().get::<Journal>(actor).unwrap().sand_chime);
}
