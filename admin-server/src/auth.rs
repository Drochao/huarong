use crate::app::AppState;
use crate::error::AppError;
use crate::permissions;

use argon2::password_hash::rand_core::OsRng as SaltOsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::{Extension, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::Engine;
use chrono::{Duration, SecondsFormat, Utc};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, SqlitePool};

const SESSION_COOKIE: &str = "huarong_session";
const CSRF_COOKIE: &str = "huarong_csrf";
const MAX_FAILED_ATTEMPTS: i64 = 5;
const LOCK_MINUTES: i64 = 15;
const REMEMBER_DAYS: i64 = 7;

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: i64,
    pub username: String,
    pub display_name: String,
    pub role: String,
    pub session_hash: String,
    pub csrf_hash: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    /// 记住登录：会话与 Cookie 延长到 7 天；密码不落地。
    #[serde(default)]
    pub remember: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserView {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub role: String,
    /// 角色对应的权限集合，前端据此渲染菜单与拦截路由。
    pub permissions: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginResponse {
    pub user: UserView,
    pub csrf_token: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeResponse {
    pub user: UserView,
}

#[derive(Debug, FromRow)]
struct UserRow {
    id: i64,
    username: String,
    password_hash: String,
    display_name: String,
    role: String,
    status: String,
    failed_attempts: i64,
    locked_until: Option<String>,
    disabled_at: Option<String>,
}

#[derive(Debug, FromRow)]
struct SessionRow {
    user_id: i64,
    username: String,
    display_name: String,
    role: String,
    csrf_hash: String,
}

impl UserView {
    fn from_parts(id: i64, username: String, display_name: String, role: String) -> Self {
        let permissions = permissions::permissions_for(&role)
            .iter()
            .map(|permission| permission.to_string())
            .collect();
        Self {
            id,
            username,
            display_name,
            role,
            permissions,
        }
    }
}

impl From<UserRow> for UserView {
    fn from(row: UserRow) -> Self {
        Self::from_parts(row.id, row.username, row.display_name, row.role)
    }
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<LoginRequest>,
) -> Result<Response, AppError> {
    let username = payload.username.trim();
    if username.is_empty() || payload.password.is_empty() {
        return Err(AppError::BadRequest("用户名和密码不能为空".to_string()));
    }

    let user = sqlx::query_as::<_, UserRow>(
        "SELECT id, username, password_hash, display_name, role, status, failed_attempts, \
         locked_until, disabled_at FROM sys_user WHERE username = ?",
    )
    .bind(username)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::LoginFailed("用户名或密码错误".to_string()))?;

    let now = Utc::now();
    if user.status != "active" {
        let disabled_at = user
            .disabled_at
            .clone()
            .unwrap_or_else(|| "未知时间".to_string());
        return Err(AppError::AccountDisabled(format!(
            "账号已于 {disabled_at} 停用，请联系管理员"
        )));
    }
    if let Some(locked_until) = user.locked_until.as_deref() {
        if let Ok(until) = chrono::DateTime::parse_from_rfc3339(locked_until) {
            if until.with_timezone(&Utc) > now {
                let minutes = ((until.with_timezone(&Utc) - now).num_seconds() + 59) / 60;
                return Err(AppError::AccountLocked(format!(
                    "账号因连续密码错误已锁定，请 {minutes} 分钟后重试"
                )));
            }
        }
    }

    let password = payload.password.clone();
    let password_hash = user.password_hash.clone();
    let verified = tokio::task::spawn_blocking(move || {
        let parsed_hash = PasswordHash::new(&password_hash).map_err(|_| ())?;
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed_hash)
            .map_err(|_| ())
    })
    .await
    .map_err(|e| AppError::Internal(anyhow::anyhow!("password verification task: {e}")))?;

    if verified.is_err() {
        let attempts = user.failed_attempts + 1;
        if attempts >= MAX_FAILED_ATTEMPTS {
            let locked_until = (now + Duration::minutes(LOCK_MINUTES))
                .to_rfc3339_opts(SecondsFormat::Secs, true);
            sqlx::query(
                "UPDATE sys_user SET failed_attempts = 0, locked_until = ?, updated_at = ? WHERE id = ?",
            )
            .bind(&locked_until)
            .bind(now.to_rfc3339_opts(SecondsFormat::Secs, true))
            .bind(user.id)
            .execute(&state.pool)
            .await?;
            return Err(AppError::AccountLocked(format!(
                "连续 {MAX_FAILED_ATTEMPTS} 次密码错误，账号已锁定 {LOCK_MINUTES} 分钟"
            )));
        }
        sqlx::query("UPDATE sys_user SET failed_attempts = ?, updated_at = ? WHERE id = ?")
            .bind(attempts)
            .bind(now.to_rfc3339_opts(SecondsFormat::Secs, true))
            .bind(user.id)
            .execute(&state.pool)
            .await?;
        return Err(AppError::LoginFailed(format!(
            "用户名或密码错误，还可尝试 {} 次",
            MAX_FAILED_ATTEMPTS - attempts
        )));
    }

    sqlx::query(
        "UPDATE sys_user SET failed_attempts = 0, locked_until = NULL, updated_at = ? WHERE id = ?",
    )
    .bind(now.to_rfc3339_opts(SecondsFormat::Secs, true))
    .bind(user.id)
    .execute(&state.pool)
    .await?;

    let session_token = random_token();
    let csrf_token = random_token();
    let session_hash = sha256_hex(&session_token);
    let csrf_hash = sha256_hex(&csrf_token);
    let created_at = now.to_rfc3339_opts(SecondsFormat::Secs, true);
    let session_seconds = if payload.remember {
        REMEMBER_DAYS * 24 * 3600
    } else {
        state.config.session_hours * 3600
    };
    let expires_at = (now + Duration::seconds(session_seconds))
        .to_rfc3339_opts(SecondsFormat::Secs, true);

    sqlx::query(
        "INSERT INTO sys_session \
         (session_hash, user_id, csrf_hash, created_at, expires_at, ip, user_agent) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&session_hash)
    .bind(user.id)
    .bind(&csrf_hash)
    .bind(&created_at)
    .bind(&expires_at)
    .bind(client_ip(&headers))
    .bind(user_agent(&headers))
    .execute(&state.pool)
    .await?;

    let max_age = session_seconds;
    let mut response_headers = HeaderMap::new();
    append_cookie(
        &mut response_headers,
        session_cookie(&session_token, max_age, state.config.cookie_secure),
    )?;
    append_cookie(
        &mut response_headers,
        csrf_cookie(&csrf_token, max_age, state.config.cookie_secure),
    )?;

    let body = LoginResponse {
        user: user.into(),
        csrf_token,
    };
    Ok((StatusCode::OK, response_headers, Json(body)).into_response())
}

#[derive(Debug, Deserialize)]
pub struct VerifyPasswordRequest {
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct VerifyPasswordResponse {
    pub ok: bool,
}

/// 只校验当前登录账号的密码，不创建新会话。
///
/// 现场端作废/删除前先用它开口令门：密码不对就不放行到单据列表，
/// 避免「随便输个非空密码」直接进列表。CSRF 由 rbac 中间件统一校验。
pub async fn verify_password_only(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Json(payload): Json<VerifyPasswordRequest>,
) -> Result<Json<VerifyPasswordResponse>, AppError> {
    if payload.password.is_empty() {
        return Err(AppError::BadRequest("请输入密码".to_string()));
    }
    verify_password(&state.pool, user.user_id, &payload.password).await?;
    Ok(Json(VerifyPasswordResponse { ok: true }))
}

pub async fn me(Extension(user): Extension<AuthUser>) -> Json<MeResponse> {
    Json(MeResponse {
        user: UserView::from_parts(
            user.user_id,
            user.username,
            user.display_name,
            user.role,
        ),
    })
}

pub async fn logout(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    verify_csrf(&user, &headers)?;

    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
    sqlx::query("UPDATE sys_session SET revoked_at = ? WHERE session_hash = ?")
        .bind(now)
        .bind(&user.session_hash)
        .execute(&state.pool)
        .await?;

    let mut response_headers = HeaderMap::new();
    append_cookie(&mut response_headers, clear_cookie(SESSION_COOKIE, true))?;
    append_cookie(&mut response_headers, clear_cookie(CSRF_COOKIE, false))?;

    Ok((
        StatusCode::OK,
        response_headers,
        Json(serde_json::json!({ "ok": true })),
    )
        .into_response())
}

/// Session middleware for protected routes.
pub async fn require_auth(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let token = cookie_value(request.headers(), SESSION_COOKIE).ok_or(AppError::Unauthorized)?;
    let session_hash = sha256_hex(&token);
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);

    let row = sqlx::query_as::<_, SessionRow>(
        "SELECT s.user_id, u.username, u.display_name, u.role, s.csrf_hash \
         FROM sys_session s JOIN sys_user u ON u.id = s.user_id \
         WHERE s.session_hash = ? AND s.revoked_at IS NULL \
           AND s.expires_at > ? AND u.status = 'active'",
    )
    .bind(&session_hash)
    .bind(now)
    .fetch_optional(&state.pool)
    .await?
    .ok_or(AppError::Unauthorized)?;

    request.extensions_mut().insert(AuthUser {
        user_id: row.user_id,
        username: row.username,
        display_name: row.display_name,
        role: row.role,
        session_hash,
        csrf_hash: row.csrf_hash,
    });

    Ok(next.run(request).await)
}

pub async fn ensure_admin(pool: &SqlitePool, password: &str) -> anyhow::Result<()> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sys_user")
        .fetch_one(pool)
        .await?;
    if count > 0 {
        return Ok(());
    }

    let password_hash = hash_password(password)?;
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);

    sqlx::query(
        "INSERT INTO sys_user \
         (username, password_hash, display_name, role, status, created_at, updated_at) \
         VALUES ('admin', ?, '管理员', 'admin', 'active', ?, ?)",
    )
    .bind(password_hash)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    tracing::warn!("created default admin user 'admin'; change ADMIN_PASSWORD before production");
    Ok(())
}

/// 使用 Argon2id 哈希密码；CPU 密集，异步上下文请放到 `spawn_blocking` 中调用。
pub fn hash_password(password: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut SaltOsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| anyhow::anyhow!("hash password: {e}"))
}

/// 校验当前登录用户的密码，用于作废等敏感操作二次确认。
pub async fn verify_password(
    pool: &SqlitePool,
    user_id: i64,
    password: &str,
) -> Result<(), AppError> {
    let hash: Option<String> =
        sqlx::query_scalar("SELECT password_hash FROM sys_user WHERE id = ? AND status = 'active'")
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
    let hash = hash.ok_or(AppError::Unauthorized)?;

    let password = password.to_string();
    let verified = tokio::task::spawn_blocking(move || {
        PasswordHash::new(&hash)
            .map(|parsed| {
                Argon2::default()
                    .verify_password(password.as_bytes(), &parsed)
                    .is_ok()
            })
            .unwrap_or(false)
    })
    .await
    .map_err(|e| AppError::Internal(anyhow::anyhow!("password verification task: {e}")))?;

    if !verified {
        return Err(AppError::BadRequest("密码错误，操作未执行".to_string()));
    }
    Ok(())
}

/// 撤销某个用户的全部有效会话（停用账号、重置密码时调用）。
pub async fn revoke_user_sessions(pool: &SqlitePool, user_id: i64) -> Result<(), sqlx::Error> {
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
    sqlx::query("UPDATE sys_session SET revoked_at = ? WHERE user_id = ? AND revoked_at IS NULL")
        .bind(now)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub(crate) fn verify_csrf(user: &AuthUser, headers: &HeaderMap) -> Result<(), AppError> {    let token = headers
        .get("x-csrf-token")
        .and_then(|value| value.to_str().ok())
        .ok_or(AppError::Forbidden)?;
    if sha256_hex(token) != user.csrf_hash {
        return Err(AppError::Forbidden);
    }
    Ok(())
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    raw.split(';').find_map(|part| {
        let (key, value) = part.trim().split_once('=')?;
        if key == name {
            Some(value.to_string())
        } else {
            None
        }
    })
}

fn append_cookie(headers: &mut HeaderMap, cookie: String) -> Result<(), AppError> {
    let value = HeaderValue::from_str(&cookie)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("invalid cookie header: {e}")))?;
    headers.append(header::SET_COOKIE, value);
    Ok(())
}

fn session_cookie(token: &str, max_age: i64, secure: bool) -> String {
    format!(
        "{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{}",
        if secure { "; Secure" } else { "" }
    )
}

fn csrf_cookie(token: &str, max_age: i64, secure: bool) -> String {
    format!(
        "{CSRF_COOKIE}={token}; Path=/; SameSite=Lax; Max-Age={max_age}{}",
        if secure { "; Secure" } else { "" }
    )
}

fn clear_cookie(name: &str, http_only: bool) -> String {
    format!(
        "{name}=; Path=/; Max-Age=0; SameSite=Lax{}",
        if http_only { "; HttpOnly" } else { "" }
    )
}

fn random_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn sha256_hex(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("unknown")
        .to_string()
}

fn user_agent(headers: &HeaderMap) -> String {
    headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("unknown")
        .chars()
        .take(256)
        .collect()
}
