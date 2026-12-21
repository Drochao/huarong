package com.huarong.wms

import com.huarong.wms.data.Batch
import com.huarong.wms.data.Customer
import com.huarong.wms.data.CustomerRate
import com.huarong.wms.data.DashboardSummary
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.Fee
import com.huarong.wms.data.Mark
import com.huarong.wms.data.Outbound
import com.huarong.wms.data.Product
import com.huarong.wms.data.Slot
import com.huarong.wms.data.SlotHolding
import com.huarong.wms.data.SlotHoldingTotals
import com.huarong.wms.data.StockResponse
import com.huarong.wms.data.StockRow
import com.huarong.wms.data.StocktakeDetail
import com.huarong.wms.data.UserView
import com.huarong.wms.data.Warehouse

enum class Page {
    LOGIN, SELECT_WAREHOUSE, HOME, BASIC, SLOTS, STOCK,
    IN_CUST, IN_ITEM, IN_CONFIRM, IN_SLOT, IN_OK,
    OUT_CUST, OUT_LIST, OUT_CONFIRM, OUT_OK,
    RECENT, EDIT_IN,
    VOID_PWD, VOID_LIST, VOID_OK,
    ST_START, ST_ITEM, ST_OK
}

/** 现场杂费草稿：常用项点选后可改金额、标记已付/未付或删除。 */
data class FeeDraft(
    val item: String,
    val amount: String,
    val picked: Boolean = true,
    val paid: Boolean = false
)

/** 入库第 2 段的分摊预估：与后台 distribute 口径一致，用于超容阻断。 */
data class SlotPlan(
    val slot: Slot,
    val boxes: Long,
    val cbm: Double,
    val weightTon: Double
) {
    val over: Boolean get() = cbm > slot.freeCbm + 0.001 || weightTon > slot.freeWeightTon + 0.001
}

/** 盘点逐单录入的实盘数据；实盘数为空即未盘。 */
data class StocktakeDraft(
    val actualBoxes: String = "",
    val actualCbm: String = "",
    /** "" = 未选，normal = 正常，diff = 不符。 */
    val result: String = "",
    val note: String = "",
    val actualSlotId: Long? = null
)

data class UiState(
    val page: Page = Page.LOGIN,
    val today: String = DateUtil.today(),

    /* 登录 */
    val username: String = "",
    val password: String = "",
    val remember: Boolean = true,
    val loginBusy: Boolean = false,
    val loginError: String = "",
    val user: UserView? = null,
    val deviceCode: String = "",

    /* 基础资料与仓库上下文 */
    val warehouses: List<Warehouse> = emptyList(),
    val warehouseId: Long? = null,
    val customers: List<Customer> = emptyList(),
    val products: List<Product> = emptyList(),
    val rates: Map<Long, List<CustomerRate>> = emptyMap(),
    val slots: List<Slot> = emptyList(),
    /** 按库位返回的当前持有（/slots/holdings）。 */
    val slotHoldings: List<SlotHolding> = emptyList(),
    val slotTotals: SlotHoldingTotals = SlotHoldingTotals(),
    val dashboard: DashboardSummary? = null,

    /* 通用加载 */
    val loading: Boolean = false,
    val loadError: String = "",

    /* 库存 */
    val stock: StockResponse? = null,
    val stockKeyword: String = "",
    val stockBusy: Boolean = false,

    /* 入库（两段式：核对 → 确认库位） */
    val inCustId: Long? = null,
    val inProductId: Long? = null,
    val ctns: String = "",
    val cbm: String = "",
    val field: String = "ctns",
    val inDate: String = DateUtil.today(),
    val inBackfill: Boolean = false,
    val containerNo: String = "",
    val markNo: String = "",
    val markId: Long? = null,
    val marks: List<Mark> = emptyList(),
    /** 第二段：勾选的库位 → 该库位分摊箱数（空 = 自动平均）。 */
    val inSlotPicks: Map<Long, String> = emptyMap(),
    val slotId: Long? = null,
    val slotPending: Boolean = false,
    val inFees: List<FeeDraft> = emptyList(),
    val inBusy: Boolean = false,
    /** 同一张入库单的重试复用同一个幂等号，避免重复入账。 */
    val inRequestId: String? = null,
    val lastIn: Batch? = null,

    /* 出库 */
    val outCustId: Long? = null,
    val outRows: List<StockRow> = emptyList(),
    val focusBatch: StockRow? = null,
    val outCtns: String = "",
    val outCbm: String = "",
    val outDate: String = DateUtil.today(),
    val outFees: List<FeeDraft> = emptyList(),
    val outUnpaidFees: List<Fee> = emptyList(),
    val outBusy: Boolean = false,
    /** 同一张出库单的重试复用同一个幂等号，避免重复计费。 */
    val outRequestId: String? = null,
    val lastOut: Outbound? = null,

    /* 最近录入与改单 */
    val recent: List<Batch> = emptyList(),
    val recentBusy: Boolean = false,
    val editBatch: Batch? = null,
    val editCtns: String = "",
    val editCbm: String = "",
    val editMarkNo: String = "",
    val editMarkId: Long? = null,
    val editMarks: List<Mark> = emptyList(),
    val editSlotId: Long? = null,
    val editBusy: Boolean = false,

    /* 最近录入删除（管理员密码） */
    val deleteBatchId: Long? = null,
    val deleteBatchNo: String = "",
    val deletePassword: String = "",
    val deleteError: String = "",
    val deleteBusy: Boolean = false,

    /* 作废 */
    val voidPassword: String = "",
    val voidError: String = "",
    val voidBusy: Boolean = false,
    val voidBatches: List<Batch> = emptyList(),
    val voidOutbounds: List<Outbound> = emptyList(),
    val voidDone: String = "",

    /* 盘点 */
    val stocktake: StocktakeDetail? = null,
    val stDrafts: Map<Long, StocktakeDraft> = emptyMap(),
    val stBusy: Boolean = false,
    val stResult: StocktakeDetail? = null,
    /** 非空 = 存在未盘项，待现场确认后才允许提交。 */
    val stUncounted: List<String> = emptyList(),

    val toast: String? = null
)
