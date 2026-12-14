package com.huarong.wms.data

import kotlinx.serialization.Serializable

@Serializable
data class Rate(
    val id: String,
    val name: String,
    val price: Double,
    val free: Int,
    val def: Boolean = false,
    val active: Boolean = true
)

@Serializable
data class Customer(
    val id: Int,
    val name: String,
    val alias: String,
    val rates: List<Rate>
)

@Serializable
data class Mark(
    val no: String,
    val use: String,
    val text: String
)

@Serializable
data class InventoryItem(
    val id: String,
    val custId: Int,
    val product: String,
    val inDate: String,
    var ctns: Int,
    var cbm: Double,
    var wt: Int = 0,
    val wh: String,
    var status: String = "in",
    var mark: String = "",
    var slot: String = "",
    var slotOver: Boolean = false,
    val by: String = "",
    val backfill: Boolean = false
)

@Serializable
data class OutRecord(
    val id: String,
    val invId: String,
    val wh: String,
    val date: String,
    val time: String,
    var voided: Boolean = false,
    var rent: Double = 0.0,
    var cbm: Double = 0.0,
    var wt: Int = 0,
    var ctns: Int = 0,
    var part: Boolean = false,
    val by: String = "",
    val rateId: String = "",
    val rateName: String = "",
    val ratePrice: Double = 0.0,
    val rateFree: Int = 0
)

@Serializable
data class FeeRecord(
    val id: String,
    val custId: Int,
    val item: String,
    var amt: Double,
    var paid: Boolean = false,
    val date: String,
    val wh: String,
    val src: String,
    val ref: String,
    val by: String = "",
    var settleRef: String? = null,
    var settleDate: String? = null
)

@Serializable
data class Slot(
    val code: String,
    val wh: String,
    val cap: Double,
    var used: Double,
    val wcap: Int,
    var wused: Int,
    val rack: String,
    val level: Int,
    var cust: Int? = null,
    var mark: String? = null
) {
    fun shelf(): String = if (rack.isNotEmpty()) "$rack · $level 层" else "地堆"
}

@Serializable
data class DeviceInfo(
    val bound: Boolean = true,
    val no: String = "DEV-0031",
    val wh: String? = "D2"
)

@Serializable
data class AppData(
    val inventory: MutableList<InventoryItem>,
    val outs: MutableList<OutRecord>,
    val fees: MutableList<FeeRecord>,
    val slots: MutableList<Slot>,
    var device: DeviceInfo = DeviceInfo(),
    var seq: Int = 1,
    var feeSeq: Int = 1,
    var stSeq: Int = 0,
    /** 未完成盘点任务的单号与开始日期，落盘后重启仍保持仓库锁定 */
    var stTaskNo: String? = null,
    var stTaskStart: String? = null
)

data class DraftFee(
    val item: String,
    var amt: Double,
    var paid: Boolean = false
)

data class AllocationCell(
    val item: InventoryItem,
    val code: String,
    val ctns: Int,
    val cbm: Double
) {
    val key: String get() = item.id + "|" + code
}

data class SlotSuggestion(
    val first: Slot?,
    val sameMark: Boolean,
    val group: List<Slot>
)

data class CalcResult(
    val customer: Customer,
    val rate: Rate,
    val days: Int,
    val billDays: Int,
    val rent: Double
)
