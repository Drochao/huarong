package com.huarong.wms.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.Page
import com.huarong.wms.StocktakeDraft
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.Fmt
import com.huarong.wms.data.StocktakeItem

/** 盘点入口：没有进行中的盘点单时展示开始页。 */
@Composable
fun StocktakeStartScreen(vm: WmsViewModel) {
    val ui = vm.ui
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BackButton { vm.goHome() }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                KTitle("盘点")
                KSub("${vm.currentWarehouse?.name ?: "—"} · 盘点期间本仓禁止出入库")
            }
        }
        Column(
            Modifier
                .fillMaxWidth()
                .background(Color.White, RoundedCornerShape(14.dp))
                .border(1.dp, WmsColors.Line, RoundedCornerShape(14.dp))
                .padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Text("开始后按在库批次逐单核对", fontSize = 15.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
            Text(
                "· 实盘数默认为空（= 未盘），点「正常」带入账面数，点「不符」再录实际值\n" +
                    "· 提交只落差异记录，进入待审核；管理员审核通过后才调整库存与库位占用\n" +
                    "· 未盘项不会调账，提交前会显式提示；提交后本仓自动解锁，可继续出入库",
                fontSize = 12.5.sp, color = WmsColors.Dim, lineHeight = 20.sp
            )
            PrimaryButton(
                if (ui.stBusy) "准备中…" else "开始盘点",
                { vm.startStocktake() },
                height = 60,
                enabled = !ui.stBusy
            )
        }
    }
}

@Composable
fun StocktakeItemScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val detail = ui.stocktake ?: return
    val counted = detail.items.count { !(ui.stDrafts[it.batchId]?.actualBoxes ?: "").isBlank() }
    val diffCount = ui.stDrafts.values.count { it.result == "diff" }
    if (ui.stUncounted.isNotEmpty()) {
        AlertDialog(
            onDismissRequest = { vm.dismissStocktakeConfirm() },
            title = {
                Text(
                    "还有 ${ui.stUncounted.size} 项未盘",
                    fontSize = 18.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Ink
                )
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        ui.stUncounted.joinToString("、"),
                        fontSize = 13.sp, color = WmsColors.Dim, lineHeight = 20.sp
                    )
                    Text(
                        "未盘项不会调账，库存保持不变。确认后提交，由管理员审核。",
                        fontSize = 13.sp, color = WmsColors.Warning, lineHeight = 20.sp
                    )
                }
            },
            confirmButton = {
                SoftButton("确认提交", { vm.confirmStocktakeSubmit() }, bg = WmsColors.Brand, fg = Color.White)
            },
            dismissButton = {
                SoftButton("继续盘点", { vm.dismissStocktakeConfirm() })
            },
            containerColor = Color.White
        )
    }
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 22.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BackButton { vm.goHome() }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                KTitle("盘点 · ${detail.stocktakeNo}")
                KSub("${detail.warehouseName} · ${detail.items.size} 单 · 已盘 $counted · 不符 $diffCount")
            }
            Badge("盘点中", WmsColors.WarningSoft, WmsColors.Warning)
        }
        detail.items.forEach { item ->
            val draft = ui.stDrafts[item.batchId] ?: StocktakeDraft()
            StocktakeRow(
                item = item,
                draft = draft,
                counted = draft.actualBoxes.isNotBlank(),
                slots = ui.slots,
                onResult = { vm.setStResult(item.batchId, it) },
                onBoxes = { vm.setStBoxes(item.batchId, it) },
                onCbm = { vm.setStCbm(item.batchId, it) },
                onNote = { vm.setStNote(item.batchId, it) },
                onSlot = { vm.setStSlot(item.batchId, it) }
            )
        }
        PrimaryButton(
            if (ui.stBusy) "提交中…" else "提交盘点（已盘 $counted / 共 ${detail.items.size}）",
            { vm.submitStocktake() },
            height = 62,
            enabled = !ui.stBusy
        )
    }
}

@Composable
private fun StocktakeRow(
    item: StocktakeItem,
    draft: StocktakeDraft,
    counted: Boolean,
    slots: List<com.huarong.wms.data.Slot>,
    onResult: (String) -> Unit,
    onBoxes: (String) -> Unit,
    onCbm: (String) -> Unit,
    onNote: (String) -> Unit,
    onSlot: (Long) -> Unit
) {
    val normal = draft.result == "normal"
    Column(
        Modifier
            .fillMaxWidth()
            .background(Color.White, RoundedCornerShape(12.dp))
            .border(
                2.dp,
                when {
                    !counted -> WmsColors.Warning
                    normal -> WmsColors.Line
                    else -> WmsColors.Warning
                },
                RoundedCornerShape(12.dp)
            )
            .padding(horizontal = 14.dp, vertical = 11.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(item.batchNo, fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Brand)
            Spacer(Modifier.width(8.dp))
            Text(
                "${item.productName} · 库位 ${item.slotCode.ifBlank { "待定" }} · 柜号 ${item.containerNo.ifBlank { "—" }}",
                fontSize = 12.sp, color = WmsColors.Dim, modifier = Modifier.weight(1f), maxLines = 1
            )
            Badge(
                if (counted) "已盘" else "未盘",
                if (counted) WmsColors.SuccessSoft else WmsColors.LineSoft,
                if (counted) WmsColors.Success else WmsColors.Muted
            )
            Spacer(Modifier.width(6.dp))
            ResultToggle(draft.result) { onResult(it) }
        }
        Text(
            "账面 ${item.bookBoxes} 箱 / ${Fmt.num(item.bookCbm)} 方",
            fontSize = 12.sp, color = WmsColors.Muted
        )
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            MiniInput("实盘箱数", draft.actualBoxes, onBoxes, Modifier.weight(1f))
            MiniInput("实盘体积", draft.actualCbm, onCbm, Modifier.weight(1f))
            MiniInput("说明", draft.note, onNote, Modifier.weight(1.4f))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            slots.take(6).forEach { slot ->
                val on = draft.actualSlotId == slot.id
                Box(
                    Modifier
                        .background(if (on) WmsColors.BrandSoft else Color.White, RoundedCornerShape(8.dp))
                        .border(1.dp, if (on) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(8.dp))
                        .clickable { onSlot(slot.id) }
                        .padding(horizontal = 10.dp, vertical = 5.dp)
                ) {
                    Text(
                        "实际 ${slot.code}", fontSize = 11.5.sp, fontWeight = FontWeight.Bold,
                        color = if (on) WmsColors.Brand else WmsColors.Dim
                    )
                }
            }
        }
    }
}

@Composable
private fun ResultToggle(result: String, onPick: (String) -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        listOf("normal" to "正常", "diff" to "不符").forEach { (value, label) ->
            val on = result == value
            val tone = if (value == "normal") WmsColors.Success else WmsColors.Warning
            val soft = if (value == "normal") WmsColors.SuccessSoft else WmsColors.WarningSoft
            Box(
                Modifier
                    .background(if (on) soft else Color.White, RoundedCornerShape(8.dp))
                    .border(1.dp, if (on) tone else WmsColors.Line, RoundedCornerShape(8.dp))
                    .clickable { onPick(value) }
                    .padding(horizontal = 10.dp, vertical = 4.dp)
            ) {
                Text(
                    label, fontSize = 12.sp, fontWeight = FontWeight.Bold,
                    color = if (on) tone else WmsColors.Dim
                )
            }
        }
    }
}

@Composable
private fun MiniInput(label: String, value: String, onChange: (String) -> Unit, modifier: Modifier = Modifier) {
    Column(modifier) {
        Text(label, fontSize = 10.5.sp, color = WmsColors.Muted)
        Box(
            Modifier
                .fillMaxWidth()
                .height(38.dp)
                .background(Color.White, RoundedCornerShape(8.dp))
                .border(1.dp, WmsColors.Line, RoundedCornerShape(8.dp))
                .padding(horizontal = 10.dp),
            contentAlignment = Alignment.CenterStart
        ) {
            BasicTextField(
                value = value,
                onValueChange = onChange,
                singleLine = true,
                textStyle = TextStyle(fontSize = 14.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink),
                decorationBox = { inner -> Box { inner() } }
            )
        }
    }
}

@Composable
fun StocktakeOkScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val result = ui.stResult
    val diff = result?.items?.count { it.result == "diff" } ?: 0
    val counted = result?.countedCount ?: 0
    OkPage(
        mark = "✓",
        title = "盘点已提交",
        line1 = result?.let { "${it.stocktakeNo} · 已盘 $counted / ${it.items.size} 单" } ?: "已提交",
        line2 = "不符 $diff 单 · 待管理员审核，审核通过后才调整库存",
        color = WmsColors.Brand
    )
    androidx.compose.runtime.LaunchedEffect(result?.id) { vm.autoHomeAfterSuccess(Page.ST_OK) }
}

private val Page.unused: Unit get() = Unit
