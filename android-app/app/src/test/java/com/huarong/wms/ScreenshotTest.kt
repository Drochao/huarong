package com.huarong.wms

import android.app.Application
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.core.app.ApplicationProvider
import com.huarong.wms.ui.WmsApp
import kotlinx.coroutines.runBlocking
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.io.FileOutputStream

/**
 * 真实 Compose 渲染截图（Robolectric native graphics）。
 * 登录与列表数据来自 HUARONG_API_BASE 指向的后台（默认本地临时库），
 * 不使用任何本地假数据。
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
    fun offline_landscape() = renderOffline("offline-landscape-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun offline_portrait() = renderOffline("offline-portrait-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun inbound_landscape() = renderInbound("inbound-landscape-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun inbound_portrait() = renderInbound("inbound-portrait-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun outbound_landscape() = renderOutbound("outbound-landscape-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun outbound_portrait() = renderOutbound("outbound-portrait-483x1024.png")

    @Test
    @Config(qualifiers = "w1024dp-h483dp-land-mdpi")
    fun stock_landscape() = renderStock("stock-landscape-1024x483.png")

    @Test
    @Config(qualifiers = "w483dp-h1024dp-port-mdpi")
    fun stock_portrait() = renderStock("stock-portrait-483x1024.png")

    /* ---------- 场景 ---------- */

    private fun renderLogin(name: String) {
        val vm = newViewModel()
        vm.update {
            it.copy(
                page = Page.LOGIN,
                username = username,
                password = "",
                loginError = ""
            )
        }
        show(vm)
        capture(name)
    }

    private fun renderInbound(name: String) {
        val vm = loggedIn()
        vm.startInbound()
        val customer = vm.ui.customers.first { it.status == "active" }
        vm.pickInCustomer(customer.id)
        val product = vm.ui.products.first { it.status == "active" }
        vm.pickInProduct(product.id)
        vm.setInputField("ctns")
        "36".forEach { vm.keyDigit(it.toString()) }
        vm.setInputField("cbm")
        "8.4".forEach { vm.keyDigit(it.toString()) }
        vm.onContainerChange("CONT-A102")
        vm.onMarkNoChange("MK-1")
        vm.setSlotPending(true)
        show(vm)
        capture(name)
    }

    private fun renderOutbound(name: String) {
        val vm = loggedIn()
        vm.startOutbound()
        val candidate = vm.ui.customers.firstOrNull { customer ->
            vm.ui.stock?.items?.any { it.customerId == customer.id } == true
        } ?: vm.ui.customers.first()
        vm.update { it.copy(outCustId = candidate.id, page = Page.OUT_LIST) }
        runBlocking { vm.loadOutboundFor(candidate.id) }
        val row = vm.ui.outRows.first()
        vm.pickOutBatch(row)
        vm.setOutCtns((row.remainingBoxes / 2).coerceAtLeast(1).toString())
        vm.setOutCbm(String.format("%.2f", row.remainingCbm / 2))
        show(vm)
        capture(name)
    }

    private fun renderStock(name: String) {
        val vm = loggedIn()
        vm.update { it.copy(page = Page.STOCK) }
        runBlocking { vm.loadStockFor("") }
        show(vm)
        capture(name)
    }

    private fun renderHome(name: String) {
        val vm = loggedIn()
        vm.goHome()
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
        check(vm.ui.warehouseId != null) { "登录后未取到仓库" }
        return vm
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
}
