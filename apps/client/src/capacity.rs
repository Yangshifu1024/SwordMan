//! Timed live encounter. Keep the ordinary camera, renderer, HUD and fighting
//! rules. Never replace a dead actor. The script only owns player commands.
use crate::{
    character::{Character, LocalPlayer},
    demon::VisibleGuards,
    input::{self, Actions, InputCursor, InputQueue, PlayerCommand, SlotInput},
    movement::Hero,
    profile::{RenderTime, render_clock},
    progression::Progress,
    scene::{Arenas, Region::Chama, Scene},
    settings::Settings,
    town::Visit,
    view::WorldCamera,
    wild,
};
use bevy::{app::RunFixedMainLoopSystems, camera::visibility::VisibleEntities, prelude::*};
use std::{any::TypeId, fmt::Write};
use web_time::Instant;
const WARM: u64 = 120;
const END: u64 = WARM + 360;
const FIELD: Scene = Scene::Field(Chama);

pub(crate) fn requested() -> Option<usize> {
    std::env::args().find_map(|s| {
        s.strip_prefix("--capacity=")
            .map(|v| v.parse().expect("expected a nonnegative crowd size"))
    })
}

#[derive(Default)]
struct Counters {
    steps: u64,
    hits: u64,
    hurt: u64,
    out: u64,
    incoming: u64,
    deaths: u64,
    stop: u64,
    sim_us: u128,
}
#[derive(Resource)]
struct Trial {
    count: usize,
    start: Option<Instant>,
    step_start: Option<Instant>,
    frame: usize,
    tick: u64,
    sample: Counters,
    hp: Vec<i32>,
    life: i32,
    csv: String,
    ready: bool,
    proof: bool,
}

pub(crate) fn install(app: &mut App, count: usize) {
    render_clock(app, Instant::now());
    // An unfocused native window has an independent 60 Hz idle timer.
    // An explicit diagnostic may bypass it without ever claiming focus.
    if std::env::args().any(|a| a == "--capacity-unpaced") {
        app.insert_resource(bevy::winit::WinitSettings::continuous());
    }
    if std::env::args().any(|a| a == "--capacity-no-vsync") {
        app.world_mut().resource_mut::<Settings>().vsync = false;
    }
    let proof = std::env::args().any(|a| a == "--capacity-proof");
    if proof || std::env::args().any(|a| a == "--capacity-texture") {
        // Covered windows can skip surface acquisition. Force a full-size
        // colour attachment for a separate GPU diagnostic, never presentation.
        crate::capture::install(app);
    }
    if std::env::args().any(|a| a == "--capacity-sync") {
        use bevy::render::{
            Render, RenderApp, RenderSystems, render_resource::PollType, renderer::RenderDevice,
        };
        assert!(std::env::args().any(|a| a == "--capacity-texture"));
        // An offscreen attachment lacks the swapchain's normal backpressure.
        // Isolate queue buildup by completing each submission before the next.
        app.sub_app_mut(RenderApp).add_systems(
            Render,
            (|device: Res<RenderDevice>| {
                device
                    .poll(PollType::wait_indefinitely())
                    .expect("GPU completion");
            })
            .in_set(RenderSystems::Cleanup),
        );
    }
    if proof {
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1. / 60.),
        ))
        .add_systems(PostUpdate, take_proof);
    }
    let columns = concat!(
        "frame,warm,focused,width,height,fps,vsync,aa,shadows,requested,alive,engaged,visible,",
        "attacking,hero_hits,enemy_hits,out_damage,in_damage,deaths,steps,meshes,triangles,",
        "main_us,render_seq,render_us,pipeline_us,surface_us,graph_us,present_us,",
        "full_ai,hit_stop,sim_us,tick,life,interval_us\n"
    );
    app.init_resource::<crate::demo::Recording>()
        .insert_resource(Trial {
            count,
            start: None,
            step_start: None,
            frame: 0,
            tick: 0,
            sample: default(),
            hp: Vec::new(),
            life: 0,
            csv: columns.into(),
            ready: false,
            proof,
        })
        .add_systems(
            First,
            start.run_if(not(resource_exists::<crate::loading::Loading>)),
        )
        .add_systems(
            RunFixedMainLoop,
            setup
                .after(input::read_keys)
                .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
        )
        .add_systems(
            FixedUpdate,
            (
                drive.before(input::consume),
                audit.after(crate::loot::settle),
            ),
        )
        .add_systems(Last, record);
}

fn take_proof(mut cmd: Commands, trial: Res<Trial>) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    if matches!(trial.tick, 60 | 105 | 195 | 315) {
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!(
                "target/perf/pack-{}-{}.png",
                trial.count, trial.tick
            )));
    }
}

fn start(mut r: ResMut<Trial>, mut exit: MessageWriter<AppExit>) {
    let now = Instant::now();
    if let Some(last) = r.start {
        writeln!(r.csv, "{}", (now - last).as_micros()).unwrap();
    }
    if r.tick >= END {
        std::fs::create_dir_all("target/perf").unwrap();
        if !r.proof {
            std::fs::write("target/perf/capacity.csv", &r.csv).unwrap();
        }
        eprintln!(
            "capacity {} actors {} frames {} ticks",
            r.count, r.frame, r.tick
        );
        exit.write(AppExit::Success);
        r.start = None;
        return;
    }
    r.start = Some(now);
}

fn setup(
    mut r: ResMut<Trial>,
    mut queue: ResMut<InputQueue>,
    mut arenas: ResMut<Arenas>,
    actor: Single<(&mut Hero, &mut Visit, &mut Progress), With<LocalPlayer>>,
) {
    if r.start.is_none() {
        return;
    }
    // Discard the blank keyboard command delivered by the local adapter.
    *queue = default();
    if r.ready {
        return;
    }
    let (mut hero, mut visit, mut progress) = actor.into_inner();
    visit.scene = FIELD;
    *progress = Progress {
        level: 100,
        enhancement: 50,
        ..default()
    };
    hero.reset_to(Hero::field(Chama, wild::STATION));
    hero.combat.life = progress.stats().max_life;
    r.life = hero.combat.life;
    let arena = wild::capacity(r.count);
    r.hp = arena.mobs.iter().map(|m| m.hp).collect();
    *arenas.get_mut(FIELD) = arena;
    r.ready = true;
}

fn replay(t: u64) -> Actions {
    let mut a = Actions::default();
    // The first two seconds warm up both ordinary strikes and plunge.
    // Leave a counterattack window after the first landing. Repeated
    // launches without a gap would suppress incoming damage throughout.
    if (120..230).contains(&t) {
        return a;
    }
    match t % 120 {
        20..=76 => a.slots[0].held = true,
        83 => a.jump = true,
        91..=100 => {
            a.slots[1] = SlotInput {
                pressed: t % 120 == 91,
                held: true,
            }
        }
        _ => {}
    }
    a
}
fn drive(
    mut r: ResMut<Trial>,
    mut queue: ResMut<InputQueue>,
    actor: Single<(&Character, &InputCursor, &Hero), With<LocalPlayer>>,
) {
    if !r.ready || r.start.is_none() {
        return;
    }
    let (c, cursor, hero) = *actor;
    r.step_start = Some(Instant::now());
    r.sample.stop += u64::from(hero.combat.stop > 0);
    queue.submit(PlayerCommand {
        actor: c.id,
        sequence: cursor.0 + 1,
        actions: replay(r.tick),
    });
}

fn audit(mut r: ResMut<Trial>, arenas: Res<Arenas>, hero: Single<&Hero, With<LocalPlayer>>) {
    let Some(before) = r.step_start.take() else {
        return;
    };
    r.sample.sim_us += before.elapsed().as_micros();
    r.tick += 1;
    if r.tick > WARM {
        assert!(hero.combat.life > 0);
        assert_eq!(
            arenas.get(FIELD).wild.as_ref().unwrap().full_ai,
            r.count,
            "inactive monsters during the measured encounter"
        );
    }
    let Trial {
        hp, life, sample, ..
    } = &mut *r;
    sample.steps += 1;
    for (m, old) in arenas.get(FIELD).mobs.iter().zip(hp) {
        if *old > m.hp {
            sample.hits += 1;
            sample.out += (*old - m.hp) as u64;
            sample.deaths += u64::from(m.hp == 0);
        }
        *old = m.hp;
    }
    if *life > hero.combat.life {
        sample.hurt += 1;
        sample.incoming += (*life - hero.combat.life) as u64;
    }
    *life = hero.combat.life;
}

fn record(
    mut r: ResMut<Trial>,
    (render, window, settings): (Res<RenderTime>, Single<&Window>, Res<Settings>),
    view: Single<(&Camera, &GlobalTransform, &VisibleEntities), With<WorldCamera>>,
    (handles, meshes): (Query<&Mesh3d>, Res<Assets<Mesh>>),
    arenas: Res<Arenas>,
    actor: Single<&Hero, With<LocalPlayer>>,
    mut models: VisibleGuards,
) {
    let Some(start) = r.start else { return };
    if !r.ready {
        return;
    }
    let main = start.elapsed().as_micros();
    let (camera, tr, entities) = *view;
    let arena = arenas.get(FIELD);
    let (visible, engaged) = models.count(camera, tr, entities, arena, actor.feet(1.));
    let mut count = 0;
    let mut tris = 0;
    for &id in entities.iter(TypeId::of::<Mesh3d>()) {
        count += 1;
        if let Ok(h) = handles.get(id)
            && let Some(mesh) = meshes.get(h)
        {
            tris += mesh
                .indices()
                .map_or_else(|| mesh.count_vertices(), |i| i.len())
                / 3;
        }
    }
    let wind = arena.mobs.iter().filter(|m| m.windup > 0).count();
    let t = render.snapshot();
    let size = window.resolution.physical_size();
    let a = std::mem::take(&mut r.sample);
    let (frame, n, tick, life) = (r.frame, r.count, r.tick, r.life);
    let warm = u8::from(tick - a.steps < WARM);
    write!(r.csv,"{frame},{warm},{},{},{},{},{:?},{:?},{:?},{n},{},{engaged},{visible},{wind},{},{},{},{},{},{},{count},{tris},{main},{},{},{},{},{},{},{},{},{},{tick},{life},",
       u8::from(window.focused),size.x,size.y,settings.fps_limit,window.present_mode,settings.quality.aa,settings.quality.shadows,arena.remaining(),
       a.hits,a.hurt,a.out,a.incoming,a.deaths,a.steps,t.sequence,t.render,t.pipeline,t.surface,t.graph,t.present,
       arena.wild.as_ref().unwrap().full_ai,a.stop,a.sim_us).unwrap();
    r.frame += 1;
}

#[cfg(test)]
mod tests;
