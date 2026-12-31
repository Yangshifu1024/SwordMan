//! 会话只在加密玩家连接中传递，数据库保存摘要。
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use rand_core::{OsRng, RngCore};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{MySql, MySqlPool, Transaction};
use std::sync::Arc;
use tokio::sync::Semaphore;

pub type Result<T> = std::result::Result<T, Fault>;
#[derive(Debug)]
pub struct Fault(pub &'static str, pub String);
impl From<sqlx::Error> for Fault {
    fn from(error: sqlx::Error) -> Self {
        if error
            .as_database_error()
            .is_some_and(|e| e.is_unique_violation())
        {
            return Fault("CONFLICT", "账号、角色名或栏位已被使用".into());
        }
        match &error {
            sqlx::Error::ColumnDecode { index, source } => {
                eprintln!("database decode error at column {index}: {source}");
            }
            sqlx::Error::Database(db_err) => {
                eprintln!(
                    "database error code={:?} kind={:?}",
                    db_err.code(),
                    db_err.kind()
                );
            }
            other => {
                eprintln!("database error: {other}");
            }
        }
        // Keep connection strings, SQL details and supplied values out of protocol errors.
        unavailable()
    }
}
pub fn unavailable() -> Fault {
    Fault("SERVICE_UNAVAILABLE", "服务暂不可用，请稍后重试".into())
}
pub fn bad(message: impl Into<String>) -> Fault {
    Fault("BAD_REQUEST", message.into())
}
pub fn expired() -> Fault {
    Fault("UNAUTHORIZED", "请重新登录".into())
}
fn busy() -> Fault {
    Fault("TOO_MANY_REQUESTS", "请求过于频繁，请稍后再试".into())
}

#[derive(Clone)]
pub struct Accounts {
    pub db: MySqlPool,
    pub world: Arc<crate::world::Host>,
    workers: Arc<Semaphore>,
    pub kicks: tokio::sync::broadcast::Sender<(Option<i64>, Option<i64>)>,
    pub admission: Arc<tokio::sync::RwLock<()>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

pub fn validate_credentials(c: &Credentials) -> Result<String> {
    let name = c.username.trim().to_ascii_lowercase();
    if !(3..=32).contains(&name.len())
        || !name
            .bytes()
            .all(|v| v.is_ascii_alphanumeric() || matches!(v, b'-' | b'_'))
    {
        return Err(bad("账号须为 3–32 位英文字母、数字、下划线或短横线"));
    }
    if !(12..=128).contains(&c.password.chars().count()) || c.password.trim().is_empty() {
        return Err(bad("密码须为 12–128 个字符"));
    }
    Ok(name)
}

pub fn digest(raw: &str) -> Vec<u8> {
    Sha256::digest(raw).to_vec()
}
pub fn secret() -> String {
    let mut bytes = [0_u8; 32];
    OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub async fn audit(
    tx: &mut Transaction<'_, MySql>,
    operator: i64,
    event: &str,
    target: i64,
) -> Result<()> {
    sqlx::query("INSERT INTO audit(operator,event,target) VALUES(?,?,?)")
        .bind(operator)
        .bind(event)
        .bind(target)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

impl Accounts {
    pub fn new(db: MySqlPool, world: Arc<crate::world::Host>) -> Self {
        Self {
            db,
            world,
            admission: Default::default(),
            kicks: tokio::sync::broadcast::channel(256).0,
            workers: Arc::new(Semaphore::new(4)),
        }
    }

    pub fn disconnect(&self, account: Option<i64>) {
        let _ = self.kicks.send((account, None));
    }
    // 清退时保留原租约和会话直到模拟线程提交最后一次检查点。
    pub async fn drain(
        &self,
        account: Option<i64>,
        actor: Option<i64>,
    ) -> Result<tokio::sync::OwnedRwLockWriteGuard<()>> {
        let guard = self.admission.clone().write_owned().await;
        let _ = self.kicks.send((account, actor));
        let wait = async {
            loop {
                let active:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM characters WHERE (account=? OR id=?) AND controller IS NOT NULL AND lease_until>UTC_TIMESTAMP(6))")
                    .bind(account).bind(actor).fetch_one(&self.db).await?;
                if !active {
                    return Ok(guard);
                }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        };
        tokio::time::timeout(std::time::Duration::from_secs(8), wait)
            .await
            .map_err(|_| bad("角色仍在落盘，请稍后重新预览"))?
    }
    async fn password(&self, password: String, stored: Option<String>) -> Result<String> {
        let permit = self
            .workers
            .clone()
            .try_acquire_owned()
            .map_err(|_| busy())?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let hasher = Argon2::default();
            if let Some(encoded) = stored {
                let hash = PasswordHash::new(&encoded).map_err(|_| unavailable())?;
                return Ok(
                    if hasher.verify_password(password.as_bytes(), &hash).is_ok() {
                        encoded
                    } else {
                        String::new()
                    },
                );
            }
            hasher
                .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
                .map(|v| v.to_string())
                .map_err(|_| unavailable())
        })
        .await
        .map_err(|_| unavailable())?
    }

    pub async fn prepare(&self, c: Credentials) -> Result<(String, String)> {
        let name = validate_credentials(&c)?;
        Ok((name, self.password(c.password, None).await?))
    }

    pub async fn user(&self, token: &[u8]) -> Result<(i64, String)> {
        sqlx::query_as(
            "SELECT a.id,a.username FROM sessions s JOIN accounts a ON a.id=s.account
            WHERE s.digest=? AND s.expires>UTC_TIMESTAMP(6) AND a.enabled=1 AND a.is_admin=0",
        )
        .bind(token)
        .fetch_optional(&self.db)
        .await?
        .ok_or_else(expired)
    }
}
/// Signup can only create a non-privileged player. Insert, audit and first
/// session commit together so a failed request never leaves a partial account.
pub async fn register(state: &Accounts, c: Credentials) -> Result<Value> {
    let (name, hash) = state.prepare(c).await?;
    let mut tx = state.db.begin().await?;
    let res = sqlx::query("INSERT INTO accounts(username,password_hash) VALUES(?,?)")
        .bind(&name)
        .bind(hash)
        .execute(&mut *tx)
        .await?;
    let id = res.last_insert_id() as i64;
    audit(&mut tx, id, "注册账号", id).await?;
    issue(tx, id, name).await
}

pub async fn login(state: &Accounts, c: Credentials) -> Result<Value> {
    let name = c.username.trim().to_ascii_lowercase();
    let invalid = || Fault("UNAUTHORIZED", "账号或密码错误，或账号已停用".into());
    let found = sqlx::query_as::<_, (i64, String, bool)>(
        "SELECT id,password_hash,COALESCE(retry_after>UTC_TIMESTAMP(6),0)
        FROM accounts WHERE username=? AND is_admin=0 AND enabled=1",
    )
    .bind(&name)
    .fetch_optional(&state.db)
    .await?;
    if matches!(found, Some((_, _, true))) {
        return Err(busy());
    }
    let checked = state
        .password(c.password, found.as_ref().map(|v| v.1.clone()))
        .await?;
    let (id, _, _) = found.ok_or_else(invalid)?;
    if checked.is_empty() {
        // MySQL evaluates SET assignments left-to-right, so retry_after must inspect the prior failures value.
        sqlx::query(
            "UPDATE accounts
            SET retry_after=CASE WHEN failures>=4 THEN DATE_ADD(UTC_TIMESTAMP(6), INTERVAL 1 MINUTE) ELSE retry_after END,
                failures=(failures+1)%5
            WHERE id=?",
        )
        .bind(id)
        .execute(&state.db)
        .await?;
        return Err(invalid());
    }
    let mut tx = state.db.begin().await?;
    let result = sqlx::query(
        "UPDATE accounts SET last_login=UTC_TIMESTAMP(6), failures=0, retry_after=NULL
        WHERE id=? AND enabled=1 AND password_hash=?
        AND (retry_after IS NULL OR retry_after<=UTC_TIMESTAMP(6))",
    )
    .bind(id)
    .bind(checked)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() != 1 {
        return Err(invalid());
    }
    // 持有账号行锁后再次确认处罚，避免并发封禁与登录产生新会话。
    let ban:Option<(String,String)>=sqlx::query_as("SELECT reason,COALESCE(CONCAT(TIMESTAMPDIFF(SECOND,UTC_TIMESTAMP(),until_at),' 秒后解除'),'永久') FROM punishments WHERE account=? AND kind='ban' AND revoked=0 AND (until_at IS NULL OR until_at>UTC_TIMESTAMP()) LIMIT 1").bind(id).fetch_optional(&mut *tx).await?;
    if let Some((reason, until)) = ban {
        return Err(bad(format!("账号已封禁，{until}，原因 {reason}")));
    }
    issue(tx, id, name).await
}

/// 独立小事务，避免登录请求承担历史过期会话和外键级联的清理成本。
/// 所有鉴权路径仍直接检查 expires，清理进度不影响凭据的有效期。
pub async fn clean_sessions(db: MySqlPool, world: std::sync::Weak<crate::world::Host>) {
    use std::time::Duration;
    let mut delay = Duration::from_secs(1);
    loop {
        tokio::select! {
            _ = db.close_event() => return,
            _ = tokio::time::sleep(delay) => {}
        }
        if world.strong_count() == 0 {
            return;
        }
        delay = match sqlx::query(
            "DELETE FROM sessions WHERE expires<=UTC_TIMESTAMP(6) ORDER BY expires,digest LIMIT 32",
        )
        .execute(&db)
        .await
        {
            Ok(result) if result.rows_affected() == 32 => Duration::from_millis(100),
            Ok(_) => Duration::from_secs(30),
            Err(e) => {
                eprintln!("会话清理失败，稍后重试 {e}");
                Duration::from_secs(30)
            }
        };
    }
}

async fn issue(mut tx: Transaction<'_, MySql>, id: i64, name: String) -> Result<Value> {
    crate::operations::daily(&mut tx, id).await?;
    let token = secret();
    sqlx::query(
        "INSERT INTO sessions(digest,account,expires) VALUES(?,?,DATE_ADD(UTC_TIMESTAMP(6), INTERVAL 12 HOUR))",
    )
    .bind(digest(&token))
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(json!({"username":name,"session":token}))
}
pub async fn logout(state: &Accounts, token: &[u8]) -> Result<Value> {
    // 入场使用会话共享锁。名册和游戏连接共享令牌时，先等游戏连接释放最后一次存档。
    let mut tx = state.db.begin().await?;
    let account: Option<i64> =
        sqlx::query_scalar("SELECT account FROM sessions WHERE digest=? FOR UPDATE")
            .bind(token)
            .fetch_optional(&mut *tx)
            .await?;
    if account.is_some() {
        let active: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM characters WHERE controller=? AND lease_until>UTC_TIMESTAMP(6))",
        )
        .bind(token)
        .fetch_one(&mut *tx)
        .await?;
        if active {
            return Err(bad("角色仍在线或正在保存，请先下线再退出账号"));
        }
        sqlx::query("DELETE FROM sessions WHERE digest=?")
            .bind(token)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(json!({}))
}
