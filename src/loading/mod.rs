//! Start with a cheap 2D camera, then actually draw the starting view under
//! the chapter illustration. Virtual time stays paused during both phases.
mod landscape;
use crate::view::WorldCamera;
use bevy::{
    camera::visibility::NoFrustumCulling,
    ecs::system::SystemParam,
    light::NotShadowCaster,
    mesh::PrimitiveTopology,
    prelude::*,
    render::{
        ExtractSchedule, MainWorld, RenderApp,
        render_resource::{CachedPipelineState, PipelineCache},
        view::screenshot::{Screenshot, save_to_disk},
    },
};
use web_time::Instant;

#[derive(Resource)]
pub(crate) struct Loading {
    launch: Instant,
    last_progress: Instant,
    scene: bool,
    pipelines: usize,
    stable: usize,
    frames: usize,
    preview: bool,
    failed: bool,
}

#[derive(Component)]
struct WarmEffect;

// Exercise both vertex-colour effect pipelines under the existing cover.
// Zero area and zero alpha keep the probes invisible even at a camera cut.
fn effects(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let probe = meshes.add(
        Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![Vec3::ZERO; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![Vec3::Y; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0_f32; 4]; 3]),
    );
    for alpha_mode in [AlphaMode::Blend, AlphaMode::Add] {
        cmd.spawn((
            WarmEffect,
            NoFrustumCulling,
            NotShadowCaster,
            Mesh3d(probe.clone()),
            MeshMaterial3d(mats.add(StandardMaterial {
                unlit: true,
                cull_mode: None,
                alpha_mode,
                ..default()
            })),
        ));
    }
}

#[derive(Component)]
struct Cover;
#[derive(Component)]
struct Fill;
#[derive(Component)]
struct Status(bool);

pub fn install(app: &mut App, launch: Instant) {
    let preview = std::env::args().any(|s| s == "--loading-preview");
    app.insert_resource(Loading {
        launch,
        last_progress: launch,
        scene: false,
        pipelines: 0,
        stable: 0,
        frames: 0,
        preview,
        failed: false,
    })
    .add_systems(PostStartup, (begin, effects))
    .add_systems(Update, advance.run_if(resource_exists::<Loading>));
    app.sub_app_mut(RenderApp)
        .add_systems(ExtractSchedule, report);
    if preview {
        app.add_systems(Update, preview_exit.run_if(not(resource_exists::<Loading>)));
    }
}

fn begin(
    mut cmd: Commands,
    mut clock: ResMut<Time<Virtual>>,
    mut world: Single<&mut Camera, With<WorldCamera>>,
) {
    clock.pause();
    world.is_active = false;
    cmd.spawn((Camera2d, Msaa::Off, IsDefaultUiCamera));
}

impl Loading {
    fn rendered(&mut self, count: usize, ready: bool) {
        // Compiling the world shaders on a slow adapter can outlast the UI
        // warm-up. Only a new pipeline or stage restarts the stall watchdog.
        if count > self.pipelines {
            self.last_progress = Instant::now();
        }
        self.frames += 1;
        self.stable = if ready && count > 0 && count == self.pipelines {
            self.stable + 1
        } else {
            0
        };
        self.pipelines = count;
    }
}

// Extract sees the *previous* render frame. A pipeline can appear several
// frames after the mesh that needs it, so a single empty queue is insufficient.
fn report(mut main: ResMut<MainWorld>, cache: Res<PipelineCache>) {
    let Some(mut boot) = main.get_resource_mut::<Loading>() else {
        return;
    };
    let ready = cache.waiting_pipelines().next().is_none()
        && cache
            .pipelines()
            .all(|p| matches!(p.state, CachedPipelineState::Ok(_)));
    boot.rendered(cache.pipelines().count(), ready);
}

#[derive(SystemParam)]
struct WarmScene<'w, 's> {
    assets: Res<'w, AssetServer>,
    meshes: Query<'w, 's, &'static Mesh3d>,
    probes: Query<'w, 's, Entity, With<WarmEffect>>,
    grip: Query<'w, 's, (), With<crate::feedback::Grip>>,
    world: Single<
        'w,
        's,
        (
            &'static mut Camera,
            &'static bevy::camera::visibility::VisibleEntities,
        ),
        With<WorldCamera>,
    >,
}

#[derive(SystemParam)]
struct LoadingScreen<'w, 's> {
    camera: Query<'w, 's, Entity, With<Camera2d>>,
    cover: Single<'w, 's, Entity, With<Cover>>,
    bar: Single<'w, 's, &'static mut Node, With<Fill>>,
    label: Single<'w, 's, (&'static mut Text, &'static Status)>,
}

fn advance(
    mut cmd: Commands,
    mut boot: ResMut<Loading>,
    mut scene: WarmScene,
    mut clock: ResMut<Time<Virtual>>,
    mut screen: LoadingScreen,
    (keys, login): (Res<ButtonInput<KeyCode>>, Option<Res<crate::login::Login>>),
    mut exit: MessageWriter<AppExit>,
) {
    let (world, visible) = &mut *scene.world;
    let world_visible = visible
        .iter(std::any::TypeId::of::<Mesh3d>())
        .any(|id| !scene.probes.contains(*id));
    let models = !scene.grip.is_empty()
        && scene.meshes.iter().all(|mesh| {
            mesh.0.path().is_none() || scene.assets.is_loaded_with_dependencies(mesh.0.id())
        });
    let (text, Status(zh)) = &mut *screen.label;
    let mut update = |cn: &str, en: &str, pct: f32| {
        let caption = if *zh { cn } else { en };
        if text.0 != caption {
            text.0 = caption.to_owned();
        }
        if screen.bar.width != percent(pct) {
            screen.bar.width = percent(pct);
        }
    };
    if boot.last_progress.elapsed().as_secs() >= 30
        && (!models || boot.stable == 0 || (boot.scene && !world_visible))
    {
        if !boot.failed {
            error!(
                "Startup stalled: models={models}, pipelines={}, scene={}",
                boot.pipelines, boot.scene
            );
            boot.failed = true;
        }
        update(
            "加载超时   ·   Esc 退出",
            "Loading timed out   /   Esc to quit",
            40.,
        );
        if (login.is_none() && keys.just_pressed(KeyCode::Escape)) || boot.preview {
            exit.write(AppExit::error());
        }
        return;
    }
    if !boot.scene {
        if !models || boot.stable < 2 {
            return;
        }
        cmd.entity(screen.camera.single().unwrap()).despawn();
        world.is_active = true;
        boot.scene = true;
        boot.last_progress = Instant::now();
        boot.stable = 0;
        update("正在点亮山河", "Preparing light and shadow", 55.);
        eprintln!(
            "loading: models ready at {} ms, {} UI pipelines",
            boot.launch.elapsed().as_millis(),
            boot.pipelines
        );
        return;
    }
    if !world_visible {
        boot.stable = 0;
        return;
    }
    if !models || boot.stable < 2 {
        return;
    }
    if boot.stable < 5 {
        update("正在布置场景", "Preparing scenery", 84.);
        if boot.preview && boot.stable == 2 {
            cmd.spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/loading.png"));
        }
    } else if boot.stable == 5 {
        update("即将启程", "Ready", 100.);
    } else {
        eprintln!(
            "loading: playable at {} ms, {} frames, {} pipelines",
            boot.launch.elapsed().as_millis(),
            boot.frames,
            boot.pipelines
        );
        for probe in &scene.probes {
            cmd.entity(probe).despawn();
        }
        cmd.entity(*screen.cover).despawn();
        cmd.remove_resource::<Loading>();
        clock.unpause();
    }
}

fn preview_exit(
    mut frames: Local<u32>,
    mut cmd: Commands,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    *frames += 1;
    if *frames == 20 {
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk("target/after-loading.png"));
    }
    if *frames > 25 && pending.is_empty() {
        exit.write(AppExit::Success);
    }
}

pub(crate) fn spawn(
    cmd: &mut Commands,
    images: &mut Assets<Image>,
    font: Option<Handle<Font>>,
    town: bool,
) {
    let zh = font.is_some();
    let gold = Color::srgb_u8(255, 206, 130);
    let paper = Color::srgb_u8(255, 245, 217);
    let jade = Color::srgb_u8(156, 218, 205);
    let at = |y: f32| Node {
        position_type: PositionType::Absolute,
        top: percent(y),
        ..default()
    };
    let text = |cn: &str, en: &str, y: f32, size: f32, color: Color| {
        (
            at(y),
            Text::new(if zh { cn } else { en }),
            TextLayout::no_wrap(),
            TextFont::from_font_size(size).with_font(font.clone().unwrap_or_default()),
            TextColor(color),
            TextShadow {
                offset: Vec2::new(0., 2.),
                color: Color::srgba(0., 0.05, 0.12, 0.55),
            },
        )
    };
    cmd.spawn((
        Cover,
        GlobalZIndex(500),
        ImageNode::new(images.add(landscape::chapter())),
        BackgroundColor(Color::srgb_u8(8, 28, 45)),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..default()
        },
    ))
    .with_children(|ui| {
        let (chapter, en, name, roman) = if town {
            (
                "第  一  章",
                "CHAPTER  I",
                "青 墨 镇",
                "Q I N G M O    T O W N",
            )
        } else {
            (
                "演  武  场",
                "TRAINING",
                "青 岚 庭",
                "Q I N G L A N    C O U R T",
            )
        };
        ui.spawn(text(chapter, en, 6.8, 16., gold));
        ui.spawn(text(
            name,
            if town { "Qingmo Town" } else { "Qinglan Court" },
            11.,
            if zh { 53. } else { 43. },
            paper,
        ));
        if zh {
            ui.spawn(text(roman, roman, 22., 12., jade));
        }
        ui.spawn((
            Status(zh),
            text(
                "正在载入角色与建筑",
                "Loading hero and buildings",
                84.,
                16.,
                paper,
            ),
        ));
        ui.spawn((
            Node {
                width: percent(30),
                height: px(3),
                ..at(90.)
            },
            BackgroundColor(Color::srgb_u8(38, 75, 85)),
        ))
        .with_child((
            Fill,
            Node {
                width: percent(18),
                height: percent(100),
                ..default()
            },
            BackgroundColor(gold),
        ));
    });
}

#[test]
fn new_or_unfinished_pipelines_reset_readiness() {
    let mut boot = Loading {
        launch: Instant::now(),
        last_progress: Instant::now() - std::time::Duration::from_secs(31),
        scene: true,
        pipelines: 0,
        stable: 0,
        frames: 0,
        preview: false,
        failed: false,
    };
    boot.rendered(0, true);
    assert_eq!(boot.stable, 0);
    assert!(boot.last_progress.elapsed().as_secs() >= 30);
    boot.rendered(4, true);
    let last_progress = boot.last_progress;
    assert!(last_progress >= boot.launch);
    boot.rendered(4, true);
    assert_eq!(boot.last_progress, last_progress);
    assert_eq!(boot.stable, 1);
    boot.rendered(5, true);
    assert_eq!(boot.stable, 0);
    boot.rendered(5, true);
    boot.rendered(5, false);
    assert_eq!(boot.stable, 0);
}
