//! Opt-in benchmark. Simulation is repeatable, all durations use the wall clock.
use crate::{
    character::LocalPlayer,
    demo,
    enemy::Arena,
    input::read_keys,
    movement::Hero,
    scene::Arenas,
    town::{SPAWN, Visit},
    view::WorldCamera,
};
use bevy::{
    app::RunFixedMainLoopSystems,
    camera::{RenderTarget, visibility::VisibleEntities},
    ecs::system::SystemParam,
    light::NotShadowCaster,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::PipelineCache,
        renderer::{RenderGraph, RenderGraphSystems},
        view::prepare_windows,
    },
    time::TimeUpdateStrategy,
    ui::RelativeCursorPosition,
};
use std::{
    any::TypeId,
    fmt::Write,
    sync::{Arc, Mutex},
    time::Duration,
};
use web_time::Instant;

const SCENES: [&str; 5] = ["spawn", "street", "market", "map", "battle"];
const UI_SCENES: [&str; 5] = ["sheet", "drag", "toggle", "eaves", "panels"];
const FRAMES: usize = 360;
const WARM: usize = 60;

#[derive(Resource, Clone, Default)]
pub(crate) struct RenderTime(Arc<Mutex<Phases>>);

#[derive(Default, Clone, Copy)]
pub(crate) struct Phases {
    pub(crate) render: u128,
    pub(crate) surface: u128,
    pub(crate) pipeline: u128,
    pub(crate) graph: u128,
    pub(crate) present: u128,
    pub(crate) pipelines: usize,
    pub(crate) sequence: usize,
}

#[derive(Resource)]
struct RenderTimer {
    stamp: Instant,
    begin: Instant,
    phases: Phases,
}

impl RenderTimer {
    fn mark(&mut self) -> u128 {
        let now = Instant::now();
        let us = (now - self.stamp).as_micros();
        self.stamp = now;
        us
    }
}

#[derive(Resource)]
struct Run {
    frame: usize,
    start: Option<Instant>,
    csv: String,
    launch: Instant,
    total: usize,
    ui: bool,
}

impl RenderTime {
    pub(crate) fn snapshot(&self) -> Phases {
        *self.0.lock().unwrap()
    }
}

pub(crate) fn render_clock(app: &mut App, launch: Instant) {
    let render = RenderTime::default();
    app.sub_app_mut(RenderApp)
        .insert_resource(render.clone())
        .insert_resource(RenderTimer {
            begin: launch,
            stamp: launch,
            phases: default(),
        })
        .add_systems(
            Render,
            (
                (|mut t: ResMut<RenderTimer>| t.begin = Instant::now())
                    .before(RenderSystems::ExtractCommands),
                (|mut t: ResMut<RenderTimer>| t.stamp = Instant::now())
                    .in_set(RenderSystems::PrepareViews)
                    .before(prepare_windows),
                (|mut t: ResMut<RenderTimer>| t.phases.surface = t.mark())
                    .in_set(RenderSystems::PrepareViews)
                    .after(prepare_windows),
                (|mut t: ResMut<RenderTimer>| t.stamp = Instant::now())
                    .after(RenderSystems::Prepare)
                    .before(RenderSystems::Render),
                (|mut t: ResMut<RenderTimer>| t.phases.present = t.mark())
                    .after(RenderSystems::Render)
                    .before(RenderSystems::Cleanup),
                (|mut t: ResMut<RenderTimer>, last: Res<RenderTime>| {
                    t.phases.render = t.begin.elapsed().as_micros();
                    t.phases.sequence += 1;
                    if t.phases.sequence <= 5 || t.phases.pipeline > 10_000 {
                        let p = t.phases;
                        eprintln!(
                            "render {} pipelines {} pipeline_us {} graph_us {} surface_us {} render_us {}",
                            p.sequence, p.pipelines, p.pipeline, p.graph, p.surface, p.render
                        );
                    }
                    *last.0.lock().unwrap() = t.phases;
                })
                .after(RenderSystems::PostCleanup),
            ),
        )
        .add_systems(
            RenderGraph,
            (
                (|mut t: ResMut<RenderTimer>, cache: Res<PipelineCache>| {
                    t.phases.pipeline = t.mark();
                    t.phases.pipelines = cache.pipelines().count();
                })
                .before(RenderGraphSystems::Begin),
                (|mut t: ResMut<RenderTimer>| t.phases.graph = t.mark())
                    .after(RenderGraphSystems::Finish),
            ),
        );
    app.insert_resource(render);
}

pub fn install(app: &mut App, launch: Instant) {
    render_clock(app, launch);
    let startup = std::env::args().any(|a| a == "--startup");
    let ui = !startup && std::env::args().any(|a| a == "--ui-profile");
    let total = if startup {
        180
    } else if ui {
        FRAMES * UI_SCENES.len()
    } else {
        FRAMES * SCENES.len()
    };
    if let Some(limit) =
        std::env::args().find_map(|a| a.strip_prefix("--fps=").and_then(|s| s.parse::<u16>().ok()))
    {
        assert!(matches!(limit, 60 | 90 | 120));
        app.world_mut()
            .resource_mut::<crate::settings::Settings>()
            .fps_limit = limit;
    }
    app.init_resource::<demo::Recording>()
        .insert_resource(Run {
            frame: 0,
            launch,
            total,
            ui,
            start: None,
            csv: "scene,frame,warm,main_us,render_us,surface_us,meshes,triangles,elapsed_us,render_seq,pipeline_us,pipelines,graph_us,present_us,focused,interval_us\n"
                .into(),
        })
        .add_systems(First, begin)
        .add_systems(Last, sample);
    if ui {
        app.add_systems(
            PreUpdate,
            drive_ui
                .after(bevy::input::InputSystems)
                .before(bevy::ui::UiSystems::Focus),
        )
        .add_systems(Last, audit_ui.before(sample));
    } else {
        app.add_systems(
            RunFixedMainLoop,
            drive
                .before(read_keys)
                .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
        );
    }
    if !std::env::args().any(|a| a == "--live-clock") {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 60.,
        )));
    }
}

fn begin(
    mut run: ResMut<Run>,
    loading: Option<Res<crate::loading::Loading>>,
    mut exit: MessageWriter<AppExit>,
) {
    // Preserve startup timing for --profile. The UI route needs the actual
    // character camera and panel input, both owned by Loading until playable.
    if run.ui && loading.is_some() {
        return;
    }
    let now = Instant::now();
    if let Some(start) = run.start {
        let elapsed = (now - start).as_micros();
        writeln!(run.csv, "{elapsed}").unwrap();
    }
    run.start = Some(now);
    if run.frame == run.total {
        std::fs::create_dir_all("target/perf").unwrap();
        let file = if run.ui { "ui-frames" } else { "frames" };
        std::fs::write(format!("target/perf/{file}.csv"), &run.csv).unwrap();
        exit.write(AppExit::Success);
    }
}

// Each key edge is consumed by the ordinary panel system. A second press
// closes the page before opening a different one.
fn ui_key(scene: usize, i: usize) -> Option<KeyCode> {
    use KeyCode::*;
    match scene {
        0 if i == 0 => Some(KeyC),
        2 if i > 0 && i.is_multiple_of(10) => Some(KeyC),
        4 if i.is_multiple_of(6) => Some([KeyP, KeyG, KeyB][i / 12 % 3]),
        _ => None,
    }
}

#[test]
fn ui_route_holds_the_character_for_drag_then_releases_before_walking() {
    let mut open = None;
    let mut switches = [0; 3];
    for scene in 0..UI_SCENES.len() {
        for i in 0..FRAMES {
            if let Some(key) = ui_key(scene, i) {
                if let Some(previous) = open.take() {
                    assert_eq!(previous, key);
                } else {
                    open = Some(key);
                    if scene == 4 {
                        let index = [KeyCode::KeyP, KeyCode::KeyG, KeyCode::KeyB]
                            .iter()
                            .position(|k| *k == key)
                            .unwrap();
                        switches[index] += 1;
                    }
                }
            }
            if scene == 1 {
                assert_eq!(open, Some(KeyCode::KeyC));
            } else if scene == 3 {
                assert_eq!(open, None);
            }
        }
    }
    assert_eq!(open, None);
    assert_eq!(switches, [10; 3]);
}

type PreviewCamera = (With<Camera3d>, Without<WorldCamera>);

fn drive_ui(
    run: Res<Run>,
    (mut keys, mut mouse, mut window): (
        ResMut<ButtonInput<KeyCode>>,
        ResMut<ButtonInput<MouseButton>>,
        Single<&mut Window>,
    ),
    mut hero: Single<&mut Hero, With<LocalPlayer>>,
    target: Single<&RenderTarget, PreviewCamera>,
    areas: Query<(&ComputedNode, &UiGlobalTransform, &ImageNode), With<RelativeCursorPosition>>,
    mut right: Local<bool>,
    mut exit: MessageWriter<AppExit>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
        return;
    }
    if run.start.is_none() || run.frame >= run.total {
        return;
    }
    let scene = run.frame / FRAMES;
    let i = run.frame % FRAMES;
    keys.reset_all();
    if i == 0 {
        eprintln!("profile {}", UI_SCENES[scene]);
        let start = if scene == 3 { vec2(1.8, 37.) } else { SPAWN };
        hero.reset_to(Hero::in_town(start));
    }
    if let Some(key) = ui_key(scene, i) {
        keys.press(key);
    }
    if scene == 1 {
        // Find the live render target, independent of window scale or layout.
        let handle = target.as_image().expect("character render target");
        let (node, transform, _) = areas
            .iter()
            .find(|(_, _, image)| &image.image == handle)
            .expect("character sheet must remain open for the drag");
        let x = 0.5 - (i % 120).abs_diff(60) as f32 / 60.;
        let cursor = transform.translation + Vec2::X * (x * 0.9 * node.size().x);
        window.set_physical_cursor_position(Some(cursor.as_dvec2()));
        mouse.press(MouseButton::Left);
    } else {
        mouse.release(MouseButton::Left);
    }
    if scene == 3 {
        // Walk the service lane along the north face of the Rain Inn. Use
        // actual position so the same route works with --live-clock.
        let x = Visit::local(&hero).x;
        if x < -13.5 {
            *right = true;
        } else if x > 1.5 {
            *right = false;
        }
        keys.press(if *right { KeyCode::KeyD } else { KeyCode::KeyA });
    }
}

#[derive(Default)]
struct UiAudit {
    eye: Vec3,
    active: usize,
    rotated: usize,
    open: usize,
    bag: usize,
    faded: usize,
    restored: bool,
}

// Report actual state changes instead of treating injected input as evidence.
fn audit_ui(
    run: Res<Run>,
    panels: Res<crate::panels::Panels>,
    preview: Single<(&Camera, &Transform), PreviewCamera>,
    roofs: Query<(&Name, Has<NotShadowCaster>), With<crate::town::occlusion::Cover>>,
    mut audit: Local<UiAudit>,
) {
    if run.start.is_none() || run.frame >= run.total {
        return;
    }
    let scene = UI_SCENES[run.frame / FRAMES];
    let i = run.frame % FRAMES;
    let (cam, pose) = *preview;
    if i == WARM {
        *audit = UiAudit {
            eye: pose.translation,
            ..default()
        };
    }
    if i < WARM {
        return;
    }
    audit.open += usize::from(panels.blocks());
    audit.bag += usize::from(panels.bag_open());
    if cam.is_active {
        audit.active += 1;
        audit.rotated += usize::from(audit.eye != pose.translation);
        audit.eye = pose.translation;
    }
    if scene == "eaves" {
        let faded = roofs
            .iter()
            .any(|(name, hidden)| hidden && name.ends_with("tingyu-inn.glb"));
        if faded {
            audit.faded += 1;
        } else if audit.faded > 0 {
            audit.restored = true;
        }
    }
    if i == FRAMES - 1 {
        eprintln!(
            "profile {scene}: blocked={} bag={} preview={} rotated={} faded={} restored={}",
            audit.open, audit.bag, audit.active, audit.rotated, audit.faded, audit.restored
        );
    }
}

fn drive(
    run: Res<Run>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    player: Single<(&mut Hero, &mut Visit), With<LocalPlayer>>,
    mut arenas: ResMut<Arenas>,
    mut exit: MessageWriter<AppExit>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
        return;
    }
    *keys = default();
    let i = run.frame % FRAMES;
    let scene = run.frame / FRAMES;
    if i == 0 {
        let (mut hero, mut visit) = player.into_inner();
        *visit = Visit::start();
        hero.reset_to(Hero::in_town(SPAWN));
        match scene {
            2 => hero.reset_to(Hero::in_town(vec2(40., 0.))),
            3 => visit.map = true,
            4 => {
                *visit = default();
                hero.reset_to(Hero::default());
                *arenas.get_mut(visit.scene) = Arena::battle();
            }
            _ => {}
        }
        if let Some(name) = SCENES.get(scene) {
            eprintln!("profile {name}");
        }
    }
    match scene {
        1 => keys.press(KeyCode::KeyW),
        2 => keys.press(KeyCode::KeyD),
        4 if i >= WARM => {
            *keys = demo::battle_keys((i - WARM) / 2);
            if (i - WARM) % 2 == 1 {
                keys.clear();
            }
        }
        _ => {}
    }
}

/// Count each visible draw, including shared depth masks. Render-only
/// field meshes no longer expose vertex attributes after extraction.
#[derive(SystemParam)]
pub(crate) struct MeshStats<'w, 's> {
    handles: Query<
        'w,
        's,
        (
            &'static Mesh3d,
            Option<&'static crate::terrain::FieldTriangles>,
        ),
    >,
    meshes: Res<'w, Assets<Mesh>>,
}

impl MeshStats<'_, '_> {
    pub(crate) fn count(&self, visible: &VisibleEntities) -> (usize, usize) {
        let draws = visible.get(TypeId::of::<Mesh3d>());
        let mut triangles = 0;
        for &id in draws {
            let Ok((handle, field)) = self.handles.get(id) else {
                continue;
            };
            if let Some(field) = field {
                triangles += field.0;
            } else if let Some(mesh) = self.meshes.get(handle) {
                triangles += mesh
                    .indices()
                    .map_or_else(|| mesh.count_vertices(), |i| i.len())
                    / 3;
            }
        }
        (draws.len(), triangles)
    }
}

fn sample(
    mut run: ResMut<Run>,
    render: Res<RenderTime>,
    visible: Single<&VisibleEntities, With<WorldCamera>>,
    stats: MeshStats,
    window: Single<&Window>,
) {
    let Some(start) = run.start else {
        return;
    };
    let scenes = if run.ui { &UI_SCENES } else { &SCENES };
    let Some(scene) = scenes.get(run.frame / FRAMES) else {
        return;
    };
    let i = run.frame % FRAMES;
    if run.frame == WARM {
        eprintln!(
            "profile {:?} {:?}",
            window.resolution.physical_size(),
            window.present_mode
        );
    }
    let main = start.elapsed().as_micros();
    let Phases {
        render: last,
        surface,
        pipeline,
        pipelines,
        graph,
        present,
        sequence,
    } = render.snapshot();
    let focused = u8::from(window.focused);
    let elapsed = (start - run.launch).as_micros();
    let (count, triangles) = stats.count(&visible);
    let warm = u8::from(i < WARM);
    write!(
        run.csv,
        "{scene},{i},{warm},{main},{last},{surface},{count},{triangles},{elapsed},{sequence},{pipeline},{pipelines},{graph},{present},{focused},"
    )
    .unwrap();
    run.frame += 1;
}
