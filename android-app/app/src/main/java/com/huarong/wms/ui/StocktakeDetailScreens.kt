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
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.Page
import com.huarong.wms.StResult
import com.huarong.wms.WmsViewModel
import com.huarong.wms.confirmStQty
import com.huarong.wms.data.Warehouse
import com.huarong.wms.pickStSlot
import com.huarong.wms.setStBadType
import com.huarong.wms.setStQtyField
import com.huarong.wms.stKey

@Composable
fun StocktakeTypeScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val key = ui.stBadId ?: return
    val parts = key.split("|")
    val item = vm.inventoryOf(parts[0]) ?: return
    val code = parts.getOrElse(1) { "" }
    val cell = Warehouse.cellsOf(item).firstOrNull { it.code == code }
    val cust = Warehouse.customer(item.custId)

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        BackButton { vm.go(Page.STOCKTAKE) }
        Column {
            KTitle("哪里不符？")
            KSub("${item.id} · ${cust?.name ?: ""} · 库位 $code")
        }
        SummaryCard {
            SummaryRow("本库位系统数量", "${cell?.ctns ?: 0} 箱 / ${String.format("%.1f", cell?.cbm ?: 0.0)} 方")
            SummaryRow("批次合计", "${item.ctns} 箱 / ${String.format("%.1f", item.cbm)} 方")
        }
        BigChoice("数量不符", "录入本库位实盘箱数", WmsColors.Brand) { vm.setStBadType(key, "qty") }
        BigChoice("位置不符", "这批货实际在哪个库位", WmsColors.Accent) { vm.setStBadType(key, "slot") }
    }
}

@Composable
private fun BigChoice(title: String, sub: String, color: Color, onClick: () -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .height(110.dp)
            .background(color, RoundedCornerShape(16.dp))
            .clickable { onClick() }
            .padding(horizontal = 20.dp),
        verticalArrangement = Arrangement.Center
    ) {
        Text(title, fontSize = 26.sp, fontWeight = FontWeight.ExtraBold, color = Color.White)
        Text(sub, fontSize = 16.sp, color = Color.White.copy(alpha = 0.88f))
    }
}

@Composable
fun StocktakeQtyScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val key = ui.stQtyId ?: return
    val parts = key.split("|")
    val item = vm.inventoryOf(parts[0]) ?: return
    val code = parts.getOrElse(1) { "" }
    val cell = Warehouse.cellsOf(item).firstOrNull { it.code == code }
    val cust = Warehouse.customer(item.custId)
    val f = ui.stQtyField

    Column(
        Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        BackButton { vm.go(Page.STOCKTAKE) }
        Column {
            KTitle("录入实盘数")
            KSub("${item.id} · ${cust?.name ?: ""} · 库位 $code")
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                SummaryCard {
                    SummaryRow("本库位系统", "${cell?.ctns ?: 0} 箱 / ${String.format("%.1f", cell?.cbm ?: 0.0)} 方")
                    SummaryRow("批次合计", "${item.ctns} 箱 / ${String.format("%.1f", item.cbm)} 方")
                }
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    QuantityField("实盘箱数", ui.stQtyStr, f == "ctns", { vm.setStQtyField("ctns") }, Modifier.weight(1f))
                    QuantityField("实盘方数", ui.stCbmStr, f == "cbm", { vm.setStQtyField("cbm") }, Modifier.weight(1f))
                }
                Text("箱数与方数分别录入、互不换算，点输入框切换键盘。", fontSize = 13.sp, color = WmsColors.Muted)
            }
            NumberKeypad(
                Modifier.width(320.dp),
                withDot = f == "cbm",
                onKey = { vm.stKey(it) },
                wideText = "确认 ${ui.stQtyStr.ifBlank { "0" }} 箱 / ${ui.stCbmStr.ifBlank { "0" }} 方",
                onWide = { vm.confirmStQty() }
            )
        }
    }
}

@Composable
fun StocktakeSlotScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val key = ui.stSlotId ?: return
    val parts = key.split("|")
    val item = vm.inventoryOf(parts[0]) ?: return
    val cur = parts.getOrElse(1) { "" }
    val cell = Warehouse.cellsOf(item).firstOrNull { it.code == cur }
    val cust = Warehouse.customer(item.custId)
    val wh = vm.data.device.wh ?: ""
    val list = vm.data.slots.filter { it.wh == wh }

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        BackButton { vm.go(Page.STOCKTAKE) }
        Column {
            KTitle("选择实际库位")
            KSub("${item.id} · ${cust?.name ?: ""} · 系统记 $cur 的 ${cell?.ctns ?: 0} 箱实际在哪")
        }
        if (list.isEmpty()) {
            Text("本仓暂无可用库位", fontSize = 13.sp, color = WmsColors.Muted)
        } else {
            list.chunked(3).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    row.forEach { s ->
                        val on = s.code == cur
                        Column(
                            Modifier
                                .weight(1f)
                                .height(84.dp)
                                .background(if (on) WmsColors.BrandSoft else Color.White, RoundedCornerShape(14.dp))
                                .border(2.dp, if (on) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(14.dp))
                                .clickable { vm.pickStSlot(s.code) }
                                .padding(vertical = 10.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.Center
                        ) {
                            Text(s.code, fontSize = 21.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                            Text(
                                (if (on) "当前库位 · " else "") + s.shelf(),
                                fontSize = 12.sp, color = WmsColors.Dim
                            )
                        }
                    }
                    repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
        Text("只转移这 ${cell?.ctns ?: 0} 箱的库位占用，同批次其他库位不受影响。", fontSize = 13.sp, color = WmsColors.Muted)
    }
}

@Composable
fun StocktakeOkScreen(vm: WmsViewModel) {
    val r: StResult = vm.ui.lastSt ?: StResult("", "", "", 0, 0)
    OkPage(
        if (r.bad > 0) "!" else "✓",
        "盘点已提交",
        Warehouse.whName(r.wh) + " · 共 " + r.n + " 项" +
            if (r.bad > 0) "，${r.bad} 项差异已提交" else "，全部正常",
        "本仓已解锁出库，办公室可在后台查看盘点记录",
        if (r.bad > 0) WmsColors.Warning else WmsColors.Success
    )
}
