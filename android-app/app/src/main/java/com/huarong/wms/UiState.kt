package com.huarong.wms

import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.DraftFee

enum class Page {
    BIND, HOME, SLOT_VIEW,
    ST_START, STOCKTAKE, ST_TYPE, ST_QTY, ST_SLOT_PICK, ST_OK,
    RECENT, EDIT_IN,
    IN_CUST, IN_ITEM, IN_CONFIRM, IN_OK,
    OUT_CUST, OUT_LIST, OUT_CONFIRM, OUT_OK,
    VOID_PWD, VOID_LIST, VOID_OK
}

data class FeeSummary(val total: Double, val unpaid: Double, val count: Int)

data class LastOut(
    val wh: String,
    val custId: Int,
    val product: String,
    val ctns: Int,
    val cbm: Double,
    val rent: Double,
    val part: Boolean,
    val restCtns: Int,
    val restCbm: Double,
    val settledN: Int,
    val settledAmt: Double,
    val total: Double
)

data class StTask(val no: String, val start: String)

data class StResult(val no: String, val wh: String, val date: String, val n: Int, val bad: Int)

data class UiState(
    val page: Page = Page.HOME,
    val today: String = DateUtil.today(),

    val bindInput: String = "",
    val bindError: String = "",

    val offline: Boolean = false,
    val pending: Int = 0,

    val custId: Int? = null,
    val product: String? = null,
    val ctns: String = "",
    val cbm: String = "",
    val field: String = "ctns",
    val backfill: Boolean = false,
    val inDate: String? = null,
    val mark: String = "",
    val slots: List<String> = emptyList(),
    val slotPending: Boolean = false,
    val slotStep: String = "check",
    val recommendationReady: Boolean = false,
    val feesIn: List<DraftFee> = emptyList(),
    val lastInFee: FeeSummary? = null,

    val focusInvId: String? = null,
    val outCtns: Int? = null,
    val outCbm: Double? = null,
    val outRateId: String? = null,
    val feesOut: List<DraftFee> = emptyList(),
    val lastOut: LastOut? = null,

    val editId: String? = null,
    val editSlots: List<String> = emptyList(),
    val editPending: Boolean = false,

    val pendingVoid: String? = null,
    val pwd: String = "",
    val pwdError: Boolean = false,
    val lastVoidMsg: String = "",

    val stTask: StTask? = null,
    val stStatus: Map<String, String> = emptyMap(),
    val stQty: Map<String, Int> = emptyMap(),
    val stCbm: Map<String, Double> = emptyMap(),
    val stSlot: Map<String, String> = emptyMap(),
    val stBadId: String? = null,
    val stQtyId: String? = null,
    val stQtyField: String = "ctns",
    val stQtyStr: String = "",
    val stCbmStr: String = "",
    val stSlotId: String? = null,
    val lastSt: StResult? = null,

    val toast: String? = null
)
