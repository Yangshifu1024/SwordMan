use super::*;

impl Writer {
    /// Synchronous flush, for tests: plan, execute and apply one step.
    async fn flush<'a>(
        &mut self,
        db: &sqlx::PgPool,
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
        let done = execute(db, &plan).await?;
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
#[ignore = "requires SWORDMAN_CHECKPOINT_TEST_URL and PostgreSQL temporary tables"]
async fn gold_audit_and_wallet_fences_are_atomic() -> Result<(), sqlx::Error> {
    // No persistent objects. Restrict every connection, including replacements,
    // to its temporary schema. A lost test connection must fail closed.
    let db = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|conn, _| {
            Box::pin(async move {
                sqlx::query("SET search_path TO pg_temp")
                    .execute(conn)
                    .await?;
                Ok(())
            })
        })
        .connect(&std::env::var("SWORDMAN_CHECKPOINT_TEST_URL").unwrap())
        .await?;
    sqlx::raw_sql("
        CREATE TEMP TABLE accounts(id bigint, enabled boolean);
        CREATE TEMP TABLE sessions(digest text, expires timestamptz);
        CREATE TEMP TABLE characters(id bigint, account bigint, epoch int, controller text,
            lease_until timestamptz, world_state text, gold bigint, level int, xp bigint,
            revision bigint, updated timestamptz, hosted_until timestamptz);
        CREATE TEMP TABLE economy(shard int, ledger text, revision bigint);
        CREATE TEMP TABLE economy_events(detail text NOT NULL);
        INSERT INTO accounts VALUES(1,true);
        INSERT INTO sessions VALUES('test',now()+interval '1 hour');
        INSERT INTO characters VALUES(10,1,3,'test',now()+interval '1 hour','initial',10,1,0,0,now(),NULL);
        INSERT INTO economy VALUES(1,'initial',1);
    ").execute(&db).await?;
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
    sqlx::query("ALTER TABLE economy_events ADD CONSTRAINT reject_new CHECK(false) NOT VALID")
        .execute(&db)
        .await?;
    let failure = writer
        .flush(&db, [&frame], false, &change)
        .await
        .err()
        .unwrap();
    assert_eq!(
        failure.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    sqlx::query("ALTER TABLE economy_events DROP CONSTRAINT reject_new")
        .execute(&db)
        .await?;
    change.ledger = Some("spent".into());
    // Missing wallet, then stale ledger version. Both must undo the UPDATE.
    for required in [vec![10, 11], vec![10]] {
        change.required = required;
        assert!(matches!(
            writer.flush(&db, [&frame], false, &change).await,
            Err(sqlx::Error::RowNotFound)
        ));
    }
    let row: (String, i64, i64, String, i64) = sqlx::query_as(
        "SELECT world_state,gold,c.revision,ledger,(SELECT count(*) FROM economy_events)
         FROM characters c CROSS JOIN economy",
    )
    .fetch_one(&db)
    .await?;
    assert_eq!(row, ("earned".into(), 15, 1, "initial".into(), 1));
    assert_eq!(writer.last[&10].saved.gold, 15);
    Ok(())
}
