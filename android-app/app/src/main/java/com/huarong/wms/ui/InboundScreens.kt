package com.huarong.wms.ui

import android.app.DatePickerDialog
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
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.Page
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.Fmt
import com.huarong.wms.data.Slot
import java.util.Calendar

@Composable
fun InCustScreen(vm: WmsViewModel) {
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
            KTitle("这批货是谁的？")
            KSub("客户来自后台 /api/v1/customers · 共 ${ui.customers.size} 户")
        }
        if (ui.customers.isEmpty()) {
            EmptyHint("暂无客户档案，请联系办公室维护")
        } else {
            CustomerGrid(ui.customers.filter { it.status == "active" }) { vm.pickInCustomer(it) }
        }
    }
}

@Composable
fun InItemScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val customer = vm.currentCustomer ?: run {
        LaunchedEffect(Unit) { vm.go(Page.IN_CUST) }
        return
    }
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        BackButton { vm.go(Page.IN_CUST) }
        Column {
            KTitle("这是什么货？")
            KSub("客户：" + customer.name + " · 品名来自 /api/v1/products")
        }
        if (ui.products.isEmpty()) {
            EmptyHint("暂无品名档案，请联系办公室维护")
        } else {
            ui.products.filter { it.status == "active" }.chunked(3).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.fillMaxWidth()) {
                    row.forEach { product ->
                        Column(
                            Modifier
                                .weight(1f)
                                .height(128.dp)
                                .background(Color.White, RoundedCornerShape(14.dp))
                                .border(2.dp, WmsColors.Line, RoundedCornerShape(14.dp))
                                .clickable { vm.pickInProduct(product.id) }
                                .padding(horizontal = 16.dp, vertical = 14.dp),
                            verticalArrangement = Arrangement.Center
                        ) {
                            Text(product.name, fontSize = 20.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                            Text(product.spec.ifBlank { product.code }, fontSize = 12.5.sp, color = WmsColors.Dim, maxLines = 1)
                            Text("密度 ${product.density} 吨/方", fontSize = 12.sp, color = WmsColors.Muted)
                        }
                    }
                    repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
fun InFormScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val customer = vm.currentCustomer ?: return
    val product = vm.currentProduct ?: return
    val cbm = ui.cbm.toDoubleOrNull() ?: 0.0
    val weight = Fmt.weightOf(product.density, cbm)
    val recommended = Fmt.recommendSlot(ui.slots, cbm, weight)
    val selectedSlot = ui.slots.firstOrNull { it.id == ui.slotId }

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(9.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BackButton { vm.go(Page.IN_ITEM) }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                KTitle("填写入库数量")
                KSub("${customer.name} · ${product.name} · 仓库 ${vm.currentWarehouse?.name ?: "—"}")
            }
        }
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val threeColumns = maxWidth >= 900.dp
            val twoColumns = maxWidth >= 720.dp
            when {
                threeColumns -> Row(
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(Modifier.weight(1.15f), verticalArrangement = Arrangement.spacedBy(9.dp)) {
                        QuantityInputs(vm, weight)
                        InboundDateRow(vm)
                    }
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        SlotPicker(vm, recommended, selectedSlot, cbm, weight)
                        OptionalFields(vm)
                    }
                    Column(Modifier.width(300.dp), verticalArrangement = Arrangement.spacedBy(9.dp)) {
                        NumberKeypad(withDot = true, onKey = { vm.keyDigit(it) })
                        SubmitInboundButton(vm)
                    }
                }
                twoColumns -> Row(
                    horizontalArrangement = Arrangement.spacedBy(16.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(9.dp)) {
                        QuantityInputs(vm, weight)
                        InboundDateRow(vm)
                        OptionalFields(vm)
                        SlotPicker(vm, recommended, selectedSlot, cbm, weight)
                    }
                    Column(Modifier.width(320.dp), verticalArrangement = Arrangement.spacedBy(9.dp)) {
                        NumberKeypad(withDot = true, onKey = { vm.keyDigit(it) })
                        SubmitInboundButton(vm)
                    }
                }
                else -> Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    QuantityInputs(vm, weight)
                    InboundDateRow(vm)
                    OptionalFields(vm)
                    NumberKeypad(withDot = true, onKey = { vm.keyDigit(it) })
                    SlotPicker(vm, recommended, selectedSlot, cbm, weight)
                    SubmitInboundButton(vm)
                }
            }
        }
        ErrorBanner(ui.loadError.ifBlank { null })
    }
}

@Composable
private fun SubmitInboundButton(vm: WmsViewModel) {
    PrimaryButton(
        if (vm.ui.inBusy) "提交中…" else "✅ 确认入库",
        { vm.submitInbound() },
        enabled = !vm.ui.inBusy,
        height = 58,
        fontSize = 19
    )
}

@Composable
private fun QuantityInputs(vm: WmsViewModel, weight: Double) {
    val ui = vm.ui
    Row(horizontalArrangement = Arrangement.spacedBy(14.dp), modifier = Modifier.fillMaxWidth()) {
        QuantityField("箱数", ui.ctns, ui.field == "ctns", { vm.setInputField("ctns") }, Modifier.weight(1f))
        QuantityField("体积（方）", ui.cbm, ui.field == "cbm", { vm.setInputField("cbm") }, Modifier.weight(1f))
    }
    Text(
        if (ui.cbm.isBlank()) "点数字框选中，再用右侧键盘输入；箱数与体积都要填。"
        else "按品名密度 ${vm.currentProduct?.density ?: 0.0} 吨/方换算，本批约 ${String.format("%.2f", weight)} 吨（以后台计算为准）。",
        fontSize = 12.5.sp, color = WmsColors.Muted, lineHeight = 19.sp
    )
}

@Composable
private fun OptionalFields(vm: WmsViewModel) {
    val ui = vm.ui
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.fillMaxWidth()) {
        LabeledField(
            "柜号（选填）", ui.containerNo, vm::onContainerChange,
            Modifier.weight(1f), placeholder = "如 CONT-A102"
        )
        LabeledField(
            "唛头短码（选填）", ui.markNo, vm::onMarkNoChange,
            Modifier.weight(1f), placeholder = "如 MK-1"
        )
    }
}

@Composable
private fun InboundDateRow(vm: WmsViewModel) {
    val ui = vm.ui
    val context = LocalContext.current
    val options = listOf(
        Triple(ui.today, "今天", ui.today.substring(5)),
        Triple(DateUtil.addDays(ui.today, -1), "昨天", DateUtil.addDays(ui.today, -1).substring(5)),
        Triple(DateUtil.addDays(ui.today, -2), "前天", DateUtil.addDays(ui.today, -2).substring(5))
    )
    Column {
        Text("进仓日期（补录可选）", fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Dim)
        Spacer(Modifier.height(5.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            options.forEach { (date, label, short) ->
                val on = ui.inDate == date
                Column(
                    Modifier
                        .weight(1f)
                        .background(if (on) WmsColors.BrandSoft else Color.White, RoundedCornerShape(10.dp))
                        .border(2.dp, if (on) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(10.dp))
                        .clickable { vm.setInDate(date) }
                        .padding(vertical = 6.dp),
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Text(label, fontSize = 13.5.sp, fontWeight = FontWeight.ExtraBold, color = if (on) WmsColors.Brand else WmsColors.Dim)
                    Text(short, fontSize = 10.5.sp, color = WmsColors.Muted)
                }
            }
            SoftButton("选日期", {
                val cal = Calendar.getInstance()
                cal.time = DateUtil.parse(ui.inDate)
                DatePickerDialog(
                    context,
                    { _, y, m, day ->
                        vm.setInDate(String.format("%04d-%02d-%02d", y, m + 1, day))
                    },
                    cal.get(Calendar.YEAR), cal.get(Calendar.MONTH), cal.get(Calendar.DAY_OF_MONTH)
                ).apply { datePicker.maxDate = DateUtil.parse(ui.today).time }.show()
            }, fontSize = 12)
        }
        Text("当前：" + ui.inDate, fontSize = 11.5.sp, color = WmsColors.Muted)
    }
}

@Composable
private fun SlotPicker(
    vm: WmsViewModel,
    recommended: Slot?,
    selected: Slot?,
    cbm: Double,
    weight: Double
) {
    val ui = vm.ui
    Column(
        Modifier
            .fillMaxWidth()
            .background(WmsColors.BrandSoft, RoundedCornerShape(13.dp))
            .border(1.dp, WmsColors.BrandLine, RoundedCornerShape(13.dp))
            .padding(horizontal = 15.dp, vertical = 10.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("库位", fontSize = 14.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
            Spacer(Modifier.weight(1f))
            Text(
                if (selected != null) "已选 ${selected.code}" else if (ui.slotPending) "自动推荐" else "未选",
                fontSize = 12.sp, fontWeight = FontWeight.Bold, color = WmsColors.Brand
            )
        }
        Text(
            "后台建议 ${recommended?.code ?: "暂无可用"} · 一个批次只落一个库位",
            fontSize = 11.5.sp, color = WmsColors.Muted, maxLines = 2
        )
        Spacer(Modifier.height(6.dp))
        ui.slots.chunked(3).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                row.forEach { slot ->
                    val on = slot.id == ui.slotId
                    val over = slot.freeCbm < cbm || slot.freeWeightTon < weight
                    Column(
                        Modifier
                            .weight(1f)
                            .background(
                                if (on) (if (over) WmsColors.DangerSoft else Color.White) else Color.White,
                                RoundedCornerShape(9.dp)
                            )
                            .border(
                                2.dp,
                                if (on) (if (over) WmsColors.Danger else WmsColors.Brand) else WmsColors.Line,
                                RoundedCornerShape(9.dp)
                            )
                            .clickable { vm.chooseSlot(slot.id) }
                            .padding(horizontal = 9.dp, vertical = 6.dp)
                    ) {
                        Text(slot.code, fontSize = 13.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                        Text(
                            "余 ${Fmt.num(slot.freeCbm)} 方" + if (over) " · 超限" else "",
                            fontSize = 10.5.sp,
                            color = if (over) WmsColors.Danger else WmsColors.Dim,
                            maxLines = 1
                        )
                    }
                }
                repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
            }
            Spacer(Modifier.height(6.dp))
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            val auto = ui.slotPending
            Box(
                Modifier
                    .background(if (auto) WmsColors.Brand else Color.White, RoundedCornerShape(7.dp))
                    .border(2.dp, if (auto) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(7.dp))
                    .clickable { vm.setSlotPending(!auto) }
                    .padding(horizontal = 10.dp, vertical = 5.dp)
            ) {
                Text(
                    (if (auto) "✓ " else "") + "不指定，自动推荐",
                    fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold,
                    color = if (auto) Color.White else WmsColors.Dim
                )
            }
            Spacer(Modifier.width(8.dp))
            Text("库位不足仍可提交，后台标记超限", fontSize = 11.sp, color = WmsColors.Muted, maxLines = 2)
        }
    }
}

@Composable
fun InOkScreen(vm: WmsViewModel) {
    val batch = vm.ui.lastIn
    LaunchedEffect(batch?.id) { vm.autoHomeAfterSuccess(Page.IN_OK) }
    if (batch == null) {
        OkPage("✓", "入库成功", "", null)
        return
    }
    val line1 = "${batch.warehouseCode} · ${batch.customerName} · ${batch.productName} · ${batch.boxes} 箱 / ${Fmt.num(batch.volumeCbm)} 方"
    val line2 = buildString {
        append("单号 ${batch.batchNo} · 库位 ${batch.slotCode}")
        if (batch.slotOver == 1) append(" · 库位超限已标记")
        append("\n进仓 ${batch.inboundAt} · 费率 ¥${String.format("%.2f", batch.unitPrice)}/${if (batch.billingUnit == "ton_day") "吨" else "方"}/天 · 免租 ${batch.freeDays} 天")
    }
    OkPage("✓", "入库成功", line1, line2)
}
