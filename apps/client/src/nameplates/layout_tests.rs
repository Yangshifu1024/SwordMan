use super::*;
use crate::{scene::Region, view::CameraMode, wild};
use bevy::camera::{RenderTargetInfo, Viewport};
use std::{hint::black_box, time::Instant};

fn rig(scale: f32, mode: CameraMode) -> (Camera, GlobalTransform) {
    let mut cam = Camera::default();
    cam.computed.target_info = Some(RenderTargetInfo {
        physical_size: uvec2(2304, 1296),
        scale_factor: scale,
    });
    cam.computed.clip_from_view = bevy::math::proj::orthographic(-14.4, 14.4, -8.1, 8.1, 100., 0.1);
    let focus = Region::Chama.origin() + vec3(wild::STATION.x, 1.34, wild::STATION.y);
    let pitch = mode.pitch();
    let eye = focus + vec3(0., pitch.sin(), pitch.cos()) * 25.;
    let pose = Transform::from_translation(eye).with_rotation(Quat::from_rotation_x(-pitch));
    (cam, GlobalTransform::from(pose))
}

fn bits(p: Vec2) -> [u32; 2] {
    p.to_array().map(f32::to_bits)
}

#[test]
fn projection_matches_bevy_to_the_bit_for_every_actor_and_viewport() {
    let arena = wild::capacity(246);
    for scale in [1., 1.25, 1.5, 2.] {
        for mode in [CameraMode::Explore, CameraMode::Court] {
            let (mut cam, pose) = rig(scale, mode);
            for step in 0..4 {
                match step {
                    1 => {
                        cam.viewport = Some(Viewport {
                            physical_position: uvec2(63, 17),
                            physical_size: uvec2(1731, 915),
                            ..default()
                        })
                    }
                    2 => {
                        cam.computed.clip_from_view =
                            bevy::math::proj::perspective(0.88, 1.76, 0.1, 80.)
                    }
                    3 => cam.computed.target_info = None,
                    _ => {}
                }
                let project = projector(&cam, &pose);
                let check = |p| {
                    assert_eq!(
                        project(p).map(bits),
                        cam.world_to_viewport(&pose, p).ok().map(bits),
                        "scale={scale} step={step} point={p:?}"
                    )
                };
                for m in &arena.mobs {
                    check(m.pos + Vec3::Y);
                    check(m.pos + Vec3::Y * m.bar_height() + *pose.up() * 0.26);
                }
                // Behind the camera and past the far plane.
                check(pose.translation() - *pose.forward());
                check(pose.translation() + *pose.forward() * 110.);
            }
        }
    }
}

fn check_anchor(rect: Rect, anchor: Vec2, size: Vec2, dpi: f32) {
    let corner = rect.min * dpi;
    assert!(corner.abs_diff_eq(corner.round(), 0.001), "{corner:?}");
    // Bevy rounds the laid-out size in physical pixels before translation.
    // Use the intended size: subtracting distant rect edges loses precision
    // exactly at half-pixel widths on fractional-DPI displays.
    let bottom = corner + (size * dpi).round() * vec2(0.5, 1.);
    assert!(
        (bottom - anchor * dpi).abs().max_element() <= 0.501,
        "anchor={anchor:?} bottom={bottom:?} dpi={dpi}"
    );
}

#[test]
fn names_stay_over_their_heads_across_hud_regions_and_fractional_dpi() {
    for screen in [vec2(768., 432.), vec2(1152., 648.), vec2(1920., 1080.)] {
        let unit = crate::hud::scale(screen).max(0.82);
        for dpi in [1., 1.25, 1.5, 2.] {
            for (name, level, rank, width) in [
                ("量水师", 100, Rank::Service, 97.),
                ("茶客", 1, Rank::Citizen, 70.),
                ("精英守卫", 12, Rank::Elite, 103.),
            ] {
                let label = Label { name, level, rank };
                for p in [
                    vec2(100., 70.),
                    vec2(screen.x - 80., 70.),
                    screen * 0.5,
                    vec2(screen.x * 0.5, screen.y - 45.),
                ] {
                    for i in 0..16 {
                        let anchor = p + vec2(0.21, -0.13) * i as f32;
                        let rect = plate_rect(label, anchor, screen, unit, dpi).unwrap();
                        check_anchor(rect, anchor, vec2(width, 20.) * unit, dpi);
                    }
                }
            }
        }
    }
}

#[test]
fn viewport_clips_partial_plates_without_pinning_or_hiding_them() {
    let screen = vec2(1152., 648.);
    let label = Label {
        name: "灰脊狼",
        level: 13,
        rank: Rank::Enemy,
    };
    let place = |p| plate_rect(label, p, screen, 1., 1.);
    let size = place(screen * 0.5).unwrap().size();
    let half = size.x * 0.5;
    for (outside, inward) in [
        (vec2(-half, 250.), Vec2::X),
        (vec2(screen.x + half, 250.), Vec2::NEG_X),
        (vec2(350., 0.), Vec2::Y),
        (vec2(350., screen.y + size.y), Vec2::NEG_Y),
    ] {
        assert!(place(outside).is_none());
        let anchor = outside + inward;
        let partial = place(anchor).unwrap();
        assert_eq!(partial.size(), size);
        check_anchor(partial, anchor, size, 1.);
    }
}

#[test]
fn dense_and_coincident_heads_keep_their_own_projected_positions() {
    let (cam, pose) = rig(2., CameraMode::Explore);
    let screen = cam.logical_viewport_size().unwrap();
    let view = projector(&cam, &pose);
    for n in [93, 246] {
        for m in &wild::capacity(n).mobs {
            let label = Label::enemy(m).unwrap();
            let head = m.pos + Vec3::Y * m.bar_height() + *pose.up() * 0.26;
            for anchor in [view(head).unwrap(), screen * 0.5] {
                let rect = plate_rect(label, anchor, screen, 1., 2.).unwrap();
                check_anchor(rect, anchor, rect.size(), 2.);
            }
        }
    }
}

#[test]
#[ignore = "Release-only nameplate projection and placement, no rendering or capacity result"]
fn compare_nameplates() {
    let (cam, pose) = rig(2., CameraMode::Explore);
    let screen = cam.logical_viewport_size().unwrap();
    let unit = crate::hud::scale(screen);
    let mut result = Vec::new();
    for n in [93, 246] {
        let arena = wild::capacity(n);
        let frame = |cached: bool, result: &mut Vec<Option<Rect>>| {
            let mobs = black_box(&arena.mobs);
            let (cam, pose) = black_box((&cam, &pose));
            let up = *pose.up();
            result.clear();
            let mut project_all = |view: &dyn Fn(Vec3) -> Option<Vec2>| {
                for m in mobs {
                    let head = m.pos + Vec3::Y * m.bar_height() + up * 0.26;
                    let label = Label::enemy(m).unwrap();
                    result.push(view(head).and_then(|p| plate_rect(label, p, screen, unit, 2.)));
                }
            };
            if cached {
                project_all(&projector(cam, pose));
            } else {
                project_all(&|p| cam.world_to_viewport(pose, p).ok());
            }
            black_box(result);
        };
        let mut expected = Vec::new();
        frame(false, &mut expected);
        frame(true, &mut result);
        assert_eq!(expected.iter().flatten().count(), n);
        assert_eq!(result, expected);
        for _ in 0..8 {
            frame(false, &mut result);
            frame(true, &mut result);
        }
        let mut ns = [0u128; 2];
        let rounds = 500;
        for i in 0..rounds {
            for cached in [i % 2 == 0, i % 2 != 0] {
                let started = Instant::now();
                frame(cached, &mut result);
                ns[usize::from(cached)] += started.elapsed().as_nanos();
            }
        }
        println!(
            "headless nameplates n={n} rounds={rounds} bevy_ns={} cached_ns={} ratio={:.2}",
            ns[0] / rounds,
            ns[1] / rounds,
            ns[0] as f64 / ns[1] as f64
        );
    }
}
