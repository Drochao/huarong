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
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.Fmt
import com.huarong.wms.data.StockRow

@Composable
fun StockScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val stock = ui.stock
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BackButton { vm.goHome() }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                KTitle("库存")
                KSub("仓库 ${vm.currentWarehouse?.name ?: "—"} · 只读")
            }
            SoftButton(if (ui.stockBusy) "刷新中…" else "刷新", { vm.refreshStock() }, fontSize = 13)
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("切换仓库", fontSize = 12.5.sp, color = WmsColors.Muted)
            Spacer(Modifier.width(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                ui.warehouses.forEach { wh ->
                    val on = wh.id == ui.warehouseId
                    Box(
                        Modifier
                            .background(if (on) WmsColors.Brand else Color.White, RoundedCornerShape(20.dp))
                            .border(1.dp, if (on) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(20.dp))
                            .padding(horizontal = 12.dp, vertical = 6.dp)
                            .clickable { vm.selectWarehouse(wh.id); vm.refreshStock() }
                    ) {
                        Text(
                            wh.code, fontSize = 12.5.sp, fontWeight = FontWeight.Bold,
                            color = if (on) Color.White else WmsColors.Dim
                        )
                    }
                }
            }
        }
        if (stock != null) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
                Metric("在库批次", stock.summary.batches.toString(), Modifier.weight(1f))
                Metric("箱数", stock.summary.totalBoxes.toString(), Modifier.weight(1f))
                Metric("体积", Fmt.num(stock.summary.totalCbm) + " 方", Modifier.weight(1f))
                Metric("重量", Fmt.num(stock.summary.totalWeightTon) + " 吨", Modifier.weight(1f))
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier
                    .weight(1f)
                    .background(Color.White, RoundedCornerShape(10.dp))
                    .border(2.dp, WmsColors.Line, RoundedCornerShape(10.dp))
                    .padding(horizontal = 14.dp, vertical = 12.dp)
            ) {
                BasicTextField(
                    value = ui.stockKeyword,
                    onValueChange = vm::onStockKeywordChange,
                    singleLine = true,
                    textStyle = TextStyle(fontSize = 15.sp, color = WmsColors.Ink),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Text),
                    decorationBox = { inner ->
                        Box {
                            if (ui.stockKeyword.isEmpty()) {
                                Text("搜索批次 / 柜号 / 唛头 / 客户 / 品名", fontSize = 14.sp, color = WmsColors.Muted)
                            }
                            inner()
                        }
                    }
                )
            }
            PrimaryButton("查询", { vm.refreshStock() }, Modifier.width(110.dp), height = 46, fontSize = 15)
        }
        ErrorBanner(ui.loadError.ifBlank { null }, onRetry = { vm.refreshStock() })
        if (ui.stockBusy) {
            Text("正在读取库存…", fontSize = 13.sp, color = WmsColors.Muted)
        }
        val items = stock?.items.orEmpty()
        if (!ui.stockBusy && items.isEmpty()) {
            EmptyHint("本仓库暂无在库批次")
        }
        items.forEach { row -> StockRowCard(row, ui.today) }
        if (items.isNotEmpty()) {
            Text(
                "共 ${stock?.total ?: items.size} 笔在库 · 显示 ${items.size} 笔",
                fontSize = 12.sp, color = WmsColors.Muted
            )
        }
    }
}

@Composable
private fun Metric(label: String, value: String, modifier: Modifier) {
    Column(
        modifier
            .background(Color.White, RoundedCornerShape(12.dp))
            .border(1.dp, WmsColors.Line, RoundedCornerShape(12.dp))
            .padding(horizontal = 14.dp, vertical = 10.dp)
    ) {
        Text(label, fontSize = 11.5.sp, color = WmsColors.Muted)
        Text(value, fontSize = 20.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Ink)
    }
}

@Composable
private fun StockRowCard(row: StockRow, today: String) {
    val days = Fmt.daysBetween(row.inboundAt, today)
    val charge = Fmt.chargeDays(days, row.freeDays)
    Column(
        Modifier
            .fillMaxWidth()
            .background(Color.White, RoundedCornerShape(12.dp))
            .border(1.dp, WmsColors.Line, RoundedCornerShape(12.dp))
            .padding(horizontal = 16.dp, vertical = 11.dp)
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(row.batchNo, fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Brand)
            Spacer(Modifier.width(8.dp))
            if (row.slotPending == 1) {
                Badge("库位待定", WmsColors.WarningSoft, WmsColors.Warning)
                Spacer(Modifier.width(8.dp))
            }
            Text(row.customerName, fontSize = 13.sp, color = WmsColors.Dim, modifier = Modifier.weight(1f), maxLines = 1)
            Text("$charge 天计费", fontSize = 12.5.sp, fontWeight = FontWeight.Bold, color = WmsColors.Brand)
        }
        Spacer(Modifier.height(4.dp))
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(
                "${row.productName} · 库位 ${row.slotLabel} · 柜号 ${row.containerNo.ifBlank { "—" }}" +
                    if (row.markNo.isNotBlank()) " · 唛头 ${row.markNo}" else "",
                fontSize = 12.5.sp, color = WmsColors.Dim, modifier = Modifier.weight(1f), maxLines = 1
            )
            Text(
                "${row.remainingBoxes} 箱 / ${Fmt.num(row.remainingCbm)} 方 / ${Fmt.num(row.remainingWeightTon)} 吨",
                fontSize = 12.5.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink
            )
        }
        Spacer(Modifier.height(2.dp))
        Text(
            "进仓 ${row.inboundAt} · 在库 $days 天 · 免租 ${row.freeDays} 天 · ¥${String.format("%.2f", row.unitPrice)}/${if (row.billingUnit == "ton_day") "吨" else "方"}/天",
            fontSize = 11.5.sp, color = WmsColors.Muted
        )
    }
}
