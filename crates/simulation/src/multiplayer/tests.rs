use super::*;

pub(crate) fn peer_count(data: &str) -> usize {
    let (p, _, _, _, crowd, _, _) = serde_json::from_str::<Snapshot>(data).unwrap();
    crowd.unpack(p.id).unwrap().len()
}

#[test]
fn channel_buffers_never_duplicate_repeated_snapshots() {
    let mut n = Network::default();
    let mut s = Community::default();
    let mut j = Journal::default();
    s.note("〔世界〕行者  出发");
    j.note("金币 +5".into());
    n.ingest(&s, &j, default());
    n.social = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    n.ingest(&s, &j, default());
    assert_eq!(n.logs[1].len(), 1);
    assert!(n.logs[2].is_empty());
    j.note("金币 +5".into());
    n.ingest(&s, &j, default());
    assert_eq!(n.logs[5].len(), 2);
    assert_eq!(n.arrivals, [0, 1, 0, 0, 0, 2]);
}

#[test]
fn hundred_swords_share_meshes_but_keep_independent_sockets() {
    let mut app = App::new();
    app.init_resource::<Time>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>();
    crate::outfit::install(&mut app);
    app.world_mut()
        .spawn((LocalPlayer, Progress::default(), Bag::default()));
    let spawn = |app: &mut App, id| {
        let root = app
            .world_mut()
            .spawn(Other {
                id: CharacterId(id),
                hero: Hero::default(),
                progress: Progress::default(),
                tassel: false,
                ornament: Some(crate::endgame::Honor::Ink),
                timeline: PeerTimeline::default(),
            })
            .id();
        let mut cmd = app.world_mut().commands();
        let sword = cmd.spawn((Transform::default(), ChildOf(root))).id();
        crate::outfit::bind(
            &mut cmd,
            sword,
            crate::character::School::Swordsman
                .definition()
                .mount
                .weapon,
        );
        app.world_mut().flush();
        root
    };
    let first = spawn(&mut app, 1);
    let assets = |app: &App| {
        (
            app.world().resource::<Assets<Mesh>>().len(),
            app.world().resource::<Assets<StandardMaterial>>().len(),
        )
    };
    app.update();
    let single = assets(&app);
    assert!(single.0 > 0 && single.1 > 0);
    let count = |app: &mut App| app.world_mut().query::<&Mesh3d>().iter(app.world()).count();
    let pieces = count(&mut app);
    for id in 2..=100 {
        spawn(&mut app, id);
    }
    app.update();
    assert_eq!(assets(&app), single);
    assert_eq!(count(&mut app), 100 * pieces);
    app.world_mut().get_mut::<Other>(first).unwrap().ornament = None;
    app.update();
    assert_eq!(count(&mut app), 100 * pieces - 1);
}
