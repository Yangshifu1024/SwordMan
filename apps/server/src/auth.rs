//! Opaque cookies are never persisted in clear. Player and operator sessions
//! are independent, including when both consoles run in the same browser.
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use rand_core::{OsRng, RngCore};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
use std::sync::Arc;
use tokio::sync::Semaphore;

pub type Result<T> = std::result::Result<T, Fault>;
pub struct Fault(pub StatusCode, pub String);
impl IntoResponse for Fault {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":self.1}))).into_response()
    }
}
impl From<sqlx::Error> for Fault {
    fn from(error: sqlx::Error) -> Self {
        if error
            .as_database_error()
            .is_some_and(|e| e.is_unique_violation())
        {
            return Fault(StatusCode::CONFLICT, "账号、角色名或栏位已被使用".into());
        }
        // Keep connection strings, SQL details and supplied values out of HTTP.
        unavailable()
    }
}
pub fn unavailable() -> Fault {
    Fault(
        StatusCode::SERVICE_UNAVAILABLE,
        "服务暂不可用，请稍后重试".into(),
    )
}
pub fn bad(message: impl Into<String>) -> Fault {
    Fault(StatusCode::BAD_REQUEST, message.into())
}
pub fn expired() -> Fault {
    Fault(StatusCode::UNAUTHORIZED, "请重新登录".into())
}
fn busy() -> Fault {
    Fault(
        StatusCode::TOO_MANY_REQUESTS,
        "请求过于频繁，请稍后再试".into(),
    )
}

#[derive(Clone)]
pub struct Accounts {
    pub db: PgPool,
    workers: Arc<Semaphore>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    pub username: String,
    pub password: String,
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
    tx: &mut Transaction<'_, Postgres>,
    operator: i64,
    event: &str,
    target: i64,
) -> Result<()> {
    sqlx::query("INSERT INTO audit(operator,event,target) VALUES($1,$2,$3)")
        .bind(operator)
        .bind(event)
        .bind(target)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

impl Accounts {
    pub fn new(db: PgPool) -> Self {
        Self {
            db,
            workers: Arc::new(Semaphore::new(4)),
        }
    }

    // Use a separate command for first installation. A normal restart cannot
    // silently add administrators or reset an existing password.
    pub async fn bootstrap(&self, credentials: Credentials) -> Result<()> {
        let (name, hash) = self.prepare(credentials).await?;
        let mut tx = self.db.begin().await?;
        sqlx::query("LOCK TABLE accounts IN SHARE ROW EXCLUSIVE MODE")
            .execute(&mut *tx)
            .await?;
        let id = sqlx::query_scalar(
            "INSERT INTO accounts(username,password_hash,is_admin)
            SELECT $1,$2,true WHERE NOT EXISTS(SELECT FROM accounts WHERE is_admin) RETURNING id",
        )
        .bind(name)
        .bind(hash)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| bad("管理员已初始化"))?;
        audit(&mut tx, id, "初始化管理员", id).await?;
        tx.commit().await?;
        Ok(())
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
        Ok((name, self.password(c.password, None).await?))
    }

    pub async fn user(&self, headers: &HeaderMap, admin: bool) -> Result<(i64, String)> {
        let token = from_cookie(headers, admin).ok_or_else(expired)?;
        sqlx::query_as(
            "SELECT a.id,a.username FROM sessions s JOIN accounts a ON a.id=s.account
            WHERE digest=$1 AND expires>now() AND enabled AND is_admin=$2",
        )
        .bind(token)
        .bind(admin)
        .fetch_optional(&self.db)
        .await?
        .ok_or_else(expired)
    }
}
fn key(admin: bool) -> &'static str {
    if admin { "sm_admin" } else { "sm_player" }
}
pub fn from_cookie(headers: &HeaderMap, admin: bool) -> Option<Vec<u8>> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|v| v.trim().split_once('='))
        .find(|(k, v)| *k == key(admin) && v.len() == 64)
        .map(|(_, raw)| digest(raw))
}
fn cookie(admin: bool, secret: &str) -> String {
    let ttl = if secret.is_empty() { 0 } else { 43200 };
    format!(
        "{}={secret}; Path=/; Max-Age={ttl}; HttpOnly; SameSite=Strict; Secure",
        key(admin)
    )
}

/// Signup can only create a non-privileged player. Insert, audit and first
/// session commit together so a failed request never leaves a partial account.
pub async fn register(
    State(state): State<Accounts>,
    Json(c): Json<Credentials>,
) -> Result<Response> {
    let (name, hash) = state.prepare(c).await?;
    let mut tx = state.db.begin().await?;
    let id = sqlx::query_scalar(
        "INSERT INTO accounts(username,password_hash) VALUES($1,$2) RETURNING id",
    )
    .bind(&name)
    .bind(hash)
    .fetch_one(&mut *tx)
    .await?;
    audit(&mut tx, id, "注册账号", id).await?;
    issue::<false>(tx, id, name).await
}

pub async fn login<const ADMIN: bool>(
    State(state): State<Accounts>,
    Json(c): Json<Credentials>,
) -> Result<Response> {
    let name = c.username.trim().to_ascii_lowercase();
    let invalid = || {
        Fault(
            StatusCode::UNAUTHORIZED,
            "账号或密码错误，或账号已停用".into(),
        )
    };
    let found = sqlx::query_as::<_, (i64, String, bool)>(
        "SELECT id,password_hash,coalesce(retry_after>now(),false)
        FROM accounts WHERE username=$1 AND is_admin=$2 AND enabled",
    )
    .bind(&name)
    .bind(ADMIN)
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
        sqlx::query(
            "UPDATE accounts SET failures=(failures+1)%5,
            retry_after=CASE WHEN failures>=4 THEN now()+interval '1 minute' ELSE retry_after END
            WHERE id=$1",
        )
        .bind(id)
        .execute(&state.db)
        .await?;
        return Err(invalid());
    }
    let mut tx = state.db.begin().await?;
    let result = sqlx::query(
        "UPDATE accounts SET last_login=now(), failures=0,retry_after=null
        WHERE id=$1 AND enabled AND password_hash=$2
        AND (retry_after IS NULL OR retry_after<=now())",
    )
    .bind(id)
    .bind(checked)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() != 1 {
        return Err(invalid());
    }
    issue::<ADMIN>(tx, id, name).await
}

async fn issue<const ADMIN: bool>(
    mut tx: Transaction<'_, Postgres>,
    id: i64,
    name: String,
) -> Result<Response> {
    let token = secret();
    sqlx::query("DELETE FROM sessions WHERE expires<=now()")
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO sessions(digest,account) VALUES($1,$2)")
        .bind(digest(&token))
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if ADMIN {
        audit(&mut tx, id, "管理员登录", id).await?;
    }
    tx.commit().await?;
    Ok((
        [(header::SET_COOKIE, cookie(ADMIN, &token))],
        Json(json!({"username":name})),
    )
        .into_response())
}

pub async fn logout<const ADMIN: bool>(
    State(state): State<Accounts>,
    headers: HeaderMap,
) -> Result<Response> {
    if let Some(token) = from_cookie(&headers, ADMIN) {
        sqlx::query(
            "DELETE FROM sessions USING accounts a
            WHERE digest=$1 AND account=a.id AND a.is_admin=$2",
        )
        .bind(token)
        .bind(ADMIN)
        .execute(&state.db)
        .await?;
    }
    Ok(([(header::SET_COOKIE, cookie(ADMIN, ""))], Json(json!({}))).into_response())
}

pub async fn me(State(state): State<Accounts>, headers: HeaderMap) -> Result<Json<Value>> {
    let (_, name) = state.user(&headers, false).await?;
    Ok(Json(json!({"username":name})))
}
