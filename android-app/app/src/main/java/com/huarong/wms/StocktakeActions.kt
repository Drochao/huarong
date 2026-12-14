package com.huarong.wms

import androidx.lifecycle.viewModelScope
import com.huarong.wms.data.AllocationCell
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.Warehouse
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/* ---------- 盘点：本仓在库单逐个核对，不改库存 ---------- */

fun WmsViewModel.openStocktake() {
    ui = ui.copy(page = if (ui.stTask?.no != null) Page.STOCKTAKE else Page.ST_START)
}

fun WmsViewModel.stocktakeCells(): List<AllocationCell> {
    val wh = data.device.wh ?: return emptyList()
    val cells = mutableListOf<AllocationCell>()
    data.inventory.filter { it.status == "in" && it.wh == wh }.forEach { cells.addAll(Warehouse.cellsOf(it)) }
    return cells.sortedWith(compareBy({ it.code }, { it.item.inDate }))
}

fun WmsViewModel.beginStocktake() {
    data.stSeq++
    val d = ui.today
    val no = "ST-" + d.substring(5, 7) + d.substring(8, 10) + "-" + String.format("%02d", data.stSeq)
    data.stTaskNo = no
    data.stTaskStart = d
    ui = ui.copy(
        stTask = StTask(no, d), stStatus = emptyMap(), stQty = emptyMap(),
        stCbm = emptyMap(), stSlot = emptyMap(), stQtyId = null, stBadId = null,
        page = Page.STOCKTAKE
    )
    save()
    toast("盘点开始，本仓已锁定出库")
}

fun WmsViewModel.setStOk(key: String) {
    val status = ui.stStatus.toMutableMap()
    status[key] = "ok"
    ui = ui.copy(
        stStatus = status,
        stQty = ui.stQty - key,
        stCbm = ui.stCbm - key,
        stSlot = ui.stSlot - key
    )
}

fun WmsViewModel.openStBad(key: String) {
    ui = ui.copy(stBadId = key, page = Page.ST_TYPE)
}

fun WmsViewModel.setStBadType(key: String, type: String) {
    val status = ui.stStatus.toMutableMap()
    status[key] = type
    if (type == "qty") {
        val parts = key.split("|")
        val item = data.inventory.firstOrNull { it.id == parts[0] }
        val cell = item?.let { Warehouse.cellsOf(it).firstOrNull { c -> c.code == parts.getOrElse(1) { "" } } }
        ui = ui.copy(
            stStatus = status, stQtyId = key,
            stQtyStr = (ui.stQty[key] ?: cell?.ctns)?.toString() ?: "",
            stCbmStr = (ui.stCbm[key] ?: cell?.cbm)?.let { String.format("%.1f", it) } ?: "",
            stQtyField = "ctns", page = Page.ST_QTY
        )
    } else {
        ui = ui.copy(stStatus = status, stSlotId = key, page = Page.ST_SLOT_PICK)
    }
}

fun WmsViewModel.setStQtyField(f: String) {
    ui = ui.copy(stQtyField = f)
}

fun WmsViewModel.stKey(k: String) {
    val isCtns = ui.stQtyField == "ctns"
    var sv = if (isCtns) ui.stQtyStr else ui.stCbmStr
    when {
        k == "⌫" -> sv = sv.dropLast(1)
        k == "." -> if (!isCtns && !sv.contains(".")) sv = if (sv.isEmpty()) "0." else "$sv."
        k.matches(Regex("^\\d$")) -> {
            if (isCtns) {
                if (sv.length < 4) sv = if (sv == "0") k else sv + k
            } else {
                val parts = sv.split(".")
                if (parts.size == 1) {
                    if (parts[0].length < 4) sv = if (sv == "0") k else sv + k
                } else if (parts[1].length < 2) {
                    sv += k
                }
            }
        }
    }
    ui = if (isCtns) ui.copy(stQtyStr = sv) else ui.copy(stCbmStr = sv)
}

fun WmsViewModel.confirmStQty() {
    val key = ui.stQtyId ?: return
    val parts = key.split("|")
    val item = data.inventory.firstOrNull { it.id == parts[0] } ?: run {
        go(Page.STOCKTAKE)
        return
    }
    val code = parts.getOrElse(1) { "" }
    val cell = Warehouse.cellsOf(item).firstOrNull { it.code == code }
    val qv = ui.stQtyStr.toIntOrNull() ?: cell?.ctns ?: 0
    val qc = ui.stCbmStr.toDoubleOrNull() ?: cell?.cbm ?: 0.0
    if (qv < 0 || qc < 0) {
        toast("请输入实盘箱数与方数")
        return
    }
    if (cell != null && (qv > cell.ctns * 3 || qc > cell.cbm * 3)) {
        toast("实盘数明显偏大，请再核对")
        return
    }
    ui = ui.copy(
        stQty = ui.stQty + (key to qv),
        stCbm = ui.stCbm + (key to Warehouse.round2(qc)),
        stQtyId = null, stQtyStr = "", stCbmStr = "", stQtyField = "ctns",
        page = Page.STOCKTAKE
    )
}

fun WmsViewModel.pickStSlot(code: String) {
    val key = ui.stSlotId ?: return
    ui = ui.copy(stSlot = ui.stSlot + (key to code), stSlotId = null, page = Page.STOCKTAKE)
}

fun WmsViewModel.markAllOk() {
    val status = ui.stStatus.toMutableMap()
    stocktakeCells().forEach { if (!status.containsKey(it.key)) status[it.key] = "ok" }
    ui = ui.copy(stStatus = status)
}

fun WmsViewModel.submitStocktake() {
    val task = ui.stTask ?: run {
        toast("请先开始盘点")
        return
    }
    val cells = stocktakeCells()
    val undone = cells.count { ui.stStatus[it.key] == null }
    if (undone > 0) {
        toast("还有 $undone 项未盘，请逐项确认")
        return
    }
    val bad = cells.filter { ui.stStatus[it.key] != "ok" }
    val missing = bad.count { c ->
        when (ui.stStatus[c.key]) {
            "qty" -> ui.stQty[c.key] == null
            "slot" -> ui.stSlot[c.key] == null
            else -> false
        }
    }
    if (missing > 0) {
        toast("还有 $missing 项未填实盘数或实际库位")
        return
    }
    data.stTaskNo = null
    data.stTaskStart = null
    ui = ui.copy(
        lastSt = StResult(task.no, data.device.wh ?: "", ui.today, cells.size, bad.size),
        stTask = null, stStatus = emptyMap(), stQty = emptyMap(), stCbm = emptyMap(),
        stSlot = emptyMap(), stQtyId = null, stBadId = null, stSlotId = null,
        page = Page.ST_OK
    )
    save()
    viewModelScope.launch {
        delay(2400)
        if (ui.page == Page.ST_OK) goHome()
    }
}
