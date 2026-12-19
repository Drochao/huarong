package com.huarong.wms

import com.huarong.wms.data.Batch
import com.huarong.wms.data.Customer
import com.huarong.wms.data.CustomerRate
import com.huarong.wms.data.DashboardSummary
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.Outbound
import com.huarong.wms.data.Product
import com.huarong.wms.data.Slot
import com.huarong.wms.data.StockResponse
import com.huarong.wms.data.StockRow
import com.huarong.wms.data.UserView
import com.huarong.wms.data.Warehouse

enum class Page {
    LOGIN, HOME, BASIC, SLOTS, STOCK,
    IN_CUST, IN_ITEM, IN_FORM, IN_OK,
    OUT_CUST, OUT_LIST, OUT_CONFIRM, OUT_OK
}

data class UiState(
    val page: Page = Page.LOGIN,
    val today: String = DateUtil.today(),

    /* 登录 */
    val baseUrl: String = "",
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
    val dashboard: DashboardSummary? = null,

    /* 通用加载 */
    val loading: Boolean = false,
    val loadError: String = "",

    /* 库存 */
    val stock: StockResponse? = null,
    val stockKeyword: String = "",
    val stockBusy: Boolean = false,

    /* 入库 */
    val inCustId: Long? = null,
    val inProductId: Long? = null,
    val ctns: String = "",
    val cbm: String = "",
    val field: String = "ctns",
    val inDate: String = DateUtil.today(),
    val containerNo: String = "",
    val markNo: String = "",
    val slotId: Long? = null,
    val slotPending: Boolean = false,
    val inBusy: Boolean = false,
    val lastIn: Batch? = null,

    /* 出库 */
    val outCustId: Long? = null,
    val outRows: List<StockRow> = emptyList(),
    val focusBatch: StockRow? = null,
    val outCtns: String = "",
    val outCbm: String = "",
    val outDate: String = DateUtil.today(),
    val outBusy: Boolean = false,
    val lastOut: Outbound? = null,

    val toast: String? = null
)
