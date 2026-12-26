use super::*;

#[test]
fn ui_route_holds_the_character_for_drag_then_releases_before_walking() {
    let mut open = None;
    let mut switches = [0; 3];
    for scene in 0..UI_SCENES.len() {
        for i in 0..FRAMES {
            if let Some(key) = ui_key(scene, i) {
                if let Some(previous) = open.take() {
                    assert_eq!(previous, key);
                } else {
                    open = Some(key);
                    if scene == 4 {
                        let index = [KeyCode::KeyP, KeyCode::KeyG, KeyCode::KeyB]
                            .iter()
                            .position(|k| *k == key)
                            .unwrap();
                        switches[index] += 1;
                    }
                }
            }
            if scene == 1 {
                assert_eq!(open, Some(KeyCode::KeyC));
            } else if scene == 3 {
                assert_eq!(open, None);
            }
        }
    }
    assert_eq!(open, None);
    assert_eq!(switches, [10; 3]);
}
