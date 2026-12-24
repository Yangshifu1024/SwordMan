//! Real-time field encounter trace. Enter each actual den and force only
//! the health threshold during a committed attack. AI, targeting, warnings,
//! field streaming, the camera and both render stages run as in normal play.
use super::{Guard, VisibleGuards};
use crate::{
    character::LocalPlayer,
    input::{self, InputQueue},
    movement::Hero,
    profile::{RenderTime, render_clock},
    progression::Progress,
    scene::{Arenas, Region, Scene},
    settings::Settings,
    town::Visit,
    view::WorldCamera,
};
use bevy::{app::RunFixedMainLoopSystems, camera::visibility::VisibleEntities, prelude::*};
use std::{any::TypeId, fmt::Write};
use web_time::Instant;

// Include the first hit, its recovery and the next long wind-up, even for
// leaders that start with a ring and then commit a second-phase special.
const STEPS: u32 = 252;

#[derive(Resource)]
struct Trace {
    start: Option<Instant>,
    regions: Vec<Region>,
    slot: usize,
    frame: usize,
    tick: u32,
    steps: u32,
    previous: [isize; 3],
    changed: bool,
    previous_phase: bool,
    offscreen: bool,
    csv: String,
}

pub(crate) fn install(app: &mut App) {
    render_clock(app, Instant::now());
    let mut csv = String::with_capacity(2_000_000);
    csv.push_str(concat!(
        "scene,frame,tick,steps,event,leader,level,phase,hp,life,chase,windup,slash,skill,",
        "total,alive,full_ai,visible,engaged,leader_parts,visible_meshes,",
        "mesh_assets,mesh_delta,materials,material_delta,pipelines,pipeline_delta,",
        "main_us,render_seq,render_us,pipeline_us,surface_us,graph_us,present_us,",
        "focused,width,height,fps,vsync,aa,shadows,offscreen,interval_us\n"
    ));
    app.init_resource::<crate::demo::Recording>()
        .insert_resource(Trace {
            start: None,
            regions: Region::ALL.to_vec(),
            slot: 0,
            frame: 0,
            tick: 0,
            steps: 0,
            previous: [0; 3],
            changed: false,
            previous_phase: false,
            offscreen: std::env::args().any(|a| a == "--offscreen"),
            csv,
        })
        .add_systems(
            First,
            begin.run_if(not(resource_exists::<crate::loading::Loading>)),
        )
        .add_systems(
            RunFixedMainLoop,
            enter
                .before(input::read_keys)
                .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
        )
        .add_systems(FixedUpdate, step.before(input::consume))
        .add_systems(Last, sample);
}

fn begin(mut t: ResMut<Trace>, mut exit: MessageWriter<AppExit>) {
    let now = Instant::now();
    if let Some(last) = t.start {
        writeln!(t.csv, "{}", (now - last).as_micros()).unwrap();
        if t.tick >= STEPS {
            t.slot += 1;
            t.frame = 0;
            t.tick = 0;
            t.previous_phase = false;
            t.changed = false;
        }
    }
    if t.slot == t.regions.len() {
        std::fs::create_dir_all("target/perf").unwrap();
        std::fs::write("target/perf/leader-frames.csv", &t.csv).unwrap();
        t.start = None;
        exit.write(AppExit::Success);
        return;
    }
    t.start = Some(now);
}

fn enter(
    t: Res<Trace>,
    mut arenas: ResMut<Arenas>,
    actor: Single<(&mut Hero, &mut Visit, &mut Progress), With<LocalPlayer>>,
    mut queue: ResMut<InputQueue>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut exit: MessageWriter<AppExit>,
) {
    if t.start.is_none() {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
        return;
    }
    keys.reset_all();
    if t.frame != 0 {
        return;
    }
    *queue = default();
    let r = t.regions[t.slot];
    let scene = Scene::Field(r);
    let m = arenas
        .get_mut(scene)
        .mobs
        .iter()
        .find(|m| m.kind.is_leader())
        .unwrap();
    let den = m.home.unwrap().pos;
    let feet = (0..16)
        .map(|i| den + Vec2::from_angle(std::f32::consts::TAU * i as f32 / 16.) * 2.65)
        .find(|&p| r.walkable(p) && r.clear_line(p, den) && crate::terrain::same_bank(r, p, den))
        .expect("leader needs a walkable melee approach");
    let (mut hero, mut visit, mut progress) = actor.into_inner();
    *visit = Visit { scene, ..default() };
    *progress = Progress {
        level: m.level,
        ..default()
    };
    hero.reset_to(Hero::field(r, feet));
    hero.combat.life = progress.stats().max_life;
}

fn step(mut t: ResMut<Trace>, mut arenas: ResMut<Arenas>) {
    if t.start.is_none() {
        return;
    }
    t.steps += 1;
    t.tick += 1;
    if !t.changed {
        let arena = arenas.get_mut(Scene::Field(t.regions[t.slot]));
        let leader = arena.mobs.iter_mut().find(|m| m.kind.is_leader()).unwrap();
        if leader.windup > 0 && leader.windup <= leader.charge() / 2 {
            leader.hp = leader.max * 49 / 100;
            t.changed = true;
        }
    }
}

type Player<'a> = (&'a Hero, &'a Visit);

fn sample(
    mut t: ResMut<Trace>,
    (render, window, settings): (Res<RenderTime>, Single<&Window>, Res<Settings>),
    view: Single<(&Camera, &GlobalTransform, &VisibleEntities), With<WorldCamera>>,
    (meshes, mats): (Res<Assets<Mesh>>, Res<Assets<StandardMaterial>>),
    (arenas, actor): (Res<Arenas>, Single<Player, With<LocalPlayer>>),
    guards: Query<(&Guard, &Children)>,
    mut counted: VisibleGuards,
) {
    let Some(start) = t.start else { return };
    let main = start.elapsed().as_micros();
    let (hero, v) = *actor;
    let r = t.regions[t.slot];
    assert_eq!(v.scene, Scene::Field(r));
    let arena = arenas.get(v.scene);
    let (i, m) = arena
        .mobs
        .iter()
        .enumerate()
        .find(|(_, m)| m.kind.is_leader())
        .unwrap();
    let (camera, tr, visible) = view.into_inner();
    let (whole, engaged) = counted.count(camera, tr, visible, arena, hero.feet(1.));
    let (_, parts) = guards.iter().find(|(g, _)| g.0 == i).unwrap();
    let mut submitted = 0;
    let mut n = 0;
    for id in visible.iter(TypeId::of::<Mesh3d>()) {
        n += 1;
        submitted += usize::from(parts.contains(id));
    }
    let snap = render.snapshot();
    let now = [
        meshes.len() as isize,
        mats.len() as isize,
        snap.pipelines as isize,
    ];
    let old = std::mem::replace(&mut t.previous, now);
    let [dm, da, dp] = if old == [0; 3] {
        [0; 3]
    } else {
        std::array::from_fn(|i| now[i] - old[i])
    };
    let phase = m.leader_phase();
    let event = match (t.frame, t.previous_phase, phase) {
        (0, _, _) => "entry",
        (_, false, true) => "shift",
        (_, true, false) => "reset",
        _ => "fight",
    };
    t.previous_phase = phase;
    let [w, h] = window.resolution.physical_size().to_array();
    let (frame, tick, steps, off) = (t.frame, t.tick, t.steps, u8::from(t.offscreen));
    write!(
        t.csv,
        "{r:?},{frame},{tick},{steps},{event},{:?},{},{},{},{},{},{},{},{},",
        m.kind,
        m.level,
        1 + u8::from(phase),
        m.hp,
        hero.combat.life,
        u8::from(m.home.unwrap().chase),
        m.windup,
        m.slash,
        m.leader_cue()
    )
    .unwrap();
    write!(
        t.csv,
        "{},{},{},{whole},{engaged},{submitted},{n},{},{dm},{},{da},{},{dp},",
        arena.mobs.len(),
        arena.remaining(),
        arena.wild.as_ref().unwrap().full_ai,
        now[0],
        now[1],
        now[2]
    )
    .unwrap();
    write!(
        t.csv,
        "{main},{},{},{},{},{},{},{},{w},{h},{},{:?},{:?},{:?},{off},",
        snap.sequence,
        snap.render,
        snap.pipeline,
        snap.surface,
        snap.graph,
        snap.present,
        u8::from(window.focused),
        settings.fps_limit,
        window.present_mode,
        settings.quality.aa,
        settings.quality.shadows
    )
    .unwrap();
    t.steps = 0;
    t.frame += 1;
}
