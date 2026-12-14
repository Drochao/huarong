package com.huarong.wms

import androidx.lifecycle.viewModelScope
import com.huarong.wms.data.Warehouse
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/* ---------- 最近录入 / 改单 / 删除 / 作废 ---------- */

fun WmsViewModel.openRecent() {
    ui = ui.copy(page = Page.RECENT)
}

fun WmsViewModel.openEditIn(id: String) {
    val item = data.inventory.firstOrNull { it.id == id } ?: return
    if (item.status != "in" || item.inDate != ui.today || outRefs(id) > 0) {
        toast("该单已不可修改")
        return
    }
    val slots = item.slot.split(",").filter { it.isNotBlank() }
    ui = ui.copy(
        editId = id, ctns = item.ctns.toString(), cbm = item.cbm.toString(),
        field = "ctns", mark = item.mark, editSlots = slots,
        editPending = slots.isEmpty(), page = Page.EDIT_IN
    )
}

fun WmsViewModel.toggleEditSlot(code: String) {
    val next = if (ui.editSlots.contains(code)) ui.editSlots - code else ui.editSlots + code
    ui = ui.copy(editSlots = next, editPending = false)
}

fun WmsViewModel.setEditPending(pending: Boolean) {
    ui = if (pending) {
        ui.copy(editPending = true, editSlots = emptyList())
    } else {
        ui.copy(editPending = false)
    }
}

fun WmsViewModel.saveEditIn() {
    val item = data.inventory.firstOrNull { it.id == ui.editId } ?: return
    if (item.status != "in" || outRefs(item.id) > 0) {
        toast("该单已不可修改")
        go(Page.RECENT)
        return
    }
    val nc = ui.ctns.toIntOrNull() ?: 0
    val nb = ui.cbm.toDoubleOrNull() ?: 0.0
    if (nc < 1) {
        toast("请填箱数")
        ui = ui.copy(field = "ctns")
        return
    }
    if (nb <= 0) {
        toast("请填体积")
        ui = ui.copy(field = "cbm")
        return
    }
    if (ui.editSlots.isEmpty() && !ui.editPending) {
        toast("请选择一个或多个库位，或勾选稍后补录")
        return
    }
    val wh = item.wh
    val oldCodes = item.slot.split(",").filter { it.isNotBlank() }
    val oldEachCbm = if (oldCodes.isEmpty()) 0.0 else item.cbm / oldCodes.size
    val oldEachWt = if (oldCodes.isEmpty()) 0.0 else item.wt.toDouble() / oldCodes.size
    oldCodes.forEach { code ->
        val s = data.slots.firstOrNull { it.wh == wh && it.code == code } ?: return@forEach
        s.used = Math.max(0.0, Warehouse.round2(s.used - oldEachCbm))
        s.wused = Math.max(0, Math.round(s.wused - oldEachWt).toInt())
    }
    val newWt = Warehouse.wtOf(item.product, nb)
    val perCbm = if (ui.editSlots.isEmpty()) 0.0 else nb / ui.editSlots.size
    val perWt = if (ui.editSlots.isEmpty()) 0.0 else newWt.toDouble() / ui.editSlots.size
    ui.editSlots.forEach { code ->
        val s = data.slots.firstOrNull { it.wh == wh && it.code == code } ?: return@forEach
        s.used = Warehouse.round2(s.used + perCbm)
        s.wused = Math.round(s.wused + perWt).toInt()
        if (s.cust == null) {
            s.cust = item.custId
            s.mark = ui.mark
        }
    }
    item.ctns = nc
    item.cbm = Warehouse.round2(nb)
    item.wt = newWt
    item.mark = ui.mark
    item.slot = ui.editSlots.joinToString(",")
    item.slotOver = ui.editSlots.any { code ->
        val s = data.slots.firstOrNull { it.wh == wh && it.code == code } ?: return@any false
        // 加完占用后再判断是否真的超出，恰好填满容量（used == cap）不算超限
        s.used > s.cap + 0.0001 || s.wused > s.wcap
    }
    save()
    val slotText = ui.editSlots.joinToString("、").ifEmpty { "待定" }
    ui = ui.copy(editId = null, editSlots = emptyList(), editPending = false)
    toast("已修改 ${item.id}：$nc 箱 / ${Warehouse.num(item.cbm)} 方 · 实际库位 $slotText")
    go(Page.RECENT)
}

fun WmsViewModel.openVoidFlow() {
    ui = ui.copy(pwd = "", pwdError = false, pendingVoid = null, page = Page.VOID_PWD)
}

fun WmsViewModel.openDeleteIn(id: String) {
    ui = ui.copy(pendingVoid = id, pwd = "", pwdError = false, page = Page.VOID_PWD)
}

fun WmsViewModel.pwdKey(k: String) {
    if (k == "⌫") {
        ui = ui.copy(pwd = ui.pwd.dropLast(1))
        return
    }
    var pwd = ui.pwd + k
    if (pwd.length < 4) {
        ui = ui.copy(pwd = pwd, pwdError = false)
        return
    }
    if (pwd == Warehouse.ADMIN_PWD) {
        val pending = ui.pendingVoid
        if (pending != null) {
            val msg = voidIn(pending)
            ui = ui.copy(pwd = "", pwdError = false, pendingVoid = null, lastVoidMsg = msg, page = Page.VOID_OK)
        } else {
            ui = ui.copy(pwd = "", pwdError = false, page = Page.VOID_LIST)
        }
    } else {
        ui = ui.copy(pwd = "", pwdError = true)
    }
}

fun WmsViewModel.pickVoid(kind: String, id: String) {
    val msg = if (kind == "in") voidIn(id) else voidOut(id)
    ui = ui.copy(lastVoidMsg = msg, page = Page.VOID_OK)
    save()
    viewModelScope.launch {
        delay(2000)
        if (ui.page == Page.VOID_OK) goHome()
    }
}

fun WmsViewModel.voidIn(id: String): String {
    val item = data.inventory.firstOrNull { it.id == id } ?: return "单据不存在"
    if (item.status == "void") return "单据已作废"
    // 已整单出库或已有出库记录时不可直接作废，否则会二次扣减库位占用、吞掉其他货物的容量
    if (outRefs(id) > 0) return "该单已有出库记录，请先作出库作废"
    if (item.status != "in") return "该单已出库，不能直接作废"
    val codes = item.slot.split(",").filter { it.isNotBlank() }
    if (codes.isNotEmpty()) {
        val eachCbm = item.cbm / codes.size
        val eachWt = item.wt.toDouble() / codes.size
        codes.forEach { code ->
            val s = data.slots.firstOrNull { it.wh == item.wh && it.code == code } ?: return@forEach
            s.used = Math.max(0.0, Warehouse.round2(s.used - eachCbm))
            s.wused = Math.max(0, Math.round(s.wused - eachWt).toInt())
        }
    }
    item.status = "void"
    save()
    return "入库单 $id 已作废，库位占用已释放"
}

fun WmsViewModel.voidOut(id: String): String {
    val out = data.outs.firstOrNull { it.id == id } ?: return "单据不存在"
    if (out.voided) return "单据已作废"
    val back = data.inventory.firstOrNull { it.id == out.invId } ?: return "原入库单不存在"
    back.ctns += out.ctns
    back.cbm = Warehouse.round2(back.cbm + out.cbm)
    back.status = "in"
    val codes = back.slot.split(",").filter { it.isNotBlank() }
    val backWt = if (out.wt > 0) out.wt else Warehouse.wtOf(back.product, out.cbm)
    if (codes.isNotEmpty()) {
        val eachCbm = out.cbm / codes.size
        val eachWt = backWt.toDouble() / codes.size
        codes.forEach { code ->
            val s = data.slots.firstOrNull { it.wh == back.wh && it.code == code } ?: return@forEach
            s.used = Warehouse.round2(s.used + eachCbm)
            s.wused = Math.round(s.wused + eachWt).toInt()
        }
    }
    back.wt += backWt
    out.voided = true
    save()
    return "出库单 $id 已作废，货物回到在库"
}
