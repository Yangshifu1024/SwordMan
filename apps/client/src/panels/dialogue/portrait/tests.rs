use super::*;

#[test]
fn residents_have_distinct_opaque_portraits() {
    let mut art = std::collections::BTreeSet::new();
    for npc in Npc::ALL.into_iter().chain([Npc::Driver]) {
        for city in City::ALL {
            let data = draw(npc, city).data.unwrap();
            assert_eq!(data.len(), W * H * 4);
            assert!(data.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
            assert!(art.insert(data));
        }
    }
}
