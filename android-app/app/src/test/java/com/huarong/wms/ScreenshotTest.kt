package com.huarong.wms

import android.app.Application
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.Looper
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performScrollTo
import androidx.test.core.app.ApplicationProvider
import com.huarong.wms.ui.WmsApp
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL

/**
 * 真实 Compose 渲染截图（Robolectric native graphics）。
 * 页面数据全部来自 HUARONG_API_BASE 指向的后台（本地临时库 + 种子数据），
 * 不使用任何本地假数据；写操作也走真实接口，落在本地临时库。
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], application = Application::class)
class ScreenshotTest {

    @get:Rule
    val composeRule = createAndroidComposeRule<ComponentActivity>()

    private val baseUrl: String = System.getenv("HUARONG_API_BASE") ?: "http://127.0.0.1:18088"
    private val username: String = System.getenv("HUARONG_API_USER") ?: "clerk"
    private val password: String = System.getenv("HUARONG_API_PASS").orEmpty()
    private val adminUser: String = System.getenv("HUARONG_API_ADMIN_USER") ?: "admin"
    private val adminPass: String = System.getenv("HUARONG_API_ADMIN_PASS").orEmpty()

    /* ---------- 截图用例：横屏 1024×483 + 竖屏 483×1024 ---------- */

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun login_landscape() = renderLogin("login-landscape-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun login_portrait() = renderLogin("login-portrait-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun home_landscape() = renderHome("home-landscape-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun home_portrait() = renderHome("home-portrait-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun inbound_confirm_landscape() = renderInboundConfirm("inbound-confirm-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun inbound_confirm_portrait() = renderInboundConfirm("inbound-confirm-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun inbound_slot_landscape() = renderInboundSlot("inbound-slot-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun inbound_slot_portrait() = renderInboundSlot("inbound-slot-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun outbound_landscape() = renderOutbound("outbound-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun outbound_portrait() = renderOutbound("outbound-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun outbound_receivable_landscape() = renderOutboundScrolled("outbound-receivable-1024x483.png", "应收合计")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun inbound_fee_landscape() = renderInboundScrolled("inbound-fee-1024x483.png", "现场杂费（不收可不选）")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun recent_landscape() = renderRecent("recent-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun recent_portrait() = renderRecent("recent-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun edit_landscape() = renderEdit("edit-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun edit_portrait() = renderEdit("edit-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun void_list_landscape() = renderVoid("void-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun void_list_portrait() = renderVoid("void-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun void_flow_landscape() = renderVoidFlow()

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun inbound_slot_over_landscape() = renderSlotOver("inbound-slot-over-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun inbound_slot_over_portrait() = renderSlotOver("inbound-slot-over-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun inbound_no_slot_landscape() = renderNoAvailableSlot("inbound-no-slot-1024x483.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun inbound_fee_unselected_landscape() =
        renderInboundScrolled("inbound-fee-unselected-1024x483.png", "未选杂费（点选列表中的项目）", pickFee = false)

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun inbound_fee_all_paid_landscape() =
        renderInboundFeePaid("inbound-fee-all-paid-1024x483.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun inbound_auto_cancel_over_landscape() =
        renderAutoCancelOver("inbound-auto-cancel-over-1024x483.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun outbound_fee_order_landscape() =
        renderOutboundFeeOrder("outbound-fee-order-1024x483.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun outbound_fail_keep_input_landscape() =
        renderOutboundFailKeepInput("outbound-fail-keep-input-1024x483.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun inbound_fail_keep_input_landscape() = renderFeeSaveError("inbound-fail-keep-input-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun outbound_fee_portrait() =
        renderOutboundScrolled("outbound-fee-483x1024.png", "现场杂费")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun outbound_receivable_portrait() =
        renderOutboundScrolled("outbound-receivable-483x1024.png", "应收合计")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun recent_delete_portrait() = renderRecentDelete("recent-delete-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun stocktake_landscape() = renderStocktake("stocktake-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun stocktake_portrait() = renderStocktake("stocktake-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun stock_landscape() = renderStock("stock-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun stock_portrait() = renderStock("stock-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun offline_landscape() = renderOffline("offline-landscape-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun offline_portrait() = renderOffline("offline-portrait-483x1024.png")

    /* ---------- 场景 ---------- */

    private fun renderLogin(name: String) {
        val vm = newViewModel()
        vm.update { it.copy(page = Page.LOGIN, username = username, password = "", loginError = "") }
        show(vm)
        capture(name)
    }

    private fun renderHome(name: String) {
        val vm = loggedIn()
        prepareTodayDocs()
        vm.reload()
        await("首页计数刷新") { (vm.ui.dashboard?.todayInbound ?: 0) > 0 }
        vm.goHome()
        show(vm)
        capture(name)
    }

    private fun renderInboundConfirm(name: String) {
        val vm = loggedIn()
        vm.startInbound(backfill = true)
        var hasMarks = false
        vm.ui.customers.filter { it.status == "active" }.forEach { customer ->
            if (!hasMarks) {
                vm.pickInCustomer(customer.id)
                hasMarks = waitFor(4000) { vm.ui.marks.isNotEmpty() }
            }
        }
        val product = vm.ui.products.first { it.status == "active" }
        vm.pickInProduct(product.id)
        vm.setInputField("ctns")
        "36".forEach { vm.keyDigit(it.toString()) }
        vm.setInputField("cbm")
        "8.4".forEach { vm.keyDigit(it.toString()) }
        vm.onContainerChange("MSCU1234567")
        vm.frontMarkPick()
        show(vm)
        capture(name)
    }

    private fun renderInboundSlot(name: String) {
        val vm = loggedIn()
        vm.startInbound()
        val customer = vm.ui.customers.first { it.status == "active" }
        vm.pickInCustomer(customer.id)
        pump()
        vm.pickInProduct(vm.ui.products.first { it.status == "active" }.id)
        vm.setInputField("ctns")
        "40".forEach { vm.keyDigit(it.toString()) }
        vm.setInputField("cbm")
        "12".forEach { vm.keyDigit(it.toString()) }
        vm.goInSlot()
        vm.ui.slots.take(2).forEach { vm.toggleInSlot(it.id) }
        show(vm)
        capture(name)
    }

    private fun renderOutbound(name: String) {
        val vm = loggedIn()
        prepareTodayDocs()
        vm.startOutbound()
        val candidate = vm.ui.customers.first { customer ->
            vm.ui.stock?.items?.any { it.customerId == customer.id } == true
        } ?: vm.ui.customers.first()
        vm.pickOutCustomer(candidate.id)
        await("在库批次") { vm.ui.outRows.isNotEmpty() }
        val row = vm.ui.outRows.firstOrNull() ?: error("没有可出库批次")
        vm.pickOutBatch(row)
        await("未付杂费读取") { vm.ui.outUnpaidFees.isNotEmpty() || vm.ui.page == Page.OUT_CONFIRM }
        vm.setInputField("outCtns")
        vm.setOutCtns((row.remainingBoxes / 2).coerceAtLeast(1).toString())
        vm.setInputField("outCbm")
        vm.setOutCbm(String.format("%.2f", row.remainingCbm / 2))
        vm.toggleOutFee(0)
        show(vm)
        capture(name)
    }

    /** 长页滚动到指定区块再截屏，证明确认页下半部分（应收/杂费）真实存在。 */
    private fun renderOutboundScrolled(name: String, anchor: String) {
        val vm = loggedIn()
        prepareTodayDocs()
        vm.startOutbound()
        val candidate = vm.ui.customers.first { customer ->
            vm.ui.stock?.items?.any { it.customerId == customer.id } == true
        } ?: vm.ui.customers.first()
        vm.pickOutCustomer(candidate.id)
        await("在库批次") { vm.ui.outRows.isNotEmpty() }
        vm.pickOutBatch(vm.ui.outRows.first())
        vm.setInputField("outCtns")
        vm.setOutCtns("1")
        vm.setInputField("outCbm")
        vm.setOutCbm("1")
        vm.toggleOutFee(0)
        show(vm)
        composeRule.onNodeWithText(anchor).performScrollTo()
        composeRule.waitForIdle()
        capture(name)
    }

    /** 已选且全部已付时才显示「全部已付」。 */
    private fun renderInboundFeePaid(name: String) {
        val vm = loggedIn()
        vm.startInbound()
        vm.pickInCustomer(vm.ui.customers.first { it.status == "active" }.id)
        waitFor(4000) { vm.ui.marks.isNotEmpty() }
        vm.pickInProduct(vm.ui.products.first { it.status == "active" }.id)
        vm.setInputField("ctns")
        "36".forEach { vm.keyDigit(it.toString()) }
        vm.setInputField("cbm")
        "8.4".forEach { vm.keyDigit(it.toString()) }
        vm.toggleInFee(0)
        vm.toggleInFeePaid(0)
        check(vm.feeUnpaidTotal(vm.ui.inFees) == 0.0)
        show(vm)
        composeRule.onNodeWithText("杂费合计 ¥200.00 · 全部已付").performScrollTo()
        composeRule.waitForIdle()
        capture(name)
    }

    private fun renderInboundScrolled(name: String, anchor: String, pickFee: Boolean = true) {
        val vm = loggedIn()
        vm.startInbound()
        val customer = vm.ui.customers.first { it.status == "active" }
        vm.pickInCustomer(customer.id)
        waitFor(4000) { vm.ui.marks.isNotEmpty() }
        vm.pickInProduct(vm.ui.products.first { it.status == "active" }.id)
        vm.setInputField("ctns")
        "36".forEach { vm.keyDigit(it.toString()) }
        vm.setInputField("cbm")
        "8.4".forEach { vm.keyDigit(it.toString()) }
        if (pickFee) vm.toggleInFee(0)
        show(vm)
        composeRule.onNodeWithText(anchor).performScrollTo()
        composeRule.waitForIdle()
        capture(name)
    }

    private fun renderRecent(name: String) {
        val vm = loggedIn()
        vm.openRecent()
        await("最近录入") { vm.ui.recent.isNotEmpty() }
        show(vm)
        capture(name)
    }

    private fun renderEdit(name: String) {
        val vm = loggedIn()
        vm.openRecent()
        await("最近录入") { vm.ui.recent.isNotEmpty() }
        val batch = vm.ui.recent.firstOrNull() ?: error("没有最近录入")
        vm.openEdit(batch)
        waitFor(3000) { vm.ui.editMarks.isNotEmpty() }
        show(vm)
        capture(name)
    }

    private fun renderVoid(name: String) {
        val vm = loggedIn()
        prepareTodayDocs()
        vm.openVoid()
        vm.onVoidPasswordChange(password)
        vm.confirmVoidPassword()
        await("今日单据") { vm.ui.page == Page.VOID_LIST || vm.ui.voidError.isNotBlank() }
        check(vm.ui.page == Page.VOID_LIST) { "作废列表未打开：${vm.ui.voidError}" }
        show(vm)
        capture(name)
    }

    /** 作废全流程：密码门（错误密码不放行）→ 今日单据 → 作废成功 → 库存/库位回补前后。 */
    private fun renderVoidFlow() {
        val vm = loggedIn()
        val api = AdminApi(baseUrl)
        api.login(adminUser, adminPass.ifBlank { "local-test-12345" })
        val (batchId, boxes, cbm) = seedBatch(api, boxes = 3, cbm = 4.0)

        // 让 VM 的库位/库存与刚建的批次对齐，作废前后的对比才有说服力。
        runBlocking { vm.loadWarehouseData(vm.ui.warehouseId!!) }
        vm.update { it.copy(page = Page.STOCK) }
        runBlocking { vm.loadStockFor("") }
        val beforeBoxes = vm.ui.stock?.summary?.totalBoxes ?: 0L
        val beforeUsed = vm.ui.slots.sumOf { it.usedCbm }
        show(vm)
        capture("void-stock-before-1024x483.png")

        vm.openVoid()
        vm.onVoidPasswordChange("wrong-password")
        vm.confirmVoidPassword()
        await("错误密码提示") { vm.ui.voidError.isNotBlank() }
        check(vm.ui.page == Page.VOID_PWD) { "错误密码不应进入今日单据列表" }
        capture("void-gate-error-1024x483.png")

        vm.onVoidPasswordChange(password)
        vm.confirmVoidPassword()
        await("今日单据") { vm.ui.page == Page.VOID_LIST }
        capture("void-list-1024x483.png")

        val target = vm.ui.voidBatches.firstOrNull { it.id == batchId }
            ?: error("作废列表里没有待作废单据 $batchId")
        vm.voidBatch(target)
        await("作废成功") { vm.ui.page == Page.VOID_OK }
        capture("void-ok-1024x483.png")

        runBlocking { vm.loadStockFor("") }
        val afterBoxes = vm.ui.stock?.summary?.totalBoxes ?: 0L
        vm.update { it.copy(page = Page.STOCK) }
        capture("void-stock-after-1024x483.png")
        check(afterBoxes == beforeBoxes - boxes) { "作废后库存未回补：$beforeBoxes -> $afterBoxes" }
        val afterUsed = vm.ui.slots.sumOf { it.usedCbm }
        check(afterUsed <= beforeUsed - cbm + 0.001) { "作废后库位占用未释放：$beforeUsed -> $afterUsed" }
    }

    /** 库位超容：一个库位已满（不可选）+ 一个库位分摊后超容（红字+警示条+提交阻断）。 */
    private fun renderSlotOver(name: String) {
        val api = AdminApi(baseUrl)
        val adminPwd = adminPass.ifBlank { "local-test-12345" }
        api.login(adminUser, adminPwd)
        val warehouses = api.get("/api/v1/warehouses?page=1&pageSize=5")["items"]!!.jsonArray
        val warehouse = warehouses.first().jsonObject
        val warehouseId = warehouse["id"]!!.jsonPrimitive.content
        val slots = api.getArray("/api/v1/warehouses/$warehouseId/slots")
            .sortedByDescending { jsonFreeCbm(it.jsonObject) }
        val fullSlot = slots[0].jsonObject
        val nearSlot = slots[1].jsonObject
        val fullFree = jsonFreeCbm(fullSlot)
        val nearFree = jsonFreeCbm(nearSlot)
        val created = mutableListOf<String>()
        try {
            if (fullFree > 0.05) {
                created += fillSlot(api, warehouseId, fullSlot, fullFree)
            }
            val keepFree = 5.0
            val fillNear = (nearFree - keepFree).coerceAtLeast(0.1)
            if (fillNear > 0.05) {
                created += fillSlot(api, warehouseId, nearSlot, fillNear)
            }

            val vm = loggedIn()
            vm.startInbound()
            val customer = vm.ui.customers.first { it.status == "active" }
            vm.pickInCustomer(customer.id)
            waitFor(3000) { vm.ui.marks.isNotEmpty() }
            vm.pickInProduct(vm.ui.products.first { it.status == "active" }.id)
            vm.setInputField("ctns")
            "10".forEach { vm.keyDigit(it.toString()) }
            vm.setInputField("cbm")
            "12".forEach { vm.keyDigit(it.toString()) }
            vm.goInSlot()
            val nearId = nearSlot["id"]!!.jsonPrimitive.content.toLong()
            vm.toggleInSlot(nearId)
            // P0：超容库位连「已选」都不允许进入，也不存在超出容量的已选。
            check(!vm.ui.inSlotPicks.containsKey(nearId)) { "超容库位仍被选中" }
            check(vm.inSlotPlans().none { it.over }) { "存在已选超容库位：${vm.inSlotPlans()}" }
            show(vm)
            capture(name)
        } finally {
            created.forEach { id ->
                api.delete("/api/v1/batches/$id", """{"password":"$adminPwd"}""")
            }
        }
    }

    /** 无任何库位放得下：不推荐、不给「选它」，提示走库位待定。 */
    private fun renderNoAvailableSlot(name: String) {
        val vm = loggedIn()
        vm.startInbound()
        vm.pickInCustomer(vm.ui.customers.first { it.status == "active" }.id)
        waitFor(3000) { vm.ui.marks.isNotEmpty() }
        vm.pickInProduct(vm.ui.products.first { it.status == "active" }.id)
        vm.setInputField("ctns")
        "10".forEach { vm.keyDigit(it.toString()) }
        vm.setInputField("cbm")
        "200".forEach { vm.keyDigit(it.toString()) }
        vm.goInSlot()
        check(vm.ui.slots.none { it.freeCbm >= 200.0 && it.freeWeightTon >= 100.0 }) { "不应有库位放得下 200 方" }
        check(vm.ui.inSlotPicks.isEmpty())
        show(vm)
        capture(name)
    }

    /** 杂费保存失败：前端必须拦在成功页之前，并保留用户输入。 */
    private fun renderFeeSaveError(name: String) {
        val vm = loggedIn()
        vm.startInbound()
        vm.pickInCustomer(vm.ui.customers.first { it.status == "active" }.id)
        waitFor(3000) { vm.ui.marks.isNotEmpty() }
        vm.pickInProduct(vm.ui.products.first { it.status == "active" }.id)
        vm.setInputField("ctns")
        "10".forEach { vm.keyDigit(it.toString()) }
        vm.setInputField("cbm")
        "2".forEach { vm.keyDigit(it.toString()) }
        vm.goInSlot()
        vm.setSlotPending(true)
        vm.toggleInFee(0)
        check(vm.feePickedCount(vm.ui.inFees) == 1)
        // 故意把客户改成不存在的 ID，让后台拒收杂费，验证不会静默吞错。
        vm.update { it.copy(inCustId = 999999L) }
        show(vm)
        vm.submitInbound()
        await("入库失败提示") { vm.ui.toast?.contains("入库失败") == true }
        check(vm.ui.page == Page.IN_SLOT) { "失败后仍离开了录入页：${vm.ui.page}" }
        check(vm.feePickedCount(vm.ui.inFees) == 1) { "失败后未保留用户输入" }
        capture(name)
    }

    /** 出库杂费随单提交：勾选两笔后应收合计与提交按钮同屏。 */
    private fun renderOutboundFeeOrder(name: String) {
        val vm = loggedIn()
        prepareTodayDocs()
        vm.startOutbound()
        val candidate = vm.ui.customers.first { customer ->
            vm.ui.stock?.items?.any { it.customerId == customer.id } == true
        } ?: vm.ui.customers.first()
        vm.pickOutCustomer(candidate.id)
        await("在库批次") { vm.ui.outRows.isNotEmpty() }
        val row = vm.ui.outRows.first()
        vm.pickOutBatch(row)
        vm.setInputField("outCtns")
        vm.setOutCtns((row.remainingBoxes / 2).coerceAtLeast(1).toString())
        vm.setInputField("outCbm")
        vm.setOutCbm(String.format("%.2f", row.remainingCbm / 2))
        vm.toggleOutFee(0)
        vm.toggleOutFee(1)
        show(vm)
        composeRule.onNodeWithText("应收合计").performScrollTo()
        composeRule.waitForIdle()
        capture(name)
    }

    /** 出库失败：提示带原因、留在确认页、数量与杂费输入都保留。 */
    private fun renderOutboundFailKeepInput(name: String) {
        val vm = loggedIn()
        prepareTodayDocs()
        vm.startOutbound()
        val candidate = vm.ui.customers.first { customer ->
            vm.ui.stock?.items?.any { it.customerId == customer.id } == true
        } ?: vm.ui.customers.first()
        vm.pickOutCustomer(candidate.id)
        await("在库批次") { vm.ui.outRows.isNotEmpty() }
        vm.pickOutBatch(vm.ui.outRows.first())
        vm.setInputField("outCtns")
        vm.setOutCtns("1")
        vm.setInputField("outCbm")
        vm.setOutCbm("1")
        vm.toggleOutFee(0)
        // 指向不存在的批次，让后台拒收，验证不会留下杂费、也不丢输入。
        vm.update { st -> st.copy(focusBatch = st.focusBatch?.copy(id = 999999L)) }
        show(vm)
        vm.submitOutbound()
        await("出库失败提示") { vm.ui.toast?.contains("出库失败") == true }
        check(vm.ui.page == Page.OUT_CONFIRM) { "失败后离开了确认页：${vm.ui.page}" }
        check(vm.ui.outCtns == "1" && vm.ui.outCbm.isNotBlank()) { "数量输入未保留" }
        check(vm.feePickedCount(vm.ui.outFees) == 1) { "杂费输入未保留" }
        capture(name)
    }

    /** 已选库位在提交前被别的设备占满：自动取消该选择并提示。 */
    private fun renderAutoCancelOver(name: String) {
        val vm = loggedIn()
        vm.startInbound()
        vm.pickInCustomer(vm.ui.customers.first { it.status == "active" }.id)
        waitFor(3000) { vm.ui.marks.isNotEmpty() }
        vm.pickInProduct(vm.ui.products.first { it.status == "active" }.id)
        vm.setInputField("ctns")
        "10".forEach { vm.keyDigit(it.toString()) }
        vm.setInputField("cbm")
        "8".forEach { vm.keyDigit(it.toString()) }
        vm.goInSlot()
        val slot = vm.ui.slots.first { it.freeCbm > 8.5 && it.freeWeightTon > 5.0 }
        vm.toggleInSlot(slot.id)
        check(vm.ui.inSlotPicks.containsKey(slot.id))
        // 模拟并发：另一台设备先把该库位占满，本地再改动时已选库位已超容。
        vm.update { st ->
            st.copy(slots = st.slots.map { if (it.id == slot.id) it.copy(usedCbm = it.capacityCbm) else it })
        }
        vm.setInSlotBoxes(slot.id, "1")
        check(!vm.ui.inSlotPicks.containsKey(slot.id)) { "超容已选库位未被自动取消" }
        await("自动取消提示") { vm.ui.toast?.contains("已自动取消选择") == true }
        show(vm)
        capture(name)
    }

    private fun renderRecentDelete(name: String) {
        val vm = loggedIn()
        prepareTodayDocs()
        vm.openRecent()
        await("最近录入") { vm.ui.recent.isNotEmpty() }
        vm.startDelete(vm.ui.recent.first())
        show(vm)
        capture(name)
    }

    private fun renderStocktake(name: String) {
        val vm = loggedIn()
        prepareTodayDocs()
        vm.openStocktake()
        await("盘点单") { vm.ui.page == Page.ST_ITEM || vm.ui.page == Page.ST_START }
        if (vm.ui.page == Page.ST_START) {
            vm.startStocktake()
            await("盘点明细") { vm.ui.page == Page.ST_ITEM || vm.ui.stocktake != null }
        }
        check(vm.ui.page == Page.ST_ITEM) { "未进入盘点明细：${vm.ui.page}" }
        vm.ui.stocktake?.items?.firstOrNull()?.let { item ->
            vm.setStBoxes(item.batchId, (item.bookBoxes - 1).coerceAtLeast(0).toString())
            vm.setStResult(item.batchId, "diff")
            vm.setStNote(item.batchId, "少 1 箱")
            vm.setStSlot(item.batchId, vm.ui.slots.last().id)
        }
        show(vm)
        capture(name)
        // 截图后立即提交，解锁仓库，避免影响其他用例；未盘项需显式确认。
        vm.submitStocktake()
        if (vm.ui.stUncounted.isNotEmpty()) vm.confirmStocktakeSubmit()
        await("盘点提交") { vm.ui.stResult != null || vm.ui.page == Page.ST_OK }
    }

    private fun renderStock(name: String) {
        val vm = loggedIn()
        vm.update { it.copy(page = Page.STOCK) }
        runBlocking { vm.loadStockFor("") }
        show(vm)
        capture(name)
    }

    private fun renderOffline(name: String) {
        val app = ApplicationProvider.getApplicationContext<Application>()
        val vm = WmsViewModel(app, "http://127.0.0.1:9")
        vm.update { it.copy(username = username, password = "offline-test") }
        val ok = runBlocking { vm.doLogin() }
        check(!ok) { "断网场景不应登录成功" }
        show(vm)
        capture(name)
    }

    /* ---------- 数据准备（真实接口，写本地临时库） ---------- */

    private fun prepareTodayDocs() {
        val api = AdminApi(baseUrl)
        api.login(adminUser, adminPass.ifBlank { "local-test-12345" })
        val customers = api.get("/api/v1/customers?page=1&pageSize=5")["items"]!!.jsonArray
        val customerId = customers.first().jsonObject["id"]!!.jsonPrimitive.content
        val products = api.get("/api/v1/products?page=1&pageSize=5")["items"]!!.jsonArray
        val productId = products.first().jsonObject["id"]!!.jsonPrimitive.content
        val warehouses = api.get("/api/v1/warehouses?page=1&pageSize=5")["items"]!!.jsonArray
        val warehouse = warehouses.first().jsonObject
        val warehouseId = warehouse["id"]!!.jsonPrimitive.content
        val slots = api.getArray("/api/v1/warehouses/$warehouseId/slots")
        val today = com.huarong.wms.data.DateUtil.today()

        // 多库位入库：一单拆两个库位。
        api.post(
            "/api/v1/inbound",
            """
            {"customerId":$customerId,"productId":$productId,"warehouseId":$warehouseId,
             "boxes":10,"volumeCbm":20.0,"inboundAt":"$today","backfill":true,"source":"app",
             "deviceCode":"DEV-0001","slots":[
               {"slotId":${slots[0].jsonObject["id"]!!.jsonPrimitive.content},"boxes":4,"volumeCbm":8.0},
               {"slotId":${slots[1].jsonObject["id"]!!.jsonPrimitive.content},"boxes":6,"volumeCbm":12.0}]}
            """.trimIndent()
        )
        // 库位待定入库。
        api.post(
            "/api/v1/inbound",
            """
            {"customerId":$customerId,"productId":$productId,"warehouseId":$warehouseId,
             "boxes":3,"volumeCbm":4.0,"slotPending":true,"inboundAt":"$today",
             "source":"app","deviceCode":"DEV-0001"}
            """.trimIndent()
        )
        // 今日出库，供作废列表展示。
        val batchId = api.get("/api/v1/inbound?page=1&pageSize=1&warehouseId=$warehouseId")["items"]!!
            .jsonArray.first().jsonObject["id"]!!.jsonPrimitive.content
        api.post(
            "/api/v1/outbound",
            """{"batchId":$batchId,"boxes":1,"outAt":"$today","deviceCode":"DEV-0001"}"""
        )
    }

    private fun jsonFreeCbm(slot: JsonObject): Double =
        slot["capacityCbm"]!!.jsonPrimitive.content.toDouble() -
            slot["usedCbm"]!!.jsonPrimitive.content.toDouble()

    /** 建一张当日入库单，返回 (id, 箱数, 体积)，供作废流程截图使用。 */
    private fun seedBatch(api: AdminApi, boxes: Long, cbm: Double): Triple<Long, Long, Double> {
        val (customerId, productId, warehouseId, slots) = basicRefs(api)
        val slotId = slots.first().jsonObject["id"]!!.jsonPrimitive.content
        val batch = api.post(
            "/api/v1/inbound",
            """
            {"customerId":$customerId,"productId":$productId,"warehouseId":$warehouseId,
             "boxes":$boxes,"volumeCbm":$cbm,"inboundAt":"${com.huarong.wms.data.DateUtil.today()}",
             "source":"app","deviceCode":"DEV-0001",
             "slots":[{"slotId":$slotId,"boxes":$boxes,"volumeCbm":$cbm}]}
            """.trimIndent()
        )
        return Triple(batch["id"]!!.jsonPrimitive.content.toLong(), boxes, cbm)
    }

    /** 往指定库位灌入指定体积，把库位做成「已满」或「仅剩一点」。返回批次 id。 */
    private fun fillSlot(api: AdminApi, warehouseId: String, slot: JsonObject, volume: Double): String {
        val (customerId, productId, _, _) = basicRefs(api)
        val slotId = slot["id"]!!.jsonPrimitive.content
        val volumeText = String.format(java.util.Locale.US, "%.3f", volume)
        val batch = api.post(
            "/api/v1/inbound",
            """
            {"customerId":$customerId,"productId":$productId,"warehouseId":$warehouseId,
             "boxes":1,"volumeCbm":$volumeText,"inboundAt":"${com.huarong.wms.data.DateUtil.today()}",
             "source":"app","deviceCode":"DEV-0001",
             "slots":[{"slotId":$slotId,"boxes":1,"volumeCbm":$volumeText}]}
            """.trimIndent()
        )
        return batch["id"]!!.jsonPrimitive.content
    }

    private fun basicRefs(api: AdminApi): BasicRefs {
        val customers = api.get("/api/v1/customers?page=1&pageSize=5")["items"]!!.jsonArray
        val products = api.get("/api/v1/products?page=1&pageSize=5")["items"]!!.jsonArray
        val warehouses = api.get("/api/v1/warehouses?page=1&pageSize=5")["items"]!!.jsonArray
        val warehouseId = warehouses.first().jsonObject["id"]!!.jsonPrimitive.content
        val slots = api.getArray("/api/v1/warehouses/$warehouseId/slots")
        return BasicRefs(
            customerId = customers.first().jsonObject["id"]!!.jsonPrimitive.content,
            productId = products.first().jsonObject["id"]!!.jsonPrimitive.content,
            warehouseId = warehouseId,
            slots = slots
        )
    }

    private data class BasicRefs(
        val customerId: String,
        val productId: String,
        val warehouseId: String,
        val slots: JsonArray
    )

    /* ---------- 工具 ---------- */

    private fun newViewModel(): WmsViewModel {
        val app = ApplicationProvider.getApplicationContext<Application>()
        return WmsViewModel(app, baseUrl).also { vm ->
            vm.update { it.copy(username = username, password = password) }
        }
    }

    private fun loggedIn(): WmsViewModel {
        assumeTrue("需要 HUARONG_API_PASS 才能登录截图", password.isNotEmpty())
        val vm = newViewModel()
        val ok = runBlocking { vm.doLogin() }
        check(ok) { "登录失败：" + vm.ui.loginError }
        await("基础资料加载") { vm.ui.warehouseId != null && vm.ui.slots.isNotEmpty() }
        return vm
    }

    private fun waitFor(timeoutMs: Long, condition: () -> Boolean): Boolean {
        val deadline = System.currentTimeMillis() + timeoutMs
        while (System.currentTimeMillis() < deadline) {
            pump()
            if (condition()) return true
            Thread.sleep(40)
        }
        return false
    }

    /** 让 viewModelScope（Main）里的协程真正跑起来，直到条件满足。 */
    private fun await(label: String, timeoutMs: Long = 15_000, condition: () -> Boolean) {
        val deadline = System.currentTimeMillis() + timeoutMs
        while (System.currentTimeMillis() < deadline) {
            pump()
            if (condition()) return
            Thread.sleep(50)
        }
        error("超时：$label")
    }

    /** 让 viewModelScope（Main）里的协程真正跑起来。 */
    private fun pump() {
        repeat(4) {
            shadowOf(Looper.getMainLooper()).idle()
            composeRule.waitForIdle()
            Thread.sleep(20)
        }
    }

    private fun show(vm: WmsViewModel) {
        composeRule.setContent { WmsApp(vm) }
        composeRule.waitForIdle()
    }

    private fun capture(name: String) {
        composeRule.waitForIdle()
        val activity = composeRule.activity
        val metrics = activity.resources.displayMetrics
        val view: View = activity.window.decorView
        val width = if (view.width > 0) view.width else metrics.widthPixels
        val height = if (view.height > 0) view.height else metrics.heightPixels
        if (view.width != width || view.height != height) {
            view.measure(
                View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY),
                View.MeasureSpec.makeMeasureSpec(height, View.MeasureSpec.EXACTLY)
            )
            view.layout(0, 0, width, height)
        }
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        view.draw(Canvas(bitmap))
        val dir = File(System.getenv("HUARONG_SHOT_DIR") ?: "build/screenshots").apply { mkdirs() }
        FileOutputStream(File(dir, name)).use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
        println("screenshot: ${File(dir, name).absolutePath} ${bitmap.width}x${bitmap.height}")
    }

    /** 最小 HTTP 客户端：会话 Cookie + CSRF 双提交，用于准备截图数据。 */
    private class AdminApi(private val baseUrl: String) {
        private val json = Json { ignoreUnknownKeys = true }
        private var session = ""
        private var csrf = ""

        fun login(username: String, password: String) {
            val conn = open("POST", "/api/v1/auth/login")
            conn.doOutput = true
            conn.setRequestProperty("Content-Type", "application/json")
            conn.outputStream.use { it.write("""{"username":"$username","password":"$password"}""".toByteArray()) }
            val status = conn.responseCode
            val text = (if (status in 200..299) conn.inputStream else conn.errorStream)
                ?.bufferedReader()?.use { it.readText() }.orEmpty()
            check(status in 200..299) { "准备数据登录失败：$status $text" }
            session = captureSession(conn)
            check(session.isNotEmpty()) { "未取到会话 Cookie" }
            csrf = json.parseToJsonElement(text).jsonObject["csrfToken"]!!.jsonPrimitive.content
        }

        fun get(path: String): JsonObject = call("GET", path, null).jsonObject

        fun post(path: String, body: String): JsonObject = call("POST", path, body).jsonObject

        fun delete(path: String, body: String) {
            val conn = open("DELETE", path)
            conn.setRequestProperty("Cookie", session)
            conn.setRequestProperty("X-CSRF-Token", csrf)
            conn.doOutput = true
            conn.setRequestProperty("Content-Type", "application/json")
            conn.outputStream.use { it.write(body.toByteArray()) }
            val status = conn.responseCode
            val text = (if (status in 200..299) conn.inputStream else conn.errorStream)
                ?.bufferedReader()?.use { it.readText() }.orEmpty()
            check(status in 200..299) { "DELETE $path -> $status $text" }
        }

        fun getArray(path: String): JsonArray = call("GET", path, null).jsonArray

        private fun call(method: String, path: String, body: String?): kotlinx.serialization.json.JsonElement {
            val conn = open(method, path)
            if (session.isNotEmpty()) conn.setRequestProperty("Cookie", session)
            if (method != "GET") conn.setRequestProperty("X-CSRF-Token", csrf)
            if (body != null) {
                conn.doOutput = true
                conn.setRequestProperty("Content-Type", "application/json")
                conn.outputStream.use { it.write(body.toByteArray()) }
            }
            val status = conn.responseCode
            val text = (if (status in 200..299) conn.inputStream else conn.errorStream)
                ?.bufferedReader()?.use { it.readText() }.orEmpty()
            check(status in 200..299) { "$method $path -> $status $text" }
            return json.parseToJsonElement(text)
        }

        private fun open(method: String, path: String): HttpURLConnection =
            (URL(baseUrl + path).openConnection() as HttpURLConnection).apply {
                requestMethod = method
                connectTimeout = 8000
                readTimeout = 15000
                setRequestProperty("Accept", "application/json")
            }

        private fun captureSession(conn: HttpURLConnection): String {
            val raw = conn.headerFields.entries
                .filter { it.key?.lowercase() == "set-cookie" }
                .flatMap { it.value.orEmpty() }
                .ifEmpty { listOfNotNull(conn.getHeaderField("set-cookie")) }
            return raw.firstOrNull { it.substringBefore(';').startsWith("huarong_session=") }
                ?.substringBefore(';')
                .orEmpty()
        }
    }
}

/** 点选第一个唛头档案，让截图里出现「已选」态。 */
private fun WmsViewModel.frontMarkPick() {
    ui.marks.firstOrNull()?.let { pickMark(it) }
}

private fun JsonArray.first(): JsonObject = this[0].jsonObject
