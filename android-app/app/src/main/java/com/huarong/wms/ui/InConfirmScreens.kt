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
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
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
import com.huarong.wms.addFee
import com.huarong.wms.backToCheck
import com.huarong.wms.data.Warehouse
import com.huarong.wms.deleteFee
import com.huarong.wms.setFeeAmt
import com.huarong.wms.setMark
import com.huarong.wms.setSlotPending
import com.huarong.wms.submitInbound
import com.huarong.wms.toSlotStep
import com.huarong.wms.toggleFeePaid
import com.huarong.wms.toggleSlot

@Composable
fun InConfirmScreen(vm: WmsViewModel) {
    val ui = vm.ui
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        if (ui.slotStep == "slot") {
            BackButton("← 上一步：核对信息") { vm.backToCheck() }
        } else {
            BackButton { vm.go(Page.IN_ITEM) }
        }
        if (ui.slotStep == "slot") {
            SlotStep(vm)
        } else {
            CheckStep(vm)
        }
    }
}

@Composable
private fun CheckStep(vm: WmsViewModel) {
    val ui = vm.ui
    val cust = Warehouse.customer(ui.custId ?: -1) ?: return
    val marks = Warehouse.MARKS[cust.id] ?: emptyList()
    val cbm = ui.cbm.toDoubleOrNull() ?: 0.0
    val wt = Warehouse.wtOf(cust.let { ui.product }, cbm)

    Column {
        KTitle("核对一下" + if (ui.backfill) " · 补录" else "")
        KSub(
            cust.name + if (ui.backfill) " · 进仓日期 ${ui.inDate ?: ui.today}，仓租从该日起算"
            else " · 确认唛头与数量，下一步选库位"
        )
    }
    SummaryCard {
        SummaryRow("唛头", ui.mark.ifBlank { "—" }, Warehouse.markOf(cust.id, ui.mark)?.text?.lineSequence()?.firstOrNull())
        SummaryRow("品名 / 箱数", "${ui.product} · ${ui.ctns} 箱")
        SummaryRow("体积 / 重量", "${ui.cbm} 方 / " + String.format("%.2f", wt / 1000.0) + " 吨")
    }
    if (marks.isNotEmpty()) {
        Column(
            Modifier
                .fillMaxWidth()
                .background(Color.White, RoundedCornerShape(12.dp))
                .border(1.dp, WmsColors.Line, RoundedCornerShape(12.dp))
                .padding(horizontal = 14.dp, vertical = 11.dp)
        ) {
            Text("这批货挂哪个唛头？", fontSize = 12.sp, fontWeight = FontWeight.Bold, color = WmsColors.Muted)
            Text("短码仅内部索引，标签印客户唛头原文", fontSize = 10.5.sp, color = WmsColors.Muted)
            Spacer(Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                marks.forEach { m ->
                    val on = ui.mark == m.no
                    Column(
                        Modifier
                            .weight(1f)
                            .background(if (on) WmsColors.BrandSoft else Color.White, RoundedCornerShape(11.dp))
                            .border(2.dp, if (on) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(11.dp))
                            .clickable { vm.setMark(m.no) }
                            .padding(horizontal = 10.dp, vertical = 8.dp)
                    ) {
                        Text(m.no, fontSize = 15.sp, fontWeight = FontWeight.ExtraBold, color = if (on) WmsColors.Brand else WmsColors.Ink)
                        Text(m.use, fontSize = 11.sp, color = WmsColors.Dim, maxLines = 1)
                    }
                }
            }
        }
    }
    FeeBlock(
        "in", ui.feesIn,
        onAdd = { vm.addFee("in", it) },
        onTogglePaid = { vm.toggleFeePaid("in", it) },
        onDelete = { vm.deleteFee("in", it) },
        onAmtChange = { i, a -> vm.setFeeAmt("in", i, a) }
    )
    PrimaryButton("下一步：确认库位 →", { vm.toSlotStep() }, height = 58, fontSize = 19)
}

@Composable
private fun SlotStep(vm: WmsViewModel) {
    val ui = vm.ui
    val wh = vm.data.device.wh ?: ""
    val cust = Warehouse.customer(ui.custId ?: -1) ?: return
    val cbm = ui.cbm.toDoubleOrNull() ?: 0.0
    val wt = Warehouse.wtOf(ui.product, cbm)
    val available = vm.data.slots.filter { it.wh == wh }
    val sug = Warehouse.suggestSlot(available, wh, cbm, wt, ui.mark)
    val selected = available.filter { ui.slots.contains(it.code) }
    val divisor = Math.max(1, ui.slots.size)
    val over = selected.any { it.cap - it.used < cbm / divisor || it.wcap - it.wused < wt.toDouble() / divisor }

    Column {
        KTitle("确认库位")
        KSub("${cust.name} · ${ui.product} · ${ui.ctns} 箱 / ${ui.cbm} 方 · 唛头 ${ui.mark.ifBlank { "—" }}")
    }
    Column(
        Modifier
            .fillMaxWidth()
            .background(WmsColors.BrandSoft, RoundedCornerShape(14.dp))
            .border(1.dp, WmsColors.BrandLine, RoundedCornerShape(14.dp))
            .padding(horizontal = 16.dp, vertical = 12.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("系统推荐库位", fontSize = 12.sp, fontWeight = FontWeight.Bold, color = WmsColors.Muted)
            if (sug.sameMark) {
                Spacer(Modifier.width(8.dp))
                Badge("同唛头优先", WmsColors.Brand, Color.White)
            }
        }
        Spacer(Modifier.height(4.dp))
        Text(
            if (sug.group.isNotEmpty()) "$wh · " + sug.group.joinToString(" + ") { it.code } + " 位"
            else "本仓暂无可推荐库位",
            fontSize = 24.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Ink
        )
        Text(
            if (sug.sameMark) "优先推荐同唛头库位。"
            else if (sug.group.size > 1) "单个位容量不足，推荐组合库位共同容纳本批。"
            else "已结合库位剩余体积与承重进行推荐。",
            fontSize = 13.sp, color = WmsColors.Muted
        )
    }
    Column(
        Modifier
            .fillMaxWidth()
            .background(WmsColors.BrandSoft, RoundedCornerShape(12.dp))
            .border(1.dp, WmsColors.BrandLine, RoundedCornerShape(12.dp))
            .padding(horizontal = 14.dp, vertical = 10.dp)
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text("实际落位（可多选）", fontSize = 15.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
            Spacer(Modifier.weight(1f))
            if (ui.slots.isNotEmpty()) {
                Text("已选 " + ui.slots.joinToString("、"), fontSize = 12.sp, fontWeight = FontWeight.Bold, color = WmsColors.Brand)
            }
        }
        Spacer(Modifier.height(8.dp))
        available.chunked(3).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                row.forEach { s ->
                    val on = ui.slots.contains(s.code)
                    val isOver = on && (s.cap - s.used < cbm / divisor || s.wcap - s.wused < wt.toDouble() / divisor)
                    Row(
                        Modifier
                            .weight(1f)
                            .background(
                                if (on) (if (isOver) WmsColors.DangerSoft else WmsColors.BrandSoft) else Color.White,
                                RoundedCornerShape(10.dp)
                            )
                            .border(
                                1.dp,
                                if (on) (if (isOver) WmsColors.Danger else WmsColors.Brand) else WmsColors.Line,
                                RoundedCornerShape(10.dp)
                            )
                            .clickable { vm.toggleSlot(s.code) }
                            .padding(horizontal = 6.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Checkbox(
                            checked = on,
                            onCheckedChange = null,
                            colors = CheckboxDefaults.colors(checkedColor = WmsColors.Brand)
                        )
                        Column {
                            Text(s.code, fontSize = 13.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                            Text(
                                s.shelf() + if (isOver) " · 超出容量" else "",
                                fontSize = 10.5.sp,
                                color = if (isOver) WmsColors.Danger else WmsColors.Dim,
                                maxLines = 1
                            )
                        }
                    }
                }
                repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
            }
            Spacer(Modifier.height(6.dp))
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Checkbox(
                checked = ui.slotPending,
                onCheckedChange = { vm.setSlotPending(it) },
                colors = CheckboxDefaults.colors(checkedColor = WmsColors.Brand)
            )
            Text("暂不确定库位，稍后补录", fontSize = 13.sp, color = WmsColors.Ink)
        }
        if (over) {
            Box(
                Modifier
                    .fillMaxWidth()
                    .background(WmsColors.WarningSoft, RoundedCornerShape(10.dp))
                    .padding(horizontal = 11.dp, vertical = 8.dp)
            ) {
                Text("有库位超出体积或承重容量，请确认实际落位；仍可继续入库。", fontSize = 12.sp, color = WmsColors.Warning)
            }
        }
    }
    Box(
        Modifier
            .fillMaxWidth()
            .background(WmsColors.ScreenBg, RoundedCornerShape(12.dp))
            .padding(horizontal = 12.dp, vertical = 7.dp)
    ) {
        Text(
            "仓库取自设备绑定；库位待定时标签标注「待定」，补录后可补打。",
            fontSize = 11.5.sp, color = WmsColors.Muted
        )
    }
    PrimaryButton("✅ 确认入库", { vm.submitInbound() }, height = 60, fontSize = 20)
}

@Composable
fun InOkScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val cust = Warehouse.customer(ui.custId ?: -1)
    val fee = ui.lastInFee
    val line1 = Warehouse.whName(vm.data.device.wh) + " · " + (cust?.name ?: "") +
        " · ${ui.product} · ${ui.ctns} 箱 / ${ui.cbm} 方 · 唛头 ${ui.mark.ifBlank { "—" }} · 实际库位 " +
        (ui.slots.joinToString("、").ifEmpty { "待定" })
    val line2 = buildString {
        if (ui.backfill) append("进仓日期 ${ui.inDate ?: ui.today} · 仓租按该日起算\n")
        if (fee != null && fee.count > 0) {
            append("杂费 " + Warehouse.money(fee.total))
            if (fee.unpaid > 0) append("（未付 " + Warehouse.money(fee.unpaid) + "，出库结算仓租时一并收）")
            else append("（已付清）")
        }
    }
    OkPage(
        "✓",
        if (ui.backfill) "补录成功" else "入库成功",
        line1,
        line2.ifEmpty { null },
        if (ui.offline) WmsColors.Warning else WmsColors.Success
    )
}
