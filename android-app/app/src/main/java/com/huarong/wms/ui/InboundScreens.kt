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
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.FeeDraft
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.Fmt
import com.huarong.wms.data.Mark
import com.huarong.wms.data.Slot

@Composable
fun InCustScreen(vm: WmsViewModel) {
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
                KTitle("选择客户")
                KSub("步骤 1 / 4 · 入库" + if (ui.inBackfill) " · 补录" else "")
            }
        }
        CustomerGrid(ui.customers.filter { it.status == "active" }, vm::pickInCustomer)
        if (ui.customers.isEmpty()) EmptyHint("没有可用客户，请先在办公室后台维护")
    }
}

@Composable
fun InItemScreen(vm: WmsViewModel) {
    val ui = vm.ui
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BackButton { vm.go(com.huarong.wms.Page.IN_CUST) }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                KTitle("选择品名")
                KSub("${vm.customerOf(ui.inCustId)?.name ?: "—"} · 步骤 2 / 4")
            }
        }
        val products = ui.products.filter { it.status == "active" }
        products.chunked(2).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.fillMaxWidth()) {
                row.forEach { product ->
                    Column(
                        Modifier
                            .weight(1f)
                            .height(92.dp)
                            .background(Color.White, RoundedCornerShape(13.dp))
                            .border(2.dp, WmsColors.Line, RoundedCornerShape(13.dp))
                            .clickable { vm.pickInProduct(product.id) }
                            .padding(horizontal = 18.dp, vertical = 12.dp),
                        verticalArrangement = Arrangement.Center
                    ) {
                        Text(product.name, fontSize = 19.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                        Text(
                            "密度 ${Fmt.num(product.density)} · ${if (product.billingUnit == "ton_day") "按吨计租" else "按方计租"}",
                            fontSize = 12.5.sp, color = WmsColors.Dim
                        )
                    }
                }
                repeat(2 - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
        if (products.isEmpty()) EmptyHint("没有可用品名")
    }
}

/** 第 1 页：核对客户/品名/唛头/数量与现场杂费。 */
@Composable
fun InConfirmScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val customer = vm.customerOf(ui.inCustId)
    val product = vm.currentProduct
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BackButton { vm.go(com.huarong.wms.Page.IN_ITEM) }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                KTitle("入库 · 核对")
                KSub("步骤 3 / 4 · ${customer?.name ?: "—"} · ${product?.name ?: "—"}")
            }
            if (ui.inBackfill) Badge("补录", WmsColors.WarningSoft, WmsColors.Warning)
        }

        if (ui.inBackfill) {
            Column(Modifier.fillMaxWidth()) {
                Text("进仓日期（补录可选今天/昨天/前天）", fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Dim)
                Spacer(Modifier.height(6.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(0, 1, 2).forEach { offset ->
                        val date = DateUtil.addDays(ui.today, -offset)
                        val on = date == ui.inDate
                        // 相对日按日期差计算，不能写死「昨天」。
                        val daysAgo = DateUtil.daysBetween(ui.today, date)
                        val label = when (daysAgo) {
                            0 -> "今天"
                            1 -> "昨天"
                            2 -> "前天"
                            else -> "$daysAgo 天前"
                        }
                        Box(
                            Modifier
                                .background(if (on) WmsColors.Warning else Color.White, RoundedCornerShape(9.dp))
                                .border(1.dp, if (on) WmsColors.Warning else WmsColors.Line, RoundedCornerShape(9.dp))
                                .clickable { vm.setInDate(date) }
                                .padding(horizontal = 14.dp, vertical = 8.dp)
                        ) {
                            Text(
                                "$label ${date.takeLast(5)}",
                                fontSize = 13.sp, fontWeight = FontWeight.Bold,
                                color = if (on) Color.White else WmsColors.Dim
                            )
                        }
                    }
                }
            }
        }

        SectionLabel("唛头档案（点选带出短码与柜号，标签印客户原文）")
        val marks = ui.marks.filter { it.status == "active" }
        if (marks.isEmpty()) {
            Text("该客户暂无唛头档案，本单按「无唛头」录入", fontSize = 12.5.sp, color = WmsColors.Muted)
        }
        marks.chunked(3).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                row.forEach { mark -> MarkChip(mark, ui.markId == mark.id, Modifier.weight(1f)) { vm.pickMark(mark) } }
                repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
        // 唛头只能从档案点选，禁止手填绕过档案；柜号仍可手填。
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            Column(Modifier.weight(1f)) {
                Text("唛头（仅档案点选）", fontSize = 12.sp, color = WmsColors.Muted)
                Box(
                    Modifier
                        .fillMaxWidth()
                        .background(WmsColors.LineSoft, RoundedCornerShape(10.dp))
                        .padding(horizontal = 12.dp, vertical = 12.dp)
                ) {
                    Text(
                        ui.markNo.ifBlank { "未选唛头" },
                        fontSize = 14.sp,
                        fontWeight = if (ui.markNo.isBlank()) FontWeight.Normal else FontWeight.Bold,
                        color = if (ui.markNo.isBlank()) WmsColors.Muted else WmsColors.Ink
                    )
                }
            }
            LabeledField("柜号", ui.containerNo, vm::onContainerChange, Modifier.weight(1f), placeholder = "MSCU1234567")
        }

        SectionLabel("数量（触摸键盘录入）")
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.fillMaxWidth()) {
            QuantityField("箱数", ui.ctns, ui.field == "ctns", { vm.setInputField("ctns") }, Modifier.weight(1f))
            QuantityField("体积 m³", ui.cbm, ui.field == "cbm", { vm.setInputField("cbm") }, Modifier.weight(1f))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.fillMaxWidth()) {
            NumberKeypad(
                Modifier.weight(1.1f),
                withDot = ui.field == "cbm",
                onKey = vm::keyDigit
            )
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SummaryCard {
                    val cbm = ui.cbm.toDoubleOrNull() ?: 0.0
                    val weight = Fmt.weightOf(product?.density ?: 0.3, cbm)
                    SummaryRow("客户", customer?.name ?: "—")
                    SummaryRow("品名", product?.name ?: "—")
                    SummaryRow("估算重量", "${Fmt.num(weight)} 吨")
                    SummaryRow("计费方式", if ((vm.rateOf(ui.inCustId)?.billingUnit ?: "cbm_day") == "ton_day") "按吨/天" else "按方/天")
                }
                InFeeEditor(vm)
            }
        }

        PrimaryButton(
            if (ui.inBusy) "提交中…" else "下一步：确认库位",
            { vm.goInSlot() },
            height = 62,
            enabled = !ui.inBusy
        )
    }
}

/** 第 2 页：实际库位（可多选、可待定）。 */
@Composable
fun InSlotScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val cbm = ui.cbm.toDoubleOrNull() ?: 0.0
    val weight = Fmt.weightOf(vm.currentProduct?.density ?: 0.3, cbm)
    val recommended = Fmt.recommendSlot(ui.slots, cbm, weight)
    val plans = vm.inSlotPlans().associateBy { it.slot.id }
    val overflow = plans.values.filter { it.over }
    val pickedBoxes = ui.inSlotPicks.entries.sumOf { entry ->
        entry.value.toLongOrNull() ?: 0L
    }
    val totalBoxes = ui.ctns.toLongOrNull() ?: 0L
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BackButton { vm.go(com.huarong.wms.Page.IN_CONFIRM) }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                KTitle("确认库位")
                KSub("步骤 4 / 4 · 可多选库位分摊，也可先挂「待定」")
            }
        }
        if (recommended != null) {
            Row(
                Modifier
                    .fillMaxWidth()
                    .background(WmsColors.BrandSoft, RoundedCornerShape(12.dp))
                    .padding(horizontal = 16.dp, vertical = 11.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("推荐 ${recommended.code}", fontSize = 16.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Brand)
                Spacer(Modifier.width(10.dp))
                Text(
                    "剩余 ${Fmt.num(recommended.freeCbm)} 方 / ${Fmt.num(recommended.freeWeightTon)} 吨",
                    fontSize = 12.5.sp, color = WmsColors.Dim, modifier = Modifier.weight(1f)
                )
                SoftButton(if (ui.inSlotPicks.containsKey(recommended.id)) "已选" else "选它", {
                    if (!ui.inSlotPicks.containsKey(recommended.id)) vm.toggleInSlot(recommended.id)
                }, fontSize = 12)
            }
        } else {
            Row(
                Modifier
                    .fillMaxWidth()
                    .background(WmsColors.WarningSoft, RoundedCornerShape(12.dp))
                    .padding(horizontal = 16.dp, vertical = 11.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    "无可用库位，请选择「库位待定」或调整箱数/体积",
                    fontSize = 13.5.sp, fontWeight = FontWeight.Bold, color = WmsColors.Warning
                )
            }
        }
        ui.slots.chunked(3).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
                row.forEach { slot ->
                    val picked = ui.inSlotPicks.containsKey(slot.id)
                    val full = slot.freeCbm <= 0.001 || slot.freeWeightTon <= 0.001
                    // 选中会超容的库位直接红字 + 不可点；已选的超容由 VM 自动取消。
                    val over = if (picked) plans[slot.id]?.over == true
                    else vm.inSlotPlanIfAdded(slot.id)?.over == true
                    SlotPickCard(
                        slot = slot,
                        picked = picked,
                        boxes = ui.inSlotPicks[slot.id] ?: "",
                        disabled = ui.slotPending || over || (full && !picked),
                        over = over,
                        full = full,
                        modifier = Modifier.weight(1f),
                        onPick = { vm.toggleInSlot(slot.id) },
                        onBoxes = { vm.setInSlotBoxes(slot.id, it) }
                    )
                }
                repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
        if (overflow.isNotEmpty()) {
            ErrorBanner(
                "超出容量：${overflow.joinToString("、") { it.slot.code }}，" +
                    "红字库位不可提交，请改选库位或调整箱数分摊"
            )
        }
        Row(
            Modifier
                .fillMaxWidth()
                .background(if (ui.slotPending) WmsColors.WarningSoft else Color.White, RoundedCornerShape(12.dp))
                .border(2.dp, if (ui.slotPending) WmsColors.Warning else WmsColors.Line, RoundedCornerShape(12.dp))
                .clickable { vm.setSlotPending(!ui.slotPending) }
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("库位待定（先进库，稍后补录实际库位）", fontSize = 15.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink, modifier = Modifier.weight(1f))
            Text(if (ui.slotPending) "已选" else "点选", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = WmsColors.Warning)
        }
        Text(
            "已分摊 ${pickedBoxes} / ${totalBoxes} 箱" +
                if (pickedBoxes == 0L) " · 未填箱数时按库位平均分摊" else "",
            fontSize = 12.5.sp, color = WmsColors.Muted
        )
        ErrorBanner(ui.loadError.ifBlank { null })
        PrimaryButton(
            if (ui.inBusy) "提交中…" else if (overflow.isNotEmpty()) "有库位超出容量，不可提交" else "确认入库",
            { vm.submitInbound() },
            height = 62,
            enabled = !ui.inBusy && overflow.isEmpty() && (ui.slotPending || ui.inSlotPicks.isNotEmpty())
        )
    }
}

@Composable
fun InOkScreen(vm: WmsViewModel) {
    val batch = vm.ui.lastIn
    OkPage(
        mark = "✓",
        title = "入库完成",
        line1 = batch?.let { "${it.batchNo} · ${it.customerName}" } ?: "已入库",
        line2 = batch?.let { "${it.productName} · ${it.boxes} 箱 ${Fmt.num(it.volumeCbm)} 方 · 库位 ${it.slotLabel}" }
    )
    androidx.compose.runtime.LaunchedEffect(batch?.id) { vm.autoHomeAfterSuccess(com.huarong.wms.Page.IN_OK) }
}

@Composable
internal fun MarkChip(mark: Mark, selected: Boolean, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Column(
        modifier
            .background(if (selected) WmsColors.BrandSoft else Color.White, RoundedCornerShape(11.dp))
            .border(2.dp, if (selected) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(11.dp))
            .clickable { onClick() }
            .padding(horizontal = 12.dp, vertical = 9.dp)
    ) {
        Text(mark.shortCode, fontSize = 15.sp, fontWeight = FontWeight.ExtraBold, color = if (selected) WmsColors.Brand else WmsColors.Ink)
        // 短码只做内部索引，现场要能核对客户唛头原文。
        Text(
            mark.markText.lineSequence().firstOrNull().orEmpty().ifBlank { "—" },
            fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Dim, maxLines = 1
        )
        Text(
            listOf(mark.usageNote, mark.containerNo).filter { it.isNotBlank() }.joinToString(" · ").ifBlank { "—" },
            fontSize = 10.5.sp, color = WmsColors.Muted, maxLines = 1
        )
    }
}

@Composable
private fun SlotPickCard(
    slot: Slot,
    picked: Boolean,
    boxes: String,
    disabled: Boolean,
    over: Boolean,
    full: Boolean,
    modifier: Modifier = Modifier,
    onPick: () -> Unit,
    onBoxes: (String) -> Unit
) {
    val bg = when {
        over -> WmsColors.DangerSoft
        picked -> WmsColors.BrandSoft
        else -> Color.White
    }
    val line = when {
        over -> WmsColors.Danger
        picked -> WmsColors.Brand
        else -> WmsColors.Line
    }
    Column(
        modifier
            .background(bg, RoundedCornerShape(12.dp))
            .border(2.dp, line, RoundedCornerShape(12.dp))
            .clickable(enabled = !disabled) { onPick() }
            .padding(horizontal = 13.dp, vertical = 10.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                slot.code, fontSize = 16.sp, fontWeight = FontWeight.ExtraBold,
                color = if (over) WmsColors.Danger else WmsColors.Ink, modifier = Modifier.weight(1f)
            )
            when {
                over -> Badge("超出容量", WmsColors.DangerSoft, WmsColors.Danger)
                picked -> Badge("已选", WmsColors.Brand, Color.White)
                full -> Badge("已满", WmsColors.LineSoft, WmsColors.Muted)
            }
        }
        Text(
            "剩余 ${Fmt.num(slot.freeCbm)} 方 / ${Fmt.num(slot.freeWeightTon)} 吨" +
                if (full && !picked) " · 不可选" else "",
            fontSize = 11.5.sp, color = if (over) WmsColors.Danger else WmsColors.Dim
        )
        Spacer(Modifier.height(6.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("箱数", fontSize = 11.5.sp, color = WmsColors.Muted)
            Spacer(Modifier.width(6.dp))
            Box(
                Modifier
                    .width(66.dp)
                    .background(Color.White, RoundedCornerShape(7.dp))
                    .border(1.dp, WmsColors.Line, RoundedCornerShape(7.dp))
                    .padding(horizontal = 8.dp, vertical = 5.dp)
            ) {
                BasicTextField(
                    value = boxes,
                    onValueChange = onBoxes,
                    singleLine = true,
                    enabled = picked && !disabled,
                    textStyle = TextStyle(fontSize = 14.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink),
                    decorationBox = { inner ->
                        Box {
                            if (boxes.isEmpty()) Text("自动", fontSize = 13.sp, color = WmsColors.Muted)
                            inner()
                        }
                    }
                )
            }
        }
    }
}

@Composable
private fun SectionLabel(text: String) {
    Text(text, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Dim)
}

/** 现场杂费：点选常用项，可标已付/未付、删除；未付杂费出库时并入应收。 */
@Composable
fun FeeListEditor(
    fees: List<FeeDraft>,
    pickedCount: Int,
    total: Double,
    unpaid: Double,
    onToggle: (Int) -> Unit,
    onAmount: (Int, String) -> Unit,
    onPaid: (Int) -> Unit,
    onRemove: (Int) -> Unit
) {
    Column(verticalArrangement = Arrangement.spacedBy(7.dp)) {
        if (fees.isEmpty()) {
            Text("未选用杂费", fontSize = 12.5.sp, color = WmsColors.Muted)
        }
        fees.forEachIndexed { index, fee ->
            Row(
                Modifier
                    .fillMaxWidth()
                    .background(if (fee.picked) WmsColors.BrandSoft else Color.White, RoundedCornerShape(9.dp))
                    .border(1.dp, if (fee.picked) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(9.dp))
                    .clickable { onToggle(index) }
                    .padding(horizontal = 10.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(fee.item, fontSize = 13.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink, modifier = Modifier.weight(1f))
                Box(
                    Modifier
                        .width(68.dp)
                        .background(Color.White, RoundedCornerShape(7.dp))
                        .border(1.dp, WmsColors.Line, RoundedCornerShape(7.dp))
                        .padding(horizontal = 7.dp, vertical = 4.dp)
                ) {
                    BasicTextField(
                        value = fee.amount,
                        onValueChange = { onAmount(index, it) },
                        singleLine = true,
                        textStyle = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink),
                        decorationBox = { inner ->
                            Box {
                                if (fee.amount.isEmpty()) Text("金额", fontSize = 12.sp, color = WmsColors.Muted)
                                inner()
                            }
                        }
                    )
                }
                Spacer(Modifier.width(6.dp))
                Box(
                    Modifier
                        .background(
                            if (fee.paid) WmsColors.SuccessSoft else WmsColors.WarningSoft,
                            RoundedCornerShape(6.dp)
                        )
                        .clickable { onPaid(index) }
                        .padding(horizontal = 7.dp, vertical = 5.dp)
                ) {
                    Text(
                        if (fee.paid) "已付" else "未付",
                        fontSize = 11.5.sp, fontWeight = FontWeight.Bold,
                        color = if (fee.paid) WmsColors.Success else WmsColors.Warning
                    )
                }
                Box(
                    Modifier
                        .clickable { onRemove(index) }
                        .padding(horizontal = 5.dp, vertical = 4.dp)
                ) {
                    Text("×", fontSize = 17.sp, color = WmsColors.Muted)
                }
            }
        }
        if (pickedCount == 0) {
            Text(
                "未选杂费" + if (fees.isEmpty()) "" else "（点选左侧项目录入金额）",
                fontSize = 12.sp, fontWeight = FontWeight.Bold, color = WmsColors.Muted
            )
        } else {
            Text(
                "杂费合计 ${Fmt.money(total)}" +
                    if (unpaid > 0.0) " · 未付 ${Fmt.money(unpaid)}" else " · 全部已付",
                fontSize = 12.sp, fontWeight = FontWeight.Bold, color = WmsColors.Dim
            )
        }
    }
}

@Composable
private fun InFeeEditor(vm: WmsViewModel) {
    val ui = vm.ui
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text("现场杂费（不收可不选）", fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Dim, modifier = Modifier.weight(1f))
            Text("未付随仓租结算", fontSize = 11.sp, color = WmsColors.Muted)
        }
        FeeListEditor(
            fees = ui.inFees,
            pickedCount = vm.feePickedCount(ui.inFees),
            total = vm.feeTotal(ui.inFees),
            unpaid = vm.feeUnpaidTotal(ui.inFees),
            onToggle = vm::toggleInFee,
            onAmount = vm::setInFeeAmount,
            onPaid = vm::toggleInFeePaid,
            onRemove = vm::removeInFee
        )
    }
}
