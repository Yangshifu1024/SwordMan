//! Render the real character sheet and rotate it through Bevy's UI focus system.
//! This isolated route never installs the player's save session.
use super::{
    model::Viewport,
    spin::{Spin, SpinArea},
};
use crate::{
    character::LocalPlayer,
    inventory::{Bag, Product},
    movement::Hero,
    progression::Progress,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};
use std::f32::consts::TAU;

const OUTFITS: [(u16, u8); 4] = [(1, 0), (50, 15), (200, 0), (200, 100)];
const SPAN: usize = 40;
pub(crate) fn install(app: &mut App) {
    std::fs::create_dir_all("target/character").unwrap();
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
    (mut frame, mut yaw): (Local<usize>, Local<Option<f32>>),
    (mut keys, mut mouse, mut window): (
        ResMut<ButtonInput<KeyCode>>,
        ResMut<ButtonInput<MouseButton>>,
        Single<&mut Window>,
    ),
    area: Query<(&ComputedNode, &UiGlobalTransform), With<SpinArea>>,
    camera: Single<&Camera, With<Viewport>>,
    spin: Res<Spin>,
    player: Single<(&mut Progress, &mut Bag, &mut Hero), With<LocalPlayer>>,
    (mut cmd, pending, mut exit): (
        Commands,
        Query<(), With<Screenshot>>,
        MessageWriter<AppExit>,
    ),
) {
    *frame += 1;
    // The last warmup frame still has the render target active.
    if *frame == 1 {
        return;
    }
    let i = *frame - 2;
    keys.reset_all();
    mouse.clear();
    window.focused = true;
    let (mut p, mut bag, mut h) = player.into_inner();
    // Render the two independent progression tracks with the same live
    // rig, camera and character sheet used by the rotating preview.
    if p.school != crate::character::School::Swordsman
        && std::env::args().any(|arg| arg == "--archer-catalog")
    {
        if i == 0 {
            keys.press(KeyCode::KeyC);
        }
        if i < 4 {
            return;
        }
        let index = (i - 4) / 3;
        if index >= 62 {
            if pending.is_empty() {
                exit.write(AppExit::Success);
            }
            return;
        }
        assert!(camera.is_active);
        let (level, enhancement, group, number) = if index < 41 {
            ((index as u16 * 5).max(1), 0, "look", index)
        } else {
            (200, ((index - 41) * 5) as u8, "glow", index - 41)
        };
        p.level = level;
        p.enhancement = enhancement;
        h.combat.life = p.stats().max_life;
        if (i - 4) % 3 == 2 {
            cmd.spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!(
                    "target/character/{group}-{number:02}.png"
                )));
        }
        return;
    }
    let outfits = if p.school != crate::character::School::Swordsman {
        [(1, 0), (100, 50), (200, 0), (200, 100)]
    } else {
        OUTFITS
    };
    let Some(&(level, enhancement)) = outfits.get(i / SPAN) else {
        if pending.is_empty() {
            assert!(!camera.is_active);
            exit.write(AppExit::Success);
        }
        return;
    };
    let n = i % SPAN;
    if n == 0 {
        assert!(!camera.is_active);
        *p = Progress {
            school: p.school,
            level,
            enhancement,
            ..default()
        };
        h.combat.life = p.stats().max_life;
        if level == 200 {
            bag.unlocked.insert(Product::Tassel);
        }
        *yaw = Some(h.yaw);
        keys.press(KeyCode::KeyC);
    } else if (4..=36).contains(&n) {
        assert!(camera.is_active);
        assert_eq!(Some(h.yaw), *yaw);
        let (node, tr) = area.single().unwrap();
        let offset = (n - 4) as f32 / 32. - 0.45;
        window.set_physical_cursor_position(Some(
            (tr.translation + Vec2::X * node.size().x * offset).as_dvec2(),
        ));
        mouse.press(MouseButton::Left);
        if n.is_multiple_of(4) && n < 36 {
            let angle = (n - 4) / 4;
            if n > 4 {
                assert!((spin.radians - TAU * (n - 5) as f32 / 32.).cos() > 0.9999);
            }
            cmd.spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!(
                    "target/character/lv{level:03}-plus{enhancement:03}-{angle}.png"
                )));
        }
    } else if n == 37 {
        assert!(spin.radians.cos() > 0.9999);
        mouse.release(MouseButton::Left);
    } else if n == 38 {
        keys.press(KeyCode::Escape);
    }
}
