//! Sculta assets and their existing gameplay footprints. The GLBs carry only
//! the visible surfaces. Avian never infers collision from projecting eaves.
use super::*;
#[cfg(not(headless))]
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Model {
    Inn,
    Tower,
    Smithy,
    Kiln,
    Anvil,
    Rack,
}

#[cfg(not(headless))]
impl Model {
    fn asset(self) -> (&'static str, &'static [u8]) {
        macro_rules! glb {
            ($path:literal) => {
                (
                    concat!("swordman/environment/", $path, ".glb"),
                    include_bytes!(concat!(
                        "../../../../assets/models/environment/",
                        $path,
                        ".glb"
                    )),
                )
            };
        }
        match self {
            Self::Inn => glb!("buildings/tingyu-inn"),
            Self::Tower => glb!("buildings/wangshui-tower"),
            Self::Smithy => glb!("buildings/mingtie-forge"),
            Self::Kiln => glb!("kit/kiln"),
            Self::Anvil => glb!("kit/anvil"),
            Self::Rack => glb!("kit/rack"),
        }
    }

    // Visibility bounds are deliberately independent of traversal bounds.
    fn visual_extent(self) -> Vec3 {
        match self {
            Self::Inn => vec3(14.66, 10.7, 9.68),
            Self::Tower => vec3(10.31, 14.49, 5.37),
            Self::Smithy => vec3(14.43, 6.24, 9.2),
            Self::Kiln => vec3(3.7, 6., 3.06),
            Self::Anvil => vec3(1.84, 1.19, 0.97),
            Self::Rack => vec3(3.78, 2.10, 0.56),
        }
    }
}

#[cfg(not(headless))]
pub(super) fn register(registry: &EmbeddedAssetRegistry) {
    use Model::*;
    for model in [Inn, Tower, Smithy, Kiln, Anvil, Rack] {
        let (path, bytes) = model.asset();
        let source = Path::new("assets/models").join(path.strip_prefix("swordman/").unwrap());
        registry.insert_asset(source, Path::new(path), bytes);
    }
}

impl Town {
    pub(super) fn landmark(&mut self, model: Model, p: Vec3) {
        match model {
            Model::Inn => self.solid(p, 12.6, 9., 7.6),
            Model::Smithy => self.solid(p, 12.7, 9., 7.),
            Model::Kiln => self.solid(p, 3.7, 5., 2.9),
            Model::Anvil => self.solid(p, 1.81, 1.18, 0.97),
            Model::Rack => self.solid(p, 3.76, 1.96, 0.57),
            // The north wall already closes the gate.
            Model::Tower => {}
        }
        self.models.push((model, p));
    }
    #[cfg(not(headless))]
    pub(super) fn spawn_models(
        &self,
        cmd: &mut Commands,
        assets: &AssetServer,
        mat: &Handle<StandardMaterial>,
        root: Entity,
    ) {
        for &(model, pos) in &self.models {
            let (path, _) = model.asset();
            let primitive = GltfAssetLabel::Primitive {
                mesh: 0,
                primitive: 0,
            };
            let handle = assets.load(primitive.from_asset(format!("embedded://{path}")));
            let half = model.visual_extent() * 0.5;
            cmd.spawn((
                ChildOf(root),
                Name::new(path),
                Mesh3d(handle),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(ORIGIN + pos),
                Cover::town(pos, half),
            ));
        }
    }
}

#[test]
fn landmarks_keep_the_original_traversal_bounds() {
    let town = Town::landscape();
    // Visual overhang, roof height and storey count must never resize these.
    let footprints = [
        (Model::Inn, at(-11.9, 42.1), vec3(12.6, 9., 7.6)),
        (Model::Smithy, at(-48., -13.), vec3(12.7, 9., 7.)),
        (Model::Kiln, at(-52., -6.72), vec3(3.7, 5., 2.9)),
        (Model::Anvil, at(-46., -5.8), vec3(1.81, 1.18, 0.97)),
        (Model::Rack, at(-39., -6.), vec3(3.76, 1.96, 0.57)),
        (Model::Rack, at(-39., 5.8), vec3(3.76, 1.96, 0.57)),
    ];
    for (model, pos, size) in footprints {
        assert!(town.models.contains(&(model, pos)));
        assert!(town.blocks.contains(&(pos + y(size.y * 0.5), size, 0.)));
    }
    assert!(town.models.contains(&(Model::Tower, at(0., -56.))));
    assert!(
        town.blocks
            .contains(&(vec3(4., 12., -56.), vec3(160., 24., 1.6), 0.))
    );
    assert!(!town.blocks.iter().any(|(p, _, _)| p.xz() == vec2(0., -56.)));
    assert_eq!(town.models.len(), footprints.len() + 1);
}
