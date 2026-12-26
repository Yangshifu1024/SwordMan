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

#[cfg(test)]
mod tests;
