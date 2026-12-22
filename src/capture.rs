//! Opt-in screenshot path for a covered or sleeping display. Keep logical
//! points, render resolution, all UI and the character's own target intact.
//! Never enabled for performance measurements or ordinary gameplay.
use bevy::{
    camera::{ImageRenderTarget, RenderTarget},
    prelude::*,
    render::{
        render_resource::{TextureFormat, TextureUsages},
        view::screenshot::Screenshot,
    },
    winit::{UpdateMode, WinitSettings},
};

#[derive(Resource)]
struct Output(ImageRenderTarget);

pub fn install(app: &mut App) {
    app.add_systems(PostStartup, setup)
        .add_systems(First, select)
        .add_systems(Last, redirect);
}
fn setup(
    mut cmd: Commands,
    window: Single<&Window>,
    mut images: ResMut<Assets<Image>>,
    mut mode: ResMut<WinitSettings>,
) {
    let size = window.resolution.physical_size();
    let mut surface =
        Image::new_target_texture(size.x, size.y, TextureFormat::Bgra8UnormSrgb, None);
    surface.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    mode.unfocused_mode = UpdateMode::Continuous;
    cmd.insert_resource(Output(ImageRenderTarget {
        handle: images.add(surface),
        scale_factor: window.resolution.scale_factor(),
    }));
}
fn select(
    mut cmd: Commands,
    out: Res<Output>,
    mut cameras: Query<(Entity, &Camera, &mut RenderTarget, Has<IsDefaultUiCamera>)>,
) {
    for (entity, camera, mut target, ui) in &mut cameras {
        if matches!(*target, RenderTarget::Window(_)) {
            *target = RenderTarget::Image(out.0.clone());
        }
        if camera.is_active
            && !ui
            && matches!(&*target,RenderTarget::Image(i) if i.handle==out.0.handle)
        {
            cmd.entity(entity).insert(IsDefaultUiCamera);
        }
    }
}
fn redirect(out: Res<Output>, mut shots: Query<&mut Screenshot>) {
    for mut shot in &mut shots {
        if matches!(shot.0, RenderTarget::Window(_)) {
            shot.0 = RenderTarget::Image(out.0.clone());
        }
    }
}
