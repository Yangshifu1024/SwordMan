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

// The old occupancy test scans every rectangle in insertion order.
fn linear(all: &mut Vec<Rect>, c: Candidate, screen: Vec2, unit: f32) -> Option<Rect> {
    let r = Layout::slot(c, screen, unit, |r| free(r, all))?;
    all.push(r.inflate(2. * unit));
    Some(r)
}

#[test]
fn banded_placement_matches_linear_even_across_resizes_and_band_edges() {
    let mut layout = Layout::default();
    for screen in [
        vec2(1152., 648.),
        vec2(768., 432.),
        vec2(1367.5, 743.25),
        vec2(1920., 1080.),
        vec2(540., 1152.),
    ] {
        let scale = crate::hud::scale(screen);
        let unit = scale.max(0.82);
        for journal in [true, false] {
            let mut all: Vec<_> = hud_regions(screen, scale, journal).collect();
            let hero = Rect::from_center_size(screen * 0.5, vec2(34., 65.) * unit);
            all.push(hero);
            layout.reserve_hud(screen, scale, journal);
            layout.reserve(hero);
            let rect_bits = |r: Rect| (bits(r.min), bits(r.max));
            for i in 0..1024 {
                // Include edge-touching, partially offscreen and crowded cases.
                let x = screen.x * ((i * 97 % 127) as f32 / 126.);
                let y = screen.y * ((i % (BANDS + 1)) as f32 / BANDS as f32);
                let c = Candidate {
                    anchor: vec2(x, y) + vec2(0.5, [0., -0.01, 0.01, 0.5][i % 4]),
                    label: Label {
                        name: ["灰脊狼", "环刀匪", "沉砚妖王", "量水师"][i % 4],
                        level: [1, 13, 50, 100][i % 4],
                        rank: Rank::Enemy,
                    },
                };
                assert_eq!(
                    layout.place(c, screen, unit).map(rect_bits),
                    linear(&mut all, c, screen, unit).map(rect_bits),
                    "screen={screen:?} journal={journal} candidate={i}"
                );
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
    let hero = Rect::from_center_size(screen * 0.5, vec2(34., 65.) * unit);
    let mut occupied = Vec::new();
    let mut layout = Layout::default();
    let mut result = Vec::new();
    let mut candidates = Vec::new();
    for n in [93, 246] {
        let arena = wild::capacity(n);
        let mut frame = |bands: bool, result: &mut Vec<Option<Rect>>| {
            let mobs = black_box(&arena.mobs);
            let (cam, pose) = black_box((&cam, &pose));
            let up = *pose.up();
            candidates.clear();
            let mut project_all = |view: &dyn Fn(Vec3) -> Option<Vec2>| {
                for m in mobs {
                    if let Some(center) = view(m.pos + Vec3::Y)
                        && center.cmpge(Vec2::ZERO).all()
                        && center.cmplt(screen).all()
                        && let Some(anchor) = view(m.pos + Vec3::Y * m.bar_height() + up * 0.26)
                    {
                        candidates.push(Candidate {
                            anchor,
                            label: Label::enemy(m).unwrap(),
                        });
                    }
                }
            };
            result.clear();
            if bands {
                project_all(&projector(cam, pose));
                layout.reserve_hud(screen, unit, false);
                layout.reserve(hero);
                result.extend(candidates.iter().map(|&c| layout.place(c, screen, unit)));
            } else {
                project_all(&|p| cam.world_to_viewport(pose, p).ok());
                occupied.clear();
                occupied.extend(hud_regions(screen, unit, false));
                occupied.push(hero);
                result.extend(
                    candidates
                        .iter()
                        .map(|&c| linear(&mut occupied, c, screen, unit)),
                );
            }
            black_box(result);
        };
        let mut expected = Vec::new();
        frame(false, &mut expected);
        frame(true, &mut result);
        assert_eq!(expected.len(), n);
        assert_eq!(result, expected);
        for _ in 0..8 {
            frame(false, &mut result);
            frame(true, &mut result);
        }
        let mut ns = [0u128; 2];
        let rounds = 500;
        for i in 0..rounds {
            for bands in [i % 2 == 0, i % 2 != 0] {
                let started = Instant::now();
                frame(bands, &mut result);
                ns[usize::from(bands)] += started.elapsed().as_nanos();
            }
        }
        println!(
            "headless nameplates n={n} rounds={rounds} linear_ns={} bands_ns={} ratio={:.2}",
            ns[0] / rounds,
            ns[1] / rounds,
            ns[0] as f64 / ns[1] as f64
        );
    }
}
