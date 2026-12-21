package com.huarong.wms.data

import java.util.Locale

/** 现场端只做展示与预估，仓租以后台返回值为准。 */
object Fmt {

    fun round2(v: Double): Double = Math.round(v * 100) / 100.0

    fun round3(v: Double): Double = Math.round(v * 1000) / 1000.0

    fun money(v: Double): String = "¥" + String.format(Locale.CHINA, "%.2f", v)

    fun num(v: Double): String =
        if (v == Math.floor(v)) v.toInt().toString() else String.format(Locale.CHINA, "%.2f", v)

    /** 输入框回填用：整数不带小数点，避免出现 "12.0"。 */
    fun numPlain(v: Double): String =
        if (v == Math.floor(v)) v.toInt().toString() else String.format(Locale.CHINA, "%.2f", v)

    fun weightOf(density: Double, cbm: Double): Double = round3(density * cbm)

    /** 在库天数（含入库当日，与后台 domain::days_between 口径一致）。 */
    fun daysBetween(from: String, to: String): Int =
        Math.max(0, DateUtil.daysBetween(to, from))

    fun chargeDays(days: Int, freeDays: Int): Int = Math.max(0, days - freeDays)

    fun estimateRent(
        inboundAt: String,
        today: String,
        freeDays: Int,
        billingUnit: String,
        unitPrice: Double,
        cbm: Double,
        weightTon: Double
    ): Pair<Int, Double> {
        val days = daysBetween(inboundAt, today)
        val charge = chargeDays(days, freeDays)
        val base = if (billingUnit == "ton_day") weightTon else cbm
        return charge to round2(charge * base * unitPrice)
    }

    /**
     * 后台一个批次只落一个库位，这里按「放得下且剩余体积最小」推荐，
     * 与后台 recommend_slot 的排序口径一致；无满足项时返回剩余空间最大的库位。
     */
    fun recommendSlot(slots: List<Slot>, cbm: Double, weightTon: Double): Slot? {
        val active = slots.filter { it.status == "active" }
        val fitted = active.filter { it.freeCbm >= cbm && it.freeWeightTon >= weightTon }
        return fitted.minByOrNull { it.freeCbm }
            ?: active.maxByOrNull { it.freeCbm }
    }

    fun rateOf(rates: List<CustomerRate>): CustomerRate? =
        rates.firstOrNull { it.isDefault == 1 && it.status == "active" }
            ?: rates.firstOrNull { it.status == "active" }

    fun warehouseLabel(wh: Warehouse?): String =
        if (wh == null) "未选择仓库" else "${wh.name} · ${wh.code}"
}
