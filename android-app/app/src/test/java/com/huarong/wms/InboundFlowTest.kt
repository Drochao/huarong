package com.huarong.wms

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
 * 主流程回归：客户 → 品名/数量 → 核对 → 库位 → 入库成功。
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class InboundFlowTest {

    @get:org.junit.Rule
    val mainDispatcherRule = MainDispatcherRule()

    @Test
    fun threeStepInbound_writesInventoryAndOccupiesSlot() {
        val vm = newVm()
        val before = vm.data.inventory.size

        vm.startInbound(false)
        assertEquals(Page.IN_CUST, vm.ui.page)
        vm.pickInCustomer(1)
        assertEquals(Page.IN_ITEM, vm.ui.page)
        vm.pickProduct("家具")
        vm.typeCtns("10")
        vm.typeCbm("3.0")
        vm.nextInStep()
        assertEquals(Page.IN_CONFIRM, vm.ui.page)

        vm.toSlotStep()
        assertTrue("应给出库位推荐", vm.ui.slots.isNotEmpty())
        assertEquals(listOf("A-03"), vm.ui.slots)
        vm.submitInbound()

        assertEquals(Page.IN_OK, vm.ui.page)
        assertEquals(before + 1, vm.data.inventory.size)
        val created = vm.data.inventory.last()
        assertEquals("IN-1111", created.id)
        assertEquals(10, created.ctns)
        assertEquals(3.0, created.cbm, 0.0001)
        assertEquals(540, created.wt)
        assertEquals("A-03", created.slot)
        assertFalse(created.slotOver)
        assertEquals("in", created.status)

        val slot = vm.data.slots.first { it.code == "A-03" }
        assertEquals(11.4, slot.used, 0.0001)
        assertEquals(2052, slot.wused)
    }

    @Test
    fun inbound_missingVolumeStaysOnInputStepWithToast() {
        val vm = newVm()
        vm.startInbound(false)
        vm.pickInCustomer(1)
        vm.pickProduct("家具")
        vm.typeCtns("10")

        vm.nextInStep()

        assertEquals(Page.IN_ITEM, vm.ui.page)
        assertEquals("请填体积", vm.ui.toast)
    }

    @Test
    fun inbound_overCapacityIsFlaggedButStillSaved() {
        val vm = newVm()
        vm.startInbound(false)
        vm.pickInCustomer(1)
        vm.pickProduct("家具")
        vm.typeCtns("10")
        vm.typeCbm("4.0")
        vm.nextInStep()
        vm.toSlotStep()

        assertEquals(listOf("A-03"), vm.ui.slots)
        vm.submitInbound()

        assertEquals(Page.IN_OK, vm.ui.page)
        val created = vm.data.inventory.last()
        assertTrue("超容应被标记", created.slotOver)
        val slot = vm.data.slots.first { it.code == "A-03" }
        assertEquals(12.4, slot.used, 0.0001)
        assertTrue("库位占用超过容量上限", slot.used > slot.cap)
    }

    @Test
    fun inbound_slotPendingStillCreatesItemWithoutOccupyingSlot() {
        val vm = newVm()
        vm.startInbound(false)
        vm.pickInCustomer(2)
        vm.pickProduct("五金")
        vm.typeCtns("5")
        vm.typeCbm("2.0")
        vm.nextInStep()
        vm.toSlotStep()
        vm.setSlotPending(true)

        vm.submitInbound()

        assertEquals(Page.IN_OK, vm.ui.page)
        val created = vm.data.inventory.last()
        assertNotNull(created)
        assertEquals("", created.slot)
        assertFalse(created.slotOver)
    }

    @Test
    fun keypad_limitsBoxesToFourDigitsAndVolumeToTwoDecimals() {
        val vm = newVm()
        vm.startInbound(false)
        vm.pickInCustomer(1)
        vm.pickProduct("家具")

        vm.ui = vm.ui.copy(field = "ctns", ctns = "")
        "12345".forEach { vm.keyDigit(it.toString()) }
        assertEquals("1234", vm.ui.ctns)

        vm.ui = vm.ui.copy(field = "cbm", cbm = "")
        "123.456".forEach { vm.keyDigit(it.toString()) }
        assertEquals("123.45", vm.ui.cbm)
    }

    @Test
    fun densityWeightMatchesSlotWeightAccounting() {
        val vm = newVm()
        vm.startInbound(false)
        vm.pickInCustomer(1)
        vm.pickProduct("家具")
        vm.typeCtns("10")
        vm.typeCbm("5.5")
        vm.nextInStep()
        vm.toSlotStep()
        vm.submitInbound()

        val created = vm.data.inventory.last()
        assertEquals(Warehouse.wtOf("家具", created.cbm), created.wt)
    }
}
