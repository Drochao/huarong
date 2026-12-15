//! 业务接口的公共类型与工具。

pub mod catalog;
pub mod finance;
pub mod movement;
pub mod sales;
pub mod stock;
pub mod transfer;

use chrono::{Datelike, NaiveDate, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

pub const DEFAULT_PAGE_SIZE: i64 = 20;
pub const MAX_PAGE_SIZE: i64 = 100;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub keyword: Option<String>,
}

impl PageQuery {
    pub fn page(&self) -> i64 {
        self.page.unwrap_or(1).max(1)
    }

    pub fn page_size(&self) -> i64 {
        self.page_size.unwrap_or(DEFAULT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE)
    }

    pub fn offset(&self) -> i64 {
        (self.page() - 1) * self.page_size()
    }

    pub fn keyword(&self) -> Option<String> {
        self.keyword
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| format!("%{value}%"))
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
}

impl<T> Page<T> {
    pub fn new(items: Vec<T>, total: i64, page: i64, page_size: i64) -> Self {
        Self {
            items,
            total,
            page,
            page_size,
        }
    }
}

pub fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub fn today() -> String {
    Utc::now().date_naive().format("%Y-%m-%d").to_string()
}

pub fn parse_date(value: &str, field: &str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| AppError::BadRequest(format!("{field} 需为 yyyy-MM-dd 格式")))
}

pub fn month_end(month: &str) -> Result<String, AppError> {
    let start = NaiveDate::parse_from_str(&format!("{month}-01"), "%Y-%m-%d")
        .map_err(|_| AppError::BadRequest("month 需为 yyyy-MM 格式".to_string()))?;
    let next = if start.month() == 12 {
        NaiveDate::from_ymd_opt(start.year() + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(start.year(), start.month() + 1, 1)
    }
    .ok_or_else(|| AppError::BadRequest("month 非法".to_string()))?;
    Ok((next - chrono::Duration::days(1))
        .format("%Y-%m-%d")
        .to_string())
}

/// 生成当日流水单号，如 `IN-20260101-0003`。
pub async fn next_doc_no(
    pool: &sqlx::SqlitePool,
    table: &str,
    column: &str,
    prefix: &str,
    date: &str,
) -> Result<String, AppError> {
    let head = format!("{prefix}-{}-", date.replace('-', ""));
    let pattern = format!("{head}%");
    let sql = format!(
        "SELECT COUNT(*) FROM {table} WHERE {column} LIKE ?"
    );
    let count: i64 = sqlx::query_scalar(&sql)
        .bind(&pattern)
        .fetch_one(pool)
        .await?;
    Ok(format!("{head}{:04}", count + 1))
}

pub fn require_text(value: &str, field: &str, max: usize) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(AppError::BadRequest(format!("{field}不能为空")));
    }
    if value.chars().count() > max {
        return Err(AppError::BadRequest(format!("{field}最长 {max} 字")));
    }
    Ok(value.to_string())
}

pub fn optional_text(value: Option<String>, max: usize) -> Result<String, AppError> {
    let value = value.unwrap_or_default();
    let value = value.trim();
    if value.chars().count() > max {
        return Err(AppError::BadRequest(format!("内容最长 {max} 字")));
    }
    Ok(value.to_string())
}
