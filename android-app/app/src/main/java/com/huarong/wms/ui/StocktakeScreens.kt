package com.huarong.wms.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.Page
import com.huarong.wms.WmsViewModel
import com.huarong.wms.beginStocktake
import com.huarong.wms.data.AllocationCell
import com.huarong.wms.data.Warehouse
import com.huarong.wms.markAllOk
import com.huarong.wms.openStBad
import com.huarong.wms.setStOk
import com.huarong.wms.stocktakeCells
import com.huarong.wms.submitStocktake

@Composable
fun StocktakeStartScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val wh = vm.data.device.wh ?: ""
    val cnt = vm.data.inventory.count { it.status == "in" && it.wh == wh }
    val d = ui.today
    val nextNo = "ST-" + d.substring(5, 7) + d.substring(8, 10) + "-" + String.format("%02d", vm.data.stSeq + 1)
    val last = ui.lastSt

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        BackButton { vm.goHome() }
        Column {
            KTitle("盘点")
            KSub(Warehouse.whName(wh) + " · 账实核对")
        }
        SummaryCard {
            SummaryRow("盘点单号", nextNo)
            SummaryRow("盘点范围", "本仓全部在库单 · $cnt 单")
            SummaryRow("盘点人", vm.data.device.no + " · 仓管")
        }
        Text(
            "开始后本仓锁定出库，提交盘点自动解锁。现场只录实盘差异，提交后办公室可在后台查看盘点记录。",
            fontSize = 13.sp, color = WmsColors.Muted, lineHeight = 20.sp
        )
        if (last != null) {
            Box(
                Modifier
                    .fillMaxWidth()
                    .background(WmsColors.WarningSoft, RoundedCornerShape(9.dp))
                    .padding(horizontal = 12.dp, vertical = 8.dp)
            ) {
                Text(
                    "上次盘点 ${last.no} · ${last.date} · ${last.n} 单，" +
                        if (last.bad > 0) "${last.bad} 单差异已交办公室" else "全部正常",
                    fontSize = 13.sp, color = WmsColors.Warning
                )
            }
        }
        if (cnt > 0) {
            PrimaryButton("开始盘点 · $cnt 单", { vm.beginStocktake() }, height = 58, fontSize = 19)
        } else {
            Text("本仓当前没有在库单，无需盘点。", fontSize = 13.sp, color = WmsColors.Muted)
        }
    }
}

@Composable
fun StocktakeScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val wh = vm.data.device.wh ?: ""
    val task = ui.stTask
    if (task == null) {
        StocktakeStartScreen(vm)
        return
    }
    val cells = vm.stocktakeCells()
    val done = cells.count { ui.stStatus[it.key] != null }
    val bad = cells.count { ui.stStatus[it.key] != null && ui.stStatus[it.key] != "ok" }
    val groups = cells.groupBy { it.code }.toSortedMap()

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        BackButton { vm.goHome() }
        Column {
            KTitle("盘点中 · " + Warehouse.whName(wh))
            KSub("按库位逐个核对；同一库位多个批次、同一批次占多个库位都单独盘")
        }
        SummaryCard {
            SummaryRow("盘点单", task.no)
            SummaryRow("进度", "$done / ${cells.size} 项已盘 · 异常 $bad 项")
        }
        groups.forEach { (code, list) ->
            val groupDone = list.count { ui.stStatus[it.key] != null }
            Column(verticalArrangement = Arrangement.spacedBy(7.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Badge("库位 $code", WmsColors.BrandSoft, WmsColors.Brand)
                    Spacer(Modifier.width(8.dp))
                    Text("$groupDone / ${list.size} 项已盘 · ${list.size} 个批次", fontSize = 12.5.sp, color = WmsColors.Dim)
                }
                list.chunked(2).forEach { row ->
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        row.forEach { c -> StCellCard(vm, c, Modifier.weight(1f)) }
                        if (row.size == 1) Spacer(Modifier.weight(1f))
                    }
                }
            }
        }
        SoftButton("其余全部正常", { vm.markAllOk() }, Modifier.fillMaxWidth(), fontSize = 14)
        PrimaryButton(
            if (bad > 0) "提交盘点（$bad 项差异）" else "提交盘点",
            { vm.submitStocktake() },
            height = 60, fontSize = 20
        )
    }
}

@Composable
private fun StCellCard(vm: WmsViewModel, cell: AllocationCell, modifier: Modifier) {
    val ui = vm.ui
    val item = cell.item
    val st = ui.stStatus[cell.key]
    val cust = Warehouse.customer(item.custId)
    Column(
        modifier
            .background(Color.White, RoundedCornerShape(13.dp))
            .border(
                2.dp,
                if (st != null && st != "ok") WmsColors.Danger else WmsColors.Line,
                RoundedCornerShape(13.dp)
            )
            .padding(horizontal = 16.dp, vertical = 12.dp)
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text("${item.id} · ${cust?.name ?: ""}", fontSize = 16.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
            Spacer(Modifier.weight(1f))
            when (st) {
                null -> Badge("未盘")
                "ok" -> Badge("正常", WmsColors.SuccessSoft, WmsColors.Success)
                "qty" -> Badge("数量不符", WmsColors.DangerSoft, WmsColors.Danger)
                else -> Badge("位置不符", WmsColors.DangerSoft, WmsColors.Danger)
            }
        }
        Spacer(Modifier.height(4.dp))
        Row(Modifier.fillMaxWidth()) {
            Text(
                "${item.product} · 本库位 ${cell.ctns} 箱 / ${String.format("%.1f", cell.cbm)} 方",
                fontSize = 13.sp, color = WmsColors.Dim
            )
            Spacer(Modifier.weight(1f))
            Text("批次共 ${item.ctns} 箱", fontSize = 13.sp, color = WmsColors.Dim)
        }
        if (st == "qty") {
            Text(
                "本库位 ${cell.ctns} 箱 → 实盘 " + (ui.stQty[cell.key]?.toString() ?: "待录入") + " 箱",
                fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Danger
            )
        } else if (st == "slot") {
            Text(
                "实际库位 " + (ui.stSlot[cell.key] ?: "待选择"),
                fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Danger
            )
        }
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            StActionButton("正常", st == "ok", WmsColors.Success) { vm.setStOk(cell.key) }
            StActionButton("不符", st != null && st != "ok", WmsColors.Danger) { vm.openStBad(cell.key) }
        }
    }
}

@Composable
private fun RowScope.StActionButton(text: String, active: Boolean, color: Color, onClick: () -> Unit) {
    Box(
        Modifier
            .weight(1f)
            .background(if (active) color.copy(alpha = 0.08f) else Color.White, RoundedCornerShape(8.dp))
            .border(2.dp, if (active) color else WmsColors.Line, RoundedCornerShape(8.dp))
            .clickable { onClick() }
            .padding(vertical = 7.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(text, fontSize = 13.5.sp, fontWeight = FontWeight.Bold, color = if (active) color else WmsColors.Dim)
    }
}
