package com.huarong.wms.data

import com.huarong.wms.testSlot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * 纯 JVM 规则测试：不依赖 Android/模拟器，覆盖仓租、重量换算、批次拆分与库位推荐。
 */
class WarehouseRulesTest {

    private val rateA = Rate("R101", "计费方案A", 3.5, 7, def = true)

    private fun item(
        id: String = "IN-R1",
        inDate: String = "2026-11-07",
        ctns: Int = 10,
        cbm: Double = 10.0,
        wt: Int = 1800,
        slot: String = "A-01",
        custId: Int = 1
    ) = InventoryItem(
        id = id, custId = custId, product = "家具", inDate = inDate,
        ctns = ctns, cbm = cbm, wt = wt, wh = "D2", mark = "AG-01", slot = slot
    )

    @Test
    fun rent_lastFreeDayHasZeroBillableDays() {
        val r = Warehouse.calc(item(inDate = "2026-11-07"), rateA, "2026-11-14")
        assertEquals(7, r.days)
        assertEquals(0, r.billDays)
        assertEquals(0.0, r.rent, 0.0001)
    }

    @Test
    fun rent_firstDayAfterFreePeriodBillsOneDay() {
        val r = Warehouse.calc(item(inDate = "2026-11-07"), rateA, "2026-11-15")
        assertEquals(8, r.days)
        assertEquals(1, r.billDays)
        assertEquals(35.0, r.rent, 0.0001)
    }

    @Test
    fun rent_neverNegativeForFutureInboundDate() {
        val r = Warehouse.calc(item(inDate = "2026-11-20"), rateA, "2026-11-14")
        assertEquals(0, r.days)
        assertEquals(0, r.billDays)
        assertEquals(0.0, r.rent, 0.0001)
    }

    @Test
    fun rent_roundsToTwoDecimals() {
        val r = Warehouse.calc(
            item(inDate = "2026-11-10", cbm = 1.23),
            Rate("R", "测试", 3.33, 0),
            "2026-11-13"
        )
        assertEquals(3, r.billDays)
        assertEquals(12.29, r.rent, 0.0001)
    }

    @Test
    fun weight_usesProductDensityInKilograms() {
        assertEquals(6930, Warehouse.wtOf("家具", 38.5))
        assertEquals(2400, Warehouse.wtOf("未知品名", 8.0))
    }

    @Test
    fun cells_splitBoxesAndVolumeEvenlyWithRemainderOnLastSlot() {
        val cells = Warehouse.cellsOf(item(ctns = 120, cbm = 38.5, slot = "A-03,A-05"))
        assertEquals(2, cells.size)
        assertEquals(60, cells[0].ctns)
        assertEquals(60, cells[1].ctns)
        assertEquals(19.25, cells[0].cbm, 0.0001)
        assertEquals(19.25, cells[1].cbm, 0.0001)
        assertEquals(38.5, cells.sumOf { it.cbm }, 0.0001)
    }

    @Test
    fun cells_threeSlotsKeepTotalsExact() {
        val cells = Warehouse.cellsOf(item(ctns = 10, cbm = 10.0, slot = "S1,S2,S3"))
        assertEquals(3, cells.size)
        assertEquals(10, cells.sumOf { it.ctns })
        assertEquals(10.0, cells.sumOf { it.cbm }, 0.0001)
        assertEquals(4, cells.last().ctns)
        assertEquals(3.34, cells.last().cbm, 0.0001)
    }

    @Test
    fun cells_withoutSlotFallsBackToPendingLocation() {
        val cells = Warehouse.cellsOf(item(slot = ""))
        assertEquals(1, cells.size)
        assertEquals("待落位", cells[0].code)
    }

    @Test
    fun suggestSlot_prefersEmptySlotAndSkipsFullOne() {
        val slots = listOf(
            testSlot("FULL", cap = 10.0, used = 10.0, wcap = 1000, wused = 1000),
            testSlot("EMPTY", cap = 10.0, used = 0.0, wcap = 1000, wused = 0)
        )
        val s = Warehouse.suggestSlot(slots, "D2", cbm = 5.0, wt = 500, mark = "AG-01")
        assertEquals("EMPTY", s.first?.code)
        assertFalse(s.sameMark)
        assertEquals(listOf("EMPTY"), s.group.map { it.code })
    }

    @Test
    fun suggestSlot_combinesSlotsForVolumeAndWeightDoubleLimit() {
        val slots = listOf(
            testSlot("S1", cap = 10.0, used = 0.0, wcap = 300, wused = 0),
            testSlot("S2", cap = 20.0, used = 0.0, wcap = 200, wused = 0)
        )
        val s = Warehouse.suggestSlot(slots, "D2", cbm = 25.0, wt = 500, mark = "AG-01")
        assertEquals(listOf("S1", "S2"), s.group.map { it.code })
        assertTrue(s.group.sumOf { it.cap - it.used } >= 25.0)
        assertTrue(s.group.sumOf { it.wcap - it.wused } >= 500)
    }

    @Test
    fun suggestSlot_skipsSlotWhoseWeightIsExhausted() {
        val slots = listOf(
            testSlot("W-FULL", cap = 100.0, used = 0.0, wcap = 1000, wused = 1000),
            testSlot("OK", cap = 100.0, used = 0.0, wcap = 1000, wused = 0)
        )
        val s = Warehouse.suggestSlot(slots, "D2", cbm = 5.0, wt = 500, mark = "AG-01")
        assertEquals(listOf("OK"), s.group.map { it.code })
    }

    @Test
    fun suggestSlot_returnsEmptyWhenNoRemainingCapacity() {
        val slots = listOf(
            testSlot("F1", cap = 10.0, used = 10.0, wcap = 1000, wused = 1000),
            testSlot("F2", cap = 10.0, used = 10.0, wcap = 1000, wused = 1000)
        )
        val s = Warehouse.suggestSlot(slots, "D2", cbm = 1.0, wt = 1, mark = "")
        assertNull(s.first)
        assertTrue(s.group.isEmpty())
    }
}
