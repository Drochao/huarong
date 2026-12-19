package com.huarong.wms.data

import kotlinx.serialization.Serializable

/**
 * 与 admin-server（src/api、src/biz）一一对应的接口模型。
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
}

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
    val slotId: Long,
    val slotCode: String,
    val containerNo: String = "",
    val markNo: String = "",
    val remainingBoxes: Long,
    val remainingCbm: Double,
    val remainingWeightTon: Double,
    val unitPrice: Double,
    val freeDays: Int,
    val billingUnit: String,
    val inboundAt: String
)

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
    val slotId: Long,
    val slotCode: String = "",
    val containerNo: String = "",
    val markNo: String = "",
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
    val inboundAt: String = ""
)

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
    val boxes: Long = 0,
    val volumeCbm: Double = 0.0,
    val weightTon: Double = 0.0,
    val rent: Double = 0.0,
    val isPartial: Int = 0,
    val chargeDays: Int = 0,
    val days: Int = 0,
    val status: String = "confirmed",
    val outAt: String = ""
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
    val todayOutbound: Long = 0,
    val lockedStocktakes: Long = 0,
    val unpaidFees: Long = 0,
    val totalCustomers: Long = 0,
    val customers: List<DashboardCustomer> = emptyList()
)

/* ---------- 写请求 ---------- */

@Serializable
data class InboundRequest(
    val customerId: Long,
    val productId: Long,
    val warehouseId: Long,
    val slotId: Long? = null,
    val containerNo: String? = null,
    val markNo: String? = null,
    val boxes: Long,
    val volumeCbm: Double,
    val inboundAt: String? = null,
    val clientRequestId: String
)

@Serializable
data class OutboundRequest(
    val batchId: Long,
    val boxes: Long,
    val volumeCbm: Double,
    val outAt: String? = null,
    val clientRequestId: String
)

@Serializable
data class ApiErrorBody(
    val code: String = "",
    val message: String = ""
)
