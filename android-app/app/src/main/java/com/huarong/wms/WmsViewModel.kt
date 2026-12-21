package com.huarong.wms

import android.app.Application
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.huarong.wms.data.ApiClient
import com.huarong.wms.data.ApiException
import com.huarong.wms.data.Batch
import com.huarong.wms.data.CustomerRate
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.Fee
import com.huarong.wms.data.Fmt
import com.huarong.wms.data.InboundRequest
import com.huarong.wms.data.Mark
import com.huarong.wms.data.SceneFeeRequest
import com.huarong.wms.data.Outbound
import com.huarong.wms.data.OutboundRequest
import com.huarong.wms.data.SessionStore
import com.huarong.wms.data.SlotAllocationRequest
import com.huarong.wms.data.SlotHolding
import com.huarong.wms.data.SlotHoldingTotals
import com.huarong.wms.data.StockRow
import com.huarong.wms.data.StocktakeCountRequest
import com.huarong.wms.data.StocktakeItem
import com.huarong.wms.data.UpdateBatchRequest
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
        val savedWarehouseId = store.warehouseId.takeIf { it > 0 }
        return UiState(
            page = when {
                !loggedIn -> Page.LOGIN
                savedWarehouseId != null -> Page.HOME
                else -> Page.SELECT_WAREHOUSE
            },
            username = store.username,
            user = restored,
            deviceCode = store.deviceCode,
            warehouseId = savedWarehouseId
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

    fun bootstrap() {
        if (ui.user == null || !store.hasSession) return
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
                warehouseId = store.warehouseId.takeIf { it > 0 },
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
        e.status == 0 -> "网络连接失败，请检查网络"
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

    internal suspend fun loadAll() {
        ui = ui.copy(loading = true, loadError = "")
        try {
            val result = coroutineScope {
                val warehouses = async { api.warehouses() }
                val customers = async { api.customers() }
                val products = async { api.products() }
                val dashboard = async { api.dashboard(ui.warehouseId) }
                Quad(warehouses.await(), customers.await(), products.await(), dashboard.await())
            }
            val previousId = ui.warehouseId
            // 只认可后台返回且启用中的仓库：本机记住的仓库失效时回到选仓，只有一个仓时自动选中，不再默认取第一个。
            val selected = result.a
                .filter { it.status == "active" }
                .let { active -> active.firstOrNull { it.id == previousId } ?: active.singleOrNull() }
            val warehouseId = selected?.id
            store.warehouseId = warehouseId ?: 0L
            ui = ui.copy(
                warehouses = result.a,
                customers = result.b,
                products = result.c,
                dashboard = if (warehouseId != null && warehouseId == previousId) result.d else null,
                warehouseId = warehouseId,
                loading = false,
                page = when {
                    warehouseId == null -> Page.SELECT_WAREHOUSE
                    ui.page == Page.LOGIN -> Page.HOME
                    // 登录后首次自动选中（此前无本机记录）直接进首页；用户主动打开选仓页则留在原地。
                    ui.page == Page.SELECT_WAREHOUSE && previousId == null -> Page.HOME
                    else -> ui.page
                }
            )
            if (warehouseId != null) {
                loadWarehouseData(warehouseId)
                if (warehouseId != previousId) refreshDashboardQuietly()
            }
        } catch (e: ApiException) {
            if (e.unauthorized) sessionExpired("登录已过期，请重新登录")
            else ui = ui.copy(loading = false, loadError = e.message)
        } catch (e: Exception) {
            ui = ui.copy(loading = false, loadError = "基础资料加载失败，请重试")
        }
    }

    internal suspend fun loadWarehouseData(warehouseId: Long) {
        ui = ui.copy(loading = true)
        try {
            coroutineScope {
                val slots = async { api.slots(warehouseId) }
                val stock = async { api.stock(warehouseId) }
                val recent = async { runCatching { api.inboundList(warehouseId, 6) }.getOrDefault(emptyList()) }
                ui = ui.copy(
                    slots = slots.await(),
                    stock = stock.await(),
                    recent = recent.await(),
                    loading = false
                )
            }
        } catch (e: ApiException) {
            if (e.unauthorized) sessionExpired("登录已过期，请重新登录")
            else ui = ui.copy(loading = false, loadError = e.message)
        }
    }

    /** 登录后手动选仓/顶栏切换：记住选择并重新加载该仓数据。 */
    fun selectWarehouse(warehouseId: Long) {
        val warehouse = ui.warehouses.firstOrNull { it.id == warehouseId && it.status == "active" } ?: return
        store.warehouseId = warehouse.id
        if (ui.warehouseId == warehouse.id && ui.page != Page.SELECT_WAREHOUSE) {
            go(Page.HOME)
            return
        }
        ui = ui.copy(
            page = Page.HOME,
            warehouseId = warehouse.id,
            slots = emptyList(),
            slotHoldings = emptyList(),
            slotTotals = SlotHoldingTotals(),
            stock = null,
            stockKeyword = "",
            dashboard = null,
            recent = emptyList(),
            marks = emptyList(),
            stocktake = null,
            stDrafts = emptyMap(),
            outRows = emptyList(),
            focusBatch = null,
            lastIn = null,
            lastOut = null,
            loadError = ""
        )
        viewModelScope.launch {
            refreshDashboardQuietly()
            // 与登录后首次加载同口径：库位、库存、最近录入一起刷新，避免切仓后「最近录入」仍为空。
            loadWarehouseData(warehouse.id)
        }
    }

    /** 顶栏切仓入口：只有一个启用仓时无需切换。 */
    fun openWarehousePicker() {
        if (ui.warehouses.count { it.status == "active" } <= 1) return
        ui = ui.copy(page = Page.SELECT_WAREHOUSE, loadError = "")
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
        viewModelScope.launch {
            loadAll()
            refreshDashboardQuietly()
        }
    }

    fun openSlots() {
        ui = ui.copy(page = Page.SLOTS)
        viewModelScope.launch {
            val warehouseId = ui.warehouseId ?: return@launch
            runCatching {
                val slots = api.slots(warehouseId)
                val holdings = api.slotHoldings(warehouseId)
                ui = ui.copy(
                    slots = slots,
                    slotHoldings = holdings.items,
                    slotTotals = holdings.totals
                )
            }
        }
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

    fun startInbound(backfill: Boolean = false) {
        ui = ui.copy(
            page = Page.IN_CUST,
            inCustId = null,
            inProductId = null,
            ctns = "",
            cbm = "",
            field = "ctns",
            inDate = ui.today,
            inBackfill = backfill,
            containerNo = "",
            markNo = "",
            markId = null,
            marks = emptyList(),
            inSlotPicks = emptyMap(),
            slotId = null,
            slotPending = false,
            inRequestId = UUID.randomUUID().toString(),
            inFees = defaultInFees(),
            lastIn = null
        )
    }

    fun pickInCustomer(id: Long) {
        ui = ui.copy(inCustId = id, inProductId = null, marks = emptyList(), page = Page.IN_ITEM)
        viewModelScope.launch {
            runCatching { api.marks(id) }.onSuccess { ui = ui.copy(marks = it) }
        }
    }

    fun pickInProduct(id: Long) {
        ui = ui.copy(inProductId = id, page = Page.IN_CONFIRM)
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

    fun pickMark(mark: Mark) {
        ui = if (ui.markId == mark.id) {
            ui.copy(markId = null, markNo = "", containerNo = "")
        } else {
            ui.copy(
                markId = mark.id,
                markNo = mark.shortCode,
                containerNo = mark.containerNo.ifBlank { ui.containerNo }
            )
        }
    }

    /* ---------- 入库杂费 ---------- */

    private fun defaultInFees(): List<FeeDraft> = listOf(
        FeeDraft("装卸费", "200", false),
        FeeDraft("叉车使用费", "150", false),
        FeeDraft("打托费", "80", false),
        FeeDraft("过磅费", "30", false),
        FeeDraft("其他", "", false)
    )

    private fun defaultOutFees(): List<FeeDraft> = listOf(
        FeeDraft("装车费", "200", false),
        FeeDraft("叉车使用费", "150", false),
        FeeDraft("加固费", "60", false),
        FeeDraft("过磅费", "30", false),
        FeeDraft("其他", "", false)
    )

    fun toggleInFee(index: Int) {
        ui = ui.copy(inFees = ui.inFees.mapIndexed { i, fee ->
            if (i == index) fee.copy(picked = !fee.picked) else fee
        })
    }

    fun setInFeeAmount(index: Int, value: String) {
        ui = ui.copy(inFees = ui.inFees.mapIndexed { i, fee ->
            if (i == index) fee.copy(amount = value.filter { it.isDigit() || it == '.' }, picked = true) else fee
        })
    }

    fun toggleOutFee(index: Int) {
        ui = ui.copy(outFees = ui.outFees.mapIndexed { i, fee ->
            if (i == index) fee.copy(picked = !fee.picked) else fee
        })
    }

    fun setOutFeeAmount(index: Int, value: String) {
        ui = ui.copy(outFees = ui.outFees.mapIndexed { i, fee ->
            if (i == index) fee.copy(amount = value.filter { it.isDigit() || it == '.' }, picked = true) else fee
        })
    }

    fun toggleInFeePaid(index: Int) {
        ui = ui.copy(inFees = ui.inFees.mapIndexed { i, fee ->
            if (i == index) fee.copy(paid = !fee.paid) else fee
        })
    }

    fun toggleOutFeePaid(index: Int) {
        ui = ui.copy(outFees = ui.outFees.mapIndexed { i, fee ->
            if (i == index) fee.copy(paid = !fee.paid) else fee
        })
    }

    fun removeInFee(index: Int) {
        ui = ui.copy(inFees = ui.inFees.filterIndexed { i, _ -> i != index })
    }

    fun removeOutFee(index: Int) {
        ui = ui.copy(outFees = ui.outFees.filterIndexed { i, _ -> i != index })
    }

    /** 已点选且有金额的杂费。 */
    private fun activeFees(fees: List<FeeDraft>): List<FeeDraft> =
        fees.filter { it.picked && (it.amount.toDoubleOrNull() ?: 0.0) > 0.0 }

    fun feeTotal(fees: List<FeeDraft>): Double =
        Fmt.round2(activeFees(fees).sumOf { it.amount.toDoubleOrNull() ?: 0.0 })

    fun feeUnpaidTotal(fees: List<FeeDraft>): Double =
        Fmt.round2(activeFees(fees).filter { !it.paid }.sumOf { it.amount.toDoubleOrNull() ?: 0.0 })

    fun feePickedCount(fees: List<FeeDraft>): Int = activeFees(fees).size

    /** 第一段「核对」：校验数量后进入库位确认页。 */
    fun goInSlot() {
        val error = validateInboundBasics()
        if (error != null) {
            toast(error)
            return
        }
        ui = ui.copy(page = Page.IN_SLOT, inSlotPicks = emptyMap(), slotId = null, slotPending = false)
    }

    fun toggleInSlot(id: Long) {
        val picks = ui.inSlotPicks.toMutableMap()
        if (picks.containsKey(id)) {
            picks.remove(id)
        } else {
            // 超容库位彻底不可选：加进来会超容就拒绝，连「已选」都不让它进。
            val target = planFor(picks + (id to "")).firstOrNull { it.slot.id == id }
            if (target == null || target.over) {
                toast("库位 ${ui.slots.firstOrNull { it.id == id }?.code ?: ""} 剩余容量不足，不可选")
                return
            }
            picks[id] = ""
        }
        // 兜底：任何已选库位一旦分摊超容立即取消，绝不留「已选 + 超出容量」。
        val over = planFor(picks).filter { it.over }
        over.forEach { picks.remove(it.slot.id) }
        ui = ui.copy(inSlotPicks = picks, slotPending = false, slotId = picks.keys.lastOrNull())
        if (over.isNotEmpty()) {
            toast("${over.joinToString("、") { it.slot.code }} 超出容量，已自动取消选择")
        }
    }

    fun setInSlotBoxes(id: Long, value: String) {
        val picks = ui.inSlotPicks.toMutableMap()
        if (!picks.containsKey(id)) return
        picks[id] = value.filter { it.isDigit() }.take(4)
        // 改了箱数导致分摊超容：自动取消这些库位，不留「已选 + 超出容量」的死局。
        val over = planFor(picks).filter { it.over }
        over.forEach { picks.remove(it.slot.id) }
        ui = ui.copy(inSlotPicks = picks, slotId = picks.keys.lastOrNull())
        if (over.isNotEmpty()) {
            toast("${over.joinToString("、") { it.slot.code }} 超出容量，已自动取消选择")
        }
    }

    fun setSlotPending(pending: Boolean) {
        ui = ui.copy(
            slotPending = pending,
            inSlotPicks = if (pending) emptyMap() else ui.inSlotPicks,
            slotId = if (pending) null else ui.slotId
        )
    }

    private fun validateInboundBasics(): String? {
        if (ui.inCustId == null) return "请选择客户"
        if (ui.inProductId == null) return "请选择品名"
        if (ui.warehouseId == null) return "请选择仓库"
        if ((ui.ctns.toLongOrNull() ?: 0L) <= 0L) return "请填写箱数"
        if ((ui.cbm.toDoubleOrNull() ?: 0.0) <= 0.0) return "请填写体积"
        return null
    }

    /** 第 2 段的分摊预估：与后台 distribute 一致，有箱数按箱数比例，全空则平均。 */
    fun inSlotPlans(): List<SlotPlan> = planFor(ui.inSlotPicks)

    /** 如果把这个库位也选上，它会分到多少；用于「点了会不会超容」的预判。 */
    fun inSlotPlanIfAdded(id: Long): SlotPlan? =
        planFor(ui.inSlotPicks + (id to "")).firstOrNull { it.slot.id == id }

    private fun planFor(picks: Map<Long, String>): List<SlotPlan> {
        val entries = picks.entries.toList()
        if (entries.isEmpty()) return emptyList()
        val totalBoxes = ui.ctns.toLongOrNull() ?: 0L
        val totalCbm = ui.cbm.toDoubleOrNull() ?: 0.0
        val totalWeight = Fmt.weightOf(currentProduct?.density ?: 0.3, totalCbm)
        val weights = entries.map { (_, text) -> (text.toLongOrNull() ?: 0L).coerceAtLeast(0L).toDouble() }
        val effective = if (weights.sum() > 0.0) weights else List(entries.size) { 1.0 }
        val sumEffective = effective.sum()
        var usedBoxes = 0L
        var usedCbm = 0.0
        var usedWeight = 0.0
        return entries.mapIndexedNotNull { index, (slotId, _) ->
            val slot = ui.slots.firstOrNull { it.id == slotId } ?: return@mapIndexedNotNull null
            val last = index == entries.lastIndex
            val boxes = if (last) (totalBoxes - usedBoxes).coerceAtLeast(0L)
            else (totalBoxes * effective[index] / sumEffective).toLong()
            val cbm = if (last) Fmt.round3((totalCbm - usedCbm).coerceAtLeast(0.0))
            else Fmt.round3(totalCbm * effective[index] / sumEffective)
            val weight = if (last) Fmt.round3((totalWeight - usedWeight).coerceAtLeast(0.0))
            else Fmt.round3(totalWeight * effective[index] / sumEffective)
            usedBoxes += boxes
            usedCbm += cbm
            usedWeight += weight
            SlotPlan(slot, boxes, cbm, weight)
        }
    }

    /** 分摊后超出库位剩余容量的第一条，用于红字提示与提交阻断。 */
    fun inSlotOverflow(): SlotPlan? = inSlotPlans().firstOrNull { it.over }

    fun submitInbound() {
        val error = validateInboundBasics() ?: run {
            if (ui.inSlotPicks.isEmpty() && !ui.slotPending) "请选择实际库位，或勾选「库位待定」" else null
        }
        if (error != null) {
            toast(error)
            return
        }
        val overflow = inSlotOverflow()
        if (overflow != null) {
            toast("库位 ${overflow.slot.code} 超出容量，请调整库位或箱数分摊")
            return
        }
        viewModelScope.launch {
            ui = ui.copy(inBusy = true)
            try {
                val boxes = ui.ctns.toLong()
                val cbm = ui.cbm.toDouble()
                val product = currentProduct
                val allocations = if (ui.slotPending) {
                    null
                } else {
                    inSlotPlans().map { plan ->
                        SlotAllocationRequest(
                            slotId = plan.slot.id,
                            boxes = plan.boxes,
                            volumeCbm = plan.cbm,
                            weightTon = plan.weightTon
                        )
                    }
                }
                // 杂费随入库单一次提交：前端先挡住金额没填的已选杂费，避免静默少计。
                val feeProblem = validatePickedFees(ui.inFees)
                if (feeProblem != null) {
                    ui = ui.copy(inBusy = false)
                    toast(feeProblem)
                    return@launch
                }
                val batch = api.createInbound(
                    InboundRequest(
                        customerId = ui.inCustId!!,
                        productId = ui.inProductId!!,
                        warehouseId = ui.warehouseId!!,
                        slotId = if (ui.slotPending) null else null,
                        slots = allocations,
                        slotPending = ui.slotPending,
                        containerNo = ui.containerNo.trim().ifBlank { null },
                        markNo = ui.markNo.trim().ifBlank { null },
                        markId = ui.markId,
                        boxes = boxes,
                        volumeCbm = cbm,
                        inboundAt = ui.inDate,
                        backfill = ui.inBackfill,
                        source = "app",
                        deviceCode = ui.deviceCode,
                        fees = pickedFeeRequests(ui.inFees, ui.inDate, "in"),
                        clientRequestId = ui.inRequestId ?: UUID.randomUUID().toString()
                    )
                )
                ui = ui.copy(inBusy = false, inRequestId = null, lastIn = batch, page = Page.IN_OK)
                loadWarehouseDataQuietly()
                refreshDashboardQuietly()
            } catch (e: ApiException) {
                if (e.unauthorized) sessionExpired("登录已过期，请重新登录")
                else ui = ui.copy(inBusy = false, page = Page.IN_SLOT)
                if (!e.unauthorized) toast("入库失败：${e.message}")
            }
        }
    }

    /** 已选但没填金额的杂费直接拦下，提示具体项目，避免提交后被静默丢弃。 */
    private fun validatePickedFees(fees: List<FeeDraft>): String? {
        fees.filter { it.picked }.forEach { fee ->
            val amount = fee.amount.toDoubleOrNull()
            if (amount == null || amount <= 0.0) return "杂费「${fee.item}」请填写金额"
        }
        return null
    }

    private fun pickedFeeRequests(fees: List<FeeDraft>, date: String, category: String): List<SceneFeeRequest> =
        fees.filter { it.picked }.mapNotNull { fee ->
            val amount = fee.amount.toDoubleOrNull() ?: return@mapNotNull null
            if (amount <= 0.0) return@mapNotNull null
            SceneFeeRequest(
                item = fee.item,
                amount = amount,
                category = category,
                paid = fee.paid,
                feeDate = date
            )
        }

    fun goHome() {
        ui = ui.copy(page = Page.HOME)
        viewModelScope.launch {
            refreshDashboardQuietly()
            loadWarehouseDataQuietly()
        }
    }

    private suspend fun refreshDashboardQuietly() {
        runCatching { api.dashboard(ui.warehouseId) }.onSuccess { ui = ui.copy(dashboard = it) }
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

    /* ---------- 最近录入与改单 ---------- */

    fun openRecent() {
        ui = ui.copy(page = Page.RECENT, recentBusy = true)
        viewModelScope.launch {
            try {
                val rows = api.inboundList(ui.warehouseId, pageSize = 6)
                ui = ui.copy(recent = rows, recentBusy = false)
            } catch (e: ApiException) {
                ui = ui.copy(recentBusy = false)
                if (e.unauthorized) sessionExpired("登录已过期，请重新登录") else toast(e.message)
            }
        }
    }

    fun openEdit(batch: Batch) {
        ui = ui.copy(
            page = Page.EDIT_IN,
            editBatch = batch,
            editCtns = batch.boxes.toString(),
            editCbm = Fmt.numPlain(batch.volumeCbm),
            editMarkNo = batch.markNo,
            editMarkId = batch.markId,
            editMarks = emptyList(),
            editSlotId = batch.slotId
        )
        viewModelScope.launch {
            runCatching { api.marks(batch.customerId) }
                .onSuccess { ui = ui.copy(editMarks = it) }
        }
    }

    fun setEditCtns(value: String) = update { it.copy(editCtns = value.filter { it.isDigit() }.take(6)) }
    fun setEditCbm(value: String) = update { it.copy(editCbm = value.filter { it.isDigit() || it == '.' }) }

    /** 改单唛头只能从档案点选：再点一次取消，回到「无唛头」。 */
    fun setEditMark(mark: Mark) {
        ui = if (ui.editMarkId == mark.id) {
            ui.copy(editMarkId = null, editMarkNo = "")
        } else {
            ui.copy(editMarkId = mark.id, editMarkNo = mark.shortCode)
        }
    }

    fun setEditSlot(id: Long) = update { it.copy(editSlotId = if (it.editSlotId == id) null else id) }

    /* ---------- 最近录入删除（管理员密码） ---------- */

    fun startDelete(batch: Batch) {
        ui = ui.copy(
            deleteBatchId = batch.id,
            deleteBatchNo = batch.batchNo,
            deletePassword = "",
            deleteError = ""
        )
    }

    fun cancelDelete() {
        ui = ui.copy(deleteBatchId = null, deleteBatchNo = "", deletePassword = "", deleteError = "")
    }

    fun onDeletePasswordChange(value: String) =
        update { it.copy(deletePassword = value, deleteError = "") }

    fun confirmDelete() {
        val id = ui.deleteBatchId ?: return
        val no = ui.deleteBatchNo
        if (ui.deletePassword.isBlank()) {
            ui = ui.copy(deleteError = "请输入管理员密码")
            return
        }
        viewModelScope.launch {
            ui = ui.copy(deleteBusy = true, deleteError = "")
            try {
                api.deleteBatch(id, ui.deletePassword)
                ui = ui.copy(
                    deleteBusy = false,
                    deleteBatchId = null,
                    deleteBatchNo = "",
                    deletePassword = "",
                    toast = "已删除入库单 $no"
                )
                openRecent()
                loadWarehouseDataQuietly()
                refreshDashboardQuietly()
            } catch (e: ApiException) {
                ui = ui.copy(deleteBusy = false)
                if (e.unauthorized) sessionExpired("登录已过期，请重新登录")
                else ui = ui.copy(deleteError = if (e.status == 400) "密码错误，操作未执行" else e.message)
            }
        }
    }

    fun saveEdit() {
        val batch = ui.editBatch ?: return
        val boxes = ui.editCtns.toLongOrNull() ?: 0L
        val cbm = ui.editCbm.toDoubleOrNull() ?: 0.0
        if (boxes <= 0 || cbm <= 0.0) {
            toast("箱数与体积都要大于 0")
            return
        }
        viewModelScope.launch {
            ui = ui.copy(editBusy = true)
            try {
                val product = ui.products.firstOrNull { it.id == batch.productId }
                val weight = Fmt.weightOf(product?.density ?: 0.3, cbm)
                val slots = ui.editSlotId?.let {
                    listOf(SlotAllocationRequest(slotId = it, boxes = boxes, volumeCbm = cbm, weightTon = weight))
                }
                api.updateBatch(
                    batch.id,
                    UpdateBatchRequest(
                        markNo = ui.editMarkNo.trim().ifBlank { null },
                        markId = ui.editMarkId,
                        boxes = boxes,
                        volumeCbm = cbm,
                        weightTon = weight,
                        slots = slots
                    )
                )
                ui = ui.copy(editBusy = false, page = Page.RECENT)
                openRecent()
                loadWarehouseDataQuietly()
                toast("已保存改单")
            } catch (e: ApiException) {
                ui = ui.copy(editBusy = false)
                if (e.unauthorized) sessionExpired("登录已过期，请重新登录") else toast(e.message)
            }
        }
    }

    /* ---------- 作废 ---------- */

    fun openVoid() {
        ui = ui.copy(page = Page.VOID_PWD, voidPassword = "", voidError = "", voidDone = "")
    }

    fun onVoidPasswordChange(value: String) = update { it.copy(voidPassword = value, voidError = "") }

    fun confirmVoidPassword() {
        if (ui.voidPassword.isBlank()) {
            ui = ui.copy(voidError = "请输入管理员密码")
            return
        }
        ui = ui.copy(voidBusy = true, voidError = "")
        viewModelScope.launch {
            try {
                // 先校验密码，密码不对不进入今日单据列表。
                api.verifyPassword(ui.voidPassword)
                val batches = api.inboundList(ui.warehouseId, pageSize = 100)
                    .filter { it.inboundAt == ui.today && it.status != "void" }
                val outbounds = api.outboundList(ui.warehouseId, ui.today)
                    .filter { it.status == "confirmed" }
                ui = ui.copy(
                    voidBusy = false,
                    voidBatches = batches,
                    voidOutbounds = outbounds,
                    page = Page.VOID_LIST
                )
            } catch (e: ApiException) {
                ui = ui.copy(voidBusy = false)
                if (e.unauthorized) sessionExpired("登录已过期，请重新登录")
                else ui = ui.copy(voidError = if (e.status == 400) "密码错误，操作未执行" else e.message)
            }
        }
    }

    fun voidBatch(batch: Batch) {
        viewModelScope.launch {
            ui = ui.copy(voidBusy = true)
            try {
                api.voidBatch(batch.id, ui.voidPassword)
                ui = ui.copy(
                    voidBusy = false,
                    page = Page.VOID_OK,
                    voidDone = "已作废入库单 ${batch.batchNo}（${batch.customerName} · ${batch.productName}）"
                )
                loadWarehouseDataQuietly()
                refreshDashboardQuietly()
            } catch (e: ApiException) {
                ui = ui.copy(voidBusy = false)
                if (e.unauthorized) sessionExpired("登录已过期，请重新登录") else toast(e.message)
            }
        }
    }

    fun voidOutbound(out: Outbound) {
        viewModelScope.launch {
            ui = ui.copy(voidBusy = true)
            try {
                api.voidOutbound(out.id, ui.voidPassword)
                ui = ui.copy(
                    voidBusy = false,
                    page = Page.VOID_OK,
                    voidDone = "已作废出库单 ${out.outNo}（${out.customerName} · ${out.productName}）"
                )
                loadWarehouseDataQuietly()
                refreshDashboardQuietly()
            } catch (e: ApiException) {
                ui = ui.copy(voidBusy = false)
                if (e.unauthorized) sessionExpired("登录已过期，请重新登录") else toast(e.message)
            }
        }
    }

    /* ---------- 盘点 ---------- */

    fun openStocktake() {
        val warehouseId = ui.warehouseId
        if (warehouseId == null) {
            toast("请先选择仓库")
            return
        }
        ui = ui.copy(page = Page.ST_START, stBusy = true)
        viewModelScope.launch {
            val locked = runCatching {
                api.stocktakes().firstOrNull {
                    it.warehouseId == warehouseId && it.status == "locked"
                }
            }.getOrNull()
            if (locked != null) {
                openStocktakeDetail(locked.id)
            } else {
                ui = ui.copy(stBusy = false)
            }
        }
    }

    private suspend fun openStocktakeDetail(id: Long) {
        runCatching {
            val detail = api.stocktake(id)
            ui = ui.copy(
                stocktake = detail,
                stBusy = false,
                stUncounted = emptyList(),
                // 实盘数默认为空 = 未盘；点「正常」才带入账面数。
                stDrafts = detail.items.associate { item ->
                    item.batchId to StocktakeDraft(actualSlotId = item.slotId)
                },
                page = Page.ST_ITEM
            )
        }.onFailure { toast(it.message ?: "盘点单读取失败") }
    }

    fun startStocktake() {
        val warehouseId = ui.warehouseId ?: return
        viewModelScope.launch {
            ui = ui.copy(stBusy = true)
            try {
                val detail = api.createStocktake(warehouseId, "现场盘点")
                ui = ui.copy(
                    stocktake = detail,
                    stBusy = false,
                    stUncounted = emptyList(),
                    stDrafts = detail.items.associate { item ->
                        item.batchId to StocktakeDraft(actualSlotId = item.slotId)
                    },
                    page = Page.ST_ITEM
                )
                refreshDashboardQuietly()
            } catch (e: ApiException) {
                ui = ui.copy(stBusy = false)
                if (e.unauthorized) sessionExpired("登录已过期，请重新登录") else toast(e.message)
            }
        }
    }

    /** 点「正常」直接带入账面箱数/体积，即视为已盘。 */
    fun setStResult(batchId: Long, result: String) {
        val item = ui.stocktake?.items?.firstOrNull { it.batchId == batchId }
        val drafts = ui.stDrafts.toMutableMap()
        val draft = drafts[batchId] ?: StocktakeDraft()
        drafts[batchId] = when {
            result != "normal" -> draft.copy(result = result)
            item != null -> draft.copy(
                result = result,
                actualBoxes = item.bookBoxes.toString(),
                actualCbm = Fmt.numPlain(item.bookCbm)
            )
            else -> draft.copy(result = result)
        }
        ui = ui.copy(stDrafts = drafts)
    }

    fun setStBoxes(batchId: Long, value: String) {
        val drafts = ui.stDrafts.toMutableMap()
        val draft = drafts[batchId] ?: StocktakeDraft()
        drafts[batchId] = draft.copy(actualBoxes = value.filter { it.isDigit() }.take(5))
        ui = ui.copy(stDrafts = drafts)
    }

    fun setStCbm(batchId: Long, value: String) {
        val drafts = ui.stDrafts.toMutableMap()
        val draft = drafts[batchId] ?: StocktakeDraft()
        drafts[batchId] = draft.copy(actualCbm = value.filter { it.isDigit() || it == '.' })
        ui = ui.copy(stDrafts = drafts)
    }

    fun setStNote(batchId: Long, value: String) {
        val drafts = ui.stDrafts.toMutableMap()
        val draft = drafts[batchId] ?: StocktakeDraft()
        drafts[batchId] = draft.copy(note = value)
        ui = ui.copy(stDrafts = drafts)
    }

    fun setStSlot(batchId: Long, slotId: Long) {
        val drafts = ui.stDrafts.toMutableMap()
        val draft = drafts[batchId] ?: StocktakeDraft()
        drafts[batchId] = draft.copy(actualSlotId = if (draft.actualSlotId == slotId) null else slotId)
        ui = ui.copy(stDrafts = drafts)
    }

    /** 提交实盘：只带已录入实盘数的行；有未盘项时先弹确认，不静默按账面通过。 */
    fun submitStocktake() {
        val detail = ui.stocktake ?: return
        val counted = detail.items.filter { !(ui.stDrafts[it.batchId]?.actualBoxes ?: "").isBlank() }
        val uncounted = detail.items.filterNot { item -> counted.any { it.batchId == item.batchId } }
        if (counted.isEmpty()) {
            toast("请至少录入一项实盘数，点「正常」可一键带入账面数")
            return
        }
        if (uncounted.isNotEmpty()) {
            ui = ui.copy(stUncounted = uncounted.map { it.batchNo })
            return
        }
        sendStocktake(counted, false)
    }

    /** 现场已确认「未盘项按账面保留」，带 confirmUncounted 重新提交。 */
    fun confirmStocktakeSubmit() {
        val detail = ui.stocktake ?: return
        val counted = detail.items.filter { !(ui.stDrafts[it.batchId]?.actualBoxes ?: "").isBlank() }
        sendStocktake(counted, true)
    }

    fun dismissStocktakeConfirm() {
        ui = ui.copy(stUncounted = emptyList())
    }

    private fun sendStocktake(items: List<StocktakeItem>, confirmUncounted: Boolean) {
        val detail = ui.stocktake ?: return
        val drafts = ui.stDrafts
        viewModelScope.launch {
            ui = ui.copy(stBusy = true, stUncounted = emptyList())
            try {
                val payload = items.map { item ->
                    val draft = drafts[item.batchId] ?: StocktakeDraft()
                    StocktakeCountRequest(
                        batchId = item.batchId,
                        actualBoxes = draft.actualBoxes.toLongOrNull() ?: item.bookBoxes,
                        actualCbm = draft.actualCbm.toDoubleOrNull() ?: item.bookCbm,
                        actualSlotId = draft.actualSlotId,
                        result = draft.result.ifBlank { null },
                        note = draft.note.ifBlank { null }
                    )
                }
                val submitted = api.submitStocktake(detail.id, payload, confirmUncounted)
                ui = ui.copy(stBusy = false, stResult = submitted, page = Page.ST_OK)
                refreshDashboardQuietly()
            } catch (e: ApiException) {
                ui = ui.copy(stBusy = false)
                if (e.unauthorized) sessionExpired("登录已过期，请重新登录") else toast(e.message)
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
            lastOut = null,
            outRequestId = UUID.randomUUID().toString(),
            outFees = defaultOutFees(),
            outUnpaidFees = emptyList()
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
            outCbm = Fmt.numPlain(row.remainingCbm),
            outDate = ui.today,
            outFees = defaultOutFees(),
            page = Page.OUT_CONFIRM
        )
        viewModelScope.launch {
            runCatching { api.fees(row.customerId, unpaidOnly = true) }
                .onSuccess { ui = ui.copy(outUnpaidFees = it) }
        }
    }

    fun setOutCtns(value: String) {
        val digits = value.filter { it.isDigit() }.take(7)
        if (digits.isEmpty()) {
            ui = ui.copy(outCtns = "")
            return
        }
        val row = ui.focusBatch ?: return
        val number = digits.toLongOrNull()?.coerceIn(1L, row.remainingBoxes) ?: row.remainingBoxes
        ui = ui.copy(outCtns = number.toString())
    }

    fun setOutCbm(value: String) {
        if (value.isBlank()) {
            ui = ui.copy(outCbm = "")
            return
        }
        val row = ui.focusBatch ?: return
        val number = value.toDoubleOrNull()?.coerceIn(0.0, row.remainingCbm) ?: row.remainingCbm
        ui = ui.copy(outCbm = Fmt.round2(number).toString())
    }

    /** 出库数量键盘：箱数为整数，体积允许一位小数。 */
    fun outKeyDigit(key: String) {
        if (ui.field == "outCbm") {
            val value = ui.outCbm
            val next = when {
                key == "⌫" -> value.dropLast(1)
                key == "." -> if (value.contains(".")) value else if (value.isEmpty()) "0." else "$value."
                value.contains(".") && value.substringAfter(".").length >= 2 -> value
                else -> if (value == "0") key else value + key
            }
            setOutCbm(next)
        } else {
            val value = ui.outCtns
            setOutCtns(if (key == "⌫") value.dropLast(1) else value + key)
        }
    }

    fun allOut() {
        val row = ui.focusBatch ?: return
        ui = ui.copy(outCtns = row.remainingBoxes.toString(), outCbm = Fmt.numPlain(row.remainingCbm))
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
                // 杂费随出库单一次提交：先挡住金额没填的已选杂费。
                val feeProblem = validatePickedFees(ui.outFees)
                if (feeProblem != null) {
                    ui = ui.copy(outBusy = false)
                    toast(feeProblem)
                    return@launch
                }
                val outbound = api.createOutbound(
                    OutboundRequest(
                        batchId = row.id,
                        boxes = boxes,
                        volumeCbm = Fmt.round3(cbm),
                        outAt = ui.outDate,
                        deviceCode = ui.deviceCode,
                        fees = pickedFeeRequests(ui.outFees, ui.outDate, "out"),
                        clientRequestId = ui.outRequestId ?: UUID.randomUUID().toString()
                    )
                )
                ui = ui.copy(outBusy = false, outRequestId = null, lastOut = outbound, page = Page.OUT_OK)
                loadWarehouseDataQuietly()
                refreshDashboardQuietly()
            } catch (e: ApiException) {
                if (e.unauthorized) sessionExpired("登录已过期，请重新登录")
                else ui = ui.copy(outBusy = false)
                if (!e.unauthorized) toast("出库失败：${e.message}")
            }
        }
    }

    /* ---------- 查询辅助 ---------- */

    val currentWarehouse get() = ui.warehouses.firstOrNull { it.id == ui.warehouseId }
    val currentCustomer get() = ui.customers.firstOrNull { it.id == ui.inCustId }
    val currentProduct get() = ui.products.firstOrNull { it.id == ui.inProductId }
    fun customerOf(id: Long?) = ui.customers.firstOrNull { it.id == id }
    fun productOf(id: Long?) = ui.products.firstOrNull { it.id == id }
    fun rateOf(customerId: Long?) = Fmt.rateOf(ui.rates[customerId] ?: emptyList())

    /** 库位当前持有，按库位分组；slotId 为空的是待定库存。 */
    fun holdingsOf(slotId: Long): List<SlotHolding> =
        ui.slotHoldings.filter { it.slotId == slotId }

    val pendingHoldings: List<SlotHolding>
        get() = ui.slotHoldings.filter { it.slotId == null }

    fun autoHomeAfterSuccess(page: Page) {
        viewModelScope.launch {
            delay(2600)
            if (ui.page == page) goHome()
        }
    }

    private data class Quad<A, B, C, D>(val a: A, val b: B, val c: C, val d: D)
}
