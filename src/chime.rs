//! Presentation-only audio. The simulation raises events even if the machine
//! has no audio device. A single bounded output queue feeds a background mixer.
mod device;
mod mix;
mod score;

use crate::{
    character::LocalPlayer,
    combat::Strike,
    loot::Journal,
    movement::Hero,
    panels::Panels,
    progression::Progress,
    scene::{Arenas, Region, Scene},
    settings::{Menu, Settings},
    town::Visit,
};
use bevy::prelude::*;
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
    levels: Option<[u8; 4]>,
    state: Option<Samples>,
    menu: bool,
}
#[derive(Default)]
struct Samples {
    scene: Scene,
    health: i32,
    level: u16,
    step: i32,
    strike: Option<u64>,
    hit: bool,
    enemy: bool,
}
impl Playback {
    fn send(&self, m: Sound) -> bool {
        self.output.as_ref().is_some_and(|o| o.send(m))
    }
    fn trigger(&self, c: Cue) {
        self.send(Sound::Trigger(c));
    }
    fn set(&mut self, music: Music, volumes: [u8; 4]) {
        if self.levels != Some(volumes) && self.send(Sound::Levels(volumes)) {
            self.levels = Some(volumes);
        }
        if self.music != Some(music) && self.send(Sound::Track(music)) {
            self.music = Some(music);
        }
    }
}

fn theme(scene: Scene, boss: bool) -> Music {
    match scene {
        Scene::Town | Scene::Beiming => Music::Town,
        Scene::Chixia => Music::Oasis,
        Scene::Court(_) => Music::Court,
        Scene::Field(Region::Sun) if boss => Music::Sluice,
        Scene::Field(_) if boss => Music::King,
        Scene::Field(Region::Chama) => Music::Path,
        Scene::Field(Region::Pine | Region::Frost) => Music::Pine,
        Scene::Field(Region::Reed | Region::Lake) => Music::Reed,
        Scene::Field(Region::Gorge | Region::Mine | Region::Palace) => Music::Gorge,
        Scene::Field(Region::Sun) => Music::Sun,
        Scene::Field(Region::Dunes) => Music::Dunes,
        Scene::Field(Region::Canyon | Region::Ridge) => Music::Canyon,
    }
}

fn play(
    mut output: Local<Playback>,
    settings: Res<Settings>,
    login: Option<Res<crate::login::Login>>,
    (menu, panels): (Res<Menu>, Res<Panels>),
    (keys, mouse): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>),
    arenas: Res<Arenas>,
    mut player: Query<(&Visit, &Hero, &Progress, &mut Journal), With<LocalPlayer>>,
) {
    // Browsers require user interaction before starting a Web Audio context.
    if !output.attempted
        && (!cfg!(target_arch = "wasm32")
            || mouse.get_just_pressed().next().is_some()
            || keys.get_just_pressed().next().is_some())
    {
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
    let now_open = panels.blocks() || menu.blocks_game();
    if now_open != output.menu {
        output.trigger(Cue::Open);
        output.menu = now_open;
    }
    if (now_open || login.is_some())
        && (keys.just_pressed(KeyCode::Enter) || mouse.just_pressed(MouseButton::Left))
    {
        output.trigger(Cue::Confirm);
    }
    if login.is_some() {
        output.set(Music::Login, settings.volumes);
        output.state = None;
        return;
    }
    let Ok((visit, h, p, mut log)) = player.single_mut() else {
        return;
    };
    if log.sand_chime {
        output.trigger(Cue::Sand);
        log.sand_chime = false;
    }
    if output.output.is_none() {
        return;
    }
    let mut now = Samples {
        scene: visit.scene,
        health: h.combat.life,
        level: p.level,
        step: (h.stride_at(1.) / 0.93) as i32,
        ..default()
    };
    let mut boss = false;
    for m in &arenas.get(visit.scene).mobs {
        if m.pos.distance_squared(h.feet(1.)) > 144. {
            continue;
        }
        boss |= m.kind.is_boss() && m.hp > 0;
        now.hit |= m.flash > 0;
        now.enemy |= m.slash > 0;
    }
    output.set(theme(visit.scene, boss), settings.volumes);
    let prev = output.state.as_ref().filter(|prev| prev.scene == now.scene);
    if let Some(prev) = prev {
        if prev.health > now.health || now.hit && !prev.hit {
            output.trigger(Cue::Hit);
        }
        if prev.level < now.level {
            output.trigger(Cue::Level);
        }
        if now.enemy && !prev.enemy {
            output.trigger(Cue::Enemy);
        }
        if h.grounded && now.step > prev.step && h.combat.swing.is_none() {
            output.trigger(Cue::Step);
        }
    }
    if let Some(s) = &h.combat.swing {
        let frame = s.frame();
        if s.active(frame) || s.traveling(frame) || frame >= s.kind.data().end {
            now.strike = Some(s.started_at);
            if prev.is_none_or(|p| p.strike != now.strike) {
                output.trigger(match s.kind {
                    Strike::Dash => Cue::Rush,
                    Strike::Plunge | Strike::Heavy => Cue::Heavy,
                    _ => Cue::Blade,
                });
            }
        }
    }
    output.state = Some(now);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_window_leaves_simulation_and_device_untouched() {
        let mut app = App::new();
        install(&mut app);
        let log = Journal {
            sand_chime: true,
            ..default()
        };
        let actor = app.world_mut().spawn((LocalPlayer, log)).id();
        app.update();
        assert!(app.world().get::<Journal>(actor).unwrap().sand_chime);
    }
}
