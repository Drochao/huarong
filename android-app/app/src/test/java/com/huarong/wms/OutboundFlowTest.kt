package com.huarong.wms

import com.huarong.wms.data.Warehouse
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * 主流程回归：客户 → 在库单 → 数量/计费 → 出库成功，覆盖整单与部分出库。
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class OutboundFlowTest {

    @get:org.junit.Rule
    val mainDispatcherRule = MainDispatcherRule()

    @Test
    fun twoStepOutbound_partialDeductsBoxesVolumeWeightAndSlot() {
        val vm = newVm()
        val before = vm.data.inventory.first { it.id == "IN-1002" }.copy()
        val rate = Warehouse.defRate(Warehouse.customer(before.custId))

        vm.pickOutCustomer(1)
        assertEquals(Page.OUT_LIST, vm.ui.page)
        vm.pickOutItem("IN-1002")
        assertEquals(Page.OUT_CONFIRM, vm.ui.page)
        assertEquals(200, vm.ui.outCtns)
        assertEquals(41.2, vm.ui.outCbm!!, 0.0001)

        vm.setOutCtns(50)
        vm.setOutCbm(10.3)
        vm.submitOutbound()

        assertEquals(Page.OUT_OK, vm.ui.page)
        val item = vm.data.inventory.first { it.id == "IN-1002" }
        assertEquals("in", item.status)
        assertEquals(150, item.ctns)
        assertEquals(30.9, item.cbm, 0.0001)
        assertEquals(2781, item.wt)

        val slot = vm.data.slots.first { it.code == "B-05" }
        assertEquals(30.9, slot.used, 0.0001)
        assertEquals(2781, slot.wused)

        val out = vm.data.outs.single { it.invId == "IN-1002" }
        assertTrue(out.part)
        assertEquals(50, out.ctns)
        assertEquals(10.3, out.cbm, 0.0001)
        assertEquals(927, out.wt)
        val expectedRent = Warehouse.round2(
            Warehouse.calc(before, rate, vm.today).billDays * 10.3 * rate.price
        )
        assertEquals(expectedRent, out.rent, 0.0001)

        val ok = vm.ui.lastOut!!
        assertEquals("已部分出库", "已部分出库")
        assertEquals(150, ok.restCtns)
        assertEquals(30.9, ok.restCbm, 0.0001)
    }

    @Test
    fun fullOutbound_closesItemAndReleasesWholeSlot() {
        val vm = newVm()
        vm.pickOutCustomer(3)
        vm.pickOutItem("IN-1021")
        vm.submitOutbound()

        assertEquals(Page.OUT_OK, vm.ui.page)
        val item = vm.data.inventory.first { it.id == "IN-1021" }
        assertEquals("out", item.status)
        val slot = vm.data.slots.first { it.code == "C-01" }
        assertEquals(0.0, slot.used, 0.0001)
        assertEquals(0, slot.wused)

        val out = vm.data.outs.single { it.invId == "IN-1021" }
        assertFalse(out.part)
        assertEquals(60, out.ctns)
        assertEquals(18.6, out.cbm, 0.0001)
        assertFalse(vm.ui.lastOut!!.part)
    }

    @Test
    fun partialOutbound_multipleSlotsDeductsEvenlyAcrossSlots() {
        val vm = newVm()
        val item = testItem(id = "IN-M1", ctns = 100, cbm = 10.0, wt = 1800, slot = "T-01,T-02")
        vm.installFixture(
            listOf(item),
            listOf(
                testSlot("T-01", cap = 50.0, used = 5.0, wcap = 5000, wused = 900),
                testSlot("T-02", cap = 50.0, used = 5.0, wcap = 5000, wused = 900)
            )
        )

        vm.pickOutItem("IN-M1")
        vm.setOutCtns(40)
        vm.setOutCbm(4.0)
        vm.submitOutbound()

        val after = vm.data.inventory.first { it.id == "IN-M1" }
        assertEquals(60, after.ctns)
        assertEquals(6.0, after.cbm, 0.0001)
        assertEquals(1080, after.wt)
        vm.data.slots.forEach { s ->
            assertEquals(3.0, s.used, 0.0001)
            assertEquals(540, s.wused)
        }
        assertTrue(vm.data.outs.single().part)
    }

    @Test
    fun outboundInputIsClampedToInventoryBounds() {
        val vm = newVm()
        vm.pickOutItem("IN-1002")

        vm.setOutCtns(999)
        assertEquals(200, vm.ui.outCtns)
        vm.setOutCtns(0)
        assertEquals(1, vm.ui.outCtns)

        vm.setOutCbm(999.0)
        assertEquals(41.2, vm.ui.outCbm!!, 0.0001)
        vm.setOutCbm(-3.0)
        assertEquals(0.0, vm.ui.outCbm!!, 0.0001)
    }

    @Test
    fun outbound_settlesUnpaidFeesOfCustomer() {
        val vm = newVm()
        vm.pickOutItem("IN-1002")
        vm.setOutCtns(50)
        vm.setOutCbm(10.3)
        vm.submitOutbound()

        val out = vm.data.outs.single { it.invId == "IN-1002" }
        val fee = vm.data.fees.first { it.id == "FEE-0003" }
        assertTrue(fee.paid)
        assertEquals(out.id, fee.settleRef)
        assertEquals(vm.today, fee.settleDate)
        assertEquals(180.0, vm.ui.lastOut!!.settledAmt, 0.0001)
    }

    @Test
    fun allOutButtonResetsSelectionToFullInventory() {
        val vm = newVm()
        vm.pickOutItem("IN-1002")
        vm.setOutCtns(20)
        vm.setOutCbm(3.0)

        vm.allOut()

        assertEquals(200, vm.ui.outCtns)
        assertEquals(41.2, vm.ui.outCbm!!, 0.0001)
    }
}
