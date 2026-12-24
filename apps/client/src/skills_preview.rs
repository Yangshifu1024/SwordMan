//! Isolated visual regression for each martial-art grade. All strikes use
//! player input and the live fixed-step controller, including the air chain.
use crate::{
    character::LocalPlayer,
    combat::Strike,
    enemy::Demon,
    movement::Hero,
    progression::Progress,
    scene::{Arenas, Scene},
    settings::{Aa, Quality, Settings, Shadows},
    town::Visit,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};

const LEVELS: [u16; 8] = [29, 30, 60, 90, 120, 150, 180, 200];
const HEAVY: usize = 74;
const DASH: usize = 96;
const SPAN: usize = 119;
const END: usize = LEVELS.len() * SPAN;

#[derive(Resource, Default)]
struct Sequence {
    frame: usize,
    seen: [bool; Strike::ALL.len()],
    path: bool,
}

pub(crate) fn install(app: &mut App) {
    std::fs::create_dir_all("target/skills").expect("skill preview directory");
    app.insert_resource(TimeUpdateStrategy::ManualDuration(crate::demo::interval()))
        .init_resource::<crate::demo::Recording>()
        .init_resource::<Sequence>()
        .add_systems(
            PreUpdate,
            advance
                .after(bevy::input::InputSystems)
                .before(crate::panels::input)
                .run_if(not(resource_exists::<crate::loading::Loading>)),
        )
        .add_systems(
            PostUpdate,
            inspect
                .after(TransformSystems::Propagate)
                .run_if(not(resource_exists::<crate::loading::Loading>)),
        );
}

fn advance(
    mut route: ResMut<Sequence>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut settings: ResMut<Settings>,
    mut arenas: ResMut<Arenas>,
    actor: Single<(&mut Hero, &mut Visit, &mut Progress), With<LocalPlayer>>,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    use KeyCode::*;
    let (mut hero, mut visit, mut progress) = actor.into_inner();
    let frame = route.frame;
    route.frame += 1;
    keys.reset_all();
    let (i, step) = (frame / SPAN, frame % SPAN);
    if step == 0 && (1..=END).contains(&frame) {
        assert!(
            route.seen.iter().all(|&v| v),
            "Lv.{} missing strikes: {:?}",
            progress.level,
            route.seen
        );
        assert_eq!(route.path, progress.tier() > 0);
        route.seen.fill(false);
        route.path = false;
    }
    if frame >= END {
        if pending.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    }
    if step == 0 {
        visit.scene = Scene::default();
        visit.map = false;
        let level = LEVELS[i];
        *progress = Progress {
            level,
            enhancement: (level / 2) as u8,
            ..default()
        };
        if level == 200 {
            for index in [11, 12, 13, 14] {
                progress.qigong[index] = 20;
            }
            settings.quality = Quality {
                aa: Aa::Off,
                shadows: Shadows::Off,
            };
        }
    }
    if matches!(step, 0 | HEAVY | DASH) {
        hero.reset_to(Hero::default());
        hero.combat.life = progress.stats().max_life;
        // Durable practice targets keep a complete six-cut chain possible
        // at Lv.200. The rear guard winds up during the ground heavy cut.
        let guard = |point: Vec2| Demon::new(point.x, point.y, 10000, 220);
        arenas.get_mut(visit.scene).mobs = match step {
            HEAVY => vec![guard(vec2(1.65, 0.)), Demon::new(-1.2, 0.25, 10000, 0)],
            DASH => {
                let dir = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
                let travel = Strike::Dash.skill(&progress).distance;
                // Keep the northeast target clear of the raised practice deck.
                vec![guard(dir * 0.76), guard(dir * (travel + 1.25).min(3.95))]
            }
            _ => vec![guard(vec2(1.55, 0.3)), guard(vec2(-2.6, 0.))],
        };
    }
    if step < HEAVY {
        let swing = hero.combat.swing.as_ref();
        if swing.is_some_and(|s| s.kind == Strike::Air3 && s.has_hit()) {
            keys.press(KeyK);
        } else if !route.seen[Strike::Air3 as usize] && !hero.combat.diving() {
            keys.press(KeyJ);
            if step > 0 {
                keys.clear(); // held, without repeated press edges
            }
        }
    } else if step == HEAVY {
        keys.press(KeyK);
    } else if step == DASH {
        let dirs: [&[KeyCode]; 8] = [
            &[KeyD],
            &[KeyS, KeyD],
            &[KeyS],
            &[KeyS, KeyA],
            &[KeyA],
            &[KeyW, KeyA],
            &[KeyW],
            &[KeyW, KeyD],
        ];
        for &key in dirs[i] {
            keys.press(key);
        }
        keys.press(KeyL);
    }
}

impl Sequence {
    fn sample(&mut self, hero: &Hero, progress: &Progress) -> Option<&'static str> {
        let s = hero.combat.swing.as_ref()?;
        let f = s.frame();
        assert_eq!(s.skill, s.kind.skill(progress));
        if !s.path().is_empty() && (7..=9).contains(&f) && !self.path {
            self.path = true;
            return Some("path");
        }
        if s.kind == Strike::Plunge {
            if !hero
                .combat
                .wave
                .is_some_and(|(_, age)| (3..=8).contains(&age))
            {
                return None;
            }
        } else if !s.active(f) || !s.has_hit() {
            return None;
        }
        let seen = &mut self.seen[s.kind as usize];
        if *seen {
            return None;
        }
        *seen = true;
        Some(s.kind.data().clip)
    }
}

fn inspect(
    mut route: ResMut<Sequence>,
    mut commands: Commands,
    player: Single<(&Hero, &Progress), With<LocalPlayer>>,
) {
    let (hero, progress) = *player;
    if route.frame <= END
        && let Some(clip) = route.sample(hero, progress)
    {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!(
                "target/skills/lv{:03}-{clip}.png",
                progress.level
            )));
    }
}

#[test]
fn preview_uses_the_live_input_path_at_every_grade_and_heading() {
    let mut app = crate::tests::simulation();
    app.add_plugins(crate::input::LocalControls)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Sequence>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(crate::demo::interval()))
        .add_systems(PreUpdate, advance);
    app.finish();
    app.cleanup();
    let mut captured = 0;
    for _ in 0..END {
        app.update();
        let world = app.world_mut();
        let actor = world.resource_entity::<LocalPlayer>().unwrap();
        world.resource_scope(|world, mut route: Mut<Sequence>| {
            let hero = world.get::<Hero>(actor).unwrap();
            let progress = world.get::<Progress>(actor).unwrap();
            if let Some(name) = route.sample(hero, progress) {
                captured += 1;
                if name == Strike::Dash.data().clip {
                    let i = (route.frame - 1) / SPAN;
                    let dir = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
                    assert!(hero.combat.face.dot(dir) > 0.999);
                }
            }
        });
    }
    assert_eq!(
        captured,
        LEVELS.len() * Strike::ALL.len() + LEVELS.len() - 1
    );
}
