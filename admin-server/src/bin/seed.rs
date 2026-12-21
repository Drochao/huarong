//! 演示种子数据：客户费率、品名、仓库库位、出入库单、杂费与设备。
//!
//! 幂等：`biz_customer` 已有数据时直接跳过。
//! 用法：`cargo run --bin seed`（默认 sqlite://data/huarong.db，可用 DATABASE_URL 覆盖）

use chrono::{Duration, NaiveDate, Utc};
use huarong_admin_server::auth;
use huarong_admin_server::config::Config;
use huarong_admin_server::db;
use huarong_admin_server::domain;
use sqlx::{SqlitePool};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("info")
        .init();

    let config = Config::from_env();
    std::fs::create_dir_all("data")?;
    let pool = db::connect(&config.database_url).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    auth::ensure_admin(&pool, &config.admin_password).await?;

    let existing: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM biz_customer")
        .fetch_one(&pool)
        .await?;
    if existing > 0 {
        println!("业务数据已存在（{existing} 个客户），跳过种子初始化。");
        return Ok(());
    }

    seed_users(&pool).await?;
    let customers = seed_customers(&pool).await?;
    let products = seed_products(&pool).await?;
    let warehouses = seed_warehouses(&pool).await?;
    seed_batches(&pool, &customers, &products, &warehouses).await?;
    seed_fees(&pool, customers[0].id).await?;
    seed_devices(&pool, warehouses[0].id).await?;

    println!("种子数据初始化完成：3 客户 / 6 品名 / 3 仓库 9 库位 / 5 入库（含 1 条超时样本）/ 2 出库 / 2 杂费 / 2 设备。");
    println!("演示账号：admin / {}（管理员），clerk / clerk12345（文员，只读客户费率与品名）", config.admin_password);
    Ok(())
}

async fn seed_users(pool: &SqlitePool) -> anyhow::Result<()> {
    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM sys_user WHERE username = 'clerk'")
        .fetch_optional(pool)
        .await?;
    if exists.is_none() {
        let hash = auth::hash_password("clerk12345")?;
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "INSERT INTO sys_user (username, password_hash, display_name, role, status, created_at, updated_at) \
             VALUES ('clerk', ?, '李倩', 'clerk', 'active', ?, ?)",
        )
        .bind(hash)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;
    }
    Ok(())
}

struct SeedCustomer {
    id: i64,
    rate_id: i64,
    unit_price: f64,
    free_days: i64,
    billing_unit: String,
}

async fn seed_customers(pool: &SqlitePool) -> anyhow::Result<Vec<SeedCustomer>> {
    let ts = Utc::now().to_rfc3339();
    let rows = [
        ("C001", "华东物流有限公司", "华东物流", "张伟", "13800001111"),
        ("C002", "远洋国际贸易", "远洋贸易", "陈静", "13800002222"),
        ("C003", "顺达五金制品厂", "顺达五金", "李强", "13800003333"),
    ];
    let mut result = Vec::new();
    for (index, (code, name, alias, contact, phone)) in rows.iter().enumerate() {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO biz_customer (code, name, alias, contact, phone, status, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, 'active', ?, ?) RETURNING id",
        )
        .bind(code)
        .bind(name)
        .bind(alias)
        .bind(contact)
        .bind(phone)
        .bind(&ts)
        .bind(&ts)
        .fetch_one(pool)
        .await?;

        let (price, free_days) = match index {
            0 => (2.5, 7),
            1 => (2.2, 10),
            _ => (1.8, 5),
        };
        let rate_id: i64 = sqlx::query_scalar(
            "INSERT INTO biz_customer_rate (customer_id, name, unit_price, free_days, billing_unit, \
             is_default, status, created_at) VALUES (?, '标准仓租', ?, ?, 'cbm_day', 1, 'active', ?) \
             RETURNING id",
        )
        .bind(id)
        .bind(price)
        .bind(free_days)
        .bind(&ts)
        .fetch_one(pool)
        .await?;
        // 唛头档案：现场点选后入库自动带出短码/柜号/原文快照。
        for (seq, (container, note)) in [
            ("MSCU1234567", "常走 1 号柜"),
            ("COSU7654321", "常走 2 号柜"),
        ]
        .iter()
        .enumerate()
        {
            sqlx::query(
                "INSERT INTO biz_mark (customer_id, salesperson_id, short_code, mark_text, usage_note, \
                 container_no, status, created_at, updated_at) \
                 VALUES (?, NULL, ?, ?, ?, ?, 'active', ?, ?)",
            )
            .bind(id)
            .bind(format!("{}-{:02}", code, seq + 1))
            .bind(format!("{name} 唛头 {}", seq + 1))
            .bind(note)
            .bind(container)
            .bind(&ts)
            .bind(&ts)
            .execute(pool)
            .await?;
        }

        result.push(SeedCustomer {
            id,
            rate_id,
            unit_price: price,
            free_days,
            billing_unit: "cbm_day".to_string(),
        });
    }
    Ok(result)
}

async fn seed_products(pool: &SqlitePool) -> anyhow::Result<Vec<i64>> {
    let ts = Utc::now().to_rfc3339();
    let rows = [
        ("P001", "钢材", "Q235 卷板", 7.85),
        ("P002", "塑料粒子", "PP 颗粒", 0.6),
        ("P003", "纸箱包装", "三层瓦楞", 0.25),
        ("P004", "铝型材", "6063 型材", 2.7),
        ("P005", "化工原料", "桶装树脂", 1.2),
        ("P006", "日用百货", "混装", 0.35),
    ];
    let mut ids = Vec::new();
    for (code, name, spec, density) in rows {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO biz_product (code, name, spec, density, billing_unit, status, created_at, updated_at) \
             VALUES (?, ?, ?, ?, 'cbm_day', 'active', ?, ?) RETURNING id",
        )
        .bind(code)
        .bind(name)
        .bind(spec)
        .bind(density)
        .bind(&ts)
        .bind(&ts)
        .fetch_one(pool)
        .await?;
        ids.push(id);
    }
    Ok(ids)
}

struct SeedWarehouse {
    id: i64,
    slots: Vec<i64>,
}

async fn seed_warehouses(pool: &SqlitePool) -> anyhow::Result<Vec<SeedWarehouse>> {
    let ts = Utc::now().to_rfc3339();
    let rows = [
        ("WH-A", "一号仓", "上海市宝山区真陈路 1 号"),
        ("WH-B", "二号仓", "上海市嘉定区曹安公路 88 号"),
        ("WH-C", "三号仓", "苏州市工业园区星港街 199 号"),
    ];
    let mut result = Vec::new();
    for (code, name, address) in rows {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO biz_warehouse (code, name, address, status, created_at) \
             VALUES (?, ?, ?, 'active', ?) RETURNING id",
        )
        .bind(code)
        .bind(name)
        .bind(address)
        .bind(&ts)
        .fetch_one(pool)
        .await?;
        let mut slots = Vec::new();
        for suffix in ["01", "02", "03"] {
            let slot_code = format!("{code}-{suffix}");
            let slot_id: i64 = sqlx::query_scalar(
                "INSERT INTO biz_slot (warehouse_id, code, capacity_cbm, max_weight_ton, \
                 used_cbm, used_weight_ton, status) VALUES (?, ?, 100, 50, 0, 0, 'active') RETURNING id",
            )
            .bind(id)
            .bind(&slot_code)
            .fetch_one(pool)
            .await?;
            slots.push(slot_id);
        }
        result.push(SeedWarehouse { id, slots });
    }
    Ok(result)
}

async fn seed_batches(
    pool: &SqlitePool,
    customers: &[SeedCustomer],
    products: &[i64],
    warehouses: &[SeedWarehouse],
) -> anyhow::Result<()> {
    let ts = Utc::now().to_rfc3339();
    let today = Utc::now().date_naive();

    // (客户下标, 品名下标记, 仓库下标, 库位下标, 箱数, 体积, 入库天数前, 柜号)
    // 末行是超时回归样本：远洋（免租 10 天）入库 45 天，计费天数 35 > 30，报表应判定超时。
    let rows: [(usize, usize, usize, usize, i64, f64, i64, &str); 5] = [
        (0, 0, 0, 0, 20, 4.0, 20, "CONT-A101"),
        (1, 1, 1, 0, 60, 12.0, 12, "CONT-B202"),
        (2, 2, 2, 0, 80, 20.0, 6, "CONT-C303"),
        (0, 3, 0, 1, 30, 6.0, 2, "CONT-A102"),
        (1, 4, 1, 1, 40, 8.0, 45, "CONT-B205"),
    ];

    let mut batches: Vec<(i64, i64, f64, f64, i64, String)> = Vec::new();
    for (index, (customer_index, product_index, warehouse_index, slot_index, boxes, cbm, days_ago, container)) in
        rows.iter().enumerate()
    {
        let customer = &customers[*customer_index];
        let product_id = products[*product_index];
        let warehouse = &warehouses[*warehouse_index];
        let slot_id = warehouse.slots[*slot_index];
        let density: f64 = sqlx::query_scalar("SELECT density FROM biz_product WHERE id = ?")
            .bind(product_id)
            .fetch_one(pool)
            .await?;
        let weight = domain::round3(cbm * density);
        let inbound_at = (today - Duration::days(*days_ago))
            .format("%Y-%m-%d")
            .to_string();
        let batch_no = format!("IN-{}-{:04}", inbound_at.replace('-', ""), index + 1);

        let id: i64 = sqlx::query_scalar(
            "INSERT INTO biz_batch (batch_no, customer_id, product_id, warehouse_id, slot_id, \
             container_no, mark_no, rate_id, billing_unit, unit_price, free_days, boxes, volume_cbm, \
             weight_ton, remaining_boxes, remaining_cbm, remaining_weight_ton, status, inbound_at, \
             created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'confirmed', ?, ?, ?) RETURNING id",
        )
        .bind(&batch_no)
        .bind(customer.id)
        .bind(product_id)
        .bind(warehouse.id)
        .bind(slot_id)
        .bind(container)
        .bind(format!("MK-{}", index + 1))
        .bind(customer.rate_id)
        .bind(&customer.billing_unit)
        .bind(customer.unit_price)
        .bind(customer.free_days)
        .bind(boxes)
        .bind(cbm)
        .bind(weight)
        .bind(boxes)
        .bind(cbm)
        .bind(weight)
        .bind(&inbound_at)
        .bind(&ts)
        .bind(&ts)
        .fetch_one(pool)
        .await?;
        sqlx::query(
            "UPDATE biz_slot SET used_cbm = used_cbm + ?, used_weight_ton = used_weight_ton + ? WHERE id = ?",
        )
        .bind(cbm)
        .bind(weight)
        .bind(slot_id)
        .execute(pool)
        .await?;
        // 演示数据同样是「单库位」分摊，保证多库位结构与老数据一致。
        sqlx::query(
            "INSERT INTO biz_batch_slot (batch_id, slot_id, boxes, volume_cbm, weight_ton, \
             remaining_boxes, remaining_cbm, remaining_weight_ton, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(slot_id)
        .bind(boxes)
        .bind(cbm)
        .bind(weight)
        .bind(boxes)
        .bind(cbm)
        .bind(weight)
        .bind(&ts)
        .bind(&ts)
        .execute(pool)
        .await?;
        batches.push((id, slot_id, *cbm, weight, *boxes, inbound_at));
    }

    // 出库 1：整单出库（批次 1）
    seed_outbound(
        pool,
        &customers[0],
        &batches[0],
        batches[0].4,
        batches[0].2,
        today - Duration::days(2),
    )
    .await?;
    // 出库 2：部分出库（批次 2，出 20/60 箱）
    seed_outbound(
        pool,
        &customers[1],
        &batches[1],
        20,
        domain::round3(batches[1].2 * 20.0 / 60.0),
        today - Duration::days(1),
    )
    .await?;
    Ok(())
}

async fn seed_outbound(
    pool: &SqlitePool,
    customer: &SeedCustomer,
    batch: &(i64, i64, f64, f64, i64, String),
    boxes: i64,
    cbm: f64,
    out_date: NaiveDate,
) -> anyhow::Result<()> {
    let batch_id = batch.0;
    let slot_id = batch.1;
    let weight = batch.3;
    let total_boxes = batch.4;
    let inbound_at = batch.5.clone();
    let weight_out = domain::round3(weight * boxes as f64 / total_boxes as f64);
    let in_date = NaiveDate::parse_from_str(&inbound_at, "%Y-%m-%d")?;
    let days = domain::days_between(out_date, in_date);
    let charge = domain::charge_days(days, customer.free_days);
    let rent = domain::rent(charge, cbm, customer.unit_price);
    let is_partial = i64::from(boxes < total_boxes);
    let out_at = out_date.format("%Y-%m-%d").to_string();
    let out_no = format!("OUT-{}-{:04}", out_at.replace('-', ""), batch_id);
    let ts = Utc::now().to_rfc3339();
    let customer_id: i64 = sqlx::query_scalar("SELECT customer_id FROM biz_batch WHERE id = ?")
        .bind(batch_id)
        .fetch_one(pool)
        .await?;
    let product_id: i64 = sqlx::query_scalar("SELECT product_id FROM biz_batch WHERE id = ?")
        .bind(batch_id)
        .fetch_one(pool)
        .await?;
    let warehouse_id: i64 = sqlx::query_scalar("SELECT warehouse_id FROM biz_batch WHERE id = ?")
        .bind(batch_id)
        .fetch_one(pool)
        .await?;

    sqlx::query(
        "INSERT INTO biz_outbound (out_no, batch_id, customer_id, product_id, warehouse_id, \
         slot_id, boxes, volume_cbm, weight_ton, rent, is_partial, charge_days, days, status, \
         out_at, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'confirmed', ?, ?, ?)",
    )
    .bind(&out_no)
    .bind(batch_id)
    .bind(customer_id)
    .bind(product_id)
    .bind(warehouse_id)
    .bind(slot_id)
    .bind(boxes)
    .bind(cbm)
    .bind(weight_out)
    .bind(rent)
    .bind(is_partial)
    .bind(charge)
    .bind(days)
    .bind(&out_at)
    .bind(&ts)
    .bind(&ts)
    .execute(pool)
    .await?;

    sqlx::query(
        "UPDATE biz_batch SET remaining_boxes = remaining_boxes - ?, \
         remaining_cbm = ROUND(remaining_cbm - ?, 3), \
         remaining_weight_ton = ROUND(remaining_weight_ton - ?, 3), updated_at = ? WHERE id = ?",
    )
    .bind(boxes)
    .bind(cbm)
    .bind(weight_out)
    .bind(&ts)
    .bind(batch_id)
    .execute(pool)
    .await?;

    sqlx::query(
        "UPDATE biz_batch_slot SET remaining_boxes = MAX(0, remaining_boxes - ?), \
         remaining_cbm = MAX(0, ROUND(remaining_cbm - ?, 3)), \
         remaining_weight_ton = MAX(0, ROUND(remaining_weight_ton - ?, 3)), updated_at = ? \
         WHERE batch_id = ?",
    )
    .bind(boxes)
    .bind(cbm)
    .bind(weight_out)
    .bind(&ts)
    .bind(batch_id)
    .execute(pool)
    .await?;

    sqlx::query(
        "UPDATE biz_slot SET used_cbm = MAX(0, ROUND(used_cbm - ?, 3)), \
         used_weight_ton = MAX(0, ROUND(used_weight_ton - ?, 3)) WHERE id = ?",
    )
    .bind(cbm)
    .bind(weight_out)
    .bind(slot_id)
    .execute(pool)
    .await?;

    Ok(())
}

async fn seed_fees(pool: &SqlitePool, customer_id: i64) -> anyhow::Result<()> {
    let ts = Utc::now().to_rfc3339();
    let today = Utc::now().date_naive();
    let rows = [
        ("装卸费", 200.0, 0, 3),
        ("叉车使用费", 150.0, 1, 5),
    ];
    for (index, (item, amount, paid, days_ago)) in rows.iter().enumerate() {
        let fee_date = (today - Duration::days(*days_ago))
            .format("%Y-%m-%d")
            .to_string();
        let fee_no = format!("FY-{}-{:04}", fee_date.replace('-', ""), index + 1);
        sqlx::query(
            "INSERT INTO biz_fee (fee_no, customer_id, category, item, amount, paid, fee_date, \
             ref_no, note, created_at, settle_ref, settle_date) \
             VALUES (?, ?, 'other', ?, ?, ?, ?, '', '', ?, ?, ?)",
        )
        .bind(&fee_no)
        .bind(customer_id)
        .bind(item)
        .bind(amount)
        .bind(paid)
        .bind(&fee_date)
        .bind(&ts)
        .bind(if *paid == 1 { Some("MANUAL") } else { None })
        .bind(if *paid == 1 { Some(fee_date.clone()) } else { None })
        .execute(pool)
        .await?;
    }
    Ok(())
}

async fn seed_devices(pool: &SqlitePool, warehouse_id: i64) -> anyhow::Result<()> {
    let ts = Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO biz_device (device_no, warehouse_id, status, bound_at, created_at) \
         VALUES ('DEV-001', ?, 'bound', ?, ?)",
    )
    .bind(warehouse_id)
    .bind(&ts)
    .bind(&ts)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO biz_device (device_no, warehouse_id, status, bound_at, created_at) \
         VALUES ('DEV-002', NULL, 'unbound', NULL, ?)",
    )
    .bind(&ts)
    .execute(pool)
    .await?;
    Ok(())
}
