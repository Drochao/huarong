//! 账号管理最小闭环：管理员建号、停用/启用、改角色、重置密码。
//!
//! 停用与重置密码都会撤销该用户全部会话，旧 Cookie 立即失效。

use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::app::AppState;
use crate::auth::{hash_password, revoke_user_sessions, AuthUser};
use crate::error::AppError;
use crate::permissions;

const MIN_PASSWORD_LEN: usize = 8;

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct UserListItem {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub role: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateUserRequest {
    pub username: String,
    pub display_name: String,
    pub password: String,
    pub role: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUserRequest {
    pub display_name: Option<String>,
    pub role: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ResetPasswordRequest {
    pub password: String,
}

pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<UserListItem>>, AppError> {
    let users = sqlx::query_as::<_, UserListItem>(
        "SELECT id, username, display_name, role, status, created_at \
         FROM sys_user ORDER BY id",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(users))
}

pub async fn create(
    State(state): State<AppState>,
    Json(payload): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<UserListItem>), AppError> {
    let username = payload.username.trim();
    if username.len() < 3
        || username.len() > 32
        || !username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(AppError::BadRequest(
            "用户名只能包含字母、数字、下划线、短横线或点，长度 3-32 位".to_string(),
        ));
    }

    let display_name = payload.display_name.trim();
    if display_name.is_empty() || display_name.chars().count() > 32 {
        return Err(AppError::BadRequest("显示名称长度需在 1-32 字之间".to_string()));
    }

    validate_password(&payload.password)?;

    if !permissions::is_valid_role(&payload.role) {
        return Err(AppError::BadRequest("角色只能是 admin 或 clerk".to_string()));
    }

    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM sys_user WHERE username = ?")
        .bind(username)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_some() {
        return Err(AppError::Conflict("用户名已存在".to_string()));
    }

    let password_hash = spawn_hash(payload.password.clone()).await?;
    let now = now();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO sys_user \
         (username, password_hash, display_name, role, status, created_at, updated_at) \
         VALUES (?, ?, ?, ?, 'active', ?, ?) RETURNING id",
    )
    .bind(username)
    .bind(password_hash)
    .bind(display_name)
    .bind(&payload.role)
    .bind(&now)
    .bind(&now)
    .fetch_one(&state.pool)
    .await?;

    let created = fetch_user(&state.pool, id).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateUserRequest>,
) -> Result<Json<UserListItem>, AppError> {
    let target = fetch_user(&state.pool, id).await?;

    let role = match payload.role {
        Some(role) => {
            if !permissions::is_valid_role(&role) {
                return Err(AppError::BadRequest("角色只能是 admin 或 clerk".to_string()));
            }
            role
        }
        None => target.role.clone(),
    };

    let status = match payload.status {
        Some(status) => {
            if !matches!(status.as_str(), "active" | "disabled") {
                return Err(AppError::BadRequest(
                    "状态只能是 active 或 disabled".to_string(),
                ));
            }
            status
        }
        None => target.status.clone(),
    };

    let display_name = match payload.display_name {
        Some(value) => {
            let value = value.trim().to_string();
            if value.is_empty() || value.chars().count() > 32 {
                return Err(AppError::BadRequest("显示名称长度需在 1-32 字之间".to_string()));
            }
            value
        }
        None => target.display_name.clone(),
    };

    if actor.user_id == id && (role != target.role || status != target.status) {
        return Err(AppError::BadRequest(
            "不能修改自己的角色或停用自己的账号".to_string(),
        ));
    }

    let drops_active_admin = target.role == "admin"
        && target.status == "active"
        && (role != "admin" || status != "active");
    if drops_active_admin {
        let remaining: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sys_user WHERE role = 'admin' AND status = 'active' AND id <> ?",
        )
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
        if remaining == 0 {
            return Err(AppError::BadRequest(
                "至少保留一个启用状态的管理员".to_string(),
            ));
        }
    }

    let ts = now();
    sqlx::query(
        "UPDATE sys_user SET display_name = ?, role = ?, status = ?, updated_at = ?, \
         disabled_at = CASE WHEN ? = 'disabled' THEN COALESCE(disabled_at, ?) \
                            WHEN ? = 'active' THEN NULL ELSE disabled_at END, \
         failed_attempts = CASE WHEN ? = 'active' THEN 0 ELSE failed_attempts END, \
         locked_until = CASE WHEN ? = 'active' THEN NULL ELSE locked_until END \
         WHERE id = ?",
    )
    .bind(&display_name)
    .bind(&role)
    .bind(&status)
    .bind(&ts)
    .bind(&status)
    .bind(&ts)
    .bind(&status)
    .bind(&status)
    .bind(&status)
    .bind(id)
    .execute(&state.pool)
    .await?;

    // 停用后既有会话立即失效（require_auth 也会按 status 兜底，这里显式撤销）。
    if status == "disabled" {
        revoke_user_sessions(&state.pool, id).await?;
    }

    Ok(Json(fetch_user(&state.pool, id).await?))
}

pub async fn reset_password(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<ResetPasswordRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    fetch_user(&state.pool, id).await?;
    validate_password(&payload.password)?;

    let password_hash = spawn_hash(payload.password).await?;
    sqlx::query(
        "UPDATE sys_user SET password_hash = ?, failed_attempts = 0, locked_until = NULL, \
         updated_at = ? WHERE id = ?",
    )
    .bind(password_hash)
    .bind(now())
    .bind(id)
    .execute(&state.pool)
    .await?;

    revoke_user_sessions(&state.pool, id).await?;

    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn fetch_user(pool: &sqlx::SqlitePool, id: i64) -> Result<UserListItem, AppError> {
    sqlx::query_as::<_, UserListItem>(
        "SELECT id, username, display_name, role, status, created_at \
         FROM sys_user WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("账号不存在".to_string()))
}

fn validate_password(password: &str) -> Result<(), AppError> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(AppError::BadRequest(format!(
            "密码至少 {MIN_PASSWORD_LEN} 位"
        )));
    }
    if password.chars().count() > 128 {
        return Err(AppError::BadRequest("密码最长 128 位".to_string()));
    }
    Ok(())
}

async fn spawn_hash(password: String) -> Result<String, AppError> {
    tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(|e| AppError::Internal(anyhow::anyhow!("hash password task: {e}")))?
        .map_err(AppError::Internal)
}

fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}
