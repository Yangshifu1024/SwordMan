use super::*;

async fn player(db: &MySqlPool) -> (i64, Vec<u8>) {
    let secret = auth::secret();
    let account = sqlx::query("INSERT INTO accounts(username,password_hash) VALUES(?, 'test')")
        .bind(&secret[..20])
        .execute(db)
        .await
        .unwrap()
        .last_insert_id() as i64;
    sqlx::query("INSERT INTO sessions(digest,account,expires) VALUES(?,?,DATE_ADD(UTC_TIMESTAMP(6), INTERVAL 1 HOUR))")
        .bind(auth::digest(&secret)).bind(account).execute(db).await.unwrap();
    (account, auth::digest(&secret))
}

#[tokio::test]
#[ignore = "需要 SWORDMAN_ROSTER_TEST_URL 指向隔离的 MySQL 8.0 测试库"]
async fn delete_is_owner_only_and_invalidates_tickets_before_slot_reuse() {
    let url = std::env::var("SWORDMAN_ROSTER_TEST_URL").unwrap();
    let db = crate::connect(&url).await.unwrap();
    let state = Accounts::new(db.clone(), Default::default());
    let (user, owner) = player(&db).await;
    let (_, other) = player(&db).await;
    let name = auth::secret()[..8].to_owned();
    let create_role = || {
        create(
            &state,
            &owner,
            Create {
                slot: 2,
                name: name.clone(),
                school: None,
            },
        )
    };
    let created = create_role().await.map_err(|e| e.1).unwrap();
    let id = created["id"].as_str().unwrap();
    let roles = list(&state, &owner).await.map_err(|e| e.1).unwrap();
    assert_eq!(roles[0].id, id);
    let remove = |headers, revision: &str| {
        delete(
            &state,
            headers,
            Delete {
                id: id.into(),
                revision: revision.into(),
            },
        )
    };
    assert!(remove(&other, "0").await.is_err());
    assert!(remove(&owner, "1").await.is_err());
    let ticket = play(
        &state,
        &owner,
        Select {
            id: id.into(),
            confirm: None,
        },
    )
    .await
    .map_err(|e| e.1)
    .unwrap();
    let ticket = ticket["ticket"].as_str().unwrap();
    let lease = Lease::acquire(&db, ticket, Some(owner.clone()))
        .await
        .unwrap();
    assert!(remove(&owner, "0").await.is_err());
    lease.release().await;
    sqlx::query("UPDATE characters SET hosted_until=DATE_ADD(UTC_TIMESTAMP(6), INTERVAL 5 MINUTE) WHERE id=?")
        .bind(id).execute(&db).await.unwrap();
    assert!(remove(&owner, "0").await.is_err());
    sqlx::query("UPDATE characters SET hosted_until=NULL WHERE id=?")
        .bind(id)
        .execute(&db)
        .await
        .unwrap();
    let pass = play(
        &state,
        &owner,
        Select {
            id: id.into(),
            confirm: None,
        },
    )
    .await
    .map_err(|e| e.1)
    .unwrap();
    let _ = remove(&owner, "0").await.map_err(|e| e.1).unwrap();
    let replacement = create_role().await.map_err(|e| e.1).unwrap();
    assert_ne!(replacement["id"], id);
    assert!(remove(&owner, "0").await.is_err());
    assert!(
        Lease::acquire(&db, pass["ticket"].as_str().unwrap(), Some(owner.clone()))
            .await
            .is_err()
    );
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit WHERE operator=? AND event LIKE '删除角色 %'",
    )
    .bind(user)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(count, 1);
}
