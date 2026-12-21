package com.huarong.wms

import android.app.Application
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.huarong.wms.data.ApiClient
import com.huarong.wms.data.ApiException
import com.huarong.wms.data.CustomerRate
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.Fmt
import com.huarong.wms.data.InboundRequest
import com.huarong.wms.data.OutboundRequest
import com.huarong.wms.data.SessionStore
import com.huarong.wms.data.StockRow
import com.huarong.wms.data.UserView
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.serialization.json.Json
import java.util.UUID

class WmsViewModel @JvmOverloads constructor(
    app: Application,
    apiBaseUrl: String = BuildConfig.API_BASE_URL
) : AndroidViewModel(app) {

    private val store = SessionStore(app)
    private val api = ApiClient(store, apiBaseUrl)
    private val json = Json { ignoreUnknownKeys = true }

    internal var ui by mutableStateOf(initialState())
        private set

    private fun initialState(): UiState {
        val restored = store.userJson.takeIf { it.isNotEmpty() }?.let {
            runCatching { json.decodeFromString(UserView.serializer(), it) }.getOrNull()
        }
        val loggedIn = restored != null && store.hasSession
        return UiState(
            page = if (loggedIn) Page.HOME else Page.LOGIN,
            username = store.username,
            user = restored,
            deviceCode = store.deviceCode,
            warehouseId = store.warehouseId.takeIf { it > 0 }
        )
    }

    fun update(block: (UiState) -> UiState) {
        ui = block(ui)
    }

    fun go(page: Page) {
        ui = ui.copy(page = page)
    }

    fun toast(msg: String) {
        ui = ui.copy(toast = msg)
    }

    fun clearToast() {
        if (ui.toast != null) ui = ui.copy(toast = null)
    }

    /* ---------- 会话 ---------- */

    /** 冷启动时校验已保存的会话；失败则回登录页。 */
    fun bootstrap() {
        if (ui.user == null || !store.hasSession) return
        // 已在本进程内登录并加载过数据时不再重复请求。
        if (ui.warehouses.isNotEmpty() && ui.stock != null) return
        viewModelScope.launch {
            try {
                val user = api.me()
                ui = ui.copy(user = user)
                if (ui.page == Page.LOGIN) ui = ui.copy(page = Page.HOME)
                loadAll()
            } catch (e: ApiException) {
                if (e.unauthorized) sessionExpired("登录已过期，请重新登录")
                else toast(e.message)
            }
        }
    }

    fun onUsernameChange(value: String) = update { it.copy(username = value, loginError = "") }
    fun onPasswordChange(value: String) = update { it.copy(password = value, loginError = "") }
    fun onRememberChange(value: Boolean) = update { it.copy(remember = value) }

    fun login() {
        viewModelScope.launch { doLogin() }
    }

    internal suspend fun doLogin(): Boolean {
        val username = ui.username.trim()
        val password = ui.password
        if (username.isEmpty() || password.isEmpty()) {
            ui = ui.copy(loginError = "请输入用户名和密码")
            return false
        }
        ui = ui.copy(loginBusy = true, loginError = "")
        return try {
            val response = api.login(username, password)
            ui = ui.copy(
                user = response.user,
                username = username,
                password = "",
                loginBusy = false,
                loginError = "",
                page = Page.HOME
            )
            loadAll()
            true
        } catch (e: ApiException) {
            ui = ui.copy(loginBusy = false, loginError = loginErrorMessage(e), password = "")
            false
        } catch (e: Exception) {
            ui = ui.copy(loginBusy = false, loginError = "登录失败，请稍后重试", password = "")
            false
        }
    }

    private fun loginErrorMessage(e: ApiException): String = when {
        e.status == 0 -> "无法连接办公室后台，请检查网络"
        e.status == 401 || e.status in 400..499 -> "用户名或密码错误"
        else -> "登录失败，请稍后重试"
    }

    fun logout() {
        viewModelScope.launch {
            runCatching { api.logout() }
            ui = UiState(
                page = Page.LOGIN,
                username = store.username,
                deviceCode = store.deviceCode
            )
        }
    }

    private fun sessionExpired(message: String) {
        store.clearSession()
        ui = UiState(
            page = Page.LOGIN,
            username = ui.username.ifBlank { store.username },
            deviceCode = store.deviceCode,
            loginError = message
        )
    }

    /* ---------- 基础资料 ---------- */

    /** 登录后一次性拉取首页与基础资料所需数据。 */
    internal suspend fun loadAll() {
        ui = ui.copy(loading = true, loadError = "")
        try {
            val result = coroutineScope {
                val warehouses = async { api.warehouses() }
                val customers = async { api.customers() }
                val products = async { api.products() }
                val dashboard = async { api.dashboard() }
                Quad(warehouses.await(), customers.await(), products.await(), dashboard.await())
            }
            val warehouseId = result.a.firstOrNull { it.id == ui.warehouseId }
                ?.id ?: result.a.firstOrNull { it.status == "active" }?.id
            store.warehouseId = warehouseId ?: 0L
            ui = ui.copy(
                warehouses = result.a,
                customers = result.b,
                products = result.c,
                dashboard = result.d,
                warehouseId = warehouseId,
                loading = false
            )
            if (warehouseId != null) loadWarehouseData(warehouseId)
        } catch (e: ApiException) {
            if (e.unauthorized) sessionExpired("登录已过期，请重新登录")
            else ui = ui.copy(loading = false, loadError = e.message)
        } catch (e: Exception) {
            ui = ui.copy(loading = false, loadError = "基础资料加载失败，请重试")
        }
    }

    fun selectWarehouse(id: Long) {
        if (id == ui.warehouseId) return
        store.warehouseId = id
        ui = ui.copy(warehouseId = id, slots = emptyList(), stock = null)
        viewModelScope.launch { loadWarehouseData(id) }
    }

    internal suspend fun loadWarehouseData(warehouseId: Long) {
        ui = ui.copy(loading = true)
        try {
            coroutineScope {
                val slots = async { api.slots(warehouseId) }
                val stock = async { api.stock(warehouseId) }
                ui = ui.copy(slots = slots.await(), stock = stock.await(), loading = false)
            }
        } catch (e: ApiException) {
            if (e.unauthorized) sessionExpired("登录已过期，请重新登录")
            else ui = ui.copy(loading = false, loadError = e.message)
        }
    }

    fun openBasic() {
        ui = ui.copy(page = Page.BASIC)
        if (ui.customers.isEmpty()) return
        viewModelScope.launch { loadRatesForAll() }
    }

    internal suspend fun loadRatesForAll() {
        try {
            val loaded = coroutineScope {
                ui.customers.map { customer ->
                    async {
                        customer.id to runCatching { api.rates(customer.id) }
                            .getOrDefault(emptyList<CustomerRate>())
                    }
                }.awaitAll()
            }
            ui = ui.copy(rates = loaded.toMap())
        } catch (_: Exception) {
            toast("费率加载失败")
        }
    }

    fun reload() {
        viewModelScope.launch { loadAll() }
    }

    /* ---------- 库存 ---------- */

    fun openStock(keyword: String = ui.stockKeyword) {
        ui = ui.copy(page = Page.STOCK, stockKeyword = keyword)
        viewModelScope.launch { loadStockFor(keyword) }
    }

    fun refreshStock(keyword: String = ui.stockKeyword) {
        viewModelScope.launch { loadStockFor(keyword) }
    }

    internal suspend fun loadStockFor(keyword: String) {
        ui = ui.copy(stockBusy = true, stockKeyword = keyword, loadError = "")
        try {
            val stock = api.stock(ui.warehouseId, keyword = keyword)
            ui = ui.copy(stock = stock, stockBusy = false)
        } catch (e: ApiException) {
            if (e.unauthorized) sessionExpired("登录已过期，请重新登录")
            else ui = ui.copy(stockBusy = false, loadError = e.message)
        }
    }

    fun onStockKeywordChange(value: String) = update { it.copy(stockKeyword = value) }

    /* ---------- 入库 ---------- */

    fun startInbound() {
        ui = ui.copy(
            page = Page.IN_CUST,
            inCustId = null,
            inProductId = null,
            ctns = "",
            cbm = "",
            field = "ctns",
            inDate = ui.today,
            containerNo = "",
            markNo = "",
            slotId = null,
            slotPending = false,
            lastIn = null
        )
    }

    fun pickInCustomer(id: Long) {
        ui = ui.copy(inCustId = id, inProductId = null, page = Page.IN_ITEM)
    }

    fun pickInProduct(id: Long) {
        ui = ui.copy(inProductId = id, page = Page.IN_FORM)
    }

    fun setInputField(field: String) = update { it.copy(field = field) }

    fun keyDigit(key: String) {
        val isCtns = ui.field == "ctns"
        val value = if (isCtns) ui.ctns else ui.cbm
        val next = when {
            key == "⌫" -> value.dropLast(1)
            key == "." -> when {
                !isCtns && !value.contains(".") -> if (value.isEmpty()) "0." else "$value."
                else -> value
            }
            else -> {
                if (isCtns) {
                    if (value.length < 4) value + key else value
                } else {
                    val parts = value.split(".")
                    if (parts.size == 1) {
                        if (parts[0].length < 4) if (value == "0") key else value + key else value
                    } else if (parts.getOrElse(1) { "" }.length < 2) {
                        value + key
                    } else {
                        value
                    }
                }
            }
        }
        ui = if (isCtns) ui.copy(ctns = next) else ui.copy(cbm = next)
    }

    fun setInDate(date: String) {
        if (date <= ui.today && date >= DateUtil.addDays(ui.today, -30)) {
            ui = ui.copy(inDate = date)
        }
    }

    fun onContainerChange(value: String) = update { it.copy(containerNo = value) }
    fun onMarkNoChange(value: String) = update { it.copy(markNo = value) }
    fun chooseSlot(id: Long) = update { it.copy(slotId = if (it.slotId == id) null else id, slotPending = false) }
    fun setSlotPending(pending: Boolean) = update { it.copy(slotPending = pending, slotId = null) }

    fun validateInbound(): String? {
        if (ui.inCustId == null) return "请选择客户"
        if (ui.inProductId == null) return "请选择品名"
        if (ui.warehouseId == null) return "请选择仓库"
        if ((ui.ctns.toLongOrNull() ?: 0L) <= 0L) return "请填写箱数"
        if ((ui.cbm.toDoubleOrNull() ?: 0.0) <= 0.0) return "请填写体积"
        if (ui.slotId == null && !ui.slotPending) return "请选择库位，或勾选由后台自动推荐"
        return null
    }

    fun submitInbound() {
        val error = validateInbound()
        if (error != null) {
            toast(error)
            return
        }
        viewModelScope.launch {
            ui = ui.copy(inBusy = true)
            try {
                val batch = api.createInbound(
                    InboundRequest(
                        customerId = ui.inCustId!!,
                        productId = ui.inProductId!!,
                        warehouseId = ui.warehouseId!!,
                        slotId = if (ui.slotPending) null else ui.slotId,
                        containerNo = ui.containerNo.trim().ifBlank { null },
                        markNo = ui.markNo.trim().ifBlank { null },
                        boxes = ui.ctns.toLong(),
                        volumeCbm = ui.cbm.toDouble(),
                        inboundAt = ui.inDate,
                        clientRequestId = UUID.randomUUID().toString()
                    )
                )
                ui = ui.copy(inBusy = false, lastIn = batch, page = Page.IN_OK)
                loadWarehouseDataQuietly()
            } catch (e: ApiException) {
                if (e.unauthorized) sessionExpired("登录已过期，请重新登录")
                else ui = ui.copy(inBusy = false, page = Page.IN_FORM)
                if (!e.unauthorized) toast(e.message)
            }
        }
    }

    fun goHome() {
        ui = ui.copy(page = Page.HOME)
        viewModelScope.launch { refreshDashboardQuietly() }
    }

    private suspend fun refreshDashboardQuietly() {
        runCatching { api.dashboard() }.onSuccess { ui = ui.copy(dashboard = it) }
    }

    private suspend fun loadWarehouseDataQuietly() {
        val warehouseId = ui.warehouseId ?: return
        runCatching {
            coroutineScope {
                val slots = async { api.slots(warehouseId) }
                val stock = async { api.stock(warehouseId) }
                ui = ui.copy(slots = slots.await(), stock = stock.await())
            }
        }
    }

    /* ---------- 出库 ---------- */

    fun startOutbound() {
        ui = ui.copy(
            page = Page.OUT_CUST,
            outCustId = null,
            outRows = emptyList(),
            focusBatch = null,
            lastOut = null
        )
    }

    fun pickOutCustomer(id: Long) {
        ui = ui.copy(outCustId = id, page = Page.OUT_LIST, stockBusy = true, outRows = emptyList())
        viewModelScope.launch { loadOutboundFor(id) }
    }

    internal suspend fun loadOutboundFor(customerId: Long) {
        ui = ui.copy(stockBusy = true)
        try {
            val stock = api.stock(ui.warehouseId, customerId = customerId)
            ui = ui.copy(outRows = stock.items, stockBusy = false)
        } catch (e: ApiException) {
            if (e.unauthorized) sessionExpired("登录已过期，请重新登录")
            else ui = ui.copy(stockBusy = false, loadError = e.message)
        }
    }

    fun pickOutBatch(row: StockRow) {
        ui = ui.copy(
            focusBatch = row,
            outCtns = row.remainingBoxes.toString(),
            outCbm = row.remainingCbm.toString(),
            outDate = ui.today,
            page = Page.OUT_CONFIRM
        )
    }

    fun setOutCtns(value: String) {
        val row = ui.focusBatch ?: return
        val digits = value.filter { it.isDigit() }.take(7)
        val number = digits.toLongOrNull()?.coerceIn(1L, row.remainingBoxes) ?: row.remainingBoxes
        ui = ui.copy(outCtns = number.toString())
    }

    fun setOutCbm(value: String) {
        val row = ui.focusBatch ?: return
        val number = value.toDoubleOrNull()?.coerceIn(0.0, row.remainingCbm) ?: row.remainingCbm
        ui = ui.copy(outCbm = Fmt.round2(number).toString())
    }

    fun allOut() {
        val row = ui.focusBatch ?: return
        ui = ui.copy(outCtns = row.remainingBoxes.toString(), outCbm = row.remainingCbm.toString())
    }

    fun submitOutbound() {
        val row = ui.focusBatch ?: return
        val boxes = ui.outCtns.toLongOrNull() ?: 0L
        val cbm = ui.outCbm.toDoubleOrNull() ?: 0.0
        if (boxes <= 0 || cbm <= 0) {
            toast("出库箱数与体积必须大于 0")
            return
        }
        if (boxes > row.remainingBoxes || cbm > row.remainingCbm) {
            toast("出库数量不能超过剩余量")
            return
        }
        viewModelScope.launch {
            ui = ui.copy(outBusy = true)
            try {
                val outbound = api.createOutbound(
                    OutboundRequest(
                        batchId = row.id,
                        boxes = boxes,
                        volumeCbm = Fmt.round3(cbm),
                        outAt = ui.outDate,
                        clientRequestId = UUID.randomUUID().toString()
                    )
                )
                ui = ui.copy(outBusy = false, lastOut = outbound, page = Page.OUT_OK)
                loadWarehouseDataQuietly()
            } catch (e: ApiException) {
                if (e.unauthorized) sessionExpired("登录已过期，请重新登录")
                else ui = ui.copy(outBusy = false)
                if (!e.unauthorized) toast(e.message)
            }
        }
    }

    /* ---------- 查询辅助 ---------- */

    val currentWarehouse get() = ui.warehouses.firstOrNull { it.id == ui.warehouseId }
    val currentCustomer get() = ui.customers.firstOrNull { it.id == ui.inCustId }
    val currentProduct get() = ui.products.firstOrNull { it.id == ui.inProductId }
    fun customerOf(id: Long?) = ui.customers.firstOrNull { it.id == id }
    fun rateOf(customerId: Long?) = Fmt.rateOf(ui.rates[customerId] ?: emptyList())

    /** 入库成功后停留一会儿再回首页，与仅演示无关，只是操作员反馈时间。 */
    fun autoHomeAfterSuccess(page: Page) {
        viewModelScope.launch {
            delay(2600)
            if (ui.page == page) goHome()
        }
    }

    private data class Quad<A, B, C, D>(val a: A, val b: B, val c: C, val d: D)
}
