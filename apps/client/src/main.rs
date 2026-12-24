#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
mod authority;
mod auto;
mod balance;
mod bestiary;
mod capacity;
mod capture;
mod character;
mod chime;
mod combat;
mod compass;
mod court;
mod demo;
mod demon;
mod endgame;
mod enemy;
mod expedition;
mod feedback;
mod field_profile;
mod hud;
mod input;
mod inventory;
#[cfg(test)]
mod isolation;
mod loading;
mod login;
mod loot;
#[cfg(target_os = "macos")]
mod metal_present;
mod movement;
mod multiplayer;
mod nameplates;
#[cfg(not(target_arch = "wasm32"))]
mod native_online;
mod outfit;
mod pacing;
mod panels;
mod profile;
mod progression;
mod quests;
mod recall;
mod residents;
mod satchel;
mod save;
mod scene;
mod services;
mod settings;
mod simulation;
mod skills;
mod skills_preview;
mod storage;
mod terrain;
mod town;
mod view;
mod wardrobe_preview;
mod waypoints;
#[cfg(target_arch = "wasm32")]
mod web;
mod wild;
#[cfg(target_os = "macos")]
mod world_pass;

use avian3d::prelude::*;
use bevy::prelude::*;

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::args().nth(1).as_deref() == Some("--world-worker") {
        // The host may shut down between the worker reading a batch and
        // publishing its last frame. Its closed output pipe ends this worker.
        if let Err(error) = authority::run()
            && error.kind() != std::io::ErrorKind::BrokenPipe
        {
            panic!("server simulation: {error}");
        }
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    let connected = std::env::args().nth(1).as_deref() == Some("--online");
    #[cfg(target_arch = "wasm32")]
    let connected = multiplayer::connected();
    let launched = web_time::Instant::now();
    // The browser has no CLI. Exclude native recording and profiling systems
    // from the linked WebAssembly module, including their embedded fixtures.
    let native = !cfg!(target_arch = "wasm32");
    let flag = |name: &str| native && std::env::args().any(|arg| arg == name);
    let tour = native
        && std::env::args()
            .skip(1)
            .any(|a| matches!(a.as_str(), "--tour" | "tour"));
    let flip_demo = flag("--flip-demo");
    let demo = flip_demo || flag("--demo");
    let battle_demo = flag("--battle-demo");
    let practice = flag("--practice");
    let battle = flag("--battle");
    let skills = flag("--skills-preview");
    let background = flag("--auto-background");
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins
            .set(bevy::pbr::PbrPlugin {
                use_gpu_instance_buffer_builder: !cfg!(target_os = "macos"),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    focused: !background,
                    name: Some("swordman".into()),
                    #[cfg(target_arch = "wasm32")]
                    canvas: Some("#game".into()),
                    #[cfg(target_arch = "wasm32")]
                    fit_canvas_to_parent: true,
                    title: if tour {
                        "SwordMan   /   地图巡览 · 临时角色".into()
                    } else {
                        "SwordMan   /   青墨镇 · 赤霞城 · 北溟关 · 天阙城".into()
                    },
                    resolution: if flag("--service-preview") && flag("--narrow") {
                        (800, 600)
                    } else if flag("--service-preview") && flag("--wide") {
                        (1512, 648)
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
        #[cfg(not(target_arch = "wasm32"))]
        native_online::install(&mut app);
    } else {
        app.add_plugins(simulation::Simulation);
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
    let field = native && expedition::requested();
    let residents = flag("--residents-preview");
    let service = flag("--service-preview") || flag("--city-preview");
    let wardrobe = flag("--wardrobe-preview");
    let character = flag("--character-preview");
    let king = flag("--king-preview");
    let bestiary = flag("--bestiary-preview");
    let benchmark = flag("--field-profile");
    let auto_preview = flag("--auto-preview");
    let load = native.then(capacity::requested).flatten();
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
        || character;
    let scripted = warm || demo || battle_demo || flag("--town-preview") || flag("--preview");
    let loading_preview = flag("--loading-preview");
    let login_preview = flag("--login-preview");
    let settings_preview = flag("--settings-preview");
    let preview = scripted || loading_preview || login_preview || settings_preview;
    if tour && (scripted || battle || practice || login_preview || settings_preview) {
        eprintln!("地图巡览请单独使用 --tour，不能同时启用演示、演武或性能采样。");
        return;
    }
    if load.is_none() && !background && preview && !profile && !benchmark && flag("--offscreen") {
        capture::install(&mut app);
    }
    settings::install(&mut app, scripted, tour);
    if !scripted || warm {
        loading::install(&mut app, launched);
    }
    if !demo && !battle_demo && !flag("--continuous") {
        pacing::install(&mut app);
    }
    // Online sessions never open the offline profile store.
    if !connected {
        if tour {
            save::install_tour(&mut app);
        } else if !scripted && !battle && !practice && !settings_preview && !loading_preview {
            save::install(&mut app);
            login::install(&mut app);
        }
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
    if native {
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
        } else if demo || battle_demo {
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
    app.run();
}

#[cfg(test)]
mod tests;
