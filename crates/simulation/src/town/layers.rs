//! Both towns are prewarmed. Keep their static colliders alive, but submit
//! only the current town's visual tree and resume only its live street props.
use super::*;
use crate::residents::Resident;
use bevy::camera::visibility::VisibilitySystems;

#[derive(Component)]
pub(super) struct CityLayer(pub(super) Scene);

pub(super) fn install(app: &mut App) {
    app.add_systems(
        PostUpdate,
        show.before(VisibilitySystems::VisibilityPropagate),
    );
}

fn show(
    visit: Single<&Visit, With<LocalPlayer>>,
    mut previous: Local<Option<Scene>>,
    mut cities: Query<(&CityLayer, &mut Visibility)>,
    mut residents: Query<(&Resident, &mut Visibility), Without<CityLayer>>,
) {
    if previous.replace(visit.scene) == Some(visit.scene) {
        return;
    }
    let active = |scene| {
        if visit.scene == scene {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    for (layer, mut v) in &mut cities {
        v.set_if_neq(active(layer.0));
    }
    for (person, mut v) in &mut residents {
        v.set_if_neq(active(person.scene));
    }
}

#[cfg(test)]
mod tests;
