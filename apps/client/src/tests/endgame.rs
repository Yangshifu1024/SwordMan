use super::{
    sun_campaign::{act, attack, loaded, progress, step},
    *,
};
use crate::{
    endgame::{self, Trial, Trial::*},
    input::{Actions, Travel},
    progression::Progress,
    save::Session,
};

fn start(app: &mut App, t: Trial) {
    let id = local_entity(app);
    app.world_mut()
        .resource_scope(|w, mut arenas: Mut<Arenas>| {
            let (mut v, mut h, p) = w
                .query::<(&mut town::Visit, &mut Hero, &Progress)>()
                .get_mut(w, id)
                .unwrap();
            endgame::enter(&mut v, &mut h, p, &mut arenas, t, 1).unwrap();
        });
}

fn play(app: &mut App, t: Trial, tick: &mut u32) {
    let initial = app.world().resource::<Session>().ledger().clears[t as usize];
    for _ in 0..45_000 {
        let arena = arena_for(app, local_entity(app));
        let b = app.world().resource::<Session>().ledger();
        if b.clears[t as usize] - initial >= if t == Wind { 4 } else { 1 } {
            return;
        }
        let a = challenge_action(t, hero(app), visit(app), arena, b);
        *tick += 1;
        step(app, *tick, a, false);
    }
    let arena = arena_for(app, local_entity(app));
    panic!(
        "{t:?} timed out at {:?} {} {:?}",
        visit(app).position(hero(app)),
        arena.trial.as_ref().unwrap().hint(t, "E"),
        arena
            .mobs
            .iter()
            .map(|m| (m.kind, m.hp, m.pos))
            .collect::<Vec<_>>()
    );
}

#[test]
fn solo_all_instances_with_fixed_tick_controls() {
    solo(Progress {
        level: 200,
        enhancement: 30,
        ..default()
    });
    solo(Progress {
        level: 200,
        enhancement: 100,
        prestige: 10,
        qigong: [20, 20, 20, 20, 0, 0, 0, 0, 0, 0, 0, 0, 20, 20, 20, 20],
        ..default()
    });
}

fn solo(build: Progress) {
    let points = build.points();
    let mut app = loaded(false, build, 500, 1);
    app.init_resource::<Session>();
    let mut tick = 0;
    for t in Trial::ALL {
        let origin = feet(&app);
        start(&mut app, t);
        play(&mut app, t, &mut tick);
        tick += 1;
        step(&mut app, tick, act(Travel::ReturnToTown), false);
        assert!(visit(&app).in_town());
        assert!(feet(&app).distance(origin) < 0.2);
        eprintln!("{t:?} cleared by tick {tick}");
    }
    let book = app.world().resource::<Session>().ledger();
    assert_eq!(book.clears, [1, 1, 1, 1, 1, 4]);
    assert_eq!(book.best_floor, 20);
    assert_eq!(book.routes, 7);
    assert_eq!(progress(&app).points(), points);
}

#[test]
fn death_restart_pause_and_transaction_retry() {
    let mut app = loaded(
        false,
        Progress {
            level: 200,
            ..default()
        },
        500,
        1,
    );
    let id = local_entity(&app);
    let path = std::env::temp_dir().join(format!("swordman-retry-{}", std::process::id()));
    let mut s = Session::open(path.clone());
    s.enter("隼").unwrap();
    let mut other = Session::open(path.clone());
    other.enter("旧名").unwrap();
    app.insert_resource(s);
    start(&mut app, Tower);
    app.world_mut().get_mut::<Hero>(id).unwrap().combat.life = 0;
    step(&mut app, 1, act(Travel::Interact), false);
    assert!(hero(&app).combat.life > 0);
    app.world_mut()
        .resource_mut::<crate::input::InputQueue>()
        .paused = true;
    for m in &mut arena_mut(&mut app).mobs {
        m.hp = 0;
    }
    step(&mut app, 2, default(), false);
    assert_eq!(app.world().resource::<Session>().ledger().best_floor, 0);
    app.world_mut()
        .resource_mut::<crate::input::InputQueue>()
        .paused = false;
    step(&mut app, 3, default(), false);
    assert!(
        arena_mut(&mut app)
            .trial
            .as_ref()
            .unwrap()
            .result(Tower, false, "E", "Tab")
            .contains("未能保存")
    );
    assert_eq!(progress(&app).current_xp(), 0);
    assert_eq!(Session::open(path.clone()).name.as_deref(), Some("旧名"));
    // Restore the original expected revision without changing the staged award.
    let file = path.join("character-1.json");
    let mut disk: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    disk["revision"] = 1.into();
    disk["data"]["name"] = "隼".into();
    std::fs::write(file, disk.to_string()).unwrap();
    step(&mut app, 4, act(Travel::Interact), false);
    step(&mut app, 5, default(), false);
    let saved = Session::open(path.clone()).snapshot();
    assert_eq!(saved.endgame.best_floor, 1);
    assert_eq!(saved.progress.current_xp(), 500);
    assert_eq!(progress(&app), &saved.progress);
    std::fs::remove_dir_all(path).unwrap();
}

pub(crate) fn challenge_action(
    t: Trial,
    h: &Hero,
    visit: &town::Visit,
    arena: &crate::enemy::Arena,
    b: &endgame::Ledger,
) -> Actions {
    let r = arena.trial.as_ref().unwrap();
    assert!(h.combat.life > 0, "{t:?} {:?}", r.hint(t, "E"));
    let p = visit.position(h);
    if let Some(m) = arena
        .mobs
        .iter()
        .filter(|m| m.hp > 0)
        .min_by_key(|m| (100. * m.pos.distance_squared(h.feet(1.))) as i32)
    {
        attack(h, m, (m.pos - h.feet(1.)).xz())
    } else if let Some(goal) = r.objective(t, p, b.routes) {
        let d = goal - p;
        if d.length() < 0.55 && t != Wind {
            act(Travel::Interact)
        } else {
            Actions {
                direction: d.normalize_or_zero().round(),
                ..default()
            }
        }
    } else {
        act(Travel::Interact)
    }
}
