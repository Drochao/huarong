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
import com.huarong.wms.data.Slot
import com.huarong.wms.data.SlotHolding

@Composable
fun BasicDataScreen(vm: WmsViewModel) {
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
                KTitle("基础资料")
                KSub("客户、品名与仓库库位 · 只读")
            }
            SoftButton("刷新", { vm.reload() }, fontSize = 13)
        }
        ErrorBanner(ui.loadError.ifBlank { null }, onRetry = { vm.reload() })

        SectionTitle("客户与费率", "${ui.customers.size} 户")
        if (ui.customers.isEmpty()) {
            EmptyHint("暂无客户档案")
        } else {
            ui.customers.chunked(2).forEach { row ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    row.forEach { customer ->
                        val rates = ui.rates[customer.id].orEmpty()
                        Column(
                            Modifier
                                .weight(1f)
                                .background(Color.White, RoundedCornerShape(12.dp))
                                .border(1.dp, WmsColors.Line, RoundedCornerShape(12.dp))
                                .padding(horizontal = 16.dp, vertical = 12.dp)
                        ) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(customer.name, fontSize = 16.5.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                                Spacer(Modifier.width(8.dp))
                                Badge(customer.code.ifBlank { "—" })
                                Spacer(Modifier.weight(1f))
                                Text(
                                    if (customer.status == "active") "启用" else "停用",
                                    fontSize = 11.5.sp,
                                    color = if (customer.status == "active") WmsColors.Success else WmsColors.Muted
                                )
                            }
                            Text(
                                listOf(customer.alias, customer.contact, customer.phone)
                                    .filter { it.isNotBlank() }.joinToString(" · ").ifBlank { "—" },
                                fontSize = 12.5.sp, color = WmsColors.Dim
                            )
                            Spacer(Modifier.height(6.dp))
                            if (rates.isEmpty()) {
                                Text("费率加载中…", fontSize = 12.sp, color = WmsColors.Muted)
                            } else {
                                rates.forEach { rate ->
                                    Text(
                                        "${rate.name} · ¥${String.format("%.2f", rate.unitPrice)}/${rate.unitLabel} · 免租 ${rate.freeDays} 天" +
                                            if (rate.isDefault == 1) " · 默认" else "",
                                        fontSize = 12.sp, color = if (rate.isDefault == 1) WmsColors.Brand else WmsColors.Dim
                                    )
                                }
                            }
                        }
                    }
                    if (row.size == 1) Spacer(Modifier.weight(1f))
                }
            }
        }

        SectionTitle("品名", "${ui.products.size} 项")
        if (ui.products.isEmpty()) {
            EmptyHint("暂无品名档案")
        } else {
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ui.products.chunked(3).forEach { row ->
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                        row.forEach { product ->
                            Column(
                                Modifier
                                    .weight(1f)
                                    .background(Color.White, RoundedCornerShape(11.dp))
                                    .border(1.dp, WmsColors.Line, RoundedCornerShape(11.dp))
                                    .padding(horizontal = 13.dp, vertical = 10.dp)
                            ) {
                                Text(product.name, fontSize = 15.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                                Text(
                                    listOf(product.code, product.spec).filter { it.isNotBlank() }.joinToString(" · "),
                                    fontSize = 11.5.sp, color = WmsColors.Dim, maxLines = 1
                                )
                                Text("密度 ${product.density} 吨/方", fontSize = 11.5.sp, color = WmsColors.Muted)
                            }
                        }
                        repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
                    }
                }
            }
        }

        SectionTitle("仓库与库位", "${ui.warehouses.size} 仓")
        ui.warehouses.chunked(3).forEach { row ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                row.forEach { warehouse ->
                    val on = warehouse.id == ui.warehouseId
                    Column(
                        Modifier
                            .weight(1f)
                            .background(if (on) WmsColors.BrandSoft else Color.White, RoundedCornerShape(12.dp))
                            .border(2.dp, if (on) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(12.dp))
                            .padding(horizontal = 15.dp, vertical = 11.dp)
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(warehouse.name, fontSize = 16.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                            Spacer(Modifier.weight(1f))
                            if (on) Badge("本机", WmsColors.Brand, Color.White) else Text(
                                warehouse.code, fontSize = 12.sp, fontWeight = FontWeight.Bold, color = WmsColors.Brand
                            )
                        }
                        Text(warehouse.address.ifBlank { "—" }, fontSize = 12.sp, color = WmsColors.Dim)
                        Text(
                            "库位 ${warehouse.slotCount} 个 · 可用 ${Fmt.num(warehouse.availableCbm)} 方",
                            fontSize = 12.sp, color = WmsColors.Muted
                        )
                    }
                }
                repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
}

@Composable
fun SlotListScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val warehouse = vm.currentWarehouse
    val slots = ui.slots
    val pending = vm.pendingHoldings
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        BackButton { vm.goHome() }
        Column {
            KTitle("库位情况")
            KSub(
                Fmt.warehouseLabel(warehouse) + " · ${slots.size} 个库位" +
                    " · 在库 ${ui.slotTotals.batches} 批 / ${ui.slotTotals.boxes} 箱" +
                    " / ${Fmt.num(ui.slotTotals.volumeCbm)} 方"
            )
        }
        ErrorBanner(ui.loadError.ifBlank { null }, onRetry = { vm.reload() })
        if (pending.isNotEmpty()) {
            PendingHoldingsCard(pending)
        }
        if (slots.isEmpty()) {
            EmptyHint("本仓暂无库位档案")
        } else {
            slots.chunked(2).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    row.forEach { slot ->
                        SlotCard(slot, vm.holdingsOf(slot.id), Modifier.weight(1f))
                    }
                    if (row.size == 1) Spacer(Modifier.weight(1f))
                }
            }
        }
    }
}

/** 库位待定的在库批次单独列出，提示到办公室补录库位。 */
@Composable
private fun PendingHoldingsCard(holdings: List<SlotHolding>) {
    Column(
        Modifier
            .fillMaxWidth()
            .background(WmsColors.WarningSoft, RoundedCornerShape(13.dp))
            .border(2.dp, WmsColors.Warning, RoundedCornerShape(13.dp))
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text("待定库位", fontSize = 16.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
            Spacer(Modifier.weight(1f))
            Text(
                "${holdings.size} 批 · ${holdings.sumOf { it.boxes }} 箱",
                fontSize = 13.sp, fontWeight = FontWeight.Bold, color = WmsColors.Warning
            )
        }
        Text(
            "以下库存在库位待定，请到办公室补录库位",
            fontSize = 12.sp, color = WmsColors.Muted
        )
        holdings.take(4).forEach { HoldingLine(it) }
        if (holdings.size > 4) {
            Text("… 另 ${holdings.size - 4} 批", fontSize = 11.5.sp, color = WmsColors.Muted)
        }
    }
}

@Composable
private fun HoldingLine(holding: SlotHolding) {
    Text(
        "${holding.batchNo} · ${holding.customerName}" +
            (if (holding.markNo.isBlank()) "" else " · 唛头 ${holding.markNo}") +
            " · ${holding.boxes} 箱 / ${Fmt.num(holding.volumeCbm)} 方 · 入库 ${holding.inboundAt}",
        fontSize = 11.5.sp, color = WmsColors.Dim, lineHeight = 16.sp
    )
}

@Composable
private fun SlotCard(slot: Slot, holdings: List<SlotHolding>, modifier: Modifier) {
    val cbmRate = if (slot.capacityCbm > 0) slot.usedCbm / slot.capacityCbm else 0.0
    val weightRate = if (slot.maxWeightTon > 0) slot.usedWeightTon / slot.maxWeightTon else 0.0
    val rate = Math.max(cbmRate, weightRate)
    val status = when {
        slot.status != "active" -> "停用"
        slot.usedCbm <= 0 && slot.usedWeightTon <= 0 -> "空置"
        rate > 1.0 -> "超限"
        rate >= 0.9 -> "满载"
        else -> "部分"
    }
    val color = when (status) {
        "超限" -> WmsColors.Danger
        "满载" -> WmsColors.Warning
        "空置" -> WmsColors.Muted
        else -> WmsColors.Success
    }
    Column(
        modifier
            .background(Color.White, RoundedCornerShape(13.dp))
            .border(2.dp, WmsColors.Line, RoundedCornerShape(13.dp))
            .padding(horizontal = 16.dp, vertical = 12.dp)
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(slot.code, fontSize = 17.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
            Spacer(Modifier.weight(1f))
            Text("$status · ${Math.round(rate * 100)}%", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = color)
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "体积 ${String.format("%.2f", slot.usedCbm)} / ${Fmt.num(slot.capacityCbm)} 方",
            fontSize = 13.sp, color = WmsColors.Dim
        )
        Text(
            "承重 ${String.format("%.2f", slot.usedWeightTon)} / ${Fmt.num(slot.maxWeightTon)} 吨",
            fontSize = 13.sp, color = WmsColors.Dim
        )
        Text(
            "剩余 ${Fmt.num(slot.freeCbm)} 方 · ${String.format("%.2f", slot.freeWeightTon)} 吨",
            fontSize = 12.sp, color = WmsColors.Muted
        )
        if (holdings.isNotEmpty()) {
            Spacer(Modifier.height(6.dp))
            Box(Modifier.fillMaxWidth().height(1.dp).background(WmsColors.Line))
            Spacer(Modifier.height(6.dp))
            Text(
                "持有 ${holdings.size} 批 · ${holdings.sumOf { it.boxes }} 箱 / ${Fmt.num(holdings.sumOf { it.volumeCbm })} 方",
                fontSize = 12.5.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink
            )
            holdings.take(2).forEach { HoldingLine(it) }
            if (holdings.size > 2) {
                Text("… 另 ${holdings.size - 2} 批", fontSize = 11.5.sp, color = WmsColors.Muted)
            }
        }
    }
}

@Composable
private fun SectionTitle(title: String, note: String) {
    Row(Modifier.fillMaxWidth().padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(title, fontSize = 17.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Ink)
        Spacer(Modifier.width(8.dp))
        Text(note, fontSize = 12.sp, color = WmsColors.Muted)
        Spacer(Modifier.weight(1f))
        Box(Modifier.fillMaxWidth(0.28f).height(1.dp).background(WmsColors.Line))
    }
}
