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
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.Page
import com.huarong.wms.WmsViewModel
import com.huarong.wms.addFee
import com.huarong.wms.allOut
import com.huarong.wms.data.Warehouse
import com.huarong.wms.deleteFee
import com.huarong.wms.setFeeAmt
import com.huarong.wms.setOutCbm
import com.huarong.wms.setOutCtns
import com.huarong.wms.setOutRate
import com.huarong.wms.submitOutbound
import com.huarong.wms.toggleFeePaid

@Composable
fun OutConfirmScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val item = vm.inventoryOf(ui.focusInvId) ?: return
    val cust = Warehouse.customer(item.custId) ?: return
    val wh = vm.data.device.wh
    val total = item.ctns
    val n = ui.outCtns ?: total
    val outCbm = ui.outCbm ?: item.cbm
    val unit = if (total > 0) item.cbm / total else 0.0
    val rates = Warehouse.activeRates(cust)
    val rate = Warehouse.rateOf(cust, ui.outRateId)
    val k = Warehouse.calc(item, rate, ui.today)
    val rent = Warehouse.round2(k.billDays * outCbm * rate.price)
    val part = n < total || outCbm < item.cbm
    val restCbm = Warehouse.round2(item.cbm - outCbm)
    val unpaidBase = vm.data.fees.filter { it.custId == item.custId && !it.paid }
    val unpaidDraft = ui.feesOut.filter { !it.paid }
    val unpaidAmt = Warehouse.round2(unpaidBase.sumOf { it.amt } + unpaidDraft.sumOf { it.amt })
    val unpaidCount = unpaidBase.size + unpaidDraft.size

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 22.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        BackButton { vm.go(Page.OUT_LIST) }
        Column {
            KTitle("确认出库")
            KSub("${cust.name} · ${item.product} · ${item.id} · ${Warehouse.whName(wh)}")
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                SummaryCard {
                    SummaryRow("唛头", item.mark.ifBlank { "—" }, Warehouse.markOf(item.custId, item.mark)?.text?.lineSequence()?.firstOrNull())
                    SummaryRow("库位", if (item.slot.isNotBlank()) item.slot.replace(",", "、") + " 位" else "—")
                    SummaryRow("进仓日期", item.inDate)
                    SummaryRow("在库数量", "${total} 箱 / ${Warehouse.num(item.cbm)} 方", "${String.format("%.3f", unit)} 方/箱")
                    SummaryRow("计费天数", "${k.billDays} 天", "在库 ${k.days} 天 − 免租 ${rate.free} 天")
                }
                RateBlock(cust.rates.filter { it.active }, rate, onPick = { vm.setOutRate(it) })
                FeeBlock(
                    "out", ui.feesOut,
                    onAdd = { vm.addFee("out", it) },
                    onTogglePaid = { vm.toggleFeePaid("out", it) },
                    onDelete = { vm.deleteFee("out", it) },
                    onAmtChange = { i, a -> vm.setFeeAmt("out", i, a) }
                )
            }
            Column(Modifier.width(340.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Column(
                    Modifier
                        .fillMaxWidth()
                        .background(Color(0xFFF7F9FB), RoundedCornerShape(12.dp))
                        .border(1.dp, Color(0xFFE3E8EF), RoundedCornerShape(12.dp))
                        .padding(horizontal = 14.dp, vertical = 11.dp)
                ) {
                    Text("本次出库数量", fontSize = 12.sp, fontWeight = FontWeight.Bold, color = Color(0xFF5F7183))
                    Text("箱数与方数分别填写，互不换算", fontSize = 10.5.sp, color = WmsColors.Muted)
                    Spacer(Modifier.height(7.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        OutQtyInput("箱", "${ui.outCtns ?: total}", KeyboardType.Number, Modifier.weight(1f)) {
                            vm.setOutCtns(it.filter { ch -> ch.isDigit() }.toIntOrNull() ?: 0)
                        }
                        OutQtyInput("方", String.format("%.2f", outCbm), KeyboardType.Decimal, Modifier.weight(1f)) {
                            vm.setOutCbm(it.toDoubleOrNull() ?: 0.0)
                        }
                    }
                    Spacer(Modifier.height(6.dp))
                    Text(
                        if (part) "剩余 ${total - n} 箱 / ${Warehouse.num(restCbm)} 方退回库存，按原批次继续计租"
                        else "整批出库，出库后该批次关闭",
                        fontSize = 12.sp, fontWeight = FontWeight.SemiBold,
                        color = if (part) WmsColors.Amber else WmsColors.Dim
                    )
                    Spacer(Modifier.height(4.dp))
                    SoftButton("整批出库", { vm.allOut() }, fontSize = 12)
                }
                Column(
                    Modifier
                        .fillMaxWidth()
                        .background(Color(0xFFEEF4FF), RoundedCornerShape(12.dp))
                        .border(1.dp, Color(0xFFCFE0F8), RoundedCornerShape(12.dp))
                        .padding(horizontal = 16.dp, vertical = 13.dp)
                ) {
                    Text("本次结算（预估）", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = Color(0xFF3F5B7D))
                    SettleRow("仓租", Warehouse.money(rent), Color(0xFF3F5B7D))
                    SettleRow("未付杂费（${unpaidCount} 笔）", Warehouse.money(unpaidAmt), if (unpaidAmt > 0) WmsColors.Amber else Color(0xFF6D86A3))
                    Spacer(Modifier.height(6.dp))
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Bottom) {
                        Text("应收合计", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = WmsColors.Blue)
                        Spacer(Modifier.weight(1f))
                        Text(Warehouse.money(rent + unpaidAmt), fontSize = 28.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Blue)
                    }
                    Text(
                        "${k.billDays} 天 × ${Warehouse.num(outCbm)} 方 × ¥${String.format("%.2f", rate.price)}（${rate.name}）" +
                            if (part) " · 剩余量不重新起算" else "",
                        fontSize = 11.5.sp, color = Color(0xFF6D86A3)
                    )
                }
                PrimaryButton(
                    "🚚 确认出库" + if (part) "（部分）" else "",
                    { vm.submitOutbound() },
                    color = WmsColors.Blue, height = 68, fontSize = 20
                )
            }
        }
    }
}

@Composable
private fun RateBlock(rates: List<com.huarong.wms.data.Rate>, rate: com.huarong.wms.data.Rate, onPick: (String) -> Unit) {
    if (rates.size > 1) {
        Column(
            Modifier
                .fillMaxWidth()
                .background(Color.White, RoundedCornerShape(12.dp))
                .border(1.dp, Color(0xFFE3E8EF), RoundedCornerShape(12.dp))
                .padding(horizontal = 14.dp, vertical = 11.dp)
        ) {
            Text("计费方式", fontSize = 12.sp, fontWeight = FontWeight.Bold, color = Color(0xFF5F7183))
            Text("按实际提货方式选择，选定后写入单据", fontSize = 10.5.sp, color = WmsColors.Muted)
            Spacer(Modifier.height(7.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                rates.forEach { r ->
                    val on = r.id == rate.id
                    Column(
                        Modifier
                            .weight(1f)
                            .background(if (on) Color(0xFFEEF4FF) else Color.White, RoundedCornerShape(10.dp))
                            .border(2.dp, if (on) WmsColors.Blue else WmsColors.Line, RoundedCornerShape(10.dp))
                            .clickable { onPick(r.id) }
                            .padding(horizontal = 11.dp, vertical = 8.dp)
                    ) {
                        Text(
                            r.name + if (r.def) "  默认" else "",
                            fontSize = 14.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Ink
                        )
                        Text(
                            "¥${String.format("%.2f", r.price)} / 方 / 天 · 免租 ${r.free} 天",
                            fontSize = 12.sp, color = if (on) WmsColors.Blue else WmsColors.Dim
                        )
                        if (on) Text("✓ 已选", fontSize = 11.5.sp, fontWeight = FontWeight.Bold, color = WmsColors.Blue)
                    }
                }
            }
        }
    } else {
        Box(
            Modifier
                .fillMaxWidth()
                .background(Color.White, RoundedCornerShape(12.dp))
                .border(1.dp, Color(0xFFE3E8EF), RoundedCornerShape(12.dp))
                .padding(horizontal = 14.dp, vertical = 10.dp)
        ) {
            Text(
                "计费方式 ${rate.name} · ¥${String.format("%.2f", rate.price)}/方/天 · 免租 ${rate.free} 天",
                fontSize = 13.sp, color = WmsColors.Dim
            )
        }
    }
}

@Composable
private fun SettleRow(label: String, value: String, color: Color) {
    Row(Modifier.fillMaxWidth().padding(top = 4.dp)) {
        Text(label, fontSize = 12.5.sp, color = color)
        Spacer(Modifier.weight(1f))
        Text(value, fontSize = 14.sp, fontWeight = FontWeight.Bold, color = color)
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
