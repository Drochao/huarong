//! 关键写接口幂等：clientRequestId 相同则复用首次响应。
//!
//! 约束：同一 id 只能用于同一 scope（接口），跨接口复用返回 409；
//! 未携带 clientRequestId 的请求保持原有行为，不做幂等。

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::app::AppState;
use crate::error::AppError;

fn normalize(key: Option<&str>) -> Option<&str> {
    key.map(str::trim).filter(|value| !value.is_empty())
}

/// 命中幂等记录时返回首次响应，否则返回 None。
pub async fn replay<T: DeserializeOwned>(
    state: &AppState,
    key: Option<&str>,
    scope: &str,
) -> Result<Option<T>, AppError> {
    let Some(key) = normalize(key) else {
        return Ok(None);
    };
    let row: Option<(String, String)> =
        sqlx::query_as("SELECT scope, response_json FROM biz_idempotency WHERE client_request_id = ?")
            .bind(key)
            .fetch_optional(&state.pool)
            .await?;
    let Some((stored_scope, json)) = row else {
        return Ok(None);
    };
    if stored_scope != scope {
        return Err(AppError::Conflict(
            "clientRequestId 已被其它接口使用".to_string(),
        ));
    }
    let value = serde_json::from_str(&json)
        .map_err(|err| AppError::Internal(anyhow::anyhow!("幂等响应解析失败: {err}")))?;
    Ok(Some(value))
}

/// 保存首次响应；并发重复时保留最早一条。
pub async fn save<T: Serialize>(
    state: &AppState,
    key: Option<&str>,
    scope: &str,
    response: &T,
) -> Result<(), AppError> {
    let Some(key) = normalize(key) else {
        return Ok(());
    };
    let json = serde_json::to_string(response)
        .map_err(|err| AppError::Internal(anyhow::anyhow!("幂等响应序列化失败: {err}")))?;
    sqlx::query(
        "INSERT OR IGNORE INTO biz_idempotency (client_request_id, scope, response_json, created_at) \
         VALUES (?, ?, ?, ?)",
    )
    .bind(key)
    .bind(scope)
    .bind(json)
    .bind(crate::biz::now())
    .execute(&state.pool)
    .await?;
    Ok(())
}
