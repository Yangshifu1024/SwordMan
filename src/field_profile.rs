//! Real-time, opt-in field benchmark. Stage setup lives outside the ordinary
//! game loop. The production renderer, AI, collisions and hit resolver stay on.
use crate::{
    character::LocalPlayer,
    enemy::Arena,
    input::{InputQueue, read_keys},
    movement::Hero,
    profile::{RenderTime, render_clock},
    progression::Progress,
    scene::{Arenas, Region::Chama, Scene},
    settings::Settings,
    town::Visit,
    view::WorldCamera,
};
use bevy::{app::RunFixedMainLoopSystems, camera::visibility::VisibleEntities, prelude::*};
use std::{any::TypeId, fmt::Write};
use web_time::Instant;

const STAGES: [&str; 4] = ["spread", "skirmish", "crowd", "plunge"];
const CYCLE: usize = 60;
const STATION: Vec2 = Vec2::new(5., 199.);

#[derive(Resource)]
struct Run {
    start: Option<Instant>,
    frame: usize,
    warm: usize,
    frames: usize,
    csv: String,
    waves: Vec<Arena>,
    requested: bool,
}

// Prebuild artificial encounters before timing. Keep every original type,
// HP, faction, attack delay and experience reward. Only positions change.
fn crowd(count: usize) -> Arena {
    let mut arena = Arena::wild(Chama);
    let center = Chama.origin().xz() + STATION;
    let mut nearest = arena.mobs.iter_mut().collect::<Vec<_>>();
    nearest.sort_by(|a, b| {
        let distance = |p: Vec3| p.xz().distance_squared(center);
        distance(a.pos).total_cmp(&distance(b.pos))
    });
    let spacing = if count == 93 { 0.336 } else { 0.68 };
    for (i, m) in nearest.into_iter().take(count).enumerate() {
        let d = Vec2::from_angle(i as f32 * 2.399963) * spacing * ((i + 4) as f32).sqrt();
        m.home.as_mut().unwrap().profile_at_station(STATION + d);
        m.pos = vec3(center.x + d.x, 0.003, center.y + d.y);
        m.previous = m.pos;
        m.face = -d.normalize();
    }
    arena
}

pub fn install(app: &mut App) {
    // Keep the short smoke test in whole plunge cycles and out of the
    // full benchmark CSV. Both paths use the same production systems.
    let (warm, frames) = if std::env::args().any(|s| s == "--field-quick") {
        (CYCLE, 2 * CYCLE)
    } else {
        (2 * CYCLE, 8 * CYCLE)
    };
    render_clock(app, Instant::now());
    app.init_resource::<crate::demo::Recording>()
        .insert_resource(Run {
            frame: 0,
            warm,
            frames,
            start: None,
            waves: (0..frames / CYCLE).map(|_| crowd(93)).collect(),
            requested: false,
            csv: "stage,frame,warm,focused,width,height,fps,vsync,aa,shadows,total,alive,full_ai,onscreen,windup,fallen,wave,meshes,triangles,main_us,render_seq,render_us,pipeline_us,surface_us,graph_us,present_us,interval_us\n".into(),
        })
        .add_systems(First, begin.run_if(not(resource_exists::<crate::loading::Loading>)))
        .add_systems(
            RunFixedMainLoop,
            drive.before(read_keys).in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
        )
        .add_systems(Last, sample);
}

fn begin(mut run: ResMut<Run>, mut exit: MessageWriter<AppExit>) {
    let now = Instant::now();
    if let Some(start) = run.start {
        writeln!(run.csv, "{}", (now - start).as_micros()).unwrap();
    }
    if run.frame == run.frames * STAGES.len() {
        std::fs::create_dir_all("target/perf").unwrap();
        let file = if run.warm == CYCLE {
            "target/perf/field-quick.csv"
        } else {
            "target/perf/field-frames.csv"
        };
        std::fs::write(file, &run.csv).unwrap();
        exit.write(AppExit::Success);
    }
    run.start = Some(now);
}

fn drive(
    mut run: ResMut<Run>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut queue: ResMut<InputQueue>,
    mut arenas: ResMut<Arenas>,
    player: Single<(&mut Hero, &mut Visit, &mut Progress), With<LocalPlayer>>,
    mut exit: MessageWriter<AppExit>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
        return;
    }
    if run.start.is_none() || run.frame >= run.frames * STAGES.len() {
        return;
    }
    keys.reset_all();
    let stage = run.frame / run.frames;
    let frame = run.frame % run.frames;
    let (mut hero, mut visit, mut progress) = player.into_inner();
    if frame == 0 {
        // A rendered frame can finish without a 60 Hz tick. Do not carry a
        // pending attack from the last skirmish into a fresh crowd sample.
        *queue = InputQueue::default();
        eprintln!("field profile {}", STAGES[stage]);
        visit.scene = Scene::Field(Chama);
        *progress = Progress {
            level: [1, 6, 200, 200][stage],
            ..default()
        };
        if stage >= 2 {
            progress.enhancement = 100;
            progress.qigong[14] = 20;
        }
        if stage < 3 {
            *arenas.get_mut(visit.scene) = if stage == 2 {
                crowd(36)
            } else {
                Arena::wild(Chama)
            };
            let local = if stage == 0 { vec2(-20., 43.) } else { STATION };
            hero.reset_to(Hero::field(Chama, local));
            hero.combat.life = progress.stats().max_life;
        }
    }
    if stage == 1 && frame >= run.warm {
        keys.press(KeyCode::KeyJ);
        if frame > run.warm {
            keys.clear();
        }
    }
    if stage == 3 {
        if frame.is_multiple_of(CYCLE) {
            *arenas.get_mut(visit.scene) = run.waves.pop().unwrap();
            hero.reset_to(Hero::field(Chama, STATION));
            hero.combat.life = progress.stats().max_life;
            run.requested = false;
        } else if frame % CYCLE == 22 {
            keys.press(KeyCode::Space);
        } else if frame % CYCLE > 22 && !hero.grounded && !run.requested {
            keys.press(KeyCode::KeyK);
            run.requested = true;
        }
    }
}

fn sample(
    mut run: ResMut<Run>,
    (render, window, settings): (Res<RenderTime>, Single<&Window>, Res<Settings>),
    view: Single<(&Camera, &GlobalTransform, &VisibleEntities), With<WorldCamera>>,
    handles: Query<&Mesh3d>,
    meshes: Res<Assets<Mesh>>,
    arenas: Res<Arenas>,
    player: Single<(&Hero, &Visit), With<LocalPlayer>>,
) {
    let Some(start) = run.start else { return };
    let Some(stage) = STAGES.get(run.frame / run.frames) else {
        return;
    };
    let main = start.elapsed().as_micros();
    let frame = run.frame % run.frames;
    let (camera, tr, visible) = view.into_inner();
    let (hero, visit) = player.into_inner();
    let arena = arenas.get(visit.scene);
    let population = arena.wild.as_ref().unwrap();
    assert_eq!(population.region, Chama);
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
    let inside = Rect::from_corners(Vec2::ZERO, window.size());
    let onscreen = arena
        .mobs
        .iter()
        .filter(|m| {
            m.hp > 0
                && camera
                    .world_to_viewport(tr, m.pos + Vec3::Y * 0.88)
                    .is_ok_and(|p| inside.contains(p))
        })
        .count();
    let times = render.snapshot();
    let size = window.resolution.physical_size();
    let warming = frame < run.warm;
    write!(run.csv, "{stage},{frame},{},{},{},{},{},{:?},{:?},{:?},{},{},{},{onscreen},{},{},{},{count},{triangles},{main},{},{},{},{},{},{},",
        u8::from(warming),u8::from(window.focused),size.x,size.y,settings.fps_limit,window.present_mode,
        settings.quality.aa,settings.quality.shadows,arena.mobs.len(),arena.remaining(),
        population.full_ai,arena.mobs.iter().filter(|m|m.windup > 0).count(),
        arena.mobs.iter().filter(|m|m.fallen > 0).count(),u8::from(hero.combat.wave.is_some_and(|(_,age)|age==0)),
        times.sequence,times.render,times.pipeline,times.surface,times.graph,times.present).unwrap();
    run.frame += 1;
}
