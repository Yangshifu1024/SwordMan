//! Render frames sample controls. Fixed ticks consume each edge once, in order.
use crate::{
    character::{Character, CharacterId, LocalPlayer, WeaponId},
    demo::Recording,
    loading::Loading,
    movement::Hero,
    scene::Arenas,
    settings::{Menu, Settings},
    town::Visit,
};
use bevy::{app::RunFixedMainLoopSystems, ecs::system::SystemParam, prelude::*};

/// Optional client adapter. The fixed simulation can run without any local player.
pub struct LocalControls;
impl Plugin for LocalControls {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settings>()
            .init_resource::<Menu>()
            .add_systems(
                RunFixedMainLoop,
                read_keys.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            );
        app.world_mut().spawn((
            LocalPlayer,
            Character::swordsman(CharacterId(1), "隼", WeaponId(1)),
        ));
    }
}

pub fn start_in_town(app: &mut App) {
    let local = app.world().resource_entity::<LocalPlayer>().unwrap();
    app.world_mut()
        .entity_mut(local)
        .insert((Visit::start(), Hero::in_town(crate::town::SPAWN)));
}

#[derive(Clone, Copy, Default, Debug)]
pub struct SlotInput {
    pub pressed: bool,
    pub held: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Travel {
    Interact,
    Practice,
    ReturnToTown,
    ReturnToInn,
    Restart,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Actions {
    pub direction: Vec2,
    pub jump: bool,
    pub medicine: bool,
    pub slots: [SlotInput; 3],
    pub travel: Option<Travel>,
}

#[derive(Clone, Copy, Debug)]
pub struct PlayerCommand {
    pub actor: CharacterId,
    pub sequence: u64,
    pub actions: Actions,
}

/// Per-character watermark survives respawns, retries and transitions.
#[derive(Component, Default)]
pub struct InputCursor(pub(crate) u64);

#[derive(Resource, Default)]
pub struct InputQueue {
    pending: Vec<PlayerCommand>,
    pub paused: bool,
}

impl InputQueue {
    pub fn submit(&mut self, command: PlayerCommand) {
        self.pending.push(command);
    }
}

#[derive(Default)]
pub struct Keyboard {
    sequence: u64,
    wait_release: bool,
    direction: Vec2,
}

impl Keyboard {
    fn sample(&mut self, keys: &ButtonInput<KeyCode>, settings: &Settings) -> Actions {
        let [medicine, recall, interact, special, leave, ..] = settings.extra;
        let [up, left, down, right, jump, first, second, third] = settings.keys;
        let axis =
            |positive, negative, prior: f32| match (keys.pressed(positive), keys.pressed(negative))
            {
                (true, true) if keys.just_pressed(positive) != keys.just_pressed(negative) => {
                    if keys.just_pressed(positive) {
                        1.
                    } else {
                        -1.
                    }
                }
                (true, true) if prior == 0. => 0.,
                (true, true) => prior.signum(),
                (p, n) => (p as i8 - n as i8) as f32,
            };
        self.direction = Vec2::new(
            axis(right, left, self.direction.x),
            axis(down, up, self.direction.y),
        );
        let travel = if keys.just_pressed(interact) {
            Some(Travel::Interact)
        } else if keys.just_pressed(special) {
            Some(Travel::Practice)
        } else if keys.just_pressed(leave) {
            Some(Travel::ReturnToTown)
        } else if keys.just_pressed(recall) {
            Some(Travel::ReturnToInn)
        } else {
            None
        };
        Actions {
            direction: self.direction,
            medicine: keys.just_pressed(medicine),
            jump: keys.just_pressed(jump),
            slots: [first, second, third].map(|key| SlotInput {
                pressed: keys.just_pressed(key),
                held: keys.pressed(key),
            }),
            travel,
        }
    }
}

#[derive(SystemParam)]
pub struct ClientState<'w, 's> {
    menu: ResMut<'w, Menu>,
    login: Option<Res<'w, crate::login::Login>>,
    panels: Option<Res<'w, crate::panels::Panels>>,
    loading: Option<Res<'w, Loading>>,
    windows: Query<'w, 's, &'static Window>,
    recording: Option<Res<'w, Recording>>,
}

pub fn read_keys(
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<Settings>,
    mut client: ClientState,
    local: Single<(&Character, &InputCursor, &mut Visit), With<LocalPlayer>>,
    mut heroes: Query<&mut Hero>,
    mut keyboard: Local<Keyboard>,
    mut queue: ResMut<InputQueue>,
) {
    let (character, cursor, mut visit) = local.into_inner();
    if client.login.is_some()
        || client.menu.blocks_game()
        || client.panels.as_ref().is_some_and(|p| p.blocks())
    {
        keyboard.wait_release = true;
    }
    if keyboard.wait_release && !keys.any_pressed(settings.bindings()) {
        keyboard.wait_release = false;
    }
    let blocked = client.loading.is_some()
        || client.login.is_some()
        || keyboard.wait_release
        || client.panels.as_ref().is_some_and(|p| p.blocks())
        || client.menu.blocks_game()
        || client.recording.is_none() && client.windows.iter().any(|w| !w.focused);
    // Map and menu are local UI. They must respond even on a frame with no tick.
    if !blocked
        && !matches!(visit.scene, crate::scene::Scene::Court(_))
        && (keys.just_pressed(settings.extra[9]) || visit.map && keys.just_pressed(KeyCode::Escape))
    {
        visit.map = !visit.map;
        visit.reading = false;
    }
    queue.paused = blocked || visit.map;
    if queue.paused {
        queue.pending.clear();
        keyboard.direction = Vec2::ZERO;
        for mut hero in &mut heroes {
            hero.release_input();
        }
        return;
    }
    let mut actions = keyboard.sample(&keys, &settings);
    if client.menu.take_restart() {
        actions.travel = Some(Travel::Restart);
    }
    keyboard.sequence = keyboard.sequence.max(cursor.0) + 1;
    queue.submit(PlayerCommand {
        actor: character.id,
        sequence: keyboard.sequence,
        actions,
    });
}

pub fn consume(
    mut queue: ResMut<InputQueue>,
    mut actors: Query<(
        &Character,
        &mut InputCursor,
        &mut Visit,
        &mut Hero,
        &crate::quests::Quests,
        &crate::progression::Progress,
    )>,
    mut arenas: ResMut<Arenas>,
) {
    if queue.paused {
        queue.pending.clear();
        return;
    }
    // A 120 Hz tap and its release can both precede one simulation tick.
    // A 30 Hz render frame can run two ticks, with no new edges on the second.
    for cmd in queue.pending.drain(..) {
        let Some((character, mut cursor, mut visit, mut hero, q, p)) =
            actors.iter_mut().find(|(c, ..)| c.id == cmd.actor)
        else {
            continue;
        };
        if cmd.sequence <= cursor.0 {
            continue;
        }
        cursor.0 = cmd.sequence;
        crate::recall::command(
            &mut hero,
            &visit,
            character.inn,
            &cmd.actions,
            arenas.get_mut(visit.scene),
        );
        hero.medicine |= cmd.actions.medicine;
        hero.pickup |= cmd.actions.travel == Some(Travel::Practice) && !visit.in_town();
        visit.travel(&cmd.actions, q, p, &mut hero, &mut arenas);
        if hero.combat.life > 0 {
            hero.apply_input(&cmd.actions, character.slots());
        }
    }
}
