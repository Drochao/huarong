//! 角色到权限的映射，是后端唯一的权限判定来源；前端只按下发结果渲染菜单。

/// 权限点按「页面:动作」命名，与后台原型 14 个页面一一对应。
pub const ALL_PERMISSIONS: &[&str] = &[
    "dashboard:view",
    "stock:view",
    "slot:view",
    "slot:write",
    "mark:view",
    "mark:write",
    "record:view",
    "record:export",
    "stocktake:view",
    // 现场账号可创建/提交盘点；审核、驳回、作废仅管理员。
    "stocktake:write",
    "stocktake:review",
    "movement:view",
    "movement:create",
    "transfer:view",
    "transfer:write",
    "recon:view",
    "recon:write",
    "fee:write",
    "report:view",
    "report:export",
    "customer:view",
    "customer:write",
    "salesperson:view",
    "salesperson:write",
    "product:view",
    "product:write",
    "warehouse:view",
    "warehouse:write",
    "device:view",
    "device:write",
    "user:view",
    "user:write",
];

/// 办公室文员：业务页面可用；客户费率与品名只读；
/// 盘点记录、业务员管理、仓库管理、设备绑定、账号管理不可用。
const CLERK_PERMISSIONS: &[&str] = &[
    "dashboard:view",
    "stock:view",
    "slot:view",
    "slot:write",
    "mark:view",
    "mark:write",
    "record:view",
    "record:export",
    // 仓库端一体机现场要能发起、提交并查看盘点记录；审核权限点只给管理员。
    "stocktake:view",
    "stocktake:write",
    "movement:view",
    "movement:create",
    "transfer:view",
    "transfer:write",
    "recon:view",
    "recon:write",
    // 现场端入库/出库要能录现场杂费；调整与结算仍走 recon:write。
    "fee:write",
    "report:view",
    "report:export",
    "customer:view",
    // PRD 3.1.1 写「业务员管理文员不可见」，本轮按团队口径给文员只读，写仍归管理员。
    "salesperson:view",
    "product:view",
];

pub const ROLES: &[&str] = &["admin", "clerk"];

pub fn is_valid_role(role: &str) -> bool {
    ROLES.contains(&role)
}

pub fn permissions_for(role: &str) -> &'static [&'static str] {
    match role {
        "admin" => ALL_PERMISSIONS,
        "clerk" => CLERK_PERMISSIONS,
        _ => &[],
    }
}

pub fn has_permission(role: &str, permission: &str) -> bool {
    permissions_for(role).contains(&permission)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_owns_every_permission() {
        for permission in ALL_PERMISSIONS {
            assert!(has_permission("admin", permission), "admin missing {permission}");
        }
    }

    #[test]
    fn clerk_keeps_business_pages_but_loses_admin_pages() {
        for permission in [
            "dashboard:view",
            "stock:view",
            "movement:create",
            "slot:write",
            "recon:write",
            "report:export",
            "customer:view",
            "product:view",
            "mark:write",
            "transfer:view",
            "transfer:write",
            "salesperson:view",
            "stocktake:view",
            "stocktake:write",
        ] {
            assert!(has_permission("clerk", permission), "clerk missing {permission}");
        }

        for permission in [
            "salesperson:write",
            "warehouse:view",
            "warehouse:write",
            "device:view",
            "device:write",
            "user:view",
            "user:write",
            // 客户费率与品名对文员只读
            "customer:write",
            "product:write",
            // 盘点审核只归管理员，避免文员自助调账。
            "stocktake:review",
        ] {
            assert!(!has_permission("clerk", permission), "clerk must not have {permission}");
        }
    }

    #[test]
    fn unknown_role_has_no_permission() {
        assert!(permissions_for("guest").is_empty());
        assert!(!has_permission("operator", "dashboard:view"));
    }

    #[test]
    fn only_admin_and_clerk_are_valid_roles() {
        assert!(is_valid_role("admin"));
        assert!(is_valid_role("clerk"));
        assert!(!is_valid_role("operator"));
        assert!(!is_valid_role(""));
    }
}
