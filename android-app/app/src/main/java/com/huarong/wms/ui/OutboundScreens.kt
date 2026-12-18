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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.Page
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.Warehouse
import com.huarong.wms.pickOutCustomer
import com.huarong.wms.pickOutItem

@Composable
fun OutCustScreen(vm: WmsViewModel) {
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        BackButton { vm.goHome() }
        Column {
            KTitle("哪家的货要出？")
            KSub("只显示 " + Warehouse.whName(vm.data.device.wh) + " 的在库货")
        }
        CustomerGrid(Warehouse.CUSTOMERS) { vm.pickOutCustomer(it) }
    }
}

@Composable
fun OutListScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val wh = vm.data.device.wh
    val cust = Warehouse.customer(ui.custId ?: -1) ?: return
    val rows = vm.data.inventory
        .filter { it.custId == cust.id && it.status == "in" && it.wh == wh }
        .sortedBy { it.inDate }

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        BackButton { vm.go(Page.OUT_CUST) }
        Column {
            KTitle("出哪一笔？")
            KSub("${cust.name} · ${Warehouse.whName(wh)} 在库 ${rows.size} 笔")
        }
        if (rows.isEmpty()) {
            Column(
                Modifier.fillMaxWidth().padding(top = 40.dp),
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                Text("📭", fontSize = 54.sp)
                Text("本仓库暂无在库货物", fontSize = 17.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                Spacer(Modifier.height(4.dp))
                Text("货在别的仓，得去那台设备上出。", fontSize = 13.5.sp, color = WmsColors.Muted)
                Spacer(Modifier.height(14.dp))
                SoftButton("返回首页", { vm.goHome() })
            }
        } else {
            rows.chunked(2).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    row.forEach { item ->
                        val k = Warehouse.calc(item, null, ui.today)
                        Column(
                            Modifier
                                .weight(1f)
                                .background(Color.White, RoundedCornerShape(13.dp))
                                .border(2.dp, WmsColors.Line, RoundedCornerShape(13.dp))
                                .clickable { vm.pickOutItem(item.id) }
                                .padding(horizontal = 16.dp, vertical = 13.dp)
                        ) {
                            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                                Text(item.product, fontSize = 17.5.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                                Spacer(Modifier.weight(1f))
                                Text("${k.days} 天", fontSize = 15.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Brand)
                            }
                            Spacer(Modifier.height(5.dp))
                            Row(Modifier.fillMaxWidth()) {
                                Text(
                                    "进仓 ${item.inDate} · ${item.mark.ifBlank { "—" }} · " +
                                        (if (item.slot.isNotBlank()) item.slot.replace(",", "、") + " 位" else "库位—"),
                                    fontSize = 13.sp, color = WmsColors.Dim, modifier = Modifier.weight(1f), maxLines = 1
                                )
                                Text(
                                    "${item.ctns} 箱 / ${Warehouse.num(item.cbm)} 方",
                                    fontSize = 13.sp, color = WmsColors.Dim
                                )
                            }
                        }
                    }
                    if (row.size == 1) Spacer(Modifier.weight(1f))
                }
            }
        }
    }
}

@Composable
fun OutOkScreen(vm: WmsViewModel) {
    val o = vm.ui.lastOut
    if (o == null) {
        OkPage("✓", "出库成功", "", null, if (vm.ui.offline) WmsColors.Warning else WmsColors.Success)
        return
    }
    val cust = Warehouse.customer(o.custId)
    val line1 = Warehouse.whName(o.wh) + " · " + (cust?.name ?: "") + " · ${o.product} · 出 ${o.ctns} 箱 / ${Warehouse.num(o.cbm)} 方"
    val line2 = buildString {
        append("应收 " + Warehouse.money(o.total))
        append("（仓租 " + Warehouse.money(o.rent))
        if (o.settledN > 0) append(" + 未付杂费 ${o.settledN} 笔 " + Warehouse.money(o.settledAmt))
        append("）")
        if (o.part) append(" · 余 ${o.restCtns} 箱 / ${Warehouse.num(o.restCbm)} 方继续计租")
    }
    OkPage(
        "✓",
        if (o.part) "已部分出库" else "出库成功",
        line1, line2,
        if (vm.ui.offline) WmsColors.Warning else WmsColors.Success
    )
}
