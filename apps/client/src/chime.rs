//! Presentation-only audio. The simulation raises events even if the machine
//! has no audio device. The device consumes bounded control and PCM queues.
mod device;
mod events;
mod mix;
mod score;

use crate::{
    character::LocalPlayer,
    endgame::Trial,
    loot::Journal,
    movement::Hero,
    panels::Panels,
    progression::Progress,
    scene::{Arenas, City, Region, Scene},
    settings::{Menu, Settings},
    town::Visit,
};
use bevy::prelude::*;
use events::Samples;
use mix::{Cue, Message as Sound};
use score::Music;
const RATE: u32 = 24_000;

pub fn install(app: &mut App) {
    app.add_systems(Update, play.run_if(any_with_component::<Window>));
}

#[derive(Default)]
struct Playback {
    output: Option<device::Output>,
    attempted: bool,
    music: Option<Music>,
    ambience: Option<Music>,
    encounter: Encounter,
    levels: Option<[u8; 4]>,
    state: Option<Samples>,
    menu: bool,
}
impl Playback {
    fn send(&self, m: Sound) -> bool {
        self.output.as_ref().is_some_and(|o| o.send(m))
    }
    fn trigger(&self, c: Cue) {
        self.send(Sound::Trigger(c));
    }
    fn set_state(&mut self, next: Option<Samples>) {
        if self.state.as_ref().is_some_and(|s| s.draw.is_some())
            && next.as_ref().is_none_or(|s| s.draw.is_none())
        {
            self.send(Sound::EndDraw);
        }
        self.state = next;
    }
    fn set_levels(&mut self, volumes: [u8; 4]) {
        if self.levels != Some(volumes) && self.send(Sound::Levels(volumes)) {
            self.levels = Some(volumes);
        }
    }
    fn set(&mut self, music: Music, location: Music, music_enabled: bool) {
        let Some(output) = &self.output else { return };
        // Keep wind and water attached to the map during boss fights and while music is off.
        if self.ambience != Some(location) && output.send(Sound::Ambience(location)) {
            self.ambience = Some(location);
        }
        let request = music_enabled.then_some(music);
        if self.music != request && output.select(request) {
            self.music = request;
        }
    }
}

#[derive(Default)]
struct Encounter {
    scene: Option<Scene>,
    combat: Option<Music>,
    hold: f32,
}

impl Encounter {
    // A short grace period bridges dashes across the trigger radius. Travel
    // always clears it, even if the destination is another boss map.
    fn select(&mut self, visit: &Visit, nearby: Option<Music>, elapsed: f32) -> Music {
        if self.scene != Some(visit.scene) {
            self.scene = Some(visit.scene);
            self.combat = None;
            self.hold = 0.;
        }
        if let Some(battle) = nearby {
            self.combat = Some(battle);
            self.hold = 3.;
        } else {
            self.hold = (self.hold - elapsed).max(0.);
            if self.hold <= 0. {
                self.combat = None;
            }
        }
        self.combat.unwrap_or_else(|| theme(visit))
    }
}
fn theme(visit: &Visit) -> Music {
    use Music::*;
    match visit.scene {
        Scene::Town => Town,
        Scene::Chixia => Oasis,
        Scene::Beiming => Beiming,
        Scene::Tianque => Tianque,
        Scene::Court(_) => match visit.court_origin {
            City::Qingmo => Court,
            City::Chixia => SandCourt,
            City::Beiming => SnowCourt,
            City::Tianque => SkyCourt,
        },
        Scene::Trial(_, kind) => match kind {
            Trial::Ink => Ink,
            Trial::Flood => Flood,
            Trial::Snow => Snow,
            Trial::Sword => Sword,
            Trial::Tower => Tower,
            Trial::Wind => Wind,
        },
        Scene::Field(region) => match region {
            Region::Chama => Path,
            Region::Pine => Pine,
            Region::Reed => Reed,
            Region::Gorge => Gorge,
            Region::Canyon => Canyon,
            Region::Dunes => Dunes,
            Region::Sun => Sun,
            Region::Frost => Frost,
            Region::Lake => Lake,
            Region::Mine => Mine,
            Region::Ridge => Ridge,
            Region::Palace => Palace,
            Region::Skyway => Skyway,
            Region::Stars => Stars,
            Region::Tombs => Tombs,
            Region::Citadel => Citadel,
            Region::Empyrean => Empyrean,
        },
    }
}
fn battle(scene: Scene, boss: bool, leader: bool) -> Option<Music> {
    let Scene::Field(region) = scene else {
        return None;
    };
    if boss {
        return Some(match region {
            Region::Gorge => Music::King,
            Region::Sun => Music::Sluice,
            Region::Palace => Music::Puppet,
            Region::Empyrean => Music::Arbiter,
            _ => Music::Leader,
        });
    }
    leader.then_some(Music::Leader)
}

// Reuse the attack-sound scan. An idle field leader should not interrupt
// exploration when the player passes the edge of its camp.
fn nearby(scene: Scene, arena: &crate::enemy::Arena, feet: Vec3) -> (bool, Option<Music>) {
    let mut enemy = false;
    let mut boss = false;
    let mut leader = false;
    for m in &arena.mobs {
        if m.pos.distance_squared(feet) > 144. {
            continue;
        }
        boss |= m.kind.is_boss() && m.hp > 0;
        leader |= m.kind.is_leader() && m.hp > 0 && m.home.is_some_and(|home| home.chase);
        enemy |= m.slash > 0;
        if boss && enemy {
            break;
        }
    }
    (enemy, battle(scene, boss, leader))
}

fn play(
    mut output: Local<Playback>,
    (settings, window): (
        Res<Settings>,
        Single<&Window, With<bevy::window::PrimaryWindow>>,
    ),
    login: Option<Res<crate::login::Login>>,
    (menu, panels): (Res<Menu>, Res<Panels>),
    (keys, mouse): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>),
    (arenas, time): (Res<Arenas>, Res<Time<Real>>),
    mut player: Query<(&Visit, &Hero, &Progress, &mut Journal), With<LocalPlayer>>,
) {
    if !output.attempted {
        output.attempted = true;
        let preview = std::env::args().any(|s| {
            s.ends_with("-preview")
                || matches!(
                    s.as_str(),
                    "--offscreen" | "--battle-demo" | "--demo" | "--preview"
                )
        });
        if !preview {
            output.output = device::Output::open();
        }
    }
    // 失焦只改变混音器输出，保持音乐进度和各路音量设置。
    output.set_levels(settings.output_volumes(window.focused));
    let music_enabled = settings.volumes[0] != 0;
    let now_open = panels.blocks() || menu.blocks_game();
    if now_open != output.menu {
        output.trigger(Cue::Open);
        output.menu = now_open;
    }
    if (now_open || login.is_some())
        && (keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
            || mouse.just_pressed(MouseButton::Left))
    {
        output.trigger(Cue::Confirm);
    }
    if login.is_some() {
        output.encounter = Encounter::default();
        output.set(Music::Login, Music::Login, music_enabled);
        output.set_state(None);
        return;
    }
    let Ok((visit, h, p, mut log)) = player.single_mut() else {
        output.set_state(None);
        return;
    };
    if log.sand_chime {
        output.trigger(Cue::Sand);
        log.sand_chime = false;
    }
    if output.output.is_none() {
        return;
    }
    let (enemy, battle) = nearby(visit.scene, arenas.get(visit.scene), h.feet(1.));
    let track = output.encounter.select(visit, battle, time.delta_secs());
    output.set(track, theme(visit), music_enabled);
    let now = Samples::observe(
        output.state.as_ref(),
        visit.scene,
        h,
        p.level,
        enemy,
        |cue| {
            output.trigger(cue);
        },
    );
    output.set_state(Some(now));
}

#[cfg(test)]
mod tests;
