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
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.Page
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.Batch
import com.huarong.wms.data.Fmt

/** 最近录入：本仓最近 6 批，当日且在库的批次可改单。 */
@Composable
fun RecentScreen(vm: WmsViewModel) {
    val ui = vm.ui
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BackButton { vm.goHome() }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                KTitle("最近录入")
                KSub("${vm.currentWarehouse?.name ?: "—"} · 最近 ${ui.recent.size} 批")
            }
            SoftButton(if (ui.recentBusy) "刷新中…" else "刷新", { vm.openRecent() }, fontSize = 13)
        }
        if (!ui.recentBusy && ui.recent.isEmpty()) EmptyHint("本仓还没有入库记录")
        if (ui.deleteBatchId != null) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .background(WmsColors.DangerSoft, RoundedCornerShape(13.dp))
                    .border(2.dp, WmsColors.Danger, RoundedCornerShape(13.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(9.dp)
            ) {
                Text("删除入库单 ${ui.deleteBatchNo}", fontSize = 15.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Danger)
                Text(
                    "删除后单据不可恢复，库位占用同步释放；请输入当前账号密码确认。",
                    fontSize = 12.sp, color = WmsColors.Dim
                )
                LabeledField(
                    "管理员密码", ui.deletePassword, vm::onDeletePasswordChange,
                    password = true, keyboardType = KeyboardType.Password
                )
                ErrorBanner(ui.deleteError.ifBlank { null })
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
                    SoftButton("取消", { vm.cancelDelete() }, Modifier.weight(1f), fontSize = 14)
                    PrimaryButton(
                        if (ui.deleteBusy) "删除中…" else "确认删除",
                        { vm.confirmDelete() },
                        Modifier.weight(1f),
                        color = WmsColors.Danger,
                        enabled = !ui.deleteBusy,
                        height = 46,
                        fontSize = 15
                    )
                }
            }
        }
        ui.recent.forEach { batch ->
            RecentRow(batch, ui.today, { vm.openEdit(batch) }, { vm.startDelete(batch) })
        }
        Text(
            "只有「当日、在库、且没有出库记录」的批次可以改数量；其余请走作废重录。",
            fontSize = 11.5.sp, color = WmsColors.Muted
        )
    }
}

@Composable
private fun RecentRow(batch: Batch, today: String, onEdit: () -> Unit, onDelete: () -> Unit) {
    val editable = batch.inboundAt == today && batch.remainingBoxes == batch.boxes &&
        batch.status == "confirmed"
    val deletable = batch.inboundAt == today && batch.status != "void" &&
        batch.remainingBoxes == batch.boxes
    Row(
        Modifier
            .fillMaxWidth()
            .background(Color.White, RoundedCornerShape(12.dp))
            .border(1.dp, WmsColors.Line, RoundedCornerShape(12.dp))
            .padding(horizontal = 16.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(batch.batchNo, fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Brand)
                Spacer(Modifier.width(8.dp))
                Badge(
                    batch.statusLabel,
                    if (batch.remainingBoxes > 0) WmsColors.SuccessSoft else WmsColors.LineSoft,
                    if (batch.remainingBoxes > 0) WmsColors.Success else WmsColors.Muted
                )
                if (batch.backfill == 1) {
                    Spacer(Modifier.width(6.dp))
                    Badge("补录", WmsColors.WarningSoft, WmsColors.Warning)
                }
                if (batch.slotPending == 1) {
                    Spacer(Modifier.width(6.dp))
                    Badge("库位待定", WmsColors.WarningSoft, WmsColors.Warning)
                }
            }
            Text(
                "${batch.customerName} · ${batch.productName} · 唛头 ${batch.markNo.ifBlank { "无唛头" }} · 库位 ${batch.slotLabel}",
                fontSize = 12.5.sp, color = WmsColors.Dim, maxLines = 1
            )
            Text(
                "进仓 ${batch.inboundAt} · ${batch.boxes} 箱 ${Fmt.num(batch.volumeCbm)} 方 · 剩余 ${batch.remainingBoxes} 箱",
                fontSize = 11.5.sp, color = WmsColors.Muted
            )
        }
        Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(5.dp)) {
            if (editable) {
                SoftButton("改单", onEdit, fontSize = 13)
            } else {
                Text("不可改", fontSize = 12.sp, color = WmsColors.Muted)
            }
            if (deletable) {
                SoftButton("删除", onDelete, bg = WmsColors.DangerSoft, fg = WmsColors.Danger, fontSize = 13)
            }
        }
    }
}

@Composable
fun EditInScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val batch = ui.editBatch ?: return
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BackButton { vm.go(Page.RECENT) }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                KTitle("改单")
                KSub("${batch.batchNo} · ${batch.customerName} · ${batch.productName}")
            }
            if (batch.backfill == 1) Badge("补录单", WmsColors.WarningSoft, WmsColors.Warning)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.fillMaxWidth()) {
            LabeledField("箱数", ui.editCtns, vm::setEditCtns, Modifier.weight(1f), keyboardType = KeyboardType.Number)
            LabeledField("体积 m³", ui.editCbm, vm::setEditCbm, Modifier.weight(1f), keyboardType = KeyboardType.Decimal)
        }
        Text(
            "唛头（必须从档案选择，短码仅内部索引）",
            fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Dim
        )
        if (ui.editMarks.isEmpty()) {
            Text(
                "该客户暂无唛头档案，本单保持原唛头 ${ui.editMarkNo.ifBlank { "无" }}",
                fontSize = 12.sp, color = WmsColors.Muted
            )
        } else {
            ui.editMarks.filter { it.status == "active" }.chunked(3).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                    row.forEach { mark ->
                        MarkChip(mark, ui.editMarkId == mark.id, Modifier.weight(1f)) { vm.setEditMark(mark) }
                    }
                    repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
        Text("实际库位（补录待定批次的落位）", fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Dim)
        ui.slots.chunked(4).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                row.forEach { slot ->
                    val on = ui.editSlotId == slot.id
                    Box(
                        Modifier
                            .weight(1f)
                            .background(if (on) WmsColors.BrandSoft else Color.White, RoundedCornerShape(10.dp))
                            .border(2.dp, if (on) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(10.dp))
                            .clickable { vm.setEditSlot(slot.id) }
                            .padding(horizontal = 10.dp, vertical = 9.dp)
                    ) {
                        Column {
                            Text(slot.code, fontSize = 14.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                            Text("余 ${Fmt.num(slot.freeCbm)} 方", fontSize = 10.5.sp, color = WmsColors.Muted)
                        }
                    }
                }
                repeat(4 - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
        if (ui.editSlotId == null) {
            Text("未选库位 = 保持待定", fontSize = 11.5.sp, color = WmsColors.Warning)
        }
        PrimaryButton(if (ui.editBusy) "保存中…" else "保存改单", { vm.saveEdit() }, height = 60, enabled = !ui.editBusy)
    }
}

/** 作废：密码门（沿用后台账号密码，不是 4 位数字）。 */
@Composable
fun VoidPasswordScreen(vm: WmsViewModel) {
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
                KTitle("作废单据")
                KSub("作废会回补库存与库位占用，需要管理员密码")
            }
        }
        Column(
            Modifier
                .fillMaxWidth()
                .background(Color.White, RoundedCornerShape(14.dp))
                .border(2.dp, WmsColors.Line, RoundedCornerShape(14.dp))
                .padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            LabeledField(
                "管理员密码", ui.voidPassword, vm::onVoidPasswordChange,
                password = true, keyboardType = KeyboardType.Password
            )
            ErrorBanner(ui.voidError.ifBlank { null })
            PrimaryButton(
                if (ui.voidBusy) "校验中…" else "验证并查看今日单据",
                { vm.confirmVoidPassword() },
                height = 58,
                enabled = !ui.voidBusy
            )
        }
    }
}

@Composable
fun VoidListScreen(vm: WmsViewModel) {
    val ui = vm.ui
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BackButton { vm.go(Page.VOID_PWD) }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                KTitle("今日单据")
                KSub("${ui.today} · 入库 ${ui.voidBatches.size} 笔 / 出库 ${ui.voidOutbounds.size} 笔")
            }
        }
        if (ui.voidBatches.isEmpty() && ui.voidOutbounds.isEmpty()) {
            EmptyHint("今天本仓还没有可作废的单据")
        }
        ui.voidBatches.forEach { batch ->
            VoidRow(
                no = batch.batchNo,
                label = "入库 · ${batch.customerName} · ${batch.productName} · ${batch.boxes} 箱 · 库位 ${batch.slotLabel}" +
                    if (batch.backfill == 1) " · 补录" else "",
                enabled = !ui.voidBusy
            ) { vm.voidBatch(batch) }
        }
        ui.voidOutbounds.forEach { out ->
            VoidRow(
                no = out.outNo,
                label = "出库 · ${out.customerName} · ${out.productName} · ${out.boxes} 箱 · ${Fmt.money(out.rent)}",
                enabled = !ui.voidBusy
            ) { vm.voidOutbound(out) }
        }
    }
}

@Composable
private fun VoidRow(no: String, label: String, enabled: Boolean, onVoid: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .background(Color.White, RoundedCornerShape(12.dp))
            .border(1.dp, WmsColors.Line, RoundedCornerShape(12.dp))
            .padding(horizontal = 16.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(Modifier.weight(1f)) {
            Text(no, fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Brand)
            Text(label, fontSize = 12.5.sp, color = WmsColors.Dim, maxLines = 2)
        }
        SoftButton("作废", onVoid, bg = WmsColors.DangerSoft, fg = WmsColors.Danger, fontSize = 13)
    }
}

@Composable
fun VoidOkScreen(vm: WmsViewModel) {
    val ui = vm.ui
    Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
        Column(
            Modifier
                .fillMaxSize()
                .background(WmsColors.DangerSoft, RoundedCornerShape(18.dp))
                .padding(28.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center
        ) {
            Text("↺", fontSize = 76.sp, color = WmsColors.Danger)
            Text("已作废", fontSize = 26.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Danger)
            Spacer(Modifier.height(8.dp))
            Text(ui.voidDone, fontSize = 15.sp, color = WmsColors.Dim)
            Spacer(Modifier.height(10.dp))
            Text("库存与库位占用已回补", fontSize = 13.sp, color = WmsColors.Muted)
            Spacer(Modifier.height(16.dp))
            PrimaryButton("回到首页", { vm.goHome() }, Modifier.width(220.dp), height = 54)
        }
    }
}
