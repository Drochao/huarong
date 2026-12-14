package com.huarong.wms

import androidx.lifecycle.viewModelScope
import com.huarong.wms.data.DraftFee
import com.huarong.wms.data.OutRecord
import com.huarong.wms.data.Warehouse
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/* ---------- 出库：客户 → 在库单 → 数量/计费/杂费 → 成功 ---------- */

fun WmsViewModel.startOutbound() {
    if (ui.stTask != null) {
        toast("盘点进行中，本仓暂不能出库")
        return
    }
    ui = ui.copy(feesOut = emptyList(), custId = null, focusInvId = null, page = Page.OUT_CUST)
}

fun WmsViewModel.pickOutCustomer(id: Int) {
    ui = ui.copy(custId = id, feesOut = emptyList(), page = Page.OUT_LIST)
}

fun WmsViewModel.pickOutItem(invId: String) {
    val item = data.inventory.firstOrNull { it.id == invId } ?: return
    val cust = Warehouse.customer(item.custId) ?: return
    ui = ui.copy(
        focusInvId = invId,
        outCtns = item.ctns,
        outCbm = item.cbm,
        outRateId = Warehouse.defRate(cust).id,
        feesOut = emptyList(),
        page = Page.OUT_CONFIRM
    )
}

fun WmsViewModel.setOutCtns(v: Int?) {
    val item = inventoryOf(ui.focusInvId) ?: return
    var n = v ?: item.ctns
    if (n < 1) n = 1
    if (n > item.ctns) n = item.ctns
    ui = ui.copy(outCtns = n)
}

fun WmsViewModel.setOutCbm(v: Double?) {
    val item = inventoryOf(ui.focusInvId) ?: return
    var c = v ?: item.cbm
    if (c < 0) c = 0.0
    if (c > item.cbm) c = item.cbm
    ui = ui.copy(outCbm = Warehouse.round2(c))
}

fun WmsViewModel.allOut() {
    val item = inventoryOf(ui.focusInvId) ?: return
    ui = ui.copy(outCtns = item.ctns, outCbm = item.cbm)
}

fun WmsViewModel.setOutRate(id: String) {
    ui = ui.copy(outRateId = id)
}

fun WmsViewModel.submitOutbound() {
    val item = inventoryOf(ui.focusInvId) ?: run {
        toast("请重新选择批次")
        go(Page.OUT_LIST)
        return
    }
    val total = item.ctns
    var n = ui.outCtns ?: total
    if (n < 1) n = 1
    if (n > total) n = total
    var outCbm = ui.outCbm ?: item.cbm
    if (outCbm < 0) outCbm = 0.0
    if (outCbm > item.cbm) outCbm = item.cbm
    outCbm = Warehouse.round2(outCbm)
    if (outCbm <= 0) {
        toast("请填写出库体积，0 方不能出库")
        return
    }
    // 箱数与方数必须同进同退：要么整单出完，要么都还有剩余，否则会留下 0 箱在库或 0 方在库的异常批次
    val fullCtns = n >= total
    val fullCbm = outCbm >= item.cbm - 0.0001
    if (fullCtns != fullCbm) {
        toast("箱数与方数需同时出完，请核对后重填")
        return
    }

    val outWt = Warehouse.wtOf(item.product, outCbm)
    val cust = Warehouse.customer(item.custId) ?: return
    val rate = Warehouse.rateOf(cust, ui.outRateId)
    val calc = Warehouse.calc(item, rate, ui.today)
    val rent = Warehouse.round2(calc.billDays * outCbm * rate.price)
    val part = !fullCtns
    val restCtns = if (part) total - n else 0
    val restCbm = if (part) Warehouse.round2(item.cbm - outCbm) else 0.0

    if (part) {
        item.ctns = restCtns
        item.cbm = restCbm
        item.wt = Math.max(0, item.wt - outWt)
    } else {
        // 整单出库：数量清零并关闭批次，出库量以出库单为准，作废时按出库单恢复，避免重复累加
        item.ctns = 0
        item.cbm = 0.0
        item.wt = 0
        item.status = "out"
    }
    val slotCodes = item.slot.split(",").filter { it.isNotBlank() }
    if (slotCodes.isNotEmpty()) {
        val eachCbm = outCbm / slotCodes.size
        val eachWt = outWt.toDouble() / slotCodes.size
        slotCodes.forEach { code ->
            val s = data.slots.firstOrNull { it.wh == item.wh && it.code == code } ?: return@forEach
            s.used = Math.max(0.0, Warehouse.round2(s.used - eachCbm))
            s.wused = Math.max(0, Math.round(s.wused - eachWt).toInt())
        }
    }

    val outId = "OUT-" + (1110 + data.seq++)
    data.outs.add(
        OutRecord(
            id = outId, invId = item.id, wh = item.wh, date = ui.today,
            time = com.huarong.wms.data.DateUtil.nowTime(), voided = false,
            rent = rent, cbm = outCbm, wt = outWt, ctns = n, part = part,
            by = data.device.no, rateId = rate.id, rateName = rate.name,
            ratePrice = rate.price, rateFree = rate.free
        )
    )
    pushFees("out", item.custId, outId, "出库")

    // 出库即结算点：该客户名下未付杂费全部结清
    val settled = data.fees.filter { it.custId == item.custId && !it.paid }
    settled.forEach {
        it.paid = true
        it.settleRef = outId
        it.settleDate = ui.today
    }
    val settledAmt = Warehouse.round2(settled.sumOf { it.amt })

    ui = ui.copy(
        lastOut = LastOut(
            wh = item.wh, custId = item.custId, product = item.product,
            ctns = n, cbm = outCbm, rent = rent, part = part,
            restCtns = restCtns, restCbm = restCbm,
            settledN = settled.size, settledAmt = settledAmt,
            total = Warehouse.round2(rent + settledAmt)
        ),
        page = Page.OUT_OK
    )
    markPending()
    save()
    viewModelScope.launch {
        delay(2400)
        if (ui.page == Page.OUT_OK) goHome()
    }
}
