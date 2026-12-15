//! 接口层权限校验：按「方法 + 路径」映射到权限点，默认拒绝。

use axum::extract::{Request, State};
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;

use crate::app::AppState;
use crate::auth::{verify_csrf, AuthUser};
use crate::error::AppError;
use crate::permissions;

/// 一个接口对权限的要求。
#[derive(Debug, PartialEq, Eq)]
pub enum Requirement {
    /// 登录即可访问，不要求具体权限点。
    Authenticated,
    /// 需要指定权限点。
    Permission(&'static str),
    /// 未登记映射：默认拒绝，避免新增接口漏配权限。
    Unmapped,
}

pub fn required_permission(method: &Method, path: &str) -> Requirement {
    let segments: Vec<&str> = path.trim_matches('/').split('/').collect();
    match (method.as_str(), segments.as_slice()) {
        ("GET", ["api", "v1", "auth", "me"]) => Requirement::Authenticated,
        ("POST", ["api", "v1", "auth", "logout"]) => Requirement::Authenticated,
        ("GET", ["api", "v1", "users"]) => Requirement::Permission("user:view"),
        ("POST", ["api", "v1", "users"]) => Requirement::Permission("user:write"),
        ("PATCH", ["api", "v1", "users", _]) => Requirement::Permission("user:write"),
        ("POST", ["api", "v1", "users", _, "password"]) => {
            Requirement::Permission("user:write")
        }
        _ => Requirement::Unmapped,
    }
}

/// 必须挂在 `require_auth` 内层，依赖其注入的 [`AuthUser`]。
pub async fn guard(
    State(_state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let user = request
        .extensions()
        .get::<AuthUser>()
        .cloned()
        .ok_or(AppError::Unauthorized)?;

    // 写操作先过 CSRF（双提交 Cookie + 请求头），GET/HEAD/OPTIONS 不校验。
    if !matches!(request.method().as_str(), "GET" | "HEAD" | "OPTIONS") {
        verify_csrf(&user, request.headers())?;
    }

    match required_permission(request.method(), request.uri().path()) {
        Requirement::Authenticated => {}
        Requirement::Permission(permission) => {
            if !permissions::has_permission(&user.role, permission) {
                tracing::warn!(
                    username = %user.username,
                    role = %user.role,
                    permission,
                    path = %request.uri().path(),
                    "permission denied"
                );
                return Err(AppError::Forbidden);
            }
        }
        Requirement::Unmapped => {
            tracing::error!(path = %request.uri().path(), "route has no permission mapping");
            return Err(AppError::Forbidden);
        }
    }

    Ok(next.run(request).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_routes() {
        assert_eq!(
            required_permission(&Method::GET, "/api/v1/auth/me"),
            Requirement::Authenticated
        );
        assert_eq!(
            required_permission(&Method::GET, "/api/v1/users"),
            Requirement::Permission("user:view")
        );
        assert_eq!(
            required_permission(&Method::PATCH, "/api/v1/users/7"),
            Requirement::Permission("user:write")
        );
        assert_eq!(
            required_permission(&Method::POST, "/api/v1/users/7/password"),
            Requirement::Permission("user:write")
        );
    }

    #[test]
    fn unknown_route_is_denied_by_default() {
        assert_eq!(
            required_permission(&Method::GET, "/api/v1/inventory/whatever"),
            Requirement::Unmapped
        );
    }
}
