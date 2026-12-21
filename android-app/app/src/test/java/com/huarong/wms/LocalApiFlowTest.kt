package com.huarong.wms

import android.app.Application
import androidx.test.core.app.ApplicationProvider
import com.huarong.wms.data.ApiClient
import com.huarong.wms.data.InboundRequest
import com.huarong.wms.data.OutboundRequest
import com.huarong.wms.data.SessionStore
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.UUID

/**
 * 本地临时库上的写路径契约测试：入库 → 出库。
 * 仅在 HUARONG_API_BASE 指向本机时执行，避免误写生产库。
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = Application::class)
class LocalApiFlowTest {

    @Test
    fun inboundThenOutboundOnLocalTempDatabase() = runBlocking {
        val base = System.getenv("HUARONG_API_BASE") ?: ""
        assumeTrue("仅在本地地址上执行写测试：$base", base.contains("127.0.0.1") || base.contains("localhost"))
        val password = System.getenv("HUARONG_API_PASS").orEmpty()
        assumeTrue("需要 HUARONG_API_PASS", password.isNotEmpty())
        val app = ApplicationProvider.getApplicationContext<Application>()
        val store = SessionStore(app)
        val api = ApiClient(store, base)
        api.login(System.getenv("HUARONG_API_USER") ?: "clerk", password)

        val customer = api.customers().first { it.status == "active" }
        val product = api.products().first { it.status == "active" }
        val warehouse = api.warehouses().first { it.status == "active" }
        val slot = api.slots(warehouse.id).first { it.status == "active" && it.freeCbm >= 0.5 }
        val tenant = "TEST-" + UUID.randomUUID().toString().take(8)

        val batch = api.createInbound(
            InboundRequest(
                customerId = customer.id,
                productId = product.id,
                warehouseId = warehouse.id,
                slotId = slot.id,
                containerNo = tenant,
                boxes = 2,
                volumeCbm = 0.5,
                clientRequestId = UUID.randomUUID().toString()
            )
        )
        assertTrue("入库单号应以 IN- 开头", batch.batchNo.startsWith("IN-"))
        assertEquals(2L, batch.boxes)

        val outbound = api.createOutbound(
            OutboundRequest(
                batchId = batch.id,
                boxes = 1,
                volumeCbm = 0.25,
                clientRequestId = UUID.randomUUID().toString()
            )
        )
        assertTrue("出库单号应以 OUT- 开头", outbound.outNo.startsWith("OUT-"))
        assertTrue("仓租不应为负", outbound.rent >= 0.0)

        val stock = api.stock(warehouse.id, customerId = customer.id, keyword = tenant)
        assertTrue("出库后该批次仍应有 1 箱在库", stock.items.any { it.batchNo == batch.batchNo && it.remainingBoxes == 1L })
    }
}
