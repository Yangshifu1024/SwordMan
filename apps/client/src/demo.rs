//! Feed key edges into the same input path the interactive build uses.
use crate::{character::LocalPlayer, input::read_keys, movement::Hero};
use bevy::{
    app::RunFixedMainLoopSystems,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};
use std::{path::Path, time::Duration};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/demo");
const BATTLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/battle-demo");
const FLIP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/flip-demo");
const FLIP_FRAMES: usize = 60;
#[derive(Resource, Default)]
pub enum Recording {
    #[default]
    Movement,
    Battle,
    Flip,
}
impl Recording {
    fn output(&self) -> (&'static str, usize) {
        match self {
            Self::Movement => (DIR, 270),
            Self::Battle => (BATTLE, BATTLE_FRAMES),
            Self::Flip => (FLIP, 8 * FLIP_FRAMES),
        }
    }
}
// Exactly two rounded fixed deltas, including the first recorded frame.
pub const BATTLE_FRAMES: usize = 210;
pub fn interval() -> Duration {
    Duration::from_secs_f64(1. / 60.) * 2
}
pub fn install(app: &mut App, mode: Recording) {
    std::fs::create_dir_all(mode.output().0).expect("demo output directory");
    app.insert_resource(mode);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(interval()))
        .add_systems(
            RunFixedMainLoop,
            record
                .before(read_keys)
                .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
        );
}

pub fn keys_at(i: usize) -> ButtonInput<KeyCode> {
    use KeyCode::*;
    let mut keys = ButtonInput::default();
    let pressed: &[KeyCode] = match i {
        24..54 => &[KeyD],
        54..80 => &[KeyW],
        98..121 => &[KeyS, KeyA],
        121..161 => &[KeyA],
        161..171 => &[KeyW, KeyA],
        171..182 => &[KeyW],
        206..235 => &[KeyS, KeyD],
        235..246 => &[KeyD],
        _ => &[],
    };
    for &key in pressed {
        keys.press(key);
    }
    if matches!(i, 54 | 63 | 162) {
        keys.press(Space);
    }
    keys
}

// 固定时长的剑客录像用强化武器，保持九招演示的收招时机。
pub const BATTLE_ENHANCEMENT: u8 = 20;

pub fn battle_keys(i: usize) -> ButtonInput<KeyCode> {
    use KeyCode::*;
    let mut keys = ButtonInput::default();
    let input: &[KeyCode] = match i {
        16..58 => &[KeyJ],
        58 => &[KeyK],
        85 => &[KeyS, KeyD, KeyL],
        108 => &[KeyS, KeyA, KeyK],
        134 => &[KeyA, KeyJ],
        135..161 => &[KeyJ],
        161 => &[KeyK],
        _ => &[],
    };
    for &k in input {
        keys.press(k);
    }
    if (17..58).contains(&i) || (135..161).contains(&i) {
        keys.clear_just_pressed(KeyJ);
    }
    keys
}

const THREAD_GUARD_HP: i32 = crate::balance::monster_life(24_000);

// The review diagram rotated onto the default +X heading. Keep the fourth guard
// outside the needle cone until the third hit, then bring it onto the swept line.
pub(crate) fn thread_targets() -> Vec<crate::enemy::Demon> {
    [(0.4, 2.), (3.4, 2.), (0., 4.)]
        .into_iter()
        .map(|(x, z)| {
            let k = std::f32::consts::FRAC_1_SQRT_2;
            crate::enemy::Demon::new((x + z) * k, (x - z) * k, THREAD_GUARD_HP, 255)
        })
        .collect()
}
pub(crate) fn fourth_guard() -> crate::enemy::Demon {
    let k = std::f32::consts::FRAC_1_SQRT_2;
    crate::enemy::Demon::new(3.25 * k, 1.25 * k, THREAD_GUARD_HP, 255)
}
// In manual practice the fourth guard arrives after the third pin, independent
// of the user's attack speed. F6 restarts just this isolated exercise.
pub(crate) fn lesson(
    mut arenas: ResMut<crate::scene::Arenas>,
    keys: Res<ButtonInput<KeyCode>>,
    mut player: Single<(&mut Hero, &crate::progression::Progress), With<LocalPlayer>>,
) {
    let arena = arenas.get_mut(default());
    if keys.just_pressed(KeyCode::F6) {
        *player.0 = Hero::default();
        player.0.combat.life = player.1.stats().max_life;
        arena.mobs = thread_targets();
    } else if arena.mobs.len() == 3
        && player
            .0
            .combat
            .silk
            .as_ref()
            .is_some_and(|s| s.pins.len() == 3)
    {
        arena.mobs.push(fourth_guard());
    }
}

fn record(
    (mode, mut arenas): (Res<Recording>, ResMut<crate::scene::Arenas>),
    mut cmd: Commands,
    mut frame: Local<usize>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    player: Single<(&mut Hero, &mut crate::progression::Progress), With<LocalPlayer>>,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    *frame += 1;
    let Some(i) = frame.checked_sub(100) else {
        return;
    };
    let (dir, frames) = mode.output();
    if i >= frames {
        if pending.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    }
    *keys = match *mode {
        Recording::Movement => keys_at(i),
        Recording::Battle if player.1.school == crate::character::School::Embroiderer => {
            use KeyCode::*;
            let mut keys = ButtonInput::default();
            if i == 24 {
                arenas.get_mut(default()).mobs.push(fourth_guard());
            }
            if matches!(i,3..=22|68..=87|122..=141|177..=197) {
                keys.press(KeyJ);
                if !matches!(i, 3 | 68 | 122 | 177) {
                    keys.clear_just_pressed(KeyJ);
                }
            }
            match i {
                29 => {
                    keys.press(KeyD);
                    keys.press(KeyS);
                    keys.press(KeyK);
                }
                51 | 99 | 165 | 201 => keys.press(KeyL),
                61..=66 => keys.press(KeyW),
                112..=117 => keys.press(KeyA),
                118 | 126 => keys.press(Space),
                144 => {
                    keys.press(KeyD);
                    keys.press(KeyK);
                }
                _ => {}
            }
            keys
        }
        Recording::Battle if player.1.school == crate::character::School::Umbrella => {
            use KeyCode::*;
            let mut keys = ButtonInput::default();
            if matches!(i, 3 | 119) {
                keys.press(KeyK);
            }
            if matches!(i,17..=105|137..=166) {
                keys.press(KeyJ);
                if !matches!(i, 17 | 137) {
                    keys.clear_just_pressed(KeyJ);
                }
            }
            if matches!(i, 60..=69) {
                keys.press(KeyS);
            }
            if i == 106 {
                keys.press(KeyL);
            }
            keys
        }
        Recording::Battle if player.1.school == crate::character::School::Archer => {
            use KeyCode::*;
            let mut pressed = ButtonInput::default();
            let key = match i {
                3..=28 | 85..=111 | 145..=169 => Some(KeyJ),
                31..=50 | 114..=135 => Some(KeyK),
                55 | 138 => Some(KeyL),
                _ => None,
            };
            if let Some(k) = key {
                pressed.press(k);
                if !matches!(i, 3 | 31 | 55 | 85 | 114 | 138 | 145) {
                    pressed.clear_just_pressed(k);
                }
            }
            if matches!(i, 51 | 136) {
                pressed.press(KeyK);
                pressed.clear_just_pressed(KeyK);
                pressed.release(KeyK);
            }
            if matches!(i,5..=18|87..=98) {
                pressed.press(KeyS);
            }
            if matches!(i,56..=75|140..=155) {
                pressed.press(KeyW);
            }
            if i == 144 {
                pressed.press(Space);
            }
            pressed
        }
        Recording::Battle => {
            if i == 0 {
                player.into_inner().1.enhancement = BATTLE_ENHANCEMENT;
            }
            battle_keys(i)
        }
        Recording::Flip => {
            use KeyCode::*;
            let directions: [&[KeyCode]; 8] = [
                &[KeyD],
                &[KeyD, KeyS],
                &[KeyS],
                &[KeyS, KeyA],
                &[KeyA],
                &[KeyA, KeyW],
                &[KeyW],
                &[KeyW, KeyD],
            ];
            let (index, step) = (i / FLIP_FRAMES, i % FLIP_FRAMES);
            if step == 0 {
                let (mut hero, mut stats) = player.into_inner();
                hero.reset_to(Hero::default());
                (stats.level, stats.enhancement) = if index < 4 { (1, 0) } else { (200, 100) };
                hero.combat.life = stats.stats().max_life;
            }
            let mut input = ButtonInput::default();
            if matches!(step, 7 | 16 | 25) {
                input.press(Space);
            }
            if step == 25 {
                for &key in directions[index] {
                    input.press(key);
                }
            }
            input
        }
    };
    cmd.spawn(Screenshot::primary_window())
        .observe(save_to_disk(Path::new(dir).join(format!("{i:03}.png"))));
}

pub fn preview(
    mut cmd: Commands,
    mut frame: Local<usize>,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    *frame += 1;
    if *frame == 105 {
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(Path::new(DIR).with_file_name("preview.png")));
    }
    if *frame > 115 && pending.is_empty() {
        exit.write(AppExit::Success);
    }
}

// Capture the town at gameplay scale. Use the normal input path to enter and
// leave the court so a visit also exercises the resident guard and HUD pools.
pub fn town_preview(
    mut cmd: Commands,
    mut frame: Local<usize>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut hero: Single<&mut Hero, With<LocalPlayer>>,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    use crate::town::{COURT, SPAWN};
    use KeyCode::*;
    let views = [
        ("inn", Some(SPAWN), None),
        ("map", None, Some(KeyM)),
        ("facade", Some(vec2(-11.9, 47.34)), Some(KeyM)),
        ("plaza", Some(vec2(-3., 5.)), None),
        ("tower", Some(vec2(1., -53.)), None),
        ("market", Some(vec2(55., 0.)), None),
        ("mill", Some(vec2(37., -35.)), None),
        ("dock", Some(vec2(60., 46.)), None),
        ("willow", Some(vec2(30., 24.)), None),
        ("lane", Some(vec2(-48., 43.)), None),
        ("forge", Some(vec2(-47., -2.)), None),
        ("smithy", Some(vec2(-48.4, -5.75)), None),
        ("bridge", Some(vec2(27., 0.)), None),
        ("cover", Some(vec2(-12., 37.)), None),
        ("gate", Some(COURT), None),
        ("battle", None, Some(KeyE)),
        ("return", None, Some(Tab)),
        ("practice", None, Some(KeyF)),
    ];
    *frame += 1;
    let Some(n) = frame.checked_sub(80) else {
        return;
    };
    let Some(&(name, pos, key)) = views.get(n / 16) else {
        if pending.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    };
    *keys = ButtonInput::default();
    if n % 16 == 0 {
        if let Some(p) = pos {
            hero.relocate(Hero::in_town(p));
        }
        if let Some(k) = key {
            keys.press(k);
        }
    }
    if n % 16 == 13 {
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(
                Path::new(DIR)
                    .with_file_name("qingmo")
                    .join(format!("{name}.png")),
            ));
    }
}

pub fn tour(app: &mut App) {
    std::fs::create_dir_all(Path::new(DIR).with_file_name("qingmo")).expect("town preview folder");
    app.init_resource::<Recording>().add_systems(
        RunFixedMainLoop,
        town_preview
            .before(read_keys)
            .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
    );
}

/// Isolated UI and recall regression, two simulation ticks per sample.
pub fn journey(app: &mut App) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(interval()))
        .init_resource::<Recording>()
        .add_systems(
            PreUpdate,
            journey_step
                .after(bevy::input::InputSystems)
                .before(crate::panels::input)
                .run_if(not(resource_exists::<crate::loading::Loading>)),
        );
}
fn journey_step(
    mut frame: Local<usize>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut cmd: Commands,
    local: Single<(&mut Hero, &mut crate::inventory::Bag), With<LocalPlayer>>,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    use crate::inventory::{Item::*, Stack};
    use KeyCode::*;
    *frame += 1;
    let n = *frame;
    keys.clear();
    let (mut h, mut bag) = local.into_inner();
    if n == 1 {
        h.combat.life = 31;
        bag.grant(
            874,
            &[
                Stack::new(Jinchuang, 40),
                Stack::new(Sand, 12),
                Stack::new(SmallPill, 3),
                Stack::new(Buckle, 2),
                Stack::new(Fang, 7),
            ],
        )
        .unwrap();
    }
    let key = match n {
        3 => Some(KeyB),
        10 => Some(Tab),
        16 | 26 => Some(Escape),
        19 => Some(KeyC),
        22 => Some(Enter),
        29 => Some(KeyQ),
        32..=55 => Some(KeyW),
        68 => Some(KeyR),
        _ => None,
    };
    keys.reset_all();
    if let Some(key) = key {
        keys.press(key);
    }
    if matches!(n, 7 | 14 | 25 | 40 | 98 | 201 | 225) {
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("target/journey-{n}.png")));
    }
    if n == 201 {
        assert!(
            (240..300).contains(&h.recall.ticks),
            "cast={}",
            h.recall.ticks
        );
    }
    if n > 232 && pending.is_empty() {
        assert!(crate::town::Visit::local(&h).distance(crate::town::SPAWN) < 0.1);
        assert_eq!(h.combat.life, 81);
        assert_eq!(bag.count(Jinchuang), 39);
        exit.write(AppExit::Success);
    }
}

/// Local review uses real input edges, panel builders and camera output.
#[cfg(debug_assertions)]
pub fn ui_preview(app: &mut App) {
    std::fs::create_dir_all("target/ui").unwrap();
    app.init_resource::<Recording>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(interval()))
        .add_systems(
            PreUpdate,
            review_ui
                .after(bevy::input::InputSystems)
                .before(bevy::ui::UiSystems::Focus)
                .run_if(not(resource_exists::<crate::loading::Loading>)),
        );
}

#[cfg(debug_assertions)]
type ReviewPointer<'w, 's> = (
    Single<'w, 's, &'static mut Window>,
    ResMut<'w, ButtonInput<MouseButton>>,
    Query<'w, 's, (&'static crate::hud::Slot, &'static UiGlobalTransform)>,
);

#[cfg(debug_assertions)]
fn review_ui(
    (mut frame, mut clock): (Local<u32>, ResMut<Time<Virtual>>),
    mut keys: ResMut<ButtonInput<KeyCode>>,
    (mut window, mut mouse, slots): ReviewPointer,
    mut cmd: Commands,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    use KeyCode::*;
    *frame += 1;
    let i = *frame;
    keys.reset_all();
    window.focused = true;
    match i {
        5 => {
            let (_, t) = slots.iter().find(|(s, _)| s.0 == 1).unwrap();
            window.set_physical_cursor_position(Some(t.translation.as_dvec2()));
            mouse.press(MouseButton::Left);
        }
        15 => window.set_physical_cursor_position(None),
        // 满弦后暂停，等蓄力界面绘制完成再截图。
        22 => clock.pause(),
        34 => {
            clock.unpause();
            mouse.release(MouseButton::Left);
            keys.press(KeyC);
        }
        40 | 53 => keys.press(Escape),
        44 => keys.press(KeyB),
        49 | 59 => keys.press(Tab),
        56 => keys.press(Escape),
        65 => keys.press(Escape),
        69 => {
            let (_, t) = slots.iter().find(|(s, _)| s.0 == 1).unwrap();
            window.set_physical_cursor_position(Some(t.translation.as_dvec2()));
            mouse.press(MouseButton::Right);
        }
        70 => mouse.release(MouseButton::Right),
        76.. if pending.is_empty() => {
            exit.write(AppExit::Success);
        }
        _ => (),
    }
    let name = match i {
        4 => "overview",
        12 => "tooltip",
        29 => "charge",
        39 => "character",
        48 => "bag",
        52 => "filter",
        63 => "settings",
        73 => "binding",
        _ => return,
    };
    cmd.spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!("target/ui/{name}.png")));
}
