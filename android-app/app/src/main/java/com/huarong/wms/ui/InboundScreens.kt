package com.huarong.wms.ui

import android.app.DatePickerDialog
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.Page
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.Warehouse
import com.huarong.wms.keyDigit
import com.huarong.wms.nextInStep
import com.huarong.wms.pickInCustomer
import com.huarong.wms.pickProduct
import com.huarong.wms.setInDate
import com.huarong.wms.setInputField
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
            KTitle(if (ui.backfill) "补录 · 这批货是谁的？" else "这批货是谁的？")
            KSub(
                if (ui.backfill) "补录与正常入库同一条流程，只在填数量时多选一个进仓日期"
                else "点客户名字"
            )
        }
        CustomerGrid(Warehouse.CUSTOMERS) { vm.pickInCustomer(it) }
    }
}

@Composable
fun InItemScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val cust = Warehouse.customer(ui.custId ?: -1) ?: return
    Column(
        Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        BackButton { vm.go(Page.IN_CUST) }
        Column {
            KTitle("这是什么货？")
            KSub("客户：" + cust.name)
        }
        if (ui.product == null) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Warehouse.PRODUCTS.chunked(3).forEach { row ->
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        row.forEach { p ->
                            Box(
                                Modifier
                                    .weight(1f)
                                    .height(140.dp)
                                    .background(Color.White, RoundedCornerShape(14.dp))
                                    .border(2.dp, WmsColors.Line, RoundedCornerShape(14.dp))
                                    .clickable { vm.pickProduct(p) },
                                contentAlignment = Alignment.Center
                            ) {
                                Text(p, fontSize = 21.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                            }
                        }
                    }
                }
            }
        } else {
            Row(Modifier.weight(1f).fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                Column(
                    Modifier.weight(1f).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Badge(ui.product, WmsColors.SoftGreen, WmsColors.Green)
                        Spacer(Modifier.width(10.dp))
                        SoftButton("换一个", { vm.pickProduct(null) }, fontSize = 13)
                    }
                    QuantityField("箱数", ui.ctns, ui.field == "ctns", { vm.setInputField("ctns") })
                    QuantityField("体积（方）", ui.cbm, ui.field == "cbm", { vm.setInputField("cbm") })
                    if (ui.backfill) BackfillDateRow(vm)
                    val cbm = ui.cbm.toDoubleOrNull() ?: 0.0
                    Text(
                        if (cbm > 0) {
                            "先点数字框选中，再用右侧键盘输入。\n按「${ui.product}」密度 ${
                                Warehouse.DENSITY[ui.product ?: ""]
                            } 吨/方换算，本批约 ${
                                String.format("%.2f", Warehouse.wtOf(ui.product, cbm) / 1000.0)
                            } 吨，库位承重会一并校验。"
                        } else {
                            "先点数字框选中，再用右侧键盘输入。"
                        },
                        fontSize = 13.sp, color = WmsColors.Muted, lineHeight = 20.sp
                    )
                }
                NumberKeypad(
                    Modifier.width(340.dp),
                    withDot = true,
                    onKey = { vm.keyDigit(it) },
                    wideText = "下一步",
                    onWide = { vm.nextInStep() }
                )
            }
        }
    }
}

@Composable
fun BackfillDateRow(vm: WmsViewModel) {
    val ui = vm.ui
    val context = LocalContext.current
    val options = listOf(
        Triple(ui.today, "今天", ui.today.substring(5)),
        Triple(DateUtil.addDays(ui.today, -1), "昨天", DateUtil.addDays(ui.today, -1).substring(5)),
        Triple(DateUtil.addDays(ui.today, -2), "前天", DateUtil.addDays(ui.today, -2).substring(5))
    )
    Column {
        Text("进仓日期（补录可选）", fontSize = 14.5.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Dim)
        Spacer(Modifier.height(5.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            options.forEach { (date, label, short) ->
                val on = (ui.inDate ?: ui.today) == date
                Column(
                    Modifier
                        .weight(1f)
                        .background(if (on) Color(0xFFE9F0FC) else Color.White, RoundedCornerShape(10.dp))
                        .border(2.dp, if (on) WmsColors.Blue else WmsColors.Line, RoundedCornerShape(10.dp))
                        .clickable { vm.setInDate(date) }
                        .padding(vertical = 7.dp),
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Text(label, fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold, color = if (on) WmsColors.Blue else Color(0xFF3C4553))
                    Text(short, fontSize = 11.sp, color = WmsColors.Muted)
                }
            }
        }
        Spacer(Modifier.height(6.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("当前：" + (ui.inDate ?: ui.today), fontSize = 12.5.sp, color = WmsColors.Dim)
            Spacer(Modifier.width(10.dp))
            SoftButton("选具体日期", {
                val cal = Calendar.getInstance()
                val cur = DateUtil.parse(ui.inDate ?: ui.today)
                cal.time = cur
                DatePickerDialog(
                    context,
                    { _, y, m, day ->
                        vm.setInDate(String.format("%04d-%02d-%02d", y, m + 1, day))
                    },
                    cal.get(Calendar.YEAR), cal.get(Calendar.MONTH), cal.get(Calendar.DAY_OF_MONTH)
                ).apply {
                    datePicker.maxDate = DateUtil.parse(ui.today).time
                }.show()
            }, fontSize = 12)
        }
    }
}
