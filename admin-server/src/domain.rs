//! 仓租与库存扣减的纯函数实现，与 android-app 已修复口径保持一致。
//!
//! - 计费按自然日差（date-only），`charge_days = max(0, days - free_days)`
//! - `rent = round2(charge_days * volume_cbm * unit_price)`
//! - 部分出库未给体积时按剩余箱数比例折算体积
//! - 超发、超容一律拒绝

use chrono::NaiveDate;

/// 金额保留两位小数。空求和会得到 -0.0，这里归一为 0.0，避免显示成 -0.00。
pub fn round2(value: f64) -> f64 {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded == 0.0 {
        0.0
    } else {
        rounded
    }
}

/// 重量保留三位小数。
pub fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// 自然日差：出库日 - 入库日，跨月跨年均按日历天计算。
pub fn days_between(out_date: NaiveDate, in_date: NaiveDate) -> i64 {
    (out_date - in_date).num_days()
}

/// 计费天数：小于等于免租天数时不计费。
pub fn charge_days(days: i64, free_days: i64) -> i64 {
    (days - free_days).max(0)
}

/// 仓租 = 计费天数 × 体积 × 单价，四舍五入两位。
pub fn rent(charge_days: i64, volume_cbm: f64, unit_price: f64) -> f64 {
    round2(charge_days as f64 * volume_cbm * unit_price)
}

/// 一次出入库计算的最终结果。
#[derive(Debug, Clone, PartialEq)]
pub struct RentResult {
    pub days: i64,
    pub charge_days: i64,
    pub rent: f64,
}

pub fn compute_rent(in_date: NaiveDate, out_date: NaiveDate, volume_cbm: f64, free_days: i64, unit_price: f64) -> RentResult {
    let days = days_between(out_date, in_date);
    let charge = charge_days(days, free_days);
    RentResult {
        days,
        charge_days: charge,
        rent: rent(charge, volume_cbm, unit_price),
    }
}

/// 出库拆分：允许整单或部分，未给体积时按箱数比例折算。
#[derive(Debug, Clone, PartialEq)]
pub struct OutboundSplit {
    pub boxes: i64,
    pub volume_cbm: f64,
    pub weight_ton: f64,
    pub is_partial: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutboundError {
    /// 剩余为 0，无法出库。
    Empty,
    /// 出库箱数必须大于 0。
    NonPositive,
    /// 出库箱数超过剩余箱数。
    OverBoxes,
    /// 出库体积超过剩余体积。
    OverVolume,
}

/// 计算本次出库量并校验是否超发。
pub fn split_outbound(
    remaining_boxes: i64,
    remaining_cbm: f64,
    remaining_weight_ton: f64,
    boxes: Option<i64>,
    volume_cbm: Option<f64>,
) -> Result<OutboundSplit, OutboundError> {
    if remaining_boxes <= 0 {
        return Err(OutboundError::Empty);
    }
    let boxes = boxes.unwrap_or(remaining_boxes);
    if boxes <= 0 {
        return Err(OutboundError::NonPositive);
    }
    if boxes > remaining_boxes {
        return Err(OutboundError::OverBoxes);
    }

    let volume = match volume_cbm {
        Some(value) => value,
        None if boxes == remaining_boxes => remaining_cbm,
        None => round2(remaining_cbm * boxes as f64 / remaining_boxes as f64),
    };
    if volume <= 0.0 {
        return Err(OutboundError::NonPositive);
    }
    // 浮点误差容忍 0.001。
    if volume > remaining_cbm + 0.001 {
        return Err(OutboundError::OverVolume);
    }

    let weight = if boxes == remaining_boxes {
        remaining_weight_ton
    } else {
        round3(remaining_weight_ton * boxes as f64 / remaining_boxes as f64)
    };

    Ok(OutboundSplit {
        boxes,
        volume_cbm: round3(volume.min(remaining_cbm)),
        weight_ton: weight.min(remaining_weight_ton),
        is_partial: boxes < remaining_boxes || (remaining_cbm - volume).abs() > 0.001,
    })
}

/// 入库体积校验：返回体积是否可放入。
pub fn fits_capacity(used_cbm: f64, volume_cbm: f64, capacity_cbm: f64) -> bool {
    used_cbm + volume_cbm <= capacity_cbm + 0.0001
}

pub fn fits_weight(used_weight_ton: f64, weight_ton: f64, max_weight_ton: f64) -> bool {
    used_weight_ton + weight_ton <= max_weight_ton + 0.0001
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").expect("valid date")
    }

    #[test]
    fn days_are_calendar_differences() {
        assert_eq!(days_between(d("2026-01-31"), d("2026-01-01")), 30);
        assert_eq!(days_between(d("2026-03-01"), d("2026-02-01")), 28);
        assert_eq!(days_between(d("2026-01-01"), d("2026-01-01")), 0);
    }

    #[test]
    fn free_days_boundary_is_zero_charge() {
        // 正好用满免租天数：不计费
        assert_eq!(charge_days(7, 7), 0);
        assert_eq!(compute_rent(d("2026-01-01"), d("2026-01-08"), 10.0, 7, 2.0).rent, 0.0);
        // 超出免租天数：只收超出部分
        assert_eq!(charge_days(8, 7), 1);
        assert_eq!(charge_days(30, 7), 23);
        // 不足免租天数：仍为 0
        assert_eq!(charge_days(3, 7), 0);
    }

    #[test]
    fn rent_rounds_to_two_decimals() {
        assert_eq!(rent(1, 3.333, 1.5), 5.0);
        assert_eq!(rent(23, 12.345, 2.2), 624.66);
        assert_eq!(round2(2.345), 2.35);
        assert_eq!(round3(1.23456), 1.235);
    }

    #[test]
    fn whole_outbound_keeps_all_remaining() {
        let split = split_outbound(10, 12.5, 3.75, None, None).expect("whole outbound");
        assert_eq!(split.boxes, 10);
        assert_eq!(split.volume_cbm, 12.5);
        assert!(!split.is_partial);
    }

    #[test]
    fn partial_outbound_twice_deducts_proportionally() {
        // 第一次：10 箱出 4 箱，体积按比例 12.0 → 4.8
        let first = split_outbound(10, 12.0, 6.0, Some(4), None).expect("first partial");
        assert_eq!(first.boxes, 4);
        assert_eq!(first.volume_cbm, 4.8);
        assert!(first.is_partial);

        let remaining_boxes = 10 - first.boxes;
        let remaining_cbm = round3(12.0 - first.volume_cbm);
        assert_eq!(remaining_boxes, 6);
        assert_eq!(remaining_cbm, 7.2);

        // 第二次：再出 3 箱，体积 7.2 * 3 / 6 = 3.6
        let second = split_outbound(remaining_boxes, remaining_cbm, 6.0, Some(3), None)
            .expect("second partial");
        assert_eq!(second.boxes, 3);
        assert_eq!(second.volume_cbm, 3.6);
        assert_eq!(remaining_boxes - second.boxes, 3);
    }

    #[test]
    fn over_boxes_or_volume_is_rejected() {
        assert_eq!(
            split_outbound(10, 12.0, 6.0, Some(11), None),
            Err(OutboundError::OverBoxes)
        );
        assert_eq!(
            split_outbound(10, 12.0, 6.0, Some(5), Some(12.5)),
            Err(OutboundError::OverVolume)
        );
        assert_eq!(
            split_outbound(0, 0.0, 0.0, None, None),
            Err(OutboundError::Empty)
        );
        assert_eq!(
            split_outbound(10, 12.0, 6.0, Some(0), None),
            Err(OutboundError::NonPositive)
        );
    }

    #[test]
    fn capacity_and_weight_limits() {
        // 超容拒绝
        assert!(!fits_capacity(8.0, 2.5, 10.0));
        assert!(fits_capacity(8.0, 2.0, 10.0));
        // 超重拒绝
        assert!(!fits_weight(4.5, 1.0, 5.0));
        assert!(fits_weight(4.0, 1.0, 5.0));
    }
}
