package com.huarong.wms.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.Page
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.Fmt
import com.huarong.wms.data.StockRow

@Composable
fun OutCustScreen(vm: WmsViewModel) {
    val ui = vm.ui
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
            KSub("客户来自后台 · 只列出当前仓库的在库货")
        }
        if (ui.customers.isEmpty()) {
            EmptyHint("暂无客户档案")
        } else {
            CustomerGrid(ui.customers.filter { it.status == "active" }) { vm.pickOutCustomer(it) }
        }
    }
}

@Composable
fun OutListScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val customer = vm.customerOf(ui.outCustId) ?: run {
        LaunchedEffect(Unit) { vm.go(Page.OUT_CUST) }
        return
    }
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
            KSub("${customer.name} · ${vm.currentWarehouse?.name ?: "—"} 在库 ${ui.outRows.size} 笔 · 来自 /api/v1/stock")
        }
        if (ui.stockBusy) {
            Text("正在读取在库批次…", fontSize = 13.sp, color = WmsColors.Muted)
        }
        if (!ui.stockBusy && ui.outRows.isEmpty()) {
            EmptyHint("本仓库暂无该客户的在库货物")
            SoftButton("返回首页", { vm.goHome() })
        }
        ui.outRows.forEach { item ->
            BatchCard(vm, item, Modifier.fillMaxWidth())
        }
    }
}

@Composable
private fun BatchCard(vm: WmsViewModel, item: StockRow, modifier: Modifier) {
    val today = vm.ui.today
    val days = Fmt.daysBetween(item.inboundAt, today)
    val charge = Fmt.chargeDays(days, item.freeDays)
    val rent = Fmt.round2(
        charge * (if (item.billingUnit == "ton_day") item.remainingWeightTon else item.remainingCbm) * item.unitPrice
    )
    Column(
        modifier
            .background(Color.White, RoundedCornerShape(13.dp))
            .border(2.dp, WmsColors.Line, RoundedCornerShape(13.dp))
            .clickable { vm.pickOutBatch(item) }
            .padding(horizontal = 16.dp, vertical = 12.dp)
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(item.productName, fontSize = 17.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
            Spacer(Modifier.weight(1f))
            Text("$charge 天计费", fontSize = 13.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Brand)
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "${item.batchNo} · ${item.slotCode} · ${item.containerNo.ifBlank { "无柜号" }}",
            fontSize = 12.sp, color = WmsColors.Dim, maxLines = 1
        )
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(
                "在库 ${item.remainingBoxes} 箱 / ${Fmt.num(item.remainingCbm)} 方 · ${item.inboundAt}",
                fontSize = 12.5.sp, color = WmsColors.Dim, modifier = Modifier.weight(1f)
            )
            Text("约 ${Fmt.money(rent)}", fontSize = 12.5.sp, fontWeight = FontWeight.Bold, color = WmsColors.Brand)
        }
    }
}

@Composable
fun OutConfirmScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val row = ui.focusBatch ?: run {
        LaunchedEffect(Unit) { vm.go(Page.OUT_LIST) }
        return
    }
    val boxes = ui.outCtns.toLongOrNull() ?: row.remainingBoxes
    val cbm = ui.outCbm.toDoubleOrNull() ?: row.remainingCbm
    val days = Fmt.daysBetween(row.inboundAt, ui.outDate)
    val charge = Fmt.chargeDays(days, row.freeDays)
    val estimated = Fmt.round2(
        charge * (if (row.billingUnit == "ton_day") row.remainingWeightTon * (cbm / row.remainingCbm.coerceAtLeast(0.001)) else cbm) * row.unitPrice
    )
    val partial = boxes < row.remainingBoxes || cbm < row.remainingCbm

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 22.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BackButton { vm.go(Page.OUT_LIST) }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                KTitle("确认出库")
                KSub("${row.customerName} · ${row.productName} · ${row.batchNo} · ${row.warehouseCode}")
            }
        }
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val wide = maxWidth >= 760.dp
            if (wide) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    OutSummaryColumn(
                        vm, row, cbm, days, charge, estimated, partial, Modifier.weight(1f)
                    )
                    OutActionColumn(vm, row, boxes, cbm, partial, Modifier.width(340.dp))
                }
            } else {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutSummaryColumn(
                        vm, row, cbm, days, charge, estimated, partial, Modifier.fillMaxWidth()
                    )
                    OutActionColumn(vm, row, boxes, cbm, partial, Modifier.fillMaxWidth())
                }
            }
        }
        ErrorBanner(ui.loadError.ifBlank { null })
    }
}

@Composable
private fun OutSummaryColumn(
    vm: WmsViewModel,
    row: StockRow,
    cbm: Double,
    days: Int,
    charge: Int,
    estimated: Double,
    partial: Boolean,
    modifier: Modifier
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SummaryCard {
            SummaryRow("库位", row.slotCode)
            SummaryRow("进仓日期", row.inboundAt)
            SummaryRow("在库数量", "${row.remainingBoxes} 箱 / ${Fmt.num(row.remainingCbm)} 方", "余重 ${Fmt.num(row.remainingWeightTon)} 吨")
            SummaryRow("计费天数", "$charge 天", "在库 $days 天 − 免租 ${row.freeDays} 天")
            SummaryRow(
                "费率",
                "¥${String.format("%.2f", row.unitPrice)} / ${if (row.billingUnit == "ton_day") "吨" else "方"} / 天",
                "后台返回"
            )
        }
        Column(
            Modifier
                .fillMaxWidth()
                .background(WmsColors.BrandSoft, RoundedCornerShape(12.dp))
                .border(1.dp, WmsColors.BrandLine, RoundedCornerShape(12.dp))
                .padding(horizontal = 16.dp, vertical = 9.dp)
        ) {
            Text("本次仓租（预估）", fontSize = 12.5.sp, fontWeight = FontWeight.Bold, color = WmsColors.Brand)
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Bottom) {
                Text(Fmt.money(estimated), fontSize = 26.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Brand)
                Spacer(Modifier.weight(1f))
                Text("以提交后后台返回为准", fontSize = 11.5.sp, color = WmsColors.Muted)
            }
            Text(
                "$charge 天 × ${Fmt.num(cbm)} ${if (row.billingUnit == "ton_day") "吨" else "方"} × ¥${String.format("%.2f", row.unitPrice)}" +
                    if (partial) " · 部分出库，剩余继续计租" else "",
                fontSize = 11.5.sp, color = WmsColors.Muted
            )
        }
    }
}

@Composable
private fun OutActionColumn(
    vm: WmsViewModel,
    row: StockRow,
    boxes: Long,
    cbm: Double,
    partial: Boolean,
    modifier: Modifier
) {
    val ui = vm.ui
    Column(modifier, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Column(
            Modifier
                .fillMaxWidth()
                .background(WmsColors.ScreenBg, RoundedCornerShape(12.dp))
                .border(1.dp, WmsColors.Line, RoundedCornerShape(12.dp))
                .padding(horizontal = 14.dp, vertical = 11.dp)
        ) {
            Text("本次出库数量", fontSize = 12.sp, fontWeight = FontWeight.Bold, color = WmsColors.Muted)
            Text("箱数与方数分别填写，互不换算", fontSize = 10.5.sp, color = WmsColors.Muted)
            Spacer(Modifier.height(7.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                OutQtyInput("箱", ui.outCtns, KeyboardType.Number, Modifier.weight(1f)) { vm.setOutCtns(it) }
                OutQtyInput("方", ui.outCbm, KeyboardType.Decimal, Modifier.weight(1f)) { vm.setOutCbm(it) }
            }
            Spacer(Modifier.height(6.dp))
            Text(
                if (partial) "剩余 ${row.remainingBoxes - boxes} 箱 / ${Fmt.num(row.remainingCbm - cbm)} 方继续计租"
                else "整批出库，出库后该批次关闭",
                fontSize = 12.sp, fontWeight = FontWeight.SemiBold,
                color = if (partial) WmsColors.Warning else WmsColors.Dim
            )
            Spacer(Modifier.height(5.dp))
            SoftButton("整批出库", { vm.allOut() }, fontSize = 12)
        }
        PrimaryButton(
            if (ui.outBusy) "提交中…" else "🚚 确认出库" + if (partial) "（部分）" else "",
            { vm.submitOutbound() },
            enabled = !ui.outBusy,
            height = 66,
            fontSize = 19
        )
    }
}

@Composable
private fun OutQtyInput(
    unit: String,
    value: String,
    keyboardType: KeyboardType,
    modifier: Modifier,
    onChange: (String) -> Unit
) {
    Row(
        modifier
            .background(Color.White, RoundedCornerShape(10.dp))
            .border(2.dp, WmsColors.Line, RoundedCornerShape(10.dp))
            .padding(horizontal = 10.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        BasicTextField(
            value = value,
            onValueChange = onChange,
            modifier = Modifier.weight(1f),
            textStyle = TextStyle(
                fontSize = 22.sp, fontWeight = FontWeight.ExtraBold,
                color = WmsColors.Ink, textAlign = TextAlign.End
            ),
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = keyboardType)
        )
        Spacer(Modifier.width(4.dp))
        Text(unit, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Dim)
    }
}

@Composable
fun OutOkScreen(vm: WmsViewModel) {
    val out = vm.ui.lastOut
    LaunchedEffect(out?.id) { vm.autoHomeAfterSuccess(Page.OUT_OK) }
    if (out == null) {
        OkPage("✓", "出库成功", "", null)
        return
    }
    val line1 = "${out.warehouseCode} · ${out.customerName} · ${out.productName} · 出 ${out.boxes} 箱 / ${Fmt.num(out.volumeCbm)} 方"
    val line2 = buildString {
        append("单号 ${out.outNo} · 仓租 ${Fmt.money(out.rent)}（计费 ${out.chargeDays} 天）")
        if (out.isPartial == 1) append("\n部分出库，剩余量继续计租")
    }
    OkPage("✓", if (out.isPartial == 1) "已部分出库" else "出库成功", line1, line2)
}
