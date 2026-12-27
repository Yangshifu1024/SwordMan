#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

include!("../../../crates/simulation/src/modules.rs");
mod bestiary;
mod capacity;
mod capture;
mod chime;
mod compass;
mod demo;
mod demon;
mod diagnostics;
mod expedition;
mod feedback;
mod field_profile;
mod hud;
#[cfg(test)]
mod isolation;
mod launcher;
mod loading;
mod login;
mod longbow;
#[cfg(target_os = "macos")]
mod metal_present;
mod nameplates;
mod native_online;
mod outfit;
mod pacing;
mod panels;
mod profile;
mod satchel;
mod settings;
mod skills_preview;
mod updater;
mod view;
mod wardrobe_preview;
#[cfg(target_os = "macos")]
mod world_pass;

use avian3d::prelude::*;
use bevy::prelude::*;

fn main() -> AppExit {
    updater::bootstrap();
    diagnostics::run(game)
}

fn game() -> AppExit {
    #[cfg(debug_assertions)]
    match std::env::args().nth(1).as_deref() {
        Some("--umbrella-review") => {
            demon::gallery::umbrella::review();
            return AppExit::Success;
        }
        Some("--embroiderer-review") => {
            demon::gallery::embroidery::review();
            return AppExit::Success;
        }
        _ => {}
    }
    #[cfg(debug_assertions)]
    if std::env::args().nth(1).as_deref() == Some("--archer-review") {
        demon::gallery::archer::review();
        return AppExit::Success;
    }
    let first_arg = std::env::args().nth(1);
    let args_len = std::env::args().len();
    if args_len == 1
        || matches!(
            first_arg.as_deref(),
            Some("--launcher" | "--launcher-preview")
        )
        || std::env::args().any(|a| a == "--launcher-preview")
    {
        return launcher::run();
    }
    let connected = first_arg.as_deref() == Some("--online");
    let launched = web_time::Instant::now();
    let flag = |name: &str| std::env::args().any(|arg| arg == name);
    let tour = std::env::args()
        .skip(1)
        .any(|a| matches!(a.as_str(), "--tour" | "tour"));
    let flip_demo = flag("--flip-demo");
    let demo = flip_demo || flag("--demo");
    let battle_demo = flag("--battle-demo");
    let practice = flag("--practice");
    let battle = flag("--battle");
    let skills = flag("--skills-preview");
    let ui_preview = cfg!(debug_assertions) && flag("--ui-preview") && !connected;
    let background = flag("--auto-background");
    diagnostics::step("初始化图形与音频");
    let mut app = App::new();
    app.add_plugins((
        diagnostics::plugins()
            .set(bevy::pbr::PbrPlugin {
                use_gpu_instance_buffer_builder: !cfg!(target_os = "macos"),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    focused: !background,
                    name: Some("swordman".into()),
                    title: if tour {
                        "青墨行 · 逐月   /   地图巡览 · 临时角色".into()
                    } else {
                        "青墨行 · 逐月   /   青墨镇 · 赤霞城 · 北溟关 · 天阙城".into()
                    },
                    resolution: if ui_preview || flag("--sale-preview") {
                        (1920, 1080)
                    } else if (flag("--service-preview") || flag("--social-preview"))
                        && flag("--narrow")
                    {
                        (800, 600)
                    } else if (flag("--service-preview") || flag("--social-preview"))
                        && flag("--wide")
                    {
                        (1512, 648)
                    } else if battle_demo && flag("--wide") {
                        (1280, 720)
                    } else if demo || battle_demo {
                        (800, 450)
                    } else {
                        (1152, 648)
                    }
                    .into(),
                    ..default()
                }),
                ..default()
            }),
        PhysicsPlugins::default(),
        input::LocalControls,
        view::Presentation,
        endgame::Scenery,
        hud::Hud,
        demon::Models,
        feedback::Feedback,
        town::Qingmo,
    ))
    .add_systems(Startup, (court::colliders, court::build));
    #[cfg(target_os = "macos")]
    {
        world_pass::install(&mut app);
        metal_present::install(&mut app);
        // The town has only sunlight and ambient light. One CPU cluster
        // avoids dispatching the GPU light grid on Metal.
        app.add_systems(
            PreStartup,
            |mut c: ResMut<bevy::light::cluster::GlobalClusterSettings>| c.gpu_clustering = None,
        );
        // Match PbrPlugin both at plugin finalization and after the device
        // initializes. A mismatch creates indirect phases with no instances.
        use bevy::render::{
            RenderApp, RenderStartup,
            batching::gpu_preprocessing::{GpuPreprocessingMode, GpuPreprocessingSupport},
            init_gpu_resource,
        };
        let cpu = GpuPreprocessingSupport {
            max_supported_mode: GpuPreprocessingMode::None,
        };
        app.sub_app_mut(RenderApp).insert_resource(cpu).add_systems(
            RenderStartup,
            (move |mut mode: ResMut<GpuPreprocessingSupport>| *mode = cpu)
                .after(init_gpu_resource::<GpuPreprocessingSupport>),
        );
    }
    if connected {
        multiplayer::install(&mut app);
        native_online::install(&mut app);
    } else {
        app.add_plugins(simulation::Simulation);
        #[cfg(debug_assertions)]
        if flag("--preview") && flag("--social-preview") {
            multiplayer::preview(&mut app);
        }
    }
    if battle_demo || battle {
        *app.world_mut()
            .resource_mut::<scene::Arenas>()
            .get_mut(default()) = enemy::Arena::battle();
    } else if !demo && !practice && !skills {
        input::start_in_town(&mut app);
    }
    let profile = flag("--profile");
    let journey = flag("--journey-preview");
    let field = expedition::requested();
    let residents = flag("--residents-preview");
    let service = flag("--service-preview") || flag("--city-preview") || flag("--sale-preview");
    let wardrobe = flag("--wardrobe-preview");
    let character = flag("--character-preview");
    let king = flag("--king-preview");
    let bestiary = flag("--bestiary-preview");
    let benchmark = flag("--field-profile");
    let auto_preview = flag("--auto-preview");
    let load = capacity::requested();
    let warm = load.is_some()
        || background
        || auto_preview
        || king
        || skills
        || bestiary
        || service
        || field
        || residents
        || journey
        || profile
        || benchmark
        || wardrobe
        || character
        || ui_preview;
    let scripted = warm || demo || battle_demo || flag("--town-preview") || flag("--preview");
    let loading_preview = flag("--loading-preview");
    let login_preview = flag("--login-preview");
    let settings_preview = flag("--settings-preview");
    let preview = scripted || loading_preview || login_preview || settings_preview;
    if tour && (scripted || battle || practice || login_preview || settings_preview) {
        eprintln!("地图巡览请单独使用 --tour，不能同时启用演示、演武或性能采样。");
        return AppExit::Success;
    }
    if load.is_none() && !background && preview && !profile && !benchmark && flag("--offscreen") {
        capture::install(&mut app);
    }
    let measure = connected && flag("--measure-online");
    settings::install(&mut app, scripted, tour || measure);
    if measure {
        let mut prefs = app.world_mut().resource_mut::<settings::Settings>();
        prefs.vsync = false;
        prefs.fps_limit = 120;
        app.add_systems(Last, view::measure_online);
    }
    if !scripted || warm {
        loading::install(&mut app, launched);
    }
    if !measure && !demo && !battle_demo && !flag("--continuous") {
        pacing::install(&mut app);
    }
    // Online sessions never open the offline profile store.
    if !connected {
        if tour {
            save::install_tour(&mut app);
        } else if !scripted && !battle && !practice && !settings_preview && !loading_preview {
            save::install(&mut app);
            login::install(&mut app);
            app.add_systems(
                Last,
                diagnostics::scene.run_if(not(resource_exists::<login::Login>)),
            );
        }
    }
    longbow::install(&mut app);
    if !connected
        && (practice || battle || battle_demo || character || flag("--town-preview"))
        && (flag("--archer") || flag("--umbrella") || flag("--embroiderer"))
    {
        use character::{Character, LocalPlayer, School, WeaponId};
        let e = app.world().resource_entity::<LocalPlayer>().unwrap();
        let peak = (battle_demo || battle || practice)
            && (flag("--archer-peak") || flag("--umbrella-peak") || flag("--embroiderer-peak"));
        if battle_demo {
            let hp = if peak { 200 } else { 1 };
            app.world_mut()
                .resource_mut::<scene::Arenas>()
                .get_mut(default())
                .mobs = vec![
                enemy::Demon::new(5., 0., 180 * hp, 240),
                enemy::Demon::new(6., 0., 200 * hp, 240),
                enemy::Demon::new(7., 0., 240 * hp, 240),
            ];
        }
        let lesson = battle && flag("--lesson");
        if (battle_demo || lesson) && flag("--embroiderer") {
            if lesson {
                app.add_systems(Update, demo::lesson);
            }
            app.world_mut()
                .resource_mut::<scene::Arenas>()
                .get_mut(default())
                .mobs = demo::thread_targets();
        }
        let school = if flag("--embroiderer") {
            School::Embroiderer
        } else if flag("--umbrella") {
            School::Umbrella
        } else {
            School::Archer
        };
        let p = progression::Progress {
            school,
            level: if peak { 200 } else { 1 },
            enhancement: if peak { 100 } else { 0 },
            ..default()
        };
        let id = app.world().get::<Character>(e).unwrap().id;
        app.world_mut()
            .get_mut::<movement::Hero>(e)
            .unwrap()
            .combat
            .life = p.stats().max_life;
        app.world_mut().entity_mut(e).insert((
            Character::new(
                school,
                id,
                if school == School::Embroiderer {
                    "千丝引"
                } else if school == School::Umbrella {
                    "听雨"
                } else {
                    "逐月"
                },
                WeaponId(id.0),
            ),
            p,
        ));
    }
    terrain::install(&mut app);
    residents::install(&mut app);
    satchel::install(&mut app);
    outfit::install(&mut app);
    panels::install(&mut app);
    compass::install(&mut app);
    waypoints::install(&mut app);
    nameplates::install(&mut app);
    chime::install(&mut app);
    auto::install(&mut app);
    {
        if let Some(n) = load {
            capacity::install(&mut app, n);
        } else if background {
            auto::background::install(&mut app);
        } else if auto_preview {
            auto::preview::install(&mut app);
        } else if king {
            enemy::boss::preview::install(&mut app);
        } else if skills {
            skills_preview::install(&mut app);
        } else if bestiary {
            bestiary::install(&mut app);
        } else if benchmark {
            field_profile::install(&mut app);
        } else if ui_preview {
            #[cfg(debug_assertions)]
            demo::ui_preview(&mut app);
        } else if character {
            panels::model_preview::install(&mut app);
        } else if wardrobe {
            wardrobe_preview::install(&mut app);
        } else if service {
            save::service_preview(&mut app);
        } else if residents {
            residents::preview::install(&mut app);
        } else if field {
            expedition::install(&mut app);
        } else if journey {
            demo::journey(&mut app);
        } else if profile {
            profile::install(&mut app, launched);
        } else if (demo || battle_demo)
            && !(cfg!(debug_assertions) && connected && flag("--archer-replay"))
        {
            let mode = if battle_demo {
                demo::Recording::Battle
            } else if flip_demo {
                demo::Recording::Flip
            } else {
                demo::Recording::Movement
            };
            demo::install(&mut app, mode);
        } else if flag("--town-preview") {
            demo::tour(&mut app);
        } else if flag("--preview") {
            app.add_systems(Update, demo::preview);
        }
    }
    app.add_systems(PreStartup, diagnostics::graphics);
    diagnostics::step("加载游戏资源");
    app.run()
}

#[cfg(test)]
mod tests;
