package com.huarong.wms

import android.app.Application
import androidx.test.core.app.ApplicationProvider
import com.huarong.wms.data.SeedData
import com.huarong.wms.data.Warehouse
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * 缺陷探针：断言业务规则应当满足的预期。
 * 这些用例失败即代表当前实现存在对应规则缺陷，用于交给开发修复；修复后应转为通过。
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class DefectProbeTest {

    @get:org.junit.Rule
    val mainDispatcherRule = MainDispatcherRule()

    /** DEF-01：整单出库后作废出库单，库存数量/体积/重量被恢复两次。 */
    @Test
    fun voidFullOutbound_restoresOriginalQuantityNotDouble() {
        val vm = newVm()
        vm.installFixture(
            listOf(testItem(id = "IN-D1", ctns = 10, cbm = 5.0, wt = 900, slot = "T-01")),
            listOf(testSlot("T-01", cap = 100.0, used = 5.0, wcap = 100_000, wused = 900))
        )
        vm.pickOutItem("IN-D1")
        vm.submitOutbound()
        val outId = vm.data.outs.single().id

        vm.voidOut(outId)

        val item = vm.data.inventory.single()
        assertEquals("作废后应回到原数量", 10, item.ctns)
        assertEquals("作废后应回到原体积", 5.0, item.cbm, 0.0001)
        assertEquals("作废后应回到原重量", 900, item.wt)
        assertEquals("作废后库位占用应回到原值", 5.0, vm.data.slots.single().used, 0.0001)
    }

    /** DEF-02：已整单出库的入库单仍可被作废，并再次扣减库位占用。 */
    @Test
    fun voidInOnFullyOutboundItem_isRejectedAndDoesNotTouchSlot() {
        val vm = newVm()
        vm.installFixture(
            listOf(testItem(id = "IN-D2", ctns = 10, cbm = 5.0, wt = 900, slot = "T-01")),
            listOf(testSlot("T-01", cap = 100.0, used = 15.0, wcap = 100_000, wused = 2700))
        )
        vm.pickOutItem("IN-D2")
        vm.submitOutbound()
        val item = vm.data.inventory.single()
        assertEquals("out", item.status)
        assertEquals(10.0, vm.data.slots.single().used, 0.0001)

        vm.voidIn("IN-D2")

        assertEquals("已出库单据不应被再次作废", "out", item.status)
        assertEquals("不应再次扣减库位占用", 10.0, vm.data.slots.single().used, 0.0001)
    }

    /** DEF-03：出库方数可填 0，产生 0 方出库单且仓租为 0。 */
    @Test
    fun zeroVolumeOutbound_isRejected() {
        val vm = newVm()
        vm.installFixture(
            listOf(testItem(id = "IN-D3", ctns = 100, cbm = 10.0, wt = 1800, slot = "T-01")),
            listOf(testSlot("T-01", cap = 100.0, used = 10.0, wcap = 100_000, wused = 1800))
        )
        vm.pickOutItem("IN-D3")
        vm.setOutCtns(40)
        vm.setOutCbm(0.0)

        vm.submitOutbound()

        assertTrue("方数为 0 不应生成出库单", vm.data.outs.isEmpty())
        assertEquals(100, vm.data.inventory.single().ctns)
        assertEquals(10.0, vm.data.inventory.single().cbm, 0.0001)
    }

    /** DEF-04：箱数全部出完但方数未出完时，批次变成 0 箱仍有体积的在库单。 */
    @Test
    fun outbound_allBoxesButPartialVolume_doesNotLeaveZeroBoxLiveItem() {
        val vm = newVm()
        vm.installFixture(
            listOf(testItem(id = "IN-D4", ctns = 100, cbm = 10.0, wt = 1800, slot = "T-01")),
            listOf(testSlot("T-01", cap = 100.0, used = 10.0, wcap = 100_000, wused = 1800))
        )
        vm.pickOutItem("IN-D4")
        vm.setOutCtns(100)
        vm.setOutCbm(4.0)

        vm.submitOutbound()

        val item = vm.data.inventory.single()
        assertTrue(
            "在库单应为正箱数，或整单关闭；实际 ${item.ctns} 箱 / ${item.cbm} 方，状态 ${item.status}",
            item.ctns > 0 || item.status == "out"
        )
    }

    /** DEF-05：修改入库单恰好填满库位容量时被误标为超限。 */
    @Test
    fun editToExactSlotCapacity_isNotFlaggedOver() {
        val vm = newVm()
        vm.installFixture(
            listOf(testItem(id = "IN-D5", ctns = 10, cbm = 5.0, wt = 900, slot = "T-01")),
            listOf(testSlot("T-01", cap = 10.0, used = 5.0, wcap = 100_000, wused = 900))
        )
        vm.openEditIn("IN-D5")
        assertEquals(Page.EDIT_IN, vm.ui.page)
        vm.ui = vm.ui.copy(ctns = "10", cbm = "10.0")

        vm.saveEditIn()

        val item = vm.data.inventory.single()
        assertEquals(10.0, item.cbm, 0.0001)
        assertEquals(10.0, vm.data.slots.single().used, 0.0001)
        assertFalse("恰好填满容量不应标记超限", item.slotOver)
    }

    /** DEF-06：同唛头库位容量不足时仍被推荐，推荐结果不满足双上限。 */
    @Test
    fun suggestSlot_sameMarkSuggestionStillRespectsCapacity() {
        val slots = listOf(
            testSlot("A-01", cap = 12.0, used = 11.0, wcap = 4000, wused = 500, mark = "AG-01"),
            testSlot("B-01", cap = 12.0, used = 0.0, wcap = 4000, wused = 0, mark = "OTHER")
        )

        val s = Warehouse.suggestSlot(slots, "D2", cbm = 5.0, wt = 100, mark = "AG-01")

        val cbmCapacity = s.group.sumOf { it.cap - it.used }
        val wtCapacity = s.group.sumOf { it.wcap - it.wused }
        assertTrue(
            "推荐组应满足 5 方/100kg，实际组 ${s.group.map { it.code }} 容量 ${cbmCapacity}方/${wtCapacity}kg",
            s.group.isNotEmpty() && cbmCapacity >= 5.0 && wtCapacity >= 100
        )
    }

    /** DEF-07：种子库存与库位占用不一致，IN-0912 记录在 A-03/A-05，但占用记在 B-02。 */
    @Test
    fun seedData_inventoryAllocationsMatchSlotOccupancy() {
        val data = SeedData.newAppData("2026-11-07")
        val violations = mutableListOf<String>()
        val allocatedCbm = mutableMapOf<String, Double>()
        val allocatedWt = mutableMapOf<String, Int>()

        data.inventory.filter { it.status == "in" }.forEach { item ->
            Warehouse.cellsOf(item).forEach { cell ->
                if (cell.code == "待落位") return@forEach
                val slot = data.slots.firstOrNull { it.code == cell.code && it.wh == item.wh }
                if (slot == null) {
                    violations += "${item.id} 引用了不存在的库位 ${cell.code}"
                    return@forEach
                }
                if (cell.cbm > slot.cap + 0.0001) {
                    violations += "${item.id} 在 ${cell.code} 占 ${cell.cbm} 方，超过库位容量 ${slot.cap}"
                }
                allocatedCbm[cell.code] = (allocatedCbm[cell.code] ?: 0.0) + cell.cbm
                allocatedWt[cell.code] = (allocatedWt[cell.code] ?: 0) + Warehouse.wtOf(item.product, cell.cbm)
            }
        }
        data.slots.forEach { slot ->
            val byCbm = allocatedCbm[slot.code] ?: 0.0
            if (Math.abs(byCbm - slot.used) > 0.05) {
                violations += "${slot.code} 库位 used=${slot.used}，库存分摊合计=${Warehouse.round2(byCbm)}"
            }
            val byWt = allocatedWt[slot.code] ?: 0
            if (Math.abs(byWt - slot.wused) > 5) {
                violations += "${slot.code} 库位 wused=${slot.wused}，库存分摊合计=$byWt"
            }
        }

        assertTrue("种子数据库位账实不符：\n" + violations.joinToString("\n"), violations.isEmpty())
    }

    /** DEF-08：盘点锁只存在内存，应用重启后盘点任务丢失、仓库自动解锁。 */
    @Test
    fun stocktakeLock_survivesProcessRestart() {
        val app = ApplicationProvider.getApplicationContext<Application>()
        val vm1 = WmsViewModel(app)
        vm1.data = SeedData.newAppData(vm1.today)
        vm1.ui = UiState(today = vm1.today)
        vm1.beginStocktake()
        assertNotNull(vm1.ui.stTask)

        val restarted = WmsViewModel(app)

        assertNotNull("重启后应仍处于盘点锁定状态", restarted.ui.stTask)
    }

    /** DEF-09：盘点进行中仍可完成入库，账实核对基准被中途改变。 */
    @Test
    fun stocktake_blocksInboundAsWell() {
        val vm = newVm()
        vm.beginStocktake()
        val before = vm.data.inventory.size

        vm.startInbound(false)
        vm.pickInCustomer(1)
        vm.pickProduct("家具")
        vm.typeCtns("10")
        vm.typeCbm("5.5")
        vm.nextInStep()
        vm.toSlotStep()
        vm.submitInbound()

        assertEquals("盘点期间不应新增入库单", before, vm.data.inventory.size)
    }
}
