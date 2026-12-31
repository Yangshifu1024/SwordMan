use super::*;

impl Writer {
    /// Synchronous flush, for tests: plan, execute and apply one step.
    async fn flush<'a>(
        &mut self,
        db: &MySqlPool,
        frames: impl IntoIterator<Item = &'a Update>,
        force: bool,
        change: &Settlement,
    ) -> Result<Vec<protocol::world::Command>, sqlx::Error> {
        // Only persisted fields matter here; the shared block is not stored.
        let frames: Vec<_> = frames
            .into_iter()
            .map(|f| {
                Arc::new(Update {
                    actor: f.actor,
                    epoch: f.epoch,
                    tick: f.tick,
                    ack: f.ack,
                    saved: f.saved.clone(),
                    durable: f.durable.clone(),
                    block: None,
                    data: f.data.clone(),
                })
            })
            .collect();
        let forced = if force {
            frames.iter().map(|f| f.actor).collect()
        } else {
            BTreeSet::new()
        };
        let Some(plan) = self.plan(
            &frames,
            &forced,
            change.ledger.clone(),
            change.journal.clone(),
            change.required.clone(),
            change.hosted.iter().copied().collect(),
            None,
        ) else {
            return Ok(Vec::new());
        };
        let done = execute(db, &plan, &mut Store::default()).await?;
        Ok(self.apply(&plan, &done))
    }
}

#[test]
fn only_hot_state_is_deferred_and_takeover_checks_the_committed_save() {
    let mut writer = Writer::default();
    let saved = Save {
        school: "Swordsman".into(),
        profile: "start".into(),
        gold: 10,
        xp: 1,
        level: 1,
    };
    let last = Checkpoint {
        epoch: 3,
        tick: 3,
        saved: saved.clone(),
        durable: "bag".into(),
    };
    let mut frame = Update {
        actor: 10,
        epoch: 3,
        tick: 6,
        ack: 1,
        saved: saved.clone(),
        durable: "bag".into(),
        block: None,
        data: String::new(),
    };
    frame.saved.profile = "moved".into();
    assert!(!last.due(&frame, false));
    assert!(last.due(&frame, true));
    frame.tick += u64::from(game_core::TICK_HZ);
    assert!(last.due(&frame, false));
    frame.tick = 6;
    frame.saved.gold += 1;
    assert!(last.due(&frame, false));
    frame.saved.gold -= 1;
    frame.durable = "new bag".into();
    assert!(last.due(&frame, false));
    writer.last.insert(10, last);
    let mut resumed = saved.clone();
    writer.resume(&frame, &mut resumed);
    assert_eq!(resumed, saved);
    frame.durable = "bag".into();
    writer.resume(&frame, &mut resumed);
    assert_eq!(resumed, frame.saved);
    let mut stale = saved;
    stale.xp = 9;
    writer.resume(&frame, &mut stale);
    assert_eq!(stale.profile, "start");
}

#[test]
fn no_retry_for_ambiguous_commit_or_failed_fence() {
    assert!(retryable(&sqlx::Error::PoolTimedOut));
    assert!(!retryable(&sqlx::Error::RowNotFound));
    assert!(!retryable(&sqlx::Error::Io(
        std::io::ErrorKind::ConnectionReset.into()
    )));
}

#[tokio::test]
#[ignore = "requires SWORDMAN_CHECKPOINT_TEST_URL and a disposable MySQL 8.0 database"]
async fn gold_audit_and_wallet_fences_are_atomic() -> Result<(), sqlx::Error> {
    let url = std::env::var("SWORDMAN_CHECKPOINT_TEST_URL").unwrap();
    let db = sqlx::mysql::MySqlPoolOptions::new()
        .max_connections(1)
        .after_connect(|conn, _| {
            Box::pin(async move {
                sqlx::query("SET SESSION time_zone = '+00:00', SESSION transaction_isolation = 'READ-COMMITTED'")
                    .execute(conn)
                    .await?;
                Ok(())
            })
        })
        .connect(&url)
        .await?;
    sqlx::raw_sql(
        "DROP TABLE IF EXISTS economy_events, economy, entries, characters, audit, sessions, accounts, district_community, _sqlx_migrations;
         CREATE TABLE accounts (id BIGINT PRIMARY KEY, enabled TINYINT(1) NOT NULL) ENGINE=InnoDB;
         CREATE TABLE sessions (digest VARBINARY(32) PRIMARY KEY, account BIGINT NOT NULL, expires DATETIME(6) NOT NULL) ENGINE=InnoDB;
         CREATE TABLE characters (
             id BIGINT PRIMARY KEY, account BIGINT NOT NULL, epoch INT NOT NULL,
             controller VARBINARY(32) NULL, lease_until DATETIME(6) NULL,
             world_state LONGTEXT NULL, gold BIGINT NOT NULL, level INT NOT NULL,
             xp BIGINT NOT NULL, revision BIGINT NOT NULL, updated DATETIME(6) NOT NULL,
             hosted_until DATETIME(6) NULL
         ) ENGINE=InnoDB;
         CREATE TABLE economy (shard INT PRIMARY KEY, ledger LONGTEXT NOT NULL, revision BIGINT NOT NULL) ENGINE=InnoDB;
         CREATE TABLE economy_events (id BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY, detail TEXT NOT NULL) ENGINE=InnoDB;
         INSERT INTO accounts VALUES (1, 1);
         INSERT INTO sessions VALUES (X'01', 1, DATE_ADD(UTC_TIMESTAMP(6), INTERVAL 1 HOUR));
         INSERT INTO characters VALUES (10, 1, 3, X'01', DATE_ADD(UTC_TIMESTAMP(6), INTERVAL 1 HOUR), 'initial', 10, 1, 0, 0, UTC_TIMESTAMP(6), NULL);
         INSERT INTO economy VALUES (1, 'initial', 1);",
    )
    .execute(&db)
    .await?;

    let mut writer = Writer::default();
    let mut frame = Update {
        actor: 10,
        epoch: 3,
        tick: 1,
        ack: 1,
        saved: Save {
            school: "Swordsman".into(),
            profile: "earned".into(),
            gold: 15,
            level: 1,
            xp: 0,
        },
        durable: "earned".into(),
        block: None,
        data: String::new(),
    };
    let mut change = Settlement::default();
    writer.flush(&db, [&frame], false, &change).await?;
    let note: String = sqlx::query_scalar("SELECT detail FROM economy_events")
        .fetch_one(&db)
        .await?;
    assert_eq!(note, "手动 角色10 金币 10 → 15 (+5)");

    frame.saved.gold = 5;
    frame.saved.profile = "spent".into();
    frame.tick += 1;
    // Reject the new audit row without requiring SUPER privileges or triggers.
    sqlx::query("ALTER TABLE economy_events ADD CONSTRAINT reject_new CHECK (detail NOT LIKE '%→ 5%') ENFORCED")
        .execute(&db)
        .await?;
    let failure = writer
        .flush(&db, [&frame], false, &change)
        .await
        .err()
        .unwrap();
    assert_eq!(
        failure.as_database_error().unwrap().kind(),
        sqlx::error::ErrorKind::CheckViolation
    );
    sqlx::query("ALTER TABLE economy_events DROP CHECK reject_new")
        .execute(&db)
        .await?;

    change.ledger = Some("spent".into());
    // Missing wallet, then stale ledger version. Both must undo the UPDATE.
    for required in [
        BTreeSet::from([(10, 3), (11, 1)]),
        BTreeSet::from([(10, 3)]),
    ] {
        change.required = required;
        assert!(matches!(
            writer.flush(&db, [&frame], false, &change).await,
            Err(sqlx::Error::RowNotFound)
        ));
    }
    // 新连接自己的写入与账本版本都有效，但不能替旧连接结算。
    writer.revision = 1;
    change.required = [(10, 2), (10, 3)].into();
    change.journal = vec!["交易".into()];
    assert!(matches!(
        writer.flush(&db, [&frame], false, &change).await,
        Err(sqlx::Error::RowNotFound)
    ));
    let row: (String, i64, i64, String, i64) = sqlx::query_as(
        "SELECT world_state, gold, c.revision, ledger, (SELECT COUNT(*) FROM economy_events)
         FROM characters c CROSS JOIN economy",
    )
    .fetch_one(&db)
    .await?;
    assert_eq!(row, ("earned".into(), 15, 1, "initial".into(), 1));
    assert_eq!(writer.last[&10].saved.gold, 15);
    verify_profile_fences(&db).await?;
    sqlx::raw_sql("DROP TABLE economy_events, economy, characters, sessions, accounts;")
        .execute(&db)
        .await?;
    Ok(())
}

// 与上面的隔离库测试共用临时表，避免两个测试并行建表。
async fn verify_profile_fences(db: &MySqlPool) -> Result<(), sqlx::Error> {
    let mut conn = db.acquire().await?;
    sqlx::raw_sql(
        "INSERT INTO accounts VALUES (2,0);
         INSERT INTO sessions VALUES (X'02',2,UTC_TIMESTAMP(6)+INTERVAL 1 HOUR),
                                     (X'03',1,UTC_TIMESTAMP(6)-INTERVAL 1 HOUR);
         INSERT INTO characters
         SELECT n, IF(n=15,2,1), IF(n=12,2,1),
             CASE n WHEN 15 THEN X'02' WHEN 16 THEN X'03' WHEN 17 THEN X'02' ELSE X'01' END,
             IF(n=13, UTC_TIMESTAMP(6)-INTERVAL 1 SECOND, UTC_TIMESTAMP(6)+INTERVAL 1 HOUR),
             'initial', 0,1,0,0,UTC_TIMESTAMP(6),IF(n=14,UTC_TIMESTAMP(6)+INTERVAL 1 HOUR,NULL)
         FROM (SELECT 11 n UNION ALL SELECT 12 UNION ALL SELECT 13 UNION ALL SELECT 14
               UNION ALL SELECT 15 UNION ALL SELECT 16 UNION ALL SELECT 17 UNION ALL SELECT 18) ids;"
    ).execute(&mut *conn).await?;
    let mut frames: Vec<_> = (11..=18).map(|id| frame(id, 1)).collect();
    Arc::get_mut(&mut frames[0]).unwrap().saved.profile = "甲，恢复".into();
    let mut store = Store::default();
    let valid = BTreeSet::from([11, 18]);
    // 混合批次只提交仍有控制权的两行，旧代次、过期租约、托管、停用和会话异常均不得写入。
    assert_eq!(
        commit_profiles(&mut conn, &frames, &mut store).await?,
        valid
    );
    assert!(
        commit_profiles(&mut conn, &frames[1..7], &mut store)
            .await?
            .is_empty()
    );
    let rows: Vec<(i64, String, i64)> =
        sqlx::query_as("SELECT id,world_state,revision FROM characters WHERE id>=11 ORDER BY id")
            .fetch_all(&mut *conn)
            .await?;
    assert_eq!(rows.len(), 8);
    for (id, profile, rev) in rows {
        let expected = match id {
            11 => "甲，恢复",
            18 => "start",
            _ => "initial",
        };
        assert_eq!(profile, expected);
        assert_eq!(rev, i64::from(valid.contains(&(id as u64))));
    }
    // 正常批次无须回读或二次提交。
    let two = [frames[0].clone(), frames[7].clone()];
    assert_eq!(commit_profiles(&mut conn, &two, &mut store).await?, valid);
    Ok(())
}

fn frame(actor: u64, tick: u64) -> Arc<Update> {
    Arc::new(Update {
        actor,
        epoch: 1,
        tick,
        ack: 1,
        saved: Save {
            school: "Swordsman".into(),
            profile: "start".into(),
            gold: 0,
            xp: 0,
            level: 1,
        },
        durable: "same".into(),
        block: None,
        data: String::new(),
    })
}

fn occupied_pipeline() -> Pipeline<()> {
    let db = sqlx::mysql::MySqlPoolOptions::new()
        .connect_lazy_with(sqlx::mysql::MySqlConnectOptions::new());
    let mut writer = Writer::default();
    for actor in 1..=6 {
        writer.last.insert(
            actor,
            Checkpoint {
                epoch: 1,
                tick: 0,
                saved: frame(actor, 0).saved.clone(),
                durable: "same".into(),
            },
        );
    }
    // 用一笔在途任务阻止真正发起数据库请求，分别检查暂存和执行阶段。
    let mut pipe = Pipeline::<()>::new(writer, db, tokio::runtime::Handle::current());
    pipe.inflight = Some(Inflight {
        ledger_hosted: None,
        frames: vec![],
        dirty: BTreeSet::new(),
        global: false,
        departures: vec![],
        started: Instant::now(),
    });
    pipe
}

#[tokio::test]
async fn scoped_directory_commit_holds_off_cadence_member_and_preserves_economic_barrier() {
    let mut pipe = occupied_pipeline();
    let scoped = Settlement {
        directory_wait: Some([1, 2].into()),
        ..Default::default()
    };
    let (now, _) = pipe
        .step(&[frame(1, 1), frame(3, 1)], &scoped, Some("{}".into()))
        .unwrap();
    assert_eq!(now.iter().map(|f| f.actor).collect::<Vec<_>>(), [3]);
    let staged = std::mem::take(&mut pipe.staged);
    pipe.inflight.as_mut().unwrap().dirty = staged.dirty;
    let (now, _) = pipe
        .step(&[frame(2, 2), frame(3, 2)], &Settlement::default(), None)
        .unwrap();
    assert_eq!(now.iter().map(|f| f.actor).collect::<Vec<_>>(), [3]);
    let economic = Settlement {
        ledger: Some("{}".into()),
        ..scoped
    };
    let (now, _) = pipe
        .step(&[frame(3, 3)], &economic, Some("{}".into()))
        .unwrap();
    assert!(now.is_empty() && pipe.staged.global);
}

#[test]
fn meter_renewal_holds_all_siblings_and_other_dirty_saves_but_never_weakens_trade() {
    let mut writer = Writer {
        hosted: [1].into(),
        ..Default::default()
    };
    let mut change = Settlement {
        hosted: vec![1],
        ledger: Some("{}".into()),
        meter_wait: Some([1, 2].into()),
        ..Default::default()
    };
    let mut frame = Update {
        actor: 3,
        epoch: 1,
        tick: 8,
        ack: 5,
        saved: Save {
            school: "Swordsman".into(),
            profile: "position".into(),
            gold: 0,
            xp: 0,
            level: 1,
        },
        durable: "same".into(),
        block: None,
        data: String::new(),
    };
    writer.last.insert(
        3,
        Checkpoint {
            epoch: 1,
            tick: 7,
            saved: frame.saved.clone(),
            durable: frame.durable.clone(),
        },
    );
    let barrier = |change: &Settlement| {
        Writer::ledger_barrier(
            change,
            &writer.hosted,
            &change.hosted.iter().copied().collect(),
        )
    };
    assert_eq!(barrier(&change), Some([1, 2].into()));
    assert!(!writer.needs_commit(&frame));
    frame.saved.gold += 1;
    assert!(writer.needs_commit(&frame));
    change.required.insert((3, 1));
    assert!(barrier(&change).is_none());
    change.required.clear();
    change.journal.push("成交".into());
    assert!(barrier(&change).is_none());
    change.journal.clear();
    change.hosted.push(3);
    assert!(barrier(&change).is_none());
    change.hosted.pop();
    change.meter_wait = Some([2].into());
    assert!(barrier(&change).is_none());
    change.meter_wait = None;
    assert!(barrier(&change).is_none());
}

#[tokio::test]
async fn market_waits_for_participants_and_late_readers_across_merged_steps() {
    let mut pipe = occupied_pipeline();
    pipe.inflight.as_mut().unwrap().ledger_hosted = Some(BTreeSet::new());
    let trade = Settlement {
        ledger: Some("trade".into()),
        required: [(1, 1)].into(),
        journal: vec!["挂单".into()],
        market_wait: [1, 2].into(),
        market_readers: [3].into(),
        ..Default::default()
    };
    let frames = |tick| (1..=6).map(|id| frame(id, tick)).collect::<Vec<_>>();
    let actors = |now: &[Arc<Update>]| now.iter().map(|f| f.actor).collect::<Vec<_>>();
    let (now, _) = pipe.step(&frames(1), &trade, None).unwrap();
    assert_eq!(actors(&now), [4, 5, 6]);
    // 本步只刷新市场，下一步才出帧。两笔未提交的账本都可能被读到。
    let read = Settlement {
        market_readers: [4].into(),
        ..Default::default()
    };
    pipe.step(&[], &read, None).unwrap();
    assert!(pipe.inflight.as_ref().unwrap().dirty.contains(&4));
    assert!(pipe.staged.dirty.contains(&4));
    let next = Settlement {
        ledger: Some("sale".into()),
        journal: vec!["成交".into()],
        required: [(2, 1)].into(),
        market_wait: [2, 5].into(),
        ..Default::default()
    };
    let (now, _) = pipe.step(&frames(2), &next, None).unwrap();
    assert_eq!(actors(&now), [6]);
    assert_eq!(pipe.staged.required, [(1, 1), (2, 1)].into());
    assert_eq!(pipe.staged.journal, ["挂单", "成交"]);
    assert_eq!(pipe.staged.ledger.as_deref(), Some("sale"));
    let staged = std::mem::take(&mut pipe.staged);
    pipe.inflight.as_mut().unwrap().dirty = staged.dirty;
    let (now, _) = pipe.step(&frames(3), &Settlement::default(), None).unwrap();
    assert_eq!(actors(&now), [6]);
    // 纯读也走 hot 快速路径，不能绕过在途账本。
    let read = Settlement {
        market_readers: [6].into(),
        ..Default::default()
    };
    assert!(pipe.step(&frames(4), &read, None).unwrap().0.is_empty());
    assert!(
        pipe.step(&frames(5), &Settlement::default(), None)
            .unwrap()
            .0
            .is_empty()
    );
    let plan = pipe
        .writer
        .plan(
            &frames(2),
            &BTreeSet::new(),
            staged.ledger,
            staged.journal,
            staged.required,
            BTreeSet::new(),
            None,
        )
        .unwrap();
    let failed = Finished::Full(Box::new(plan), Err(sqlx::Error::RowNotFound));
    assert!(pipe.finish(failed).is_err());
    assert_eq!(pipe.writer.revision, 0);
}

#[tokio::test]
async fn meter_and_market_merge_without_advancing_committed_host_state() {
    let mut pipe = occupied_pipeline();
    let frames = [frame(1, 1), frame(6, 1)];
    let start = Settlement {
        ledger: Some("start".into()),
        hosted: vec![1],
        meter_wait: Some([1, 2].into()),
        journal: vec!["上架".into()],
        required: [(3, 1)].into(),
        market_wait: [3, 4].into(),
        ..Default::default()
    };
    let (now, _) = pipe.step(&frames, &start, None).unwrap();
    assert_eq!(now.len(), 1);
    assert_eq!(now[0].actor, 6);
    assert_eq!(pipe.staged.dirty, [1, 2, 3, 4].into());
    let quiet = Settlement {
        hosted: vec![1],
        ..Default::default()
    };
    assert_eq!(pipe.step(&frames, &quiet, None).unwrap().0.len(), 1);
    let job = pipe.inflight.as_mut().unwrap();
    let staged = std::mem::take(&mut pipe.staged);
    job.ledger_hosted = staged.hosted;
    job.dirty = staged.dirty;
    assert_eq!(pipe.step(&frames, &quiet, None).unwrap().0.len(), 1);
    assert!(pipe.writer.hosted.is_empty());
    // 遗漏刚停托管的旧角色或必写钱包时，不能放行无关帧。
    let stop = Settlement {
        ledger: Some("stop".into()),
        meter_wait: Some([2].into()),
        ..Default::default()
    };
    assert!(pipe.step(&frames, &stop, None).unwrap().0.is_empty());
    assert!(pipe.staged.global);
    let mut incomplete = start;
    incomplete.market_wait.remove(&3);
    assert!(Writer::ledger_barrier(&incomplete, &BTreeSet::new(), &[1].into()).is_none());
}

#[tokio::test]
async fn queued_writes_recheck_personal_saves_but_keep_ledger_dependencies() {
    let mut pipe = occupied_pipeline();
    let earning = |actor| {
        let mut f = frame(actor, 2);
        Arc::get_mut(&mut f).unwrap().saved.gold = 10;
        f
    };
    let sale = Settlement {
        ledger: Some("sale".into()),
        required: [(1, 1)].into(),
        journal: vec!["成交".into()],
        market_wait: [1, 2].into(),
        ..Default::default()
    };
    let frames = [earning(1), earning(2), earning(3), frame(4, 2), earning(5)];
    pipe.inflight.as_mut().unwrap().dirty = [1, 2, 3, 4].into();
    let (now, _) = pipe.step(&frames, &sale, None).unwrap();
    assert!(now.is_empty());
    assert_eq!(pipe.staged.gameplay, [1, 2, 3, 5].into());
    // 模拟前一笔返回。1、2 仍有交易，3 已落盘，4 需要写回原值，5 有新收入。
    pipe.inflight = None;
    for id in 1..=4 {
        pipe.writer.last.get_mut(&id).unwrap().saved.gold = 10;
    }
    pipe.launch();
    assert_eq!(pipe.inflight.as_ref().unwrap().dirty, [1, 2, 4, 5].into());
    let (now, _) = pipe.step(&frames, &Settlement::default(), None).unwrap();
    assert_eq!(now.iter().map(|f| f.actor).collect::<Vec<_>>(), [3]);
}

#[tokio::test]
async fn unchanged_host_does_not_wait_for_unrelated_trade_but_renewal_does() {
    let mut pipe = occupied_pipeline();
    pipe.writer.hosted.insert(1);
    let trade = Settlement {
        ledger: Some("offer".into()),
        hosted: vec![1],
        journal: vec!["上架".into()],
        required: [(3, 1)].into(),
        market_wait: [3, 4].into(),
        ..Default::default()
    };
    let frames = [frame(1, 1), frame(3, 1), frame(4, 1), frame(6, 1)];
    let (now, _) = pipe.step(&frames, &trade, None).unwrap();
    assert_eq!(now.iter().map(|f| f.actor).collect::<Vec<_>>(), [1, 6]);
    let renewal = Settlement {
        ledger: Some("renew".into()),
        hosted: vec![1],
        meter_wait: Some([1, 2].into()),
        ..Default::default()
    };
    let (now, _) = pipe.step(&frames, &renewal, None).unwrap();
    assert_eq!(now.iter().map(|f| f.actor).collect::<Vec<_>>(), [6]);
    assert_eq!(pipe.staged.dirty, [1, 2, 3, 4].into());
}

#[test]
fn only_dense_position_batches_start_early_and_keep_the_original_deadline() {
    let mut writer = Writer::default();
    let hosted = BTreeSet::new();
    let frames: Vec<_> = (1..=80)
        .map(|id| {
            let mut f = frame(id, 57);
            writer.last.insert(
                id,
                Checkpoint {
                    epoch: f.epoch,
                    tick: 0,
                    saved: f.saved.clone(),
                    durable: f.durable.clone(),
                },
            );
            Arc::get_mut(&mut f)
                .unwrap()
                .saved
                .profile
                .push_str("moved");
            f
        })
        .collect();
    let rows = |writer: &Writer, count| {
        writer.hot_rows(frames.iter().take(count).map(AsRef::as_ref), &hosted)
    };
    assert!(rows(&writer, 47).is_empty());
    let first = rows(&writer, 80);
    assert_eq!(first.len(), 40);
    assert!(writer.last.values().all(|c| c.tick == 0));
    // 假设提前写入遗漏一行，下一批仍然要写回。
    writer.apply_hot(first.into_iter().skip(1).collect());
    assert!(rows(&writer, 80).is_empty());
    let mut frames = frames;
    for f in &mut frames {
        let f = Arc::get_mut(f).unwrap();
        f.tick = 60;
        f.saved.profile.push('2');
    }
    let second = writer.hot_rows(frames.iter().map(AsRef::as_ref), &hosted);
    assert_eq!(second.len(), 41);
    assert!(second.iter().any(|r| r.id == 1 && r.profile.ends_with('2')));
    let f = Arc::get_mut(&mut frames[1]).unwrap();
    f.saved.gold += 1;
    assert!(!writer.hot([&*f], &hosted));
    assert!(writer.needs_commit(f));
}
