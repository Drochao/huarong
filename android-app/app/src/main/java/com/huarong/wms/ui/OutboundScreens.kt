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
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.Fmt

@Composable
fun OutCustScreen(vm: WmsViewModel) {
    val ui = vm.ui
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
                KTitle("出库 · 选择客户")
                KSub("步骤 1 / 3 · 只列出本仓在库批次")
            }
        }
        CustomerGrid(ui.customers.filter { it.status == "active" }, vm::pickOutCustomer)
        if (ui.customers.isEmpty()) EmptyHint("没有可用客户")
    }
}

@Composable
fun OutListScreen(vm: WmsViewModel) {
    val ui = vm.ui
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BackButton { vm.go(Page.OUT_CUST) }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                KTitle("选择货物")
                KSub("${vm.customerOf(ui.outCustId)?.name ?: "—"} · 步骤 2 / 3")
            }
            SoftButton("刷新", { ui.outCustId?.let { vm.pickOutCustomer(it) } }, fontSize = 13)
        }
        if (ui.stockBusy) Text("正在读取在库批次…", fontSize = 13.sp, color = WmsColors.Muted)
        if (!ui.stockBusy && ui.outRows.isEmpty()) EmptyHint("该客户在本仓没有在库批次")
        ui.outRows.forEach { row ->
            Row(
                Modifier
                    .fillMaxWidth()
                    .background(Color.White, RoundedCornerShape(12.dp))
                    .border(2.dp, WmsColors.Line, RoundedCornerShape(12.dp))
                    .clickable { vm.pickOutBatch(row) }
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(Modifier.weight(1f)) {
                    Text(row.batchNo, fontSize = 15.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Brand)
                    Text(
                        "${row.productName} · 库位 ${row.slotLabel} · 柜号 ${row.containerNo.ifBlank { "—" }}" +
                            if (row.markNo.isNotBlank()) " · 唛头 ${row.markNo}" else "",
                        fontSize = 12.5.sp, color = WmsColors.Dim, maxLines = 1
                    )
                }
                Column(horizontalAlignment = Alignment.End) {
                    Text("${row.remainingBoxes} 箱", fontSize = 16.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Ink)
                    Text("${Fmt.num(row.remainingCbm)} 方 · 进仓 ${row.inboundAt.takeLast(5)}", fontSize = 11.5.sp, color = WmsColors.Muted)
                }
            }
        }
    }
}

@Composable
fun OutConfirmScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val row = ui.focusBatch ?: return
    val cbm = ui.outCbm.toDoubleOrNull() ?: 0.0
    val boxes = ui.outCtns.toLongOrNull() ?: 0L
    val weight = if (row.billedByTon()) {
        cbm
    } else {
        Fmt.weightOf(vm.productOf(row.productId)?.density ?: 0.3, cbm)
    }
    val (chargeDays, rent) = Fmt.estimateRent(
        row.inboundAt, ui.today, row.freeDays, row.billingUnit, row.unitPrice, cbm, weight
    )
    val unpaid = ui.outUnpaidFees.sumOf { it.amount }
    val picked = vm.feeUnpaidTotal(ui.outFees)
    val pickedTotal = vm.feeTotal(ui.outFees)
    val receivable = Fmt.round2(rent + unpaid + picked)
    val part = boxes in 1 until row.remainingBoxes || (boxes > 0 && (cbm + 0.001 < row.remainingCbm))
    val restBoxes = (row.remainingBoxes - boxes).coerceAtLeast(0L)
    val restCbm = Fmt.round3((row.remainingCbm - cbm).coerceAtLeast(0.0))

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BackButton { vm.go(Page.OUT_LIST) }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                KTitle("出库 · 确认")
                KSub("步骤 3 / 3 · ${row.batchNo} · ${row.customerName}")
            }
            SoftButton("全部出库", { vm.allOut() }, fontSize = 13)
        }
        SummaryCard {
            SummaryRow("唛头", row.markNo.ifBlank { "无唛头" })
            SummaryRow("品名", row.productName)
            SummaryRow("库位", row.slotLabel)
            SummaryRow("在库", "${row.remainingBoxes} 箱 · ${Fmt.num(row.remainingCbm)} 方")
            SummaryRow("进仓日期", "${row.inboundAt} · 免租 ${row.freeDays} 天")
        }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.fillMaxWidth()) {
            QuantityField("出库箱数", ui.outCtns, ui.field == "outCtns", { vm.setInputField("outCtns") }, Modifier.weight(1f))
            QuantityField("出库体积 m³", ui.outCbm, ui.field == "outCbm", { vm.setInputField("outCbm") }, Modifier.weight(1f))
        }
        Text(
            if (part) "部分出库：剩余 $restBoxes 箱 / ${Fmt.num(restCbm)} 方退回库存，按原批次继续计租"
            else "整批出库：出库后该批次关闭",
            fontSize = 12.5.sp, fontWeight = FontWeight.Bold,
            color = if (part) WmsColors.Warning else WmsColors.Muted
        )
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.fillMaxWidth()) {
            NumberKeypad(
                Modifier.weight(1f),
                withDot = true,
                onKey = vm::outKeyDigit,
                wideText = "切换箱数/体积",
                onWide = { vm.setInputField(if (ui.field == "outCbm") "outCtns" else "outCbm") }
            )
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("仓租（预估，以后台为准）", fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Dim)
                SummaryCard {
                    SummaryRow("在库天数", "${Fmt.daysBetween(row.inboundAt, ui.today)} 天")
                    SummaryRow("计费天数", "$chargeDays 天")
                    SummaryRow("单价", "¥${Fmt.num(row.unitPrice)}/${if (row.billingUnit == "ton_day") "吨" else "方"}/天")
                    SummaryRow("本次仓租", Fmt.money(rent))
                }
                Text("现场杂费", fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Dim)
                FeeListEditor(
                    fees = ui.outFees,
                    pickedCount = vm.feePickedCount(ui.outFees),
                    total = pickedTotal,
                    unpaid = picked,
                    onToggle = vm::toggleOutFee,
                    onAmount = vm::setOutFeeAmount,
                    onPaid = vm::toggleOutFeePaid,
                    onRemove = vm::removeOutFee
                )
            }
        }
        if (ui.outUnpaidFees.isNotEmpty()) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .background(WmsColors.WarningSoft, RoundedCornerShape(11.dp))
                    .border(1.dp, WmsColors.Warning, RoundedCornerShape(11.dp))
                    .padding(horizontal = 14.dp, vertical = 10.dp)
            ) {
                Text("未付杂费 ${ui.outUnpaidFees.size} 笔 · ${Fmt.money(unpaid)}（本次出库一并结清）", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = WmsColors.Warning)
                ui.outUnpaidFees.take(3).forEach { fee ->
                    Text("· ${fee.item} ${Fmt.money(fee.amount)}（${fee.feeDate}）", fontSize = 11.5.sp, color = WmsColors.Dim)
                }
            }
        }
        Row(
            Modifier
                .fillMaxWidth()
                .background(WmsColors.BrandSoft, RoundedCornerShape(12.dp))
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("应收合计", fontSize = 15.sp, fontWeight = FontWeight.Bold, color = WmsColors.Dim, modifier = Modifier.weight(1f))
            Text(
                "仓租 ${Fmt.money(rent)} + 未付杂费 ${Fmt.money(unpaid + picked)}",
                fontSize = 12.5.sp, color = WmsColors.Dim
            )
            Spacer(Modifier.width(12.dp))
            Text(Fmt.money(receivable), fontSize = 26.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Brand)
        }
        if (boxes > row.remainingBoxes || cbm > row.remainingCbm) {
            ErrorBanner("出库数量不能超过剩余 ${row.remainingBoxes} 箱 / ${Fmt.num(row.remainingCbm)} 方")
        }
        PrimaryButton(
            if (ui.outBusy) "提交中…"
            else (if (part) "确认部分出库" else "确认出库") + " · 应收 ${Fmt.money(receivable)}",
            { vm.submitOutbound() },
            height = 62,
            enabled = !ui.outBusy && boxes in 1..row.remainingBoxes && cbm > 0.0 && cbm <= row.remainingCbm
        )
    }
}

private fun com.huarong.wms.data.StockRow.billedByTon(): Boolean = billingUnit == "ton_day"

@Composable
fun OutOkScreen(vm: WmsViewModel) {
    val out = vm.ui.lastOut
    val partial = out?.isPartial == 1
    OkPage(
        mark = "✓",
        title = if (partial) "已部分出库" else "出库完成",
        line1 = out?.let { "${it.outNo} · ${it.customerName}" } ?: "已出库",
        line2 = out?.let {
            "${it.productName} · ${it.boxes} 箱 · 仓租 ${Fmt.money(it.rent)} · 库位 ${it.slotCodes.ifBlank { it.slotCode }}" +
                if (partial) " · 剩余按原批次继续计租" else ""
        }
    )
    androidx.compose.runtime.LaunchedEffect(out?.id) { vm.autoHomeAfterSuccess(Page.OUT_OK) }
}
