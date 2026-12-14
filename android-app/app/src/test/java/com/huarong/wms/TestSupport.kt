package com.huarong.wms

import android.app.Application
import androidx.test.core.app.ApplicationProvider
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.InventoryItem
import com.huarong.wms.data.SeedData
import com.huarong.wms.data.Slot
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestDispatcher
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.rules.TestWatcher
import org.junit.runner.Description

@OptIn(ExperimentalCoroutinesApi::class)
class MainDispatcherRule(
    private val dispatcher: TestDispatcher = UnconfinedTestDispatcher()
) : TestWatcher() {
    override fun starting(description: Description) {
        Dispatchers.setMain(dispatcher)
    }

    override fun finished(description: Description) {
        Dispatchers.resetMain()
    }
}

fun newVm(today: String = DateUtil.today()): WmsViewModel {
    val app = ApplicationProvider.getApplicationContext<Application>()
    val vm = WmsViewModel(app)
    vm.data = SeedData.newAppData(today)
    vm.ui = UiState(today = today)
    return vm
}

fun testItem(
    id: String = "IN-T1",
    custId: Int = 1,
    product: String = "家具",
    inDate: String = DateUtil.today(),
    ctns: Int = 100,
    cbm: Double = 10.0,
    wt: Int = 1800,
    wh: String = "D2",
    status: String = "in",
    mark: String = "AG-01",
    slot: String = "T-01"
): InventoryItem = InventoryItem(
    id = id, custId = custId, product = product, inDate = inDate,
    ctns = ctns, cbm = cbm, wt = wt, wh = wh, status = status, mark = mark, slot = slot
)

fun testSlot(
    code: String = "T-01",
    wh: String = "D2",
    cap: Double = 100.0,
    used: Double = 0.0,
    wcap: Int = 100_000,
    wused: Int = 0,
    rack: String = "T",
    level: Int = 1,
    cust: Int? = null,
    mark: String? = null
): Slot = Slot(
    code = code, wh = wh, cap = cap, used = used, wcap = wcap, wused = wused,
    rack = rack, level = level, cust = cust, mark = mark
)

/** 用固定库存/库位替换种子数据，避免种子数据自身不一致干扰用例。 */
fun WmsViewModel.installFixture(items: List<InventoryItem>, slots: List<Slot>) {
    data.inventory.clear()
    data.inventory.addAll(items)
    data.slots.clear()
    data.slots.addAll(slots)
    data.outs.clear()
    data.fees.clear()
    data.seq = 1
    data.feeSeq = 1
    data.stSeq = 0
    ui = UiState(today = ui.today)
}

fun WmsViewModel.typeCtns(value: String) {
    ui = ui.copy(field = "ctns", ctns = "")
    value.forEach { keyDigit(it.toString()) }
}

fun WmsViewModel.typeCbm(value: String) {
    ui = ui.copy(field = "cbm", cbm = "")
    value.forEach { keyDigit(it.toString()) }
}
