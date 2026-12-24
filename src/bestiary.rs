//! Isolated field portraits followed by the ordinary pursuit and attack loop.
//! Never inserted in a saved session. Screenshots use the normal field camera.
use crate::{
    character::LocalPlayer,
    enemy::{Arena, Demon},
    movement::Hero,
    progression::Progress,
    scene::{Arenas, Region::Chama, Scene},
    settings::{Aa, Quality, Settings, Shadows},
    town::Visit,
    wild::Kind::{self, *},
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};

const GROUPS: &[(&str, [Kind; 3], u16)] = &[
    ("pine", [Tusk, Charcoal, AxeChief], 30),
    ("reed", [Hook, ReedBow, Claw], 35),
    ("warden", [Stele, Warden, InkHound], 40),
    ("gorge", [InkHound, Stele, InkSpirit], 50),
    ("sun", [BronzeGuard, SunMirror, SealKeeper], 100),
    ("dunes", [SandRam, Blowgun, DuneChief], 85),
    ("canyon", [CliffBlade, CliffDart, CliffChief], 70),
];

pub fn install(app: &mut App) {
    if std::env::args().any(|a| a == "--leader-trace") {
        return crate::demon::leader_trace::install(app);
    }
    if std::env::args().any(|a| a == "--leader-hud") {
        return crate::compass::preview::install(app);
    }
    if std::env::args().any(|a| a == "--leaders") {
        return crate::demon::gallery::install(app);
    }
    app.insert_resource(TimeUpdateStrategy::ManualDuration(crate::demo::interval()))
        .init_resource::<crate::demo::Recording>()
        .add_systems(
            PreUpdate,
            show.after(bevy::input::InputSystems)
                .run_if(not(resource_exists::<crate::loading::Loading>)),
        );
}

fn show(
    mut frame: Local<usize>,
    mut cmd: Commands,
    mut settings: ResMut<Settings>,
    mut arenas: ResMut<Arenas>,
    local: Single<(&mut Hero, &mut Visit, &mut Progress), With<LocalPlayer>>,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    let (mut h, mut v, mut p) = local.into_inner();
    let n = *frame;
    *frame += 1;
    let low = n / 75 >= GROUPS.len();
    if n >= GROUPS.len() * 150 {
        if pending.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    }
    let (name, actors, level) = GROUPS[n / 75 % GROUPS.len()];
    if n.is_multiple_of(75) {
        if n / 75 == GROUPS.len() {
            settings.quality = Quality {
                aa: Aa::Off,
                shadows: Shadows::Off,
            };
        }
        let anchor = vec2(5., 199.);
        v.scene = Scene::Field(Chama);
        *p = Progress { level, ..default() };
        h.reset_to(Hero::field(Chama, anchor + vec2(0., 2.6)));
        h.combat.life = p.stats().max_life;
        let mut room = Arena::wild(Chama);
        room.mobs.truncate(3);
        for (i, (m, kind)) in room.mobs.iter_mut().zip(actors).enumerate() {
            let pos = anchor + vec2((i as f32 - 1.) * 3.5, -0.4);
            let global = Chama.origin().xz() + pos;
            let mut home = m.home.unwrap();
            home.profile_at_station(pos);
            *m = Demon::new(global.x, global.y, kind.rank().life(level), 18);
            m.home = Some(home);
            m.kind = kind;
            m.level = level;
            m.face = Vec2::Y;
        }
        *arenas.get_mut(v.scene) = room;
    }
    if matches!(n % 75, 12 | 47 | 66) {
        let quality = if low { "low" } else { "high" };
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!(
                "target/bestiary-{name}-{quality}-{}.png",
                n % 75
            )));
    }
}
