#[cfg(test)]
pub(crate) fn peer_count(data: &str) -> usize {
    let (p, _, _, _, crowd, _, _) = serde_json::from_str::<Snapshot>(data).unwrap();
    crowd.unpack(p.id).unwrap().len()
}

fn animate(
    time: Res<Time<Real>>,
    net: Res<Network>,
    mut local: Single<&mut Hero, With<LocalPlayer>>,
    mut peers: Query<&mut Other>,
) {
    if net.epoch == 0 {
        return;
    }
    let [x, z] = net.previous.0;
    let dir = vec2(x as f32, z as f32).normalize_or_zero();
    local.animate_network(time.delta_secs(), Some(dir));
    for mut peer in &mut peers {
        peer.hero.animate_network(time.delta_secs(), None);
    }
}

impl Network {
    pub fn restock_pending(&self) -> bool {
        self.refill.is_some() || self.waiting.is_some()
    }
    pub fn restock(&mut self, order: Order, gold: u64) {
        self.refill = Some((order, gold));
    }
}

impl Network {
    fn ingest(&mut self, s: &Community, j: &Journal) {
        if self.social.party.first() != s.party.first() {
            self.logs[2].clear()
        }
        if self.social.roster.guild != s.roster.guild {
            self.logs[4].clear()
        }
        let count = if s.serial < self.social.serial {
            s.serial
        } else {
            s.serial - self.social.serial
        };
        for line in s.messages.iter().rev().take(count as usize).rev() {
            let Some(channel) = ["〔附近", "〔世界", "〔队伍", "〔私聊", "〔公会"]
                .iter()
                .position(|tag| line.starts_with(tag))
            else {
                continue;
            };
            if channel == 2 && s.party.is_empty() {
                continue;
            }
            self.logs[channel].push_back(line.clone());
        }
        let count = if j.serial < self.seen_info {
            j.serial
        } else {
            j.serial - self.seen_info
        };
        self.logs[5].extend(j.lines.iter().rev().take(count as usize).rev().cloned());
        self.seen_info = j.serial;
        for log in &mut self.logs {
            while log.len() > 100 {
                log.pop_front();
            }
        }
    }
    pub(crate) fn hosting_panel(&mut self) {
        self.show_host = true;
    }
}

#[test]
fn channel_buffers_never_duplicate_repeated_snapshots() {
    let mut n = Network::default();
    let mut s = Community::default();
    let mut j = Journal::default();
    s.note("〔世界〕行者  出发");
    j.note("金币 +5".into());
    n.ingest(&s, &j);
    n.social = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    n.ingest(&s, &j);
    assert_eq!(n.logs[1].len(), 1);
    assert!(n.logs[2].is_empty());
    j.note("金币 +5".into());
    n.ingest(&s, &j);
    assert_eq!(n.logs[5].len(), 2);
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
            })
            .id();
        let mut cmd = app.world_mut().commands();
        let sword = cmd.spawn((Transform::default(), ChildOf(root))).id();
        crate::outfit::bind(
            &mut cmd,
            sword,
            crate::character::School::Swordsman.definition().sword,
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
