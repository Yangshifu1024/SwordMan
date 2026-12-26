use super::*;
use crate::input::SlotInput;
use bevy::mesh::VertexAttributeValues;
use serde_json::json;

#[test]
fn embroiderer_grips_follow_each_action_in_eight_directions() {
    for air in [false, true] {
        for tier in 0..=6 {
            let mut h = Hero::default();
            h.grounded = !air;
            let school = School::Embroiderer;
            let p = Progress {
                school,
                level: (30 * tier).max(1),
                ..default()
            };
            let mut seen = [false; 5];
            for step in 0..80 {
                let mut input = [SlotInput::default(); 3];
                input[0].held = step < 41;
                input[1].pressed = step == 42;
                input[2].pressed = step == 58;
                h.combat.read(input, air, school.definition().slots);
                if step == 58 {
                    h.combat
                        .silk
                        .as_mut()
                        .unwrap()
                        .pins
                        .push((Demon::new(2., 0., 100, 0).id(), 180));
                }
                h.combat.begin_for(school, air, &p, false);
                let action = h.combat.silk.as_ref().unwrap().action.unwrap();
                seen[usize::from(if action.slot == 0 {
                    action.index
                } else {
                    action.slot + 2
                })] = true;
                let rig = Rig::sample(&h);
                for heading in 0..8 {
                    let yaw = Quat::from_rotation_y(heading as f32 * TAU / 8.);
                    let tip = yaw * rig.needle_tip;
                    let eye = yaw * rig.thread_eye();
                    assert!((tip.distance(yaw * rig.needle_grip) - 0.22).abs() < 1e-5);
                    assert!((eye.distance(yaw * rig.rim(0., 0.)) - 0.19).abs() < 1e-5);
                    assert!(eye.y > 0.22 && tip.y > 0.22);
                }
            }
            assert!(seen.into_iter().all(|b| b));
        }
    }
}

// Optional inspection asset, baked from the exact same vertex streams as the game.
// Animation and weapon attachments remain procedural at runtime.
#[test]
fn embroiderer_bake_for_review() {
    let mesh = body(
        &Hero::default(),
        &Progress {
            school: School::Embroiderer,
            level: 200,
            enhancement: 100,
            ..default()
        },
        true,
    );
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!()
    };
    let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
    else {
        panic!()
    };
    let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
    else {
        panic!()
    };
    let n = positions.len();
    assert_eq!(normals.len(), n);
    assert_eq!(colors.len(), n);
    assert!(normals.iter().flatten().all(|v| v.is_finite()));
    let Some(root) = std::env::var_os("SWORDMAN_RECORD_SILK") else {
        return;
    };
    let (min, max) = positions
        .iter()
        .fold((Vec3::MAX, Vec3::MIN), |(min, max), &pt| {
            (min.min(Vec3::from_array(pt)), max.max(Vec3::from_array(pt)))
        });
    let mut header = serde_json::to_vec(&json!({
        "asset":{"version":"2.0","generator":"SwordMan"},
        "scene":0, "scenes":[{"nodes":[0]}],"nodes":[{"name":"千丝引","mesh":0}],
        "materials":[{"doubleSided":true,"pbrMetallicRoughness":{"metallicFactor":0,"roughnessFactor":0.78}}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1,"COLOR_0":2},"material":0}]}],
        "buffers":[{"byteLength":40*n}],
        "bufferViews":[{"buffer":0,"byteLength":12*n},{"buffer":0,"byteOffset":12*n,"byteLength":12*n},
           {"buffer":0,"byteOffset":24*n,"byteLength":16*n}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":n,"type":"VEC3","min":min.to_array(),"max":max.to_array()},
           {"bufferView":1,"componentType":5126,"count":n,"type":"VEC3"},
           {"bufferView":2,"componentType":5126,"count":n,"type":"VEC4"}]
    })).unwrap();
    header.resize(header.len().next_multiple_of(4), b' ');
    let mut glb = b"glTF".to_vec();
    for size in [2, 28 + header.len() + 40 * n, header.len()] {
        glb.extend((size as u32).to_le_bytes());
    }
    glb.extend(b"JSON");
    glb.extend(header);
    glb.extend((40 * n as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    for f in positions
        .iter()
        .flatten()
        .chain(normals.iter().flatten())
        .chain(colors.iter().flatten())
    {
        glb.extend(f.to_le_bytes());
    }
    std::fs::write(std::path::Path::new(&root).join("qiansiyin.glb"), glb).unwrap();
}
