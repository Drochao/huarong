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
import androidx.compose.foundation.layout.fillMaxHeight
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
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val compact = maxHeight < 620.dp || maxWidth < 640.dp
        val portrait = maxHeight > maxWidth
        val veryShort = maxHeight < 430.dp
        Column(
            Modifier
                .fillMaxSize()
                .padding(
                    horizontal = if (compact) 16.dp else 24.dp,
                    vertical = if (compact) 10.dp else 16.dp
                ),
            verticalArrangement = Arrangement.spacedBy(if (compact) 6.dp else 12.dp)
        ) {
            BackButton { vm.go(Page.IN_CUST) }
            Column {
                KTitle("这是什么货？", fontSize = if (compact) 22 else 26)
                KSub("客户：" + cust.name, fontSize = if (compact) 13 else 14)
            }
            if (ui.product == null) {
                Column(
                    Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(if (compact) 8.dp else 12.dp)
                ) {
                    Warehouse.PRODUCTS.chunked(3).forEach { row ->
                        Row(horizontalArrangement = Arrangement.spacedBy(if (compact) 8.dp else 12.dp)) {
                            row.forEach { p ->
                                Box(
                                    Modifier
                                        .weight(1f)
                                        .height(if (compact) 104.dp else 140.dp)
                                        .background(Color.White, RoundedCornerShape(14.dp))
                                        .border(2.dp, WmsColors.Line, RoundedCornerShape(14.dp))
                                        .clickable { vm.pickProduct(p) },
                                    contentAlignment = Alignment.Center
                                ) {
                                    Text(
                                        p,
                                        fontSize = if (compact) 18.sp else 21.sp,
                                        fontWeight = FontWeight.Bold,
                                        color = WmsColors.Ink
                                    )
                                }
                            }
                        }
                    }
                }
            } else if (portrait) {
                Column(
                    Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(if (compact) 6.dp else 12.dp)
                ) {
                    InQtyFields(vm, compact, veryShort)
                }
                NumberKeypad(
                    Modifier.fillMaxWidth(),
                    withDot = true,
                    keyHeight = if (compact) 44.dp else 52.dp,
                    gap = if (compact) 6.dp else 9.dp,
                    wideHeight = if (compact) 48.dp else 56.dp,
                    onKey = { vm.keyDigit(it) },
                    wideText = "下一步",
                    onWide = { vm.nextInStep() }
                )
            } else {
                Row(
                    Modifier.weight(1f).fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(if (compact) 12.dp else 20.dp)
                ) {
                    Column(
                        Modifier.weight(1f).verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(if (compact) 6.dp else 12.dp)
                    ) {
                        InQtyFields(vm, compact, veryShort)
                    }
                    BoxWithConstraints(
                        Modifier
                            .width(if (compact) 300.dp else 340.dp)
                            .fillMaxHeight()
                    ) {
                        val gap = if (compact) 6.dp else 9.dp
                        val wideHeight = if (compact) 46.dp else 56.dp
                        val keyHeight = ((maxHeight - wideHeight - gap * 4) / 4).coerceIn(30.dp, 52.dp)
                        NumberKeypad(
                            Modifier.fillMaxSize(),
                            withDot = true,
                            keyHeight = keyHeight,
                            gap = gap,
                            wideHeight = wideHeight,
                            onKey = { vm.keyDigit(it) },
                            wideText = "下一步",
                            onWide = { vm.nextInStep() }
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun InQtyFields(vm: WmsViewModel, compact: Boolean, hideDensity: Boolean) {
    val ui = vm.ui
    Row(verticalAlignment = Alignment.CenterVertically) {
        Badge(ui.product ?: "", WmsColors.BrandSoft, WmsColors.Brand)
        Spacer(Modifier.width(10.dp))
        SoftButton("换一个", { vm.pickProduct(null) }, fontSize = if (compact) 12 else 13)
    }
    QuantityField(
        "箱数",
        ui.ctns,
        ui.field == "ctns",
        { vm.setInputField("ctns") },
        fieldHeight = if (compact) 52 else 62
    )
    QuantityField(
        "体积（方）",
        ui.cbm,
        ui.field == "cbm",
        { vm.setInputField("cbm") },
        fieldHeight = if (compact) 52 else 62
    )
    if (ui.backfill) BackfillDateRow(vm)
    val cbm = ui.cbm.toDoubleOrNull() ?: 0.0
    Text(
        if (cbm > 0 && !hideDensity) {
            "先点数字框选中，再用右侧键盘输入。\n按「${ui.product}」密度 ${
                Warehouse.DENSITY[ui.product ?: ""]
            } 吨/方换算，本批约 ${
                String.format("%.2f", Warehouse.wtOf(ui.product, cbm) / 1000.0)
            } 吨，库位承重会一并校验。"
        } else {
            "先点数字框选中，再用右侧键盘输入。"
        },
        fontSize = if (compact) 12.sp else 13.sp,
        color = WmsColors.Muted,
        lineHeight = if (compact) 16.sp else 20.sp
    )
    Spacer(Modifier.height(2.dp))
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
                        .background(if (on) WmsColors.BrandSoft else Color.White, RoundedCornerShape(10.dp))
                        .border(2.dp, if (on) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(10.dp))
                        .clickable { vm.setInDate(date) }
                        .padding(vertical = 7.dp),
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Text(label, fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold, color = if (on) WmsColors.Brand else WmsColors.Dim)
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
