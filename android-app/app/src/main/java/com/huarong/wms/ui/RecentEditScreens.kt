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
import com.huarong.wms.data.Warehouse
import com.huarong.wms.keyDigit
import com.huarong.wms.openDeleteIn
import com.huarong.wms.openEditIn
import com.huarong.wms.saveEditIn
import com.huarong.wms.setEditPending
import com.huarong.wms.setInputField
import com.huarong.wms.setMark
import com.huarong.wms.toggleEditSlot

@Composable
fun RecentScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val wh = vm.data.device.wh
    val rows = vm.data.inventory.filter { it.wh == wh }
        .sortedByDescending { it.id.substringAfter("-").toIntOrNull() ?: 0 }
        .take(6)

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        BackButton { vm.goHome() }
        Column {
            KTitle("最近录入")
            KSub(Warehouse.whName(wh) + " · 今天录错的单可当场改或删")
        }
        if (rows.isEmpty()) {
            Text("这个仓库还没有入库记录。", fontSize = 13.sp, color = WmsColors.Muted)
        }
        rows.forEach { item ->
            val cust = Warehouse.customer(item.custId)
            val refs = vm.outRefs(item.id)
            val today = item.inDate == ui.today
            val canEdit = today && item.status == "in" && refs == 0
            val canDel = today && item.status != "void" && refs == 0
            val badge = when {
                item.status == "void" -> Triple("已作废", WmsColors.LineSoft, WmsColors.Muted)
                item.status == "out" -> Triple("已出库", WmsColors.BrandSoft, WmsColors.Brand)
                refs > 0 -> Triple("部分出库", WmsColors.WarningSoft, WmsColors.Warning)
                else -> Triple("在库", WmsColors.SuccessSoft, WmsColors.Success)
            }
            Column(
                Modifier
                    .fillMaxWidth()
                    .background(Color.White, RoundedCornerShape(13.dp))
                    .border(2.dp, WmsColors.Line, RoundedCornerShape(13.dp))
                    .padding(horizontal = 16.dp, vertical = 11.dp)
            ) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text("${cust?.name ?: ""} · ${item.product}", fontSize = 17.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                    Spacer(Modifier.width(8.dp))
                    Badge(badge.first, badge.second, badge.third)
                    Spacer(Modifier.weight(1f))
                    Text(item.id, fontSize = 12.sp, color = WmsColors.Muted)
                }
                Spacer(Modifier.height(3.dp))
                Text(
                    "${item.ctns} 箱 / ${Warehouse.num(item.cbm)} 方 · " +
                        (item.mark.ifBlank { "无唛头" }) +
                        Warehouse.markOf(item.custId, item.mark)?.let { "（${it.text.lineSequence().first()}）" }.orEmpty() +
                        " · 实际库位 " + item.slot.replace(",", "、").ifBlank { "待定" } +
                        if (item.slotOver) "（超限）" else "",
                    fontSize = 14.sp, color = WmsColors.Dim
                )
                Spacer(Modifier.height(7.dp))
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text("${item.inDate} · ${item.by.ifBlank { vm.data.device.no }}", fontSize = 12.sp, color = WmsColors.Muted)
                    Spacer(Modifier.weight(1f))
                    if (canEdit) {
                        SoftButton("修改", { vm.openEditIn(item.id) }, bg = WmsColors.BrandSoft, fg = WmsColors.Brand, fontSize = 13)
                        Spacer(Modifier.width(8.dp))
                    }
                    if (canDel) {
                        SoftButton("删除", { vm.openDeleteIn(item.id) }, bg = WmsColors.DangerSoft, fg = WmsColors.Danger, fontSize = 13)
                    }
                    if (!canEdit && !canDel) {
                        Text(
                            if (item.status == "void") "已作废" else "仅当日可改",
                            fontSize = 12.sp, color = WmsColors.Muted
                        )
                    }
                }
            }
        }
        Text(
            "修改只保留原单号、不留废单；删除需管理员密码，删除后库位占用同步释放。已出库或已有出库记录的单据不能改数量，需先作出库作废。",
            fontSize = 12.5.sp, color = WmsColors.Muted, lineHeight = 19.sp
        )
    }
}

@Composable
fun EditInScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val item = vm.inventoryOf(ui.editId) ?: return
    val cust = Warehouse.customer(item.custId) ?: return
    val wh = item.wh
    val slots = vm.data.slots.filter { it.wh == wh }
    val marks = Warehouse.MARKS[item.custId] ?: emptyList()

    Column(
        Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        BackButton { vm.go(Page.RECENT) }
        Column {
            KTitle("修改入库单")
            KSub("${item.id} · ${cust.name} · ${item.product}")
        }
        Row(Modifier.weight(1f).fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(20.dp)) {
            Column(
                Modifier.weight(1f).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    QuantityField("箱数", ui.ctns, ui.field == "ctns", { vm.setInputField("ctns") }, Modifier.weight(1f))
                    QuantityField("体积（方）", ui.cbm, ui.field == "cbm", { vm.setInputField("cbm") }, Modifier.weight(1f))
                }
                if (marks.isNotEmpty()) {
                    Column {
                        Text("唛头", fontSize = 12.sp, fontWeight = FontWeight.Bold, color = WmsColors.Muted)
                        Spacer(Modifier.height(5.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                            marks.forEach { m ->
                                val on = ui.mark == m.no
                                Box(
                                    Modifier
                                        .weight(1f)
                                        .height(40.dp)
                                        .background(if (on) WmsColors.BrandSoft else Color.White, RoundedCornerShape(11.dp))
                                        .border(2.dp, if (on) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(11.dp))
                                        .clickable { vm.setMark(m.no) }
                                        .padding(horizontal = 10.dp),
                                    contentAlignment = Alignment.CenterStart
                                ) {
                                    Text(
                                        m.no, fontSize = 14.sp, fontWeight = FontWeight.ExtraBold,
                                        color = if (on) WmsColors.Brand else WmsColors.Ink
                                    )
                                }
                            }
                        }
                    }
                }
                Column {
                    Text("实际库位（可多选）", fontSize = 12.sp, fontWeight = FontWeight.Bold, color = WmsColors.Muted)
                    Spacer(Modifier.height(5.dp))
                    slots.chunked(2).forEach { row ->
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            row.forEach { s ->
                                val on = ui.editSlots.contains(s.code)
                                Row(
                                    Modifier
                                        .weight(1f)
                                        .background(if (on) WmsColors.BrandSoft else Color.White, RoundedCornerShape(10.dp))
                                        .border(1.dp, if (on) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(10.dp))
                                        .clickable { vm.toggleEditSlot(s.code) }
                                        .padding(horizontal = 6.dp, vertical = 3.dp),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Checkbox(
                                        checked = on,
                                        onCheckedChange = null,
                                        colors = CheckboxDefaults.colors(checkedColor = WmsColors.Brand)
                                    )
                                    Text("${s.code} · ${s.shelf()}", fontSize = 12.5.sp, color = WmsColors.Ink, maxLines = 1)
                                }
                            }
                            repeat(2 - row.size) { Spacer(Modifier.weight(1f)) }
                        }
                        Spacer(Modifier.height(6.dp))
                    }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(
                            checked = ui.editPending,
                            onCheckedChange = { vm.setEditPending(it) },
                            colors = CheckboxDefaults.colors(checkedColor = WmsColors.Brand)
                        )
                        Text("暂不确定库位，稍后补录", fontSize = 13.sp, color = WmsColors.Ink)
                    }
                }
                Text(
                    "保存时按修改后的箱数、体积与实际库位重算占用。若容量超限，会标记并保留，不自动改到其他库位。",
                    fontSize = 12.5.sp, color = WmsColors.Muted, lineHeight = 19.sp
                )
                PrimaryButton("保存修改", { vm.saveEditIn() }, height = 56, fontSize = 18)
            }
            NumberKeypad(
                Modifier.width(320.dp),
                withDot = true,
                onKey = { vm.keyDigit(it) }
            )
        }
    }
}
