package com.huarong.wms

import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.DraftFee
import com.huarong.wms.data.FeeRecord
import com.huarong.wms.data.InventoryItem
import com.huarong.wms.data.Warehouse
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import androidx.lifecycle.viewModelScope

/* ---------- 入库：客户 → 品名 → 数量 → 核对/杂费 → 库位 → 成功 ---------- */

fun WmsViewModel.startInbound(backfill: Boolean) {
    if (ui.stTask != null) {
        toast("盘点进行中，本仓暂不能入库")
        return
    }
    ui = ui.copy(
        custId = null, product = null, ctns = "", cbm = "", field = "ctns",
        mark = "", slots = emptyList(), slotPending = false, slotStep = "check",
        recommendationReady = false, feesIn = emptyList(),
        backfill = backfill, inDate = if (backfill) ui.today else null,
        page = Page.IN_CUST
    )
}

fun WmsViewModel.pickInCustomer(id: Int) {
    ui = ui.copy(
        custId = id, product = null, ctns = "", cbm = "", field = "ctns",
        feesIn = emptyList(), slots = emptyList(), slotPending = false,
        mark = "", recommendationReady = false, page = Page.IN_ITEM
    )
}

fun WmsViewModel.pickProduct(p: String?) {
    ui = if (p == null) {
        ui.copy(product = null, ctns = "", cbm = "", field = "ctns")
    } else {
        ui.copy(product = p)
    }
}

fun WmsViewModel.setInputField(f: String) {
    ui = ui.copy(field = f)
}

fun WmsViewModel.setInDate(date: String) {
    if (date <= ui.today && date >= DateUtil.addDays(ui.today, -30)) {
        ui = ui.copy(inDate = date)
    }
}

/** 入库/改单共用的箱数、方数键盘输入 */
fun WmsViewModel.keyDigit(k: String) {
    val isCtns = ui.field == "ctns"
    val v = if (isCtns) ui.ctns else ui.cbm
    val nv = when {
        k == "⌫" -> v.dropLast(1)
        k == "." -> when {
            !isCtns && !v.contains(".") -> if (v.isEmpty()) "0." else "$v."
            else -> v
        }
        else -> {
            if (isCtns) {
                if (v.length < 4) v + k else v
            } else {
                val parts = v.split(".")
                if (parts.size == 1) {
                    if (parts[0].length < 4) if (v == "0") k else v + k else v
                } else if (parts.getOrElse(1) { "" }.length < 2) {
                    v + k
                } else v
            }
        }
    }
    ui = if (isCtns) ui.copy(ctns = nv) else ui.copy(cbm = nv)
}

fun WmsViewModel.nextInStep() {
    val c = ui.ctns.toIntOrNull() ?: 0
    val b = ui.cbm.toDoubleOrNull() ?: 0.0
    if (c < 1) {
        toast("请填箱数")
        ui = ui.copy(field = "ctns")
        return
    }
    if (b <= 0) {
        toast("请填体积")
        ui = ui.copy(field = "cbm")
        return
    }
    val marks = ui.custId?.let { Warehouse.MARKS[it] } ?: emptyList()
    ui = ui.copy(
        ctns = c.toString(), cbm = b.toString(),
        mark = ui.mark.ifBlank { marks.firstOrNull()?.no ?: "" },
        recommendationReady = false, slotStep = "check",
        slots = emptyList(), slotPending = false,
        page = Page.IN_CONFIRM
    )
}

fun WmsViewModel.setMark(no: String) {
    ui = ui.copy(mark = no, slots = emptyList(), slotPending = false, recommendationReady = false)
}

fun WmsViewModel.addFee(scope: String, idx: Int) {
    val cats = Warehouse.FEE_CATS[scope] ?: return
    val cat = cats.getOrNull(idx) ?: return
    val list = if (scope == "in") ui.feesIn else ui.feesOut
    if (list.any { it.item == cat.first }) {
        toast("已添加 " + cat.first)
        return
    }
    val newList = list + DraftFee(cat.first, cat.second)
    updateFees(scope, newList)
}

fun WmsViewModel.toggleFeePaid(scope: String, idx: Int) {
    val list = (if (scope == "in") ui.feesIn else ui.feesOut).toMutableList()
    val f = list.getOrNull(idx) ?: return
    list[idx] = f.copy(paid = !f.paid)
    updateFees(scope, list)
}

fun WmsViewModel.deleteFee(scope: String, idx: Int) {
    val list = (if (scope == "in") ui.feesIn else ui.feesOut).toMutableList()
    if (idx !in list.indices) return
    list.removeAt(idx)
    updateFees(scope, list)
}

fun WmsViewModel.setFeeAmt(scope: String, idx: Int, amt: Double) {
    val list = (if (scope == "in") ui.feesIn else ui.feesOut).toMutableList()
    val f = list.getOrNull(idx) ?: return
    list[idx] = f.copy(amt = Warehouse.round2(if (amt < 0) 0.0 else amt))
    updateFees(scope, list)
}

internal fun WmsViewModel.updateFees(scope: String, list: List<DraftFee>) {
    ui = if (scope == "in") ui.copy(feesIn = list) else ui.copy(feesOut = list)
}

internal fun WmsViewModel.pushFees(scope: String, custId: Int, ref: String, src: String): List<DraftFee> {
    val list = if (scope == "in") ui.feesIn else ui.feesOut
    list.forEach { f ->
        data.fees.add(
            FeeRecord(
                id = "FEE-" + (100 + data.feeSeq++),
                custId = custId, item = f.item, amt = Warehouse.round2(f.amt),
                paid = f.paid, date = ui.today, wh = data.device.wh ?: "",
                src = src, ref = ref, by = data.device.no
            )
        )
    }
    ui = if (scope == "in") ui.copy(feesIn = emptyList()) else ui.copy(feesOut = emptyList())
    return list
}

fun WmsViewModel.toSlotStep() {
    val cbm = ui.cbm.toDoubleOrNull() ?: 0.0
    val wt = Warehouse.wtOf(ui.product, cbm)
    val sug = Warehouse.suggestSlot(data.slots, data.device.wh ?: "", cbm, wt, ui.mark)
    ui = ui.copy(
        slotStep = "slot", recommendationReady = true,
        slots = sug.group.map { it.code },
        slotPending = sug.group.isEmpty()
    )
}

fun WmsViewModel.backToCheck() {
    ui = ui.copy(slotStep = "check")
}

fun WmsViewModel.toggleSlot(code: String) {
    val cur = ui.slots
    val next = if (cur.contains(code)) cur - code else cur + code
    ui = ui.copy(slots = next, slotPending = false)
}

fun WmsViewModel.setSlotPending(pending: Boolean) {
    ui = if (pending) {
        ui.copy(slotPending = true, slots = emptyList())
    } else {
        ui.copy(slotPending = false)
    }
}

fun WmsViewModel.submitInbound() {
    if (ui.stTask != null) {
        toast("盘点进行中，本仓暂不能入库")
        return
    }
    val custId = ui.custId ?: return
    val product = ui.product ?: return
    val wh = data.device.wh ?: return
    val cbm = ui.cbm.toDoubleOrNull() ?: 0.0
    val ctns = ui.ctns.toIntOrNull() ?: 0
    if (ui.slots.isEmpty() && !ui.slotPending) {
        toast("请选择一个或多个实际库位，或勾选稍后补录")
        return
    }
    val wt = Warehouse.wtOf(product, cbm)
    val newId = "IN-" + (1110 + data.seq++)
    val inDate = if (ui.backfill) (ui.inDate ?: ui.today) else ui.today
    val selected = ui.slots
    val perCbm = if (selected.isEmpty()) 0.0 else cbm / selected.size
    val perWt = if (selected.isEmpty()) 0.0 else wt.toDouble() / selected.size
    val over = selected.any { code ->
        val s = data.slots.firstOrNull { it.wh == wh && it.code == code }
        s != null && (s.cap - s.used < perCbm || s.wcap - s.wused < perWt)
    }
    data.inventory.add(
        InventoryItem(
            id = newId, custId = custId, product = product, inDate = inDate,
            ctns = ctns, cbm = Warehouse.round2(cbm), wt = wt, wh = wh,
            status = "in", mark = ui.mark, slot = selected.joinToString(","),
            slotOver = over, by = data.device.no, backfill = ui.backfill
        )
    )
    selected.forEach { code ->
        val s = data.slots.firstOrNull { it.wh == wh && it.code == code } ?: return@forEach
        s.used = Warehouse.round2(s.used + perCbm)
        s.wused = Math.round(s.wused + perWt).toInt()
        if (s.cust == null) {
            s.cust = custId
            s.mark = ui.mark
        }
    }
    val feeList = pushFees("in", custId, newId, "入库")
    ui = ui.copy(
        lastInFee = FeeSummary(
            total = feeList.sumOf { it.amt },
            unpaid = feeList.filter { !it.paid }.sumOf { it.amt },
            count = feeList.size
        ),
        page = Page.IN_OK
    )
    markPending()
    save()
    viewModelScope.launch {
        delay(2000)
        if (ui.page == Page.IN_OK) goHome()
    }
}
