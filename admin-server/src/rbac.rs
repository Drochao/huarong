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
        ("POST", ["api", "v1", "auth", "verify-password"]) => Requirement::Authenticated,
        ("GET", ["api", "v1", "users"]) => Requirement::Permission("user:view"),
        ("POST", ["api", "v1", "users"]) => Requirement::Permission("user:write"),
        ("PATCH", ["api", "v1", "users", _]) => Requirement::Permission("user:write"),
        ("POST", ["api", "v1", "users", _, "password"]) => {
            Requirement::Permission("user:write")
        }
        ("GET", ["api", "v1", "dashboard", "summary"]) => {
            Requirement::Permission("dashboard:view")
        }
        // 业务员与唛头
        ("GET", ["api", "v1", "salespersons"]) => {
            Requirement::Permission("salesperson:view")
        }
        ("POST", ["api", "v1", "salespersons"]) => {
            Requirement::Permission("salesperson:write")
        }
        ("PATCH", ["api", "v1", "salespersons", _]) => {
            Requirement::Permission("salesperson:write")
        }
        ("GET", ["api", "v1", "marks"]) => Requirement::Permission("mark:view"),
        ("POST", ["api", "v1", "marks"]) => Requirement::Permission("mark:write"),
        ("PATCH", ["api", "v1", "marks", _]) => Requirement::Permission("mark:write"),
        // 转仓
        ("GET", ["api", "v1", "transfers"]) => Requirement::Permission("transfer:view"),
        ("POST", ["api", "v1", "transfers"]) => Requirement::Permission("transfer:write"),
        ("POST", ["api", "v1", "transfers", _, "confirm"]) => {
            Requirement::Permission("transfer:write")
        }
        ("POST", ["api", "v1", "transfers", _, "cancel"]) => {
            Requirement::Permission("transfer:write")
        }
        ("POST", ["api", "v1", "transfers", _, "revert"]) => {
            Requirement::Permission("transfer:write")
        }
        // 客户与费率
        ("GET", ["api", "v1", "customers"]) => Requirement::Permission("customer:view"),
        ("POST", ["api", "v1", "customers"]) => Requirement::Permission("customer:write"),
        ("PATCH", ["api", "v1", "customers", _]) => Requirement::Permission("customer:write"),
        ("GET", ["api", "v1", "customers", _, "rates"]) => {
            Requirement::Permission("customer:view")
        }
        ("POST", ["api", "v1", "customers", _, "rates"]) => {
            Requirement::Permission("customer:write")
        }
        ("PATCH", ["api", "v1", "customers", _, "rates", _]) => {
            Requirement::Permission("customer:write")
        }
        // 品名
        ("GET", ["api", "v1", "products"]) => Requirement::Permission("product:view"),
        ("POST", ["api", "v1", "products"]) => Requirement::Permission("product:write"),
        ("PATCH", ["api", "v1", "products", _]) => Requirement::Permission("product:write"),
        // 仓库与库位：读取走 slot:view，写走 warehouse:write
        ("GET", ["api", "v1", "warehouses"]) => Requirement::Permission("slot:view"),
        ("POST", ["api", "v1", "warehouses"]) => Requirement::Permission("warehouse:write"),
        ("PATCH", ["api", "v1", "warehouses", _]) => {
            Requirement::Permission("warehouse:write")
        }
        ("GET", ["api", "v1", "warehouses", _, "slots"]) => {
            Requirement::Permission("slot:view")
        }
        ("POST", ["api", "v1", "warehouses", _, "slots"]) => {
            Requirement::Permission("slot:write")
        }
        ("GET", ["api", "v1", "slots"]) => Requirement::Permission("slot:view"),
        ("GET", ["api", "v1", "slots", "holdings"]) => Requirement::Permission("slot:view"),
        ("PATCH", ["api", "v1", "slots", _]) => Requirement::Permission("slot:write"),
        // 出入库
        ("GET", ["api", "v1", "inbound"]) => Requirement::Permission("record:view"),
        ("POST", ["api", "v1", "inbound"]) => Requirement::Permission("movement:create"),
        ("GET", ["api", "v1", "inbound-orders"]) => Requirement::Permission("record:view"),
        ("GET", ["api", "v1", "inbound-orders", _]) => Requirement::Permission("record:view"),
        ("GET", ["api", "v1", "outbound"]) => Requirement::Permission("record:view"),
        ("POST", ["api", "v1", "outbound"]) => Requirement::Permission("movement:create"),
        ("POST", ["api", "v1", "outbound", _, "void"]) => {
            Requirement::Permission("movement:create")
        }
        ("PATCH", ["api", "v1", "batches", _]) => {
            Requirement::Permission("movement:create")
        }
        ("POST", ["api", "v1", "batches", _, "void"]) => {
            Requirement::Permission("movement:create")
        }
        ("DELETE", ["api", "v1", "batches", _]) => {
            Requirement::Permission("movement:create")
        }
        // 库存与盘点
        ("GET", ["api", "v1", "stock"]) => Requirement::Permission("stock:view"),
        ("GET", ["api", "v1", "stocktakes"]) => Requirement::Permission("stocktake:view"),
        ("POST", ["api", "v1", "stocktakes"]) => Requirement::Permission("stocktake:write"),
        ("GET", ["api", "v1", "stocktakes", _]) => Requirement::Permission("stocktake:view"),
        // 提交盘点是现场动作，审核/驳回/作废只归管理员。
        ("POST", ["api", "v1", "stocktakes", _, "submit"]) => {
            Requirement::Permission("stocktake:write")
        }
        ("POST", ["api", "v1", "stocktakes", _, "approve"]) => {
            Requirement::Permission("stocktake:review")
        }
        ("POST", ["api", "v1", "stocktakes", _, "reject"]) => {
            Requirement::Permission("stocktake:review")
        }
        ("POST", ["api", "v1", "stocktakes", _, "void"]) => {
            Requirement::Permission("stocktake:review")
        }
        // 对账与杂费
        ("GET", ["api", "v1", "recon", "summary"]) => Requirement::Permission("recon:view"),
        ("GET", ["api", "v1", "recon", "lines"]) => Requirement::Permission("recon:view"),
        ("GET", ["api", "v1", "recon", "batches"]) => Requirement::Permission("recon:view"),
        ("PATCH", ["api", "v1", "recon", "lines", _, "settle"]) => {
            Requirement::Permission("recon:write")
        }
        ("POST", ["api", "v1", "recon", "lines", _, "receipt"]) => {
            Requirement::Permission("recon:write")
        }
        ("DELETE", ["api", "v1", "recon", "lines", _, "receipt"]) => {
            Requirement::Permission("recon:write")
        }
        ("GET", ["api", "v1", "fees"]) => Requirement::Permission("recon:view"),
        ("POST", ["api", "v1", "fees"]) => Requirement::Permission("fee:write"),
        ("PATCH", ["api", "v1", "fees", _]) => Requirement::Permission("recon:write"),
        ("POST", ["api", "v1", "fees", _, "adjust"]) => {
            Requirement::Permission("recon:write")
        }
        ("POST", ["api", "v1", "fees", _, "settle"]) => {
            Requirement::Permission("recon:write")
        }
        // 报表与结算单
        ("GET", ["api", "v1", "reports", "detail"]) => Requirement::Permission("report:view"),
        ("GET", ["api", "v1", "reports", "inventory"]) => {
            Requirement::Permission("report:view")
        }
        ("GET", ["api", "v1", "reports", "settlement"]) => {
            Requirement::Permission("report:view")
        }
        ("GET", ["api", "v1", "reports", "settlement", "batch"]) => {
            Requirement::Permission("report:view")
        }
        // 设备绑定
        ("GET", ["api", "v1", "devices"]) => Requirement::Permission("device:view"),
        ("POST", ["api", "v1", "devices"]) => Requirement::Permission("device:write"),
        ("PATCH", ["api", "v1", "devices", _]) => Requirement::Permission("device:write"),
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
        assert_eq!(
            required_permission(&Method::POST, "/api/v1/warehouses/3/slots"),
            Requirement::Permission("slot:write")
        );
        assert_eq!(
            required_permission(&Method::PATCH, "/api/v1/slots/9"),
            Requirement::Permission("slot:write")
        );
        assert_eq!(
            required_permission(&Method::GET, "/api/v1/recon/lines"),
            Requirement::Permission("recon:view")
        );
        assert_eq!(
            required_permission(&Method::PATCH, "/api/v1/recon/lines/12/settle"),
            Requirement::Permission("recon:write")
        );
        assert_eq!(
            required_permission(&Method::POST, "/api/v1/recon/lines/12/receipt"),
            Requirement::Permission("recon:write")
        );
        assert_eq!(
            required_permission(&Method::DELETE, "/api/v1/recon/lines/12/receipt"),
            Requirement::Permission("recon:write")
        );
        assert_eq!(
            required_permission(&Method::PATCH, "/api/v1/warehouses/3"),
            Requirement::Permission("warehouse:write")
        );
        assert_eq!(
            required_permission(&Method::GET, "/api/v1/reports/inventory"),
            Requirement::Permission("report:view")
        );
        assert_eq!(
            required_permission(&Method::GET, "/api/v1/slots/holdings"),
            Requirement::Permission("slot:view")
        );
        assert_eq!(
            required_permission(&Method::GET, "/api/v1/inbound-orders/3"),
            Requirement::Permission("record:view")
        );
        assert_eq!(
            required_permission(&Method::POST, "/api/v1/stocktakes/5/submit"),
            Requirement::Permission("stocktake:write")
        );
        assert_eq!(
            required_permission(&Method::POST, "/api/v1/stocktakes/5/approve"),
            Requirement::Permission("stocktake:review")
        );
        assert_eq!(
            required_permission(&Method::POST, "/api/v1/stocktakes/5/reject"),
            Requirement::Permission("stocktake:review")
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
