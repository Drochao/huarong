package com.huarong.wms

import com.huarong.wms.data.DateUtil
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * 状态机回归：盘点锁定、盘点提交、作废密码、作废后的库存/库位恢复。
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class StocktakeAndVoidTest {

    @get:org.junit.Rule
    val mainDispatcherRule = MainDispatcherRule()

    @Test
    fun stocktake_blocksOutboundStart() {
        val vm = newVm()
        vm.beginStocktake()
        assertNotNull(vm.ui.stTask)

        vm.startOutbound()

        assertEquals(Page.STOCKTAKE, vm.ui.page)
        assertTrue(vm.ui.toast!!.contains("盘点进行中"))
    }

    @Test
    fun stocktake_requiresEveryCellBeforeSubmit() {
        val vm = newVm()
        vm.beginStocktake()

        vm.submitStocktake()

        assertEquals(Page.STOCKTAKE, vm.ui.page)
        assertNotNull(vm.ui.stTask)
        assertTrue(vm.ui.toast!!.startsWith("还有"))
    }

    @Test
    fun stocktake_markAllOkThenSubmitUnlocksWarehouse() {
        val vm = newVm()
        vm.beginStocktake()
        val expectedCells = vm.stocktakeCells().size
        assertTrue(expectedCells > 0)

        vm.markAllOk()
        vm.submitStocktake()

        assertEquals(Page.ST_OK, vm.ui.page)
        assertNull(vm.ui.stTask)
        assertEquals(expectedCells, vm.ui.lastSt!!.n)
        assertEquals(0, vm.ui.lastSt!!.bad)
    }

    @Test
    fun stocktake_differenceCannotSubmitWithoutActualQuantity() {
        val vm = newVm()
        vm.beginStocktake()
        val key = vm.stocktakeCells().first().key
        vm.openStBad(key)
        vm.setStBadType(key, "qty")
        vm.markAllOk()
        vm.go(Page.STOCKTAKE)

        vm.submitStocktake()

        assertEquals(Page.STOCKTAKE, vm.ui.page)
        assertTrue(vm.ui.toast!!.contains("未填实盘数"))
    }

    @Test
    fun voidIn_releasesSlotAndMarksDocumentVoid() {
        val vm = newVm()
        vm.installFixture(
            listOf(testItem(id = "IN-V1", ctns = 100, cbm = 10.0, wt = 1800, slot = "T-01")),
            listOf(testSlot("T-01", cap = 100.0, used = 10.0, wcap = 10_000, wused = 1800))
        )

        val msg = vm.voidIn("IN-V1")

        assertTrue(msg.contains("已作废"))
        assertEquals("void", vm.data.inventory.single().status)
        assertEquals(0.0, vm.data.slots.single().used, 0.0001)
        assertEquals(0, vm.data.slots.single().wused)
    }

    @Test
    fun voidIn_secondCallIsRejected() {
        val vm = newVm()
        vm.installFixture(
            listOf(testItem(id = "IN-V2", slot = "T-01")),
            listOf(testSlot("T-01", cap = 100.0, used = 10.0, wcap = 100_000, wused = 1800))
        )
        vm.voidIn("IN-V2")

        val second = vm.voidIn("IN-V2")

        assertEquals("单据已作废", second)
    }

    @Test
    fun voidOut_partialRestoresInventorySlotAndWeight() {
        val vm = newVm()
        vm.installFixture(
            listOf(testItem(id = "IN-V3", ctns = 100, cbm = 10.0, wt = 1800, slot = "T-01")),
            listOf(testSlot("T-01", cap = 100.0, used = 10.0, wcap = 100_000, wused = 1800))
        )
        vm.pickOutItem("IN-V3")
        vm.setOutCtns(40)
        vm.setOutCbm(4.0)
        vm.submitOutbound()
        val outId = vm.data.outs.single().id

        vm.voidOut(outId)

        val item = vm.data.inventory.single()
        assertEquals("in", item.status)
        assertEquals(100, item.ctns)
        assertEquals(10.0, item.cbm, 0.0001)
        assertEquals(1800, item.wt)
        assertEquals(10.0, vm.data.slots.single().used, 0.0001)
        assertEquals(1800, vm.data.slots.single().wused)
        assertTrue(vm.data.outs.single().voided)
    }

    @Test
    fun voidOut_secondCallDoesNotRestoreTwice() {
        val vm = newVm()
        vm.installFixture(
            listOf(testItem(id = "IN-V4", ctns = 100, cbm = 10.0, wt = 1800, slot = "T-01")),
            listOf(testSlot("T-01", cap = 100.0, used = 10.0, wcap = 100_000, wused = 1800))
        )
        vm.pickOutItem("IN-V4")
        vm.setOutCtns(40)
        vm.setOutCbm(4.0)
        vm.submitOutbound()
        val outId = vm.data.outs.single().id
        vm.voidOut(outId)

        val second = vm.voidOut(outId)

        assertEquals("单据已作废", second)
        assertEquals(100, vm.data.inventory.single().ctns)
        assertEquals(10.0, vm.data.slots.single().used, 0.0001)
    }

    @Test
    fun adminPassword_wrongThenCorrectControlsVoid() {
        val vm = newVm()
        vm.installFixture(
            listOf(testItem(id = "IN-V5", slot = "T-01")),
            listOf(testSlot("T-01", cap = 100.0, used = 10.0, wcap = 100_000, wused = 1800))
        )
        vm.openDeleteIn("IN-V5")
        assertEquals(Page.VOID_PWD, vm.ui.page)

        "9999".forEach { vm.pwdKey(it.toString()) }
        assertTrue(vm.ui.pwdError)
        assertEquals("in", vm.data.inventory.single().status)

        "1234".forEach { vm.pwdKey(it.toString()) }
        assertEquals(Page.VOID_OK, vm.ui.page)
        assertEquals("void", vm.data.inventory.single().status)
    }

    @Test
    fun adminPassword_opensVoidListWithoutPendingDocument() {
        val vm = newVm()
        vm.openVoidFlow()
        "1234".forEach { vm.pwdKey(it.toString()) }

        assertEquals(Page.VOID_LIST, vm.ui.page)
        assertFalse(vm.ui.pwdError)
    }

    @Test
    fun editIn_recalculatesBoxesVolumeWeightAndSlotOccupancy() {
        val vm = newVm()
        vm.installFixture(
            listOf(testItem(id = "IN-E1", ctns = 100, cbm = 10.0, wt = 1800, slot = "T-01")),
            listOf(testSlot("T-01", cap = 100.0, used = 10.0, wcap = 100_000, wused = 1800))
        )
        vm.openEditIn("IN-E1")
        vm.ui = vm.ui.copy(ctns = "60", cbm = "6.0")

        vm.saveEditIn()

        val item = vm.data.inventory.single()
        assertEquals(60, item.ctns)
        assertEquals(6.0, item.cbm, 0.0001)
        assertEquals(1080, item.wt)
        assertEquals(6.0, vm.data.slots.single().used, 0.0001)
        assertEquals(1080, vm.data.slots.single().wused)
        assertFalse(item.slotOver)
        assertEquals(Page.RECENT, vm.ui.page)
    }

    @Test
    fun editIn_rejectsDocumentFromPreviousDay() {
        val vm = newVm()
        vm.installFixture(
            listOf(
                testItem(
                    id = "IN-E2", inDate = DateUtil.addDays(DateUtil.today(), -1),
                    slot = "T-01"
                )
            ),
            listOf(testSlot("T-01", cap = 100.0, used = 10.0, wcap = 100_000, wused = 1800))
        )

        vm.openEditIn("IN-E2")

        assertEquals(Page.HOME, vm.ui.page)
        assertEquals("该单已不可修改", vm.ui.toast)
    }

    @Test
    fun resetDemo_restoresSeedDataAndHomeState() {
        val vm = newVm()
        vm.data.inventory.clear()
        vm.ui = vm.ui.copy(page = Page.RECENT, offline = true, pending = 3)

        vm.resetDemo()

        assertEquals(9, vm.data.inventory.size)
        assertEquals(Page.HOME, vm.ui.page)
        assertFalse(vm.ui.offline)
        assertEquals(0, vm.ui.pending)
        assertEquals("演示数据已重置", vm.ui.toast)
    }
}
