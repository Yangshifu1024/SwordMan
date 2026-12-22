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
    camera::visibility::VisibleEntities,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::PipelineCache,
        renderer::{RenderGraph, RenderGraphSystems},
        view::prepare_windows,
    },
    time::TimeUpdateStrategy,
};
use std::{
    any::TypeId,
    fmt::Write,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const SCENES: [&str; 5] = ["spawn", "street", "market", "map", "battle"];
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
    start: Instant,
    csv: String,
    launch: Instant,
    total: usize,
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
    let total = if std::env::args().any(|a| a == "--startup") {
        180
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
            start: Instant::now(),
            csv: "scene,frame,warm,main_us,render_us,surface_us,meshes,triangles,elapsed_us,render_seq,pipeline_us,pipelines,graph_us,present_us,focused,interval_us\n"
                .into(),
        })
        .add_systems(First, begin)
        .add_systems(
            RunFixedMainLoop,
            drive
                .before(read_keys)
                .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
        )
        .add_systems(Last, sample);
    if !std::env::args().any(|a| a == "--live-clock") {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 60.,
        )));
    }
}

fn begin(mut run: ResMut<Run>, mut exit: MessageWriter<AppExit>) {
    let now = Instant::now();
    if run.frame > 0 {
        let elapsed = (now - run.start).as_micros();
        writeln!(run.csv, "{elapsed}").unwrap();
    }
    run.start = now;
    if run.frame == run.total {
        std::fs::create_dir_all("target/perf").unwrap();
        std::fs::write("target/perf/frames.csv", &run.csv).unwrap();
        exit.write(AppExit::Success);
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

fn sample(
    mut run: ResMut<Run>,
    render: Res<RenderTime>,
    visible: Single<&VisibleEntities, With<WorldCamera>>,
    handles: Query<&Mesh3d>,
    meshes: Res<Assets<Mesh>>,
    window: Single<&Window>,
) {
    let Some(scene) = SCENES.get(run.frame / FRAMES) else {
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
    let main = run.start.elapsed().as_micros();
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
    let elapsed = (run.start - run.launch).as_micros();
    let mut count = 0;
    let mut triangles = 0;
    for &e in visible.iter(TypeId::of::<Mesh3d>()) {
        count += 1;
        if let Ok(handle) = handles.get(e)
            && let Some(mesh) = meshes.get(handle)
        {
            triangles += mesh
                .indices()
                .map_or_else(|| mesh.count_vertices(), |i| i.len())
                / 3;
        }
    }
    let warm = u8::from(i < WARM);
    write!(
        run.csv,
        "{scene},{i},{warm},{main},{last},{surface},{count},{triangles},{elapsed},{sequence},{pipeline},{pipelines},{graph},{present},{focused},"
    )
    .unwrap();
    run.frame += 1;
}
