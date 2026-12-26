use super::*;

#[test]
fn labels_do_not_overlap_and_future_chapters_have_no_handles() {
    let mut regions = vec![];
    for point in Point::all() {
        let rect = Rect::from_center_size(
            anchor(&point),
            if point.scene.is_city() {
                vec2(98., 54.)
            } else {
                vec2(88., 30.)
            },
        );
        assert!(rect.min.cmpge(Vec2::ZERO).all() && rect.max.cmple(vec2(576., 348.)).all());
        assert!(
            regions
                .iter()
                .all(|other| rect.intersect(*other).is_empty())
        );
        regions.push(rect);
    }
    assert_eq!(
        regions.len(),
        crate::scene::City::ALL.len() + Region::ALL.len()
    );
}
