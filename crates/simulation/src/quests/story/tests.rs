use super::*;
use crate::{
    input::{Actions, Travel},
    movement::Hero,
    progression::Progress,
    scene::{Arenas, Scene},
    town::Visit,
};

#[test]
fn observations_use_the_live_landmarks_without_affecting_rewards_or_travel() {
    let mut arenas = Arenas::default();
    let mut q = Quests::default();
    q.refresh(15);
    let original = q.clone();
    for region in [Region::Pine, Region::Reed, Region::Gorge] {
        let mut seen = 0;
        for &(name, point) in crate::terrain::stops(region) {
            let Some((label, text)) = q.discovery(region, point) else {
                continue;
            };
            assert_eq!(name, label);
            seen += 1;
            let mut hero = Hero::field(region, point);
            let scene = Scene::Field(region);
            let mut visit = Visit {
                scene,
                ..Default::default()
            };
            let read = Actions {
                travel: Some(Travel::Interact),
                ..Default::default()
            };
            for _ in 0..2 {
                visit.travel(&read, &q, &Progress::default(), &mut hero, &mut arenas);
                assert_eq!(hero.recall.notice.take(), Some(text));
                assert!(!visit.reading && !visit.map);
                assert_eq!(visit.scene, scene);
            }
            hero.launch(8.);
            visit.travel(&read, &q, &Progress::default(), &mut hero, &mut arenas);
            assert!(hero.recall.notice.is_none());
        }
        assert_eq!(seen, 3, "{region:?}");
        assert!(q.discovery(region, region.entry()).is_none());
    }
    assert_eq!(q, original);
}
