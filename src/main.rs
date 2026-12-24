#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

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
mod loading;
mod login;
mod loot;
#[cfg(target_os = "macos")]
mod metal_present;
mod movement;
mod nameplates;
mod outfit;
mod pacing;
mod panels;
mod profile;
mod progression;
mod protocol;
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
    let launched = web_time::Instant::now();
    let tour = std::env::args()
        .skip(1)
        .any(|a| matches!(a.as_str(), "--tour" | "tour"));
    let flip_demo = std::env::args().any(|a| a == "--flip-demo");
    let demo = flip_demo || std::env::args().any(|a| a == "--demo");
    let battle_demo = std::env::args().any(|a| a == "--battle-demo");
    let practice = std::env::args().any(|a| a == "--practice");
    let battle = std::env::args().any(|a| a == "--battle");
    let skills = std::env::args().any(|a| a == "--skills-preview");
    let background = std::env::args().any(|a| a == "--auto-background");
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
                    resolution: if std::env::args().any(|a| a == "--service-preview")
                        && std::env::args().any(|a| a == "--narrow")
                    {
                        (800, 600)
                    } else if std::env::args().any(|a| a == "--service-preview")
                        && std::env::args().any(|a| a == "--wide")
                    {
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
        simulation::Simulation,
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
    if battle_demo || battle {
        *app.world_mut()
            .resource_mut::<scene::Arenas>()
            .get_mut(default()) = enemy::Arena::battle();
    } else if !demo && !practice && !skills {
        input::start_in_town(&mut app);
    }
    let profile = std::env::args().any(|a| a == "--profile");
    let journey = std::env::args().any(|a| a == "--journey-preview");
    let field = expedition::requested();
    let residents = std::env::args().any(|a| a == "--residents-preview");
    let service = std::env::args().any(|a| a == "--service-preview" || a == "--city-preview");
    let wardrobe = std::env::args().any(|a| a == "--wardrobe-preview");
    let character = std::env::args().any(|a| a == "--character-preview");
    let king = std::env::args().any(|a| a == "--king-preview");
    let bestiary = std::env::args().any(|a| a == "--bestiary-preview");
    let benchmark = std::env::args().any(|a| a == "--field-profile");
    let auto_preview = std::env::args().any(|a| a == "--auto-preview");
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
        || character;
    let scripted = warm
        || demo
        || battle_demo
        || std::env::args().any(|a| matches!(a.as_str(), "--town-preview" | "--preview"));
    let loading_preview = std::env::args().any(|a| a == "--loading-preview");
    let login_preview = std::env::args().any(|a| a == "--login-preview");
    let settings_preview = std::env::args().any(|a| a == "--settings-preview");
    let preview = scripted || loading_preview || login_preview || settings_preview;
    if tour && (scripted || battle || practice || login_preview || settings_preview) {
        eprintln!("地图巡览请单独使用 --tour，不能同时启用演示、演武或性能采样。");
        return;
    }
    if load.is_none()
        && !background
        && preview
        && !profile
        && !benchmark
        && std::env::args().any(|a| a == "--offscreen")
    {
        capture::install(&mut app);
    }
    settings::install(&mut app, scripted, tour);
    if !scripted || warm {
        loading::install(&mut app, launched);
    }
    if !demo && !battle_demo && !std::env::args().any(|a| a == "--continuous") {
        pacing::install(&mut app);
    }
    if tour {
        save::install_tour(&mut app);
    } else if !scripted && !battle && !practice && !settings_preview && !loading_preview {
        save::install(&mut app);
        login::install(&mut app);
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
    } else if std::env::args().any(|a| a == "--town-preview") {
        demo::tour(&mut app);
    } else if std::env::args().any(|a| a == "--preview") {
        app.add_systems(Update, demo::preview);
    }
    app.run();
}

#[cfg(test)]
mod tests;
