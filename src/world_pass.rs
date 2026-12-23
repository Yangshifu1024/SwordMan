//! Keep MSAA colour and depth live through all three phases on tile-based GPUs.
//! Resolving after the opaque phase would write an image we immediately replace.
use crate::view::WorldCamera;
use bevy::{
    camera::MainPassResolutionOverride,
    core_pipeline::{
        core_3d::{
            AlphaMask3d, Opaque3d, Transparent3d, main_opaque_pass_3d, main_transparent_pass_3d,
        },
        oit::OrderIndependentTransparencySettings,
        schedule::{Core3d, Core3dSystems},
        skybox::SkyboxPipelineId,
    },
    ecs::schedule::ScheduleCleanupPolicy,
    pbr::{ExtractedAtmosphere, ScreenSpaceTransmission},
    prelude::*,
    render::{
        RenderApp,
        camera::ExtractedCamera,
        diagnostic::RecordDiagnostics,
        extract_component::ExtractComponentPlugin,
        render_phase::{ViewBinnedRenderPhases, ViewSortedRenderPhases},
        render_resource::{RenderPassDescriptor, StoreOp},
        renderer::{CurrentView, RenderContext, ViewQuery},
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget},
    },
};

pub(crate) fn install(app: &mut App) {
    app.add_plugins(ExtractComponentPlugin::<WorldCamera>::default());
    let render = app.sub_app_mut(RenderApp);
    // Preserve the ordering edges from Bevy's render plugins to the original
    // system sets. Re-register both passes verbatim for all other views.
    let policy = ScheduleCleanupPolicy::RemoveSystemsOnly;
    assert_eq!(
        render
            .remove_systems_in_set(Core3d, main_opaque_pass_3d, policy)
            .unwrap(),
        1
    );
    assert_eq!(
        render
            .remove_systems_in_set(Core3d, main_transparent_pass_3d, policy)
            .unwrap(),
        1
    );
    render.add_systems(
        Core3d,
        (
            (
                main_opaque_pass_3d.run_if(not(merge)),
                main_transparent_pass_3d.run_if(not(merge)),
            )
                .chain(),
            draw.run_if(merge),
        )
            .in_set(Core3dSystems::MainPass),
    );
}

// No scene colour consumers between phases. Keep the stock path for the
// wardrobe camera, custom viewports, non-MSAA modes and any such consumer.
type ForwardWorld = (
    With<WorldCamera>,
    With<ViewDepthStencilTexture>,
    Without<ScreenSpaceTransmission>,
    Without<ExtractedAtmosphere>,
    Without<OrderIndependentTransparencySettings>,
    Without<SkyboxPipelineId>,
    Without<MainPassResolutionOverride>,
);

fn merge(
    id: Res<CurrentView>,
    views: Query<(&ExtractedView, &ExtractedCamera, &ViewTarget), ForwardWorld>,
    transparent: Res<ViewSortedRenderPhases<Transparent3d>>,
) -> bool {
    let Ok((view, camera, target)) = views.get(id.0) else {
        return false;
    };
    camera.viewport.is_none()
        && target.sampled_main_texture().is_some()
        && transparent
            .get(&view.retained_view_entity)
            .is_some_and(|phase| !phase.items.is_empty())
}

fn draw(
    world: &World,
    view: ViewQuery<(&ExtractedView, &ViewTarget, &ViewDepthStencilTexture)>,
    opaque: Res<ViewBinnedRenderPhases<Opaque3d>>,
    masks: Res<ViewBinnedRenderPhases<AlphaMask3d>>,
    transparent: Res<ViewSortedRenderPhases<Transparent3d>>,
    mut ctx: RenderContext,
) {
    debug_once!("world_msaa active");
    let id = view.entity();
    let (view, target, depth) = view.into_inner();
    let key = &view.retained_view_entity;
    let diagnostics = ctx.diagnostic_recorder();
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("world_msaa"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        ..default()
    });
    let diagnostics = diagnostics.as_deref();
    let span = diagnostics.pass_span(&mut pass, "world_msaa");
    if let Some(phase) = opaque.get(key)
        && !phase.is_empty()
        && let Err(e) = phase.render(&mut pass, world, id)
    {
        error!("Opaque world geometry: {e:?}");
    }
    if let Some(phase) = masks.get(key)
        && !phase.is_empty()
        && let Err(e) = phase.render(&mut pass, world, id)
    {
        error!("Alpha-masked world geometry: {e:?}");
    }
    if let Err(e) = transparent[key].render(&mut pass, world, id) {
        error!("Transparent world geometry: {e:?}");
    }
    span.end(&mut pass);
}
