//! Runtime checks against the loaded, animated GLB. Use the same camera,
//! animation blending and 60 Hz combat controller as regular play.
use crate::{
    character::LocalPlayer,
    combat::Strike,
    feedback::Grip,
    movement::Hero,
    outfit,
    progression::Progress,
    scene::{Region, Scene},
    settings::{Aa, Quality, Settings, Shadows},
    town::{self, Visit},
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};

const OUTFITS: [(u16, u8); 4] = [(1, 0), (50, 15), (200, 0), (200, 100)];
const DIRECTIONS: [&str; 8] = [
    "east",
    "south-east",
    "south",
    "south-west",
    "west",
    "north-west",
    "north",
    "north-east",
];
const FRAMES: usize = 108;
const ACTION_FRAMES: usize = OUTFITS.len() * FRAMES;
const TURN: usize = DIRECTIONS.len() * 4;
const LOW: Quality = Quality {
    aa: Aa::Off,
    shadows: Shadows::Off,
};

#[derive(Resource, Default)]
struct Sequence {
    frame: usize,
    contacts: [bool; OUTFITS.len()],
    // Additional turntables only. The original 68 captures stay unchanged
    // unless --wardrobe-boundaries accompanies --wardrobe-preview.
    boundaries: Vec<(u16, u8, bool)>,
}

impl Sequence {
    fn recall(&self) -> usize {
        ACTION_FRAMES + self.boundaries.len() * TURN
    }

    fn stage(&self, frame: usize) -> (usize, Option<(u16, u8, bool)>) {
        match frame.checked_sub(ACTION_FRAMES) {
            None => (frame % FRAMES, None),
            Some(i) => (i % TURN, Some(self.boundaries[i / TURN])),
        }
    }
}

fn boundary_samples() -> Vec<(u16, u8, bool)> {
    // Before/after each theme transition with matching light and view.
    // Change quality once, then leave Lv.200 +100 equipped for recall.
    let mut samples = Vec::new();
    for band in 0..10 {
        let first = 5 + band * 20;
        for level in [first - 1, first] {
            samples.push((level, (band * 10 + 5) as u8, band >= 5));
        }
    }
    samples.extend([(1, 100, true), (200, 100, true)]);
    samples
}

pub fn install(app: &mut App) {
    std::fs::create_dir_all("target/wardrobe").expect("wardrobe preview directory");
    let mut sequence = Sequence::default();
    if std::env::args().any(|arg| arg == "--wardrobe-boundaries") {
        sequence.boundaries = boundary_samples();
    }
    app.insert_resource(TimeUpdateStrategy::ManualDuration(crate::demo::interval()))
        .init_resource::<crate::demo::Recording>()
        .insert_resource(sequence)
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
    mut sequence: ResMut<Sequence>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut settings: ResMut<Settings>,
    player: Single<(&mut Hero, &mut Visit, &mut Progress), With<LocalPlayer>>,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    use KeyCode::*;
    let (mut h, mut visit, mut progress) = player.into_inner();
    keys.reset_all();
    let frame = sequence.frame;
    sequence.frame += 1;
    if frame >= sequence.recall() {
        match frame - sequence.recall() {
            0 => {
                settings.quality = LOW;
                visit.scene = Scene::Field(Region::Chama);
                h.reset_to(Hero::field(Region::Chama, vec2(0., 10.)));
                h.combat.life = progress.stats().max_life;
            }
            20 => keys.press(KeyR),
            187.. if pending.is_empty() => {
                assert!(sequence.contacts.iter().all(|&contact| contact));
                assert!(visit.in_town() && Visit::local(&h).distance(town::SPAWN) < 0.1);
                exit.write(AppExit::Success);
            }
            _ => {}
        }
        return;
    }
    let (step, sample) = sequence.stage(frame);
    if step == 0 {
        visit.scene = Scene::default();
        let (level, enhancement) = if let Some((level, enhancement, low)) = sample {
            if low && settings.quality != LOW {
                settings.quality = LOW;
            }
            (level, enhancement)
        } else {
            OUTFITS[frame / FRAMES]
        };
        *progress = Progress {
            level,
            enhancement,
            ..default()
        };
    }
    if matches!(step, 0 | 32 | 42 | 62 | 85 | 94) {
        h.reset_to(Hero::default());
        h.combat.life = progress.stats().max_life;
        h.yaw = 0.;
        h.combat.face = Vec2::X;
    }
    match step {
        0..32 => {
            let angle = (step / 4) as f32 * std::f32::consts::FRAC_PI_4;
            h.yaw = -angle;
            h.combat.face = Vec2::from_angle(angle);
        }
        32..42 => keys.press(KeyD),
        42 | 70 => keys.press(KeyK),
        62 => keys.press(Space),
        85 => keys.press(KeyJ),
        94 => keys.press(KeyL),
        _ => {}
    }
}

fn inspect(
    mut sequence: ResMut<Sequence>,
    mut cmd: Commands,
    player: Single<(&Hero, &Progress), With<LocalPlayer>>,
    grip: Single<&GlobalTransform, With<Grip>>,
    nodes: Query<(&Name, &GlobalTransform), Without<crate::panels::PreviewPart>>,
) {
    let Some(frame) = sequence.frame.checked_sub(1) else {
        return;
    };
    let (hero, progress) = player.into_inner();
    let capture = |cmd: &mut Commands, name: &str| {
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!(
                "target/wardrobe/lv{:03}-plus{:03}-{name}.png",
                progress.level, progress.enhancement
            )));
    };
    if frame >= sequence.recall() {
        match frame - sequence.recall() {
            32 => capture(&mut cmd, "recall-low-start"),
            99 => capture(&mut cmd, "recall-low-cast"),
            161 => capture(&mut cmd, "recall-low-flight"),
            173 => capture(&mut cmd, "recall-low-arrival"),
            _ => {}
        }
        return;
    }
    let (step, sample) = sequence.stage(frame);
    let swing = hero.combat.swing.as_ref().map(|s| (s.kind, s.frame()));
    let name = match swing {
        Some((Strike::Heavy, 10 | 11)) => "lift",
        Some((Strike::Heavy, 16 | 17)) => "cut",
        Some((Strike::Plunge, 6 | 7)) => "plunge-lift",
        Some((Strike::Plunge, 10 | 11)) => "plunge-fall",
        Some((Strike::Plunge, 16 | 17)) => "plunge-contact",
        Some((Strike::Light, 8 | 9)) => "slash",
        Some((Strike::Dash, 8 | 9)) => "dash",
        _ if step < 32 && step % 4 == 3 => DIRECTIONS[step / 4],
        _ if step == 40 => "run",
        _ => return,
    };
    let node = |key: &str| {
        nodes
            .iter()
            .find(|(n, _)| n.as_str() == key)
            .unwrap_or_else(|| panic!("missing Kestrel socket: {key}"))
            .1
    };
    let along = |x| grip.transform_point(Vec3::X * x);
    for (hand, x) in [("HandL", 0.146), ("HandR", -0.146), ("Sword", 0.)] {
        assert!(
            node(hand).translation().distance(along(x)) < 0.001,
            "{hand} moved during {name}"
        );
    }
    // The exported edge runs from x=0.316 to x=1.61. Measuring the mesh
    // node also catches a blade part left on the unscaled hilt.
    let edge = node("Sword_edge");
    let tip = edge.transform_point(Vec3::X * 1.61);
    assert!(
        edge.transform_point(Vec3::X * 0.316).distance(along(0.316)) < 0.001,
        "{name} moved the guard"
    );
    assert!(
        tip.distance(along(outfit::tip(progress.look()))) < 0.001,
        "{name} trail misses tip"
    );
    if name == "plunge-contact" {
        let height = tip.y - hero.feet(1.).y;
        eprintln!(
            "wardrobe: Lv.{} +{} plunge tip {:.4} m above feet",
            progress.level, progress.enhancement, height
        );
        assert!(
            hero.grounded && height.abs() < 0.03,
            "plunge contact misses floor"
        );
        sequence.contacts[frame / FRAMES] = true;
    }
    if let Some((level, enhancement, low)) = sample {
        assert_eq!((progress.level, progress.enhancement), (level, enhancement));
        // Inspect the grip and tip at every heading. Save a single matching
        // view per transition plus eight views at both low-quality extremes.
        if level == 1 || level == 200 || step / 4 == (level as usize / 20) % 8 {
            capture(
                &mut cmd,
                &format!("boundary-{}-{name}", if low { "low" } else { "high" }),
            );
        }
    } else {
        capture(&mut cmd, name);
    }
}
