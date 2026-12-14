package com.huarong.wms

import android.app.Application
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import com.huarong.wms.data.AppData
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.DeviceInfo
import com.huarong.wms.data.Warehouse
import com.huarong.wms.data.WmsRepository

class WmsViewModel(app: Application) : AndroidViewModel(app) {
    private val repo = WmsRepository(app)

    internal var data: AppData = repo.load()
    internal var ui by mutableStateOf(
        UiState(today = DateUtil.today()).let { st ->
            val taskNo = data.stTaskNo
            when {
                !data.device.bound -> st.copy(page = Page.BIND)
                // 盘点任务已落盘：重启后恢复锁定，不允许静默解锁
                taskNo != null -> st.copy(
                    stTask = StTask(taskNo, data.stTaskStart ?: st.today),
                    page = Page.STOCKTAKE
                )
                else -> st
            }
        }
    )

    val today: String get() = ui.today

    fun save() {
        repo.save(data)
    }

    fun update(block: (UiState) -> UiState) {
        ui = block(ui)
    }

    fun go(page: Page) {
        ui = ui.copy(page = page, pwdError = false)
    }

    fun toast(msg: String) {
        ui = ui.copy(toast = msg)
    }

    fun clearToast() {
        if (ui.toast != null) ui = ui.copy(toast = null)
    }

    /* ---------- 设备绑定 ---------- */
    fun bindKey(k: String) {
        if (k == "⌫") {
            update { it.copy(bindInput = it.bindInput.dropLast(1), bindError = "") }
            return
        }
        if (ui.bindInput.length >= 6) return
        val next = ui.bindInput + k
        if (next.length == 6) {
            if (next == Warehouse.BIND_CODE) {
                data.device = DeviceInfo(bound = true, no = "DEV-0031", wh = "D2")
                save()
                ui = ui.copy(bindInput = "", bindError = "", page = Page.HOME, offline = false, pending = 0)
                toast("绑定成功：" + Warehouse.whName("D2"))
            } else {
                ui = ui.copy(bindInput = "", bindError = "绑定码无效或已过期，请联系办公室")
            }
        } else {
            ui = ui.copy(bindInput = next, bindError = "")
        }
    }

    /** 演示用：切到未绑定设备（DEV-0040） */
    fun simulateUnbound() {
        data.device = DeviceInfo(bound = false, no = "DEV-0040", wh = null)
        save()
        ui = ui.copy(page = Page.BIND, bindInput = "", bindError = "", toast = null)
    }

    /* ---------- 离线模拟 ---------- */
    fun toggleOffline() {
        if (ui.offline) {
            update { it.copy(offline = false, pending = 0) }
            toast("已恢复联网，待上传单据已补传")
        } else {
            update { it.copy(offline = true) }
            toast("已切换为离线，单据先进本地队列")
        }
    }

    fun markPending() {
        if (ui.offline) update { it.copy(pending = it.pending + 1) }
    }

    /* ---------- 重置演示 ---------- */
    fun resetDemo() {
        data = repo.reset()
        ui = UiState(today = DateUtil.today())
        if (!data.device.bound) ui = ui.copy(page = Page.BIND)
        toast("演示数据已重置")
    }

    /* ---------- 查询辅助 ---------- */
    fun inventoryOf(id: String?) = data.inventory.firstOrNull { it.id == id }

    fun outRefs(id: String) = data.outs.count { it.invId == id && !it.voided }

    fun unpaidOfCust(custId: Int, extra: List<com.huarong.wms.data.DraftFee> = emptyList()) =
        data.fees.filter { it.custId == custId && !it.paid }
            .map { it.amt } + extra.filter { !it.paid }.map { it.amt }

    fun goHome() {
        ui = ui.copy(
            page = Page.HOME, custId = null, product = null, ctns = "", cbm = "",
            field = "ctns", backfill = false, inDate = null, mark = "", slots = emptyList(),
            slotPending = false, slotStep = "check", recommendationReady = false,
            feesIn = emptyList(), feesOut = emptyList(), focusInvId = null
        )
    }
}
