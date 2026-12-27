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

#[test]
fn every_map_and_trial_has_its_own_score() {
    let mut list = vec![Music::Login, Music::Leader];
    for city in [City::Qingmo, City::Chixia, City::Beiming, City::Tianque] {
        list.push(theme(&Visit::in_city(city)));
        list.push(theme(&Visit {
            scene: Scene::Court(42),
            court_origin: city,
            ..default()
        }));
    }
    for region in Region::ALL {
        let scene = Scene::Field(region);
        list.push(theme(&Visit { scene, ..default() }));
        assert_eq!(battle(scene, false, true), Some(Music::Leader));
        assert_eq!(battle(scene, false, false), None);
    }
    for t in Trial::ALL {
        let scene = Scene::Trial(1, t);
        let music = theme(&Visit { scene, ..default() });
        assert_eq!(battle(scene, true, true), None);
        assert_eq!(
            music,
            theme(&Visit {
                scene: Scene::Trial(2, t),
                court_origin: City::Beiming,
                ..default()
            })
        );
        list.push(music);
    }
    for r in [Region::Gorge, Region::Sun, Region::Palace, Region::Empyrean] {
        list.push(battle(Scene::Field(r), true, true).unwrap());
    }
    assert_eq!(list.len(), score::TRACKS.len());
    for music in score::TRACKS {
        assert_eq!(list.iter().filter(|m| *m == music).count(), 1, "{music:?}");
    }
}

#[test]
fn crossing_the_boss_radius_keeps_the_song_but_teleport_clears_it() {
    let mut state = Encounter::default();
    let v = Visit {
        scene: Scene::Field(Region::Palace),
        ..default()
    };
    assert_eq!(state.select(&v, None, 0.), Music::Palace);
    assert_eq!(state.select(&v, Some(Music::Puppet), 0.1), Music::Puppet);
    assert_eq!(state.select(&v, None, 2.9), Music::Puppet);
    assert_eq!(state.select(&v, None, 0.2), Music::Palace);
    state.select(&v, Some(Music::Puppet), 0.);
    assert_eq!(
        state.select(&Visit::in_city(City::Tianque), None, 0.),
        Music::Tianque
    );
}

#[test]
fn idle_and_defeated_leaders_leave_exploration_uninterrupted() {
    let scene = Scene::Field(Region::Chama);
    let mut arena = crate::enemy::Arena::wild(Region::Chama);
    let index = arena.mobs.iter().position(|m| m.kind.is_leader()).unwrap();
    let feet = arena.mobs[index].pos;
    assert_eq!(nearby(scene, &arena, feet).1, None);
    arena.mobs[index].home.as_mut().unwrap().chase = true;
    arena.mobs[index].slash = 1;
    assert_eq!(nearby(scene, &arena, feet), (true, Some(Music::Leader)));
    assert_eq!(nearby(scene, &arena, feet + Vec3::X * 13.).1, None);
    arena.mobs[index].hp = 0;
    assert_eq!(nearby(scene, &arena, feet).1, None);
}
