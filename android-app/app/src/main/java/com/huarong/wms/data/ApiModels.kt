package com.huarong.wms.data

import kotlinx.serialization.Serializable

/**
 * 与 admin-server（src/biz）一一对应的接口模型。
 * 字段名使用后台 serde 的 camelCase 输出，不做本地改名，便于对照契约。
 */

@Serializable
data class UserView(
    val id: Long,
    val username: String,
    val displayName: String,
    val role: String,
    val permissions: List<String> = emptyList()
)

@Serializable
data class LoginRequest(
    val username: String,
    val password: String,
    val remember: Boolean = true
)

@Serializable
data class LoginResponse(
    val user: UserView,
    val csrfToken: String
)

@Serializable
data class MeResponse(val user: UserView)

@Serializable
data class Page<T>(
    val items: List<T> = emptyList(),
    val total: Long = 0,
    val page: Int = 1,
    val pageSize: Int = 20
)

@Serializable
data class Customer(
    val id: Long,
    val code: String = "",
    val name: String,
    val alias: String = "",
    val contact: String = "",
    val phone: String = "",
    val status: String = "active"
)

@Serializable
data class CustomerRate(
    val id: Long,
    val customerId: Long = 0,
    val name: String,
    val unitPrice: Double,
    val freeDays: Int,
    val billingUnit: String,
    val isDefault: Int = 0,
    val status: String = "active"
) {
    val unitLabel: String get() = if (billingUnit == "ton_day") "吨/天" else "方/天"
}

@Serializable
data class Product(
    val id: Long,
    val code: String = "",
    val name: String,
    val spec: String = "",
    val density: Double = 0.0,
    val billingUnit: String = "cbm_day",
    val status: String = "active"
)

@Serializable
data class Warehouse(
    val id: Long,
    val code: String,
    val name: String,
    val address: String = "",
    val status: String = "active",
    val slotCount: Int = 0,
    val remainingSlots: Int = 0,
    val availableCbm: Double = 0.0
)

@Serializable
data class Slot(
    val id: Long,
    val warehouseId: Long = 0,
    val warehouseCode: String = "",
    val warehouseName: String = "",
    val code: String,
    val capacityCbm: Double,
    val maxWeightTon: Double,
    val usedCbm: Double = 0.0,
    val usedWeightTon: Double = 0.0,
    val status: String = "active"
) {
    val freeCbm: Double get() = capacityCbm - usedCbm
    val freeWeightTon: Double get() = maxWeightTon - usedWeightTon
    val usageRatio: Double get() = if (capacityCbm > 0.0) usedCbm / capacityCbm else 0.0
}

/** 唛头档案：现场点选后入库单会带出短码、柜号与原文快照。 */
@Serializable
data class Mark(
    val id: Long,
    val shortCode: String,
    val customerId: Long,
    val salespersonId: Long? = null,
    val markText: String = "",
    val usageNote: String = "",
    val containerNo: String = "",
    val status: String = "active"
)

@Serializable
data class StockRow(
    val id: Long,
    val batchNo: String,
    val customerId: Long,
    val customerName: String,
    val productId: Long,
    val productName: String,
    val warehouseId: Long,
    val warehouseCode: String,
    val slotId: Long? = null,
    val slotCode: String = "",
    val slotCodes: String = "",
    val slotPending: Int = 0,
    val containerNo: String = "",
    val markNo: String = "",
    val remainingBoxes: Long,
    val remainingCbm: Double,
    val remainingWeightTon: Double,
    val unitPrice: Double,
    val freeDays: Int,
    val billingUnit: String,
    val inboundAt: String
) {
    val slotLabel: String get() = slotCodes.ifBlank { slotCode }.ifBlank { "待定" }
}

@Serializable
data class StockSummary(
    val totalBoxes: Long = 0,
    val totalCbm: Double = 0.0,
    val totalWeightTon: Double = 0.0,
    val batches: Long = 0
)

@Serializable
data class StockResponse(
    val items: List<StockRow> = emptyList(),
    val total: Long = 0,
    val page: Int = 1,
    val pageSize: Int = 20,
    val summary: StockSummary = StockSummary()
)

@Serializable
data class Batch(
    val id: Long,
    val batchNo: String,
    val customerId: Long,
    val customerName: String = "",
    val productId: Long,
    val productName: String = "",
    val warehouseId: Long,
    val warehouseCode: String = "",
    val slotId: Long? = null,
    val slotCode: String = "",
    val slotCodes: String = "",
    val slotPending: Int = 0,
    val containerNo: String = "",
    val markNo: String = "",
    val markId: Long? = null,
    val billingUnit: String = "cbm_day",
    val unitPrice: Double = 0.0,
    val freeDays: Int = 0,
    val boxes: Long = 0,
    val volumeCbm: Double = 0.0,
    val weightTon: Double = 0.0,
    val remainingBoxes: Long = 0,
    val remainingCbm: Double = 0.0,
    val remainingWeightTon: Double = 0.0,
    val status: String = "confirmed",
    val slotOver: Int = 0,
    val backfill: Int = 0,
    val source: String = "",
    val deviceCode: String = "",
    val inboundAt: String = ""
) {
    val slotLabel: String get() = slotCodes.ifBlank { slotCode }.ifBlank { "待定" }
    val statusLabel: String
        get() = when {
            status == "void" -> "已作废"
            remainingBoxes <= 0L -> "已出库"
            remainingBoxes < boxes -> "部分出库"
            else -> "在库"
        }
}

@Serializable
data class Outbound(
    val id: Long,
    val outNo: String,
    val batchId: Long,
    val batchNo: String = "",
    val customerName: String = "",
    val productName: String = "",
    val warehouseCode: String = "",
    val slotCode: String = "",
    val slotCodes: String = "",
    val boxes: Long = 0,
    val volumeCbm: Double = 0.0,
    val weightTon: Double = 0.0,
    val rent: Double = 0.0,
    val isPartial: Int = 0,
    val chargeDays: Int = 0,
    val days: Int = 0,
    val status: String = "confirmed",
    val outAt: String = "",
    val deviceCode: String = ""
)

@Serializable
data class DashboardCustomer(
    val customerId: Long,
    val customerName: String,
    val batches: Long,
    val boxes: Long,
    val volumeCbm: Double,
    val share: Double
)

@Serializable
data class DashboardSummary(
    val inStockBatches: Long = 0,
    val inStockBoxes: Long = 0,
    val inStockCbm: Double = 0.0,
    val todayInbound: Long = 0,
    val todayOutbound: Long = 0,
    val lockedStocktakes: Long = 0,
    val unpaidFees: Long = 0,
    val totalCustomers: Long = 0,
    val customers: List<DashboardCustomer> = emptyList()
)

/** 现场杂费；未付杂费会在出库时并入应收并结清。 */
@Serializable
data class Fee(
    val id: Long,
    val feeNo: String = "",
    val customerId: Long = 0,
    val category: String = "other",
    val direction: String = "receivable",
    val item: String = "",
    val amount: Double = 0.0,
    val paid: Int = 0,
    val paidAmount: Double = 0.0,
    val feeDate: String = "",
    val refNo: String = "",
    val outboundId: Long? = null,
    val note: String = ""
)

/** 库位当前持有的一个批次（来自 /slots/holdings，已扣 confirmed 出库）。 */
@Serializable
data class SlotHolding(
    val slotId: Long? = null,
    val slotCode: String = "",
    val batchId: Long = 0,
    val batchNo: String = "",
    val customerId: Long = 0,
    val customerName: String = "",
    val productName: String = "",
    val containerNo: String = "",
    val markNo: String = "",
    val boxes: Long = 0,
    val volumeCbm: Double = 0.0,
    val weightTon: Double = 0.0,
    val inboundAt: String = ""
)

@Serializable
data class SlotHoldingTotals(
    val boxes: Long = 0,
    val volumeCbm: Double = 0.0,
    val weightTon: Double = 0.0,
    val batches: Long = 0
)

@Serializable
data class SlotHoldingResponse(
    val warehouseId: Long? = null,
    val items: List<SlotHolding> = emptyList(),
    val totals: SlotHoldingTotals = SlotHoldingTotals()
)

@Serializable
data class StocktakeItem(
    val id: Long,
    val batchId: Long,
    val batchNo: String,
    val productName: String = "",
    val containerNo: String = "",
    val slotId: Long? = null,
    val slotCode: String = "",
    val actualSlotId: Long? = null,
    val actualSlotCode: String = "",
    val result: String = "normal",
    val note: String = "",
    val bookBoxes: Long = 0,
    val actualBoxes: Long = 0,
    val diffBoxes: Long = 0,
    val bookCbm: Double = 0.0,
    val actualCbm: Double = 0.0,
    val diffCbm: Double = 0.0,
    /** 1 = 已盘，0 = 未盘（审核时跳过）。 */
    val counted: Long = 0
)

@Serializable
data class Stocktake(
    val id: Long,
    val stocktakeNo: String = "",
    val warehouseId: Long = 0,
    val warehouseName: String = "",
    val status: String = "locked",
    val note: String = "",
    val lockedAt: String = "",
    val finishedAt: String? = null,
    val submittedAt: String? = null,
    val reviewedAt: String? = null,
    val reviewedBy: String = "",
    val reviewNote: String = "",
    val createdAt: String = "",
    val itemCount: Long = 0,
    val countedCount: Long = 0,
    val uncountedCount: Long = 0
)

@Serializable
data class StocktakeDetail(
    val id: Long,
    val stocktakeNo: String = "",
    val warehouseId: Long = 0,
    val warehouseName: String = "",
    val status: String = "locked",
    val note: String = "",
    val lockedAt: String = "",
    val finishedAt: String? = null,
    val submittedAt: String? = null,
    val reviewedAt: String? = null,
    val reviewedBy: String = "",
    val reviewNote: String = "",
    val createdAt: String = "",
    val itemCount: Long = 0,
    val countedCount: Long = 0,
    val uncountedCount: Long = 0,
    val items: List<StocktakeItem> = emptyList()
)

/* ---------- 写请求 ---------- */

@Serializable
data class SlotAllocationRequest(
    val slotId: Long? = null,
    val boxes: Long? = null,
    val volumeCbm: Double? = null,
    val weightTon: Double? = null
)

@Serializable
data class InboundRequest(
    val customerId: Long,
    val productId: Long,
    val warehouseId: Long,
    val slotId: Long? = null,
    val slots: List<SlotAllocationRequest>? = null,
    val slotPending: Boolean = false,
    val containerNo: String? = null,
    val markNo: String? = null,
    val markId: Long? = null,
    val boxes: Long,
    val volumeCbm: Double,
    val inboundAt: String? = null,
    val backfill: Boolean = false,
    val source: String = "app",
    val deviceCode: String? = null,
    /** 随单杂费：与批次、库位同一事务提交，失败整单回滚。 */
    val fees: List<SceneFeeRequest> = emptyList(),
    val clientRequestId: String
)

@Serializable
data class SceneFeeRequest(
    val item: String,
    val amount: Double,
    val category: String = "in",
    val paid: Boolean = false,
    val feeDate: String? = null,
    val note: String? = null
)

@Serializable
data class OutboundRequest(
    val batchId: Long,
    val boxes: Long,
    val volumeCbm: Double,
    val outAt: String? = null,
    val deviceCode: String? = null,
    /** 随单现场杂费：与出库单同一事务提交，失败整单回滚。 */
    val fees: List<SceneFeeRequest> = emptyList(),
    val clientRequestId: String
)

@Serializable
data class UpdateBatchRequest(
    val containerNo: String? = null,
    val markNo: String? = null,
    val markId: Long? = null,
    val boxes: Long? = null,
    val volumeCbm: Double? = null,
    val weightTon: Double? = null,
    val slots: List<SlotAllocationRequest>? = null
)

@Serializable
data class PasswordRequest(val password: String)

@Serializable
data class CreateStocktakeRequest(
    val warehouseId: Long,
    val note: String? = null,
    val clientRequestId: String
)

@Serializable
data class StocktakeCountRequest(
    val batchId: Long,
    val actualBoxes: Long,
    val actualCbm: Double? = null,
    val actualSlotId: Long? = null,
    val result: String? = null,
    val note: String? = null
)

@Serializable
data class SubmitStocktakeRequest(
    val items: List<StocktakeCountRequest>,
    val confirmUncounted: Boolean = false
)

@Serializable
data class CreateFeeRequest(
    val customerId: Long,
    val item: String,
    val amount: Double,
    val category: String = "other",
    val direction: String = "receivable",
    val feeDate: String,
    val refNo: String? = null,
    val outboundId: Long? = null,
    val paid: Boolean = false,
    val note: String? = null
)

@Serializable
data class ApiErrorBody(
    val code: String = "",
    val message: String = ""
)
