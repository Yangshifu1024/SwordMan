//! Exercise the real HUD, controller, field population and local controls.
//! Only used for a scripted session without a persistent character.
use super::{Pilot, overlay::Action};
use crate::{
    character::LocalPlayer,
    inventory::{Bag, Item, Stack},
    movement::Hero,
    progression::Progress,
    scene::{Arenas, Region, Scene},
    settings::Settings,
    town::Visit,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};

pub(crate) fn install(app: &mut App) {
    std::fs::create_dir_all("target/auto-preview").unwrap();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(crate::demo::interval()))
        .init_resource::<crate::demo::Recording>()
        .add_systems(
            PreUpdate,
            drive
                .after(bevy::input::InputSystems)
                .before(bevy::ui::UiSystems::Focus)
                .run_if(not(resource_exists::<crate::loading::Loading>)),
        );
}

fn drive(
    mut frame: Local<usize>,
    (mut window, mut keys, mut mouse): (
        Single<&mut Window>,
        ResMut<ButtonInput<KeyCode>>,
        ResMut<ButtonInput<MouseButton>>,
    ),
    settings: Res<Settings>,
    mut arenas: ResMut<Arenas>,
    actor: Single<(&mut Hero, &mut Visit, &mut Bag, &mut Progress, &Pilot), With<LocalPlayer>>,
    buttons: Query<(&Action, &UiGlobalTransform)>,
    (mut commands, pending, mut exit): (
        Commands,
        Query<(), With<Screenshot>>,
        MessageWriter<AppExit>,
    ),
) {
    let (mut hero, mut visit, mut bag, mut progress, pilot) = actor.into_inner();
    let i = *frame;
    *frame += 1;
    window.focused = true;
    keys.reset_all();
    mouse.reset_all();
    if i == 0 {
        let r = Region::Chama;
        visit.scene = Scene::Field(r);
        arenas.get_mut(visit.scene);
        *progress = Progress {
            level: 5,
            ..default()
        };
        hero.reset_to(Hero::field(r, vec2(-17., 38.)));
        hero.combat.life = progress.stats().max_life;
        *bag = Bag {
            quick: Item::Jinchuang,
            auto: 40,
            ..default()
        };
        bag.grant(45, &[Stack::new(Item::Jinchuang, 12)]).unwrap();
    }
    let click = match i {
        20 | 120 | 163 | 173 => Some(Action::Details),
        24 => Some(Action::Radius(24)),
        28 => Some(Action::Limit(10)),
        36 | 186 => Some(Action::Toggle),
        124 => Some(Action::Radius(10)),
        128 => Some(Action::Limit(50)),
        _ => None,
    };
    if let Some(action) = click {
        let (_, pos) = buttons.iter().find(|(a, _)| **a == action).unwrap();
        window.set_physical_cursor_position(Some(pos.translation.as_dvec2()));
        mouse.press(MouseButton::Left);
    } else {
        window.set_physical_cursor_position(None);
    }
    match i {
        32 => assert_eq!((pilot.radius, pilot.limit), (24, 10)),
        56 | 182 => assert!(pilot.active, "{}", pilot.status()),
        140 => {
            assert!(pilot.active && pilot.stats.ticks > 0, "{}", pilot.status());
            assert_eq!((pilot.radius, pilot.limit), (24, 10));
            eprintln!(
                "auto preview ticks={} kills={} xp={} gold={} spent={}",
                pilot.stats.ticks,
                pilot.stats.kills,
                pilot.stats.xp,
                pilot.stats.gold,
                pilot.stats.spent
            );
        }
        148 => keys.press(settings.keys[3]),
        152 | 193 => assert!(!pilot.enabled()),
        179 => keys.press(settings.extra[11]),
        _ => (),
    }
    let name = match i {
        15 => "entry",
        32 => "settings",
        56 => "hunting",
        140 => "report",
        152 => "takeover",
        169 => "summary",
        193 => "stop",
        _ => {
            if i >= 200 && pending.is_empty() {
                exit.write(AppExit::Success);
            }
            return;
        }
    };
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!("target/auto-preview/{name}.png")));
}
