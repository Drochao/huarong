package com.huarong.wms.ui

import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.Page
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.Warehouse
import com.huarong.wms.pickVoid
import com.huarong.wms.pwdKey
import kotlinx.coroutines.delay

@Composable
fun VoidPwdScreen(vm: WmsViewModel) {
    val ui = vm.ui
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        BackButton { vm.go(if (ui.pendingVoid != null) Page.RECENT else Page.HOME) }
        Column {
            KTitle("管理员密码")
            KSub(
                (if (ui.pendingVoid != null) "删除入库单" else "作废单据") +
                    "需要密码（演示密码 ${Warehouse.ADMIN_PWD}）"
            )
        }
        Row(
            Modifier.fillMaxWidth().padding(vertical = 14.dp),
            horizontalArrangement = Arrangement.Center
        ) {
            repeat(4) { i ->
                Box(
                    Modifier
                        .padding(horizontal = 6.dp)
                        .size(14.dp)
                        .background(if (i < ui.pwd.length) WmsColors.Ink else WmsColors.Line, CircleShape)
                )
            }
        }
        if (ui.pwdError) {
            Text(
                "密码不对，再试一次",
                fontSize = 13.sp, fontWeight = FontWeight.Bold, color = WmsColors.Red,
                modifier = Modifier.fillMaxWidth(), textAlign = TextAlign.Center
            )
        }
        Column(Modifier.width(380.dp).align(Alignment.CenterHorizontally), verticalArrangement = Arrangement.spacedBy(9.dp)) {
            listOf(
                listOf("1", "2", "3"), listOf("4", "5", "6"),
                listOf("7", "8", "9"), listOf("", "0", "⌫")
            ).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                    row.forEach { k ->
                        if (k.isEmpty()) Spacer(Modifier.weight(1f))
                        else KeyButton(k, Modifier.weight(1f)) { vm.pwdKey(k) }
                    }
                }
            }
        }
    }
}

@Composable
fun VoidListScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val wh = vm.data.device.wh
    // 只有仍在库且没有未作废出库记录的入库单才能直接作废
    val ins = vm.data.inventory.filter {
        it.inDate == ui.today && it.status == "in" && vm.outRefs(it.id) == 0 && it.wh == wh
    }
    val outs = vm.data.outs.filter { it.date == ui.today && !it.voided && it.wh == wh }

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        BackButton { vm.goHome() }
        Column {
            KTitle("作废哪一笔？")
            KSub(Warehouse.whName(wh) + " · 只能作废今天的单据")
        }
        ins.forEach { item ->
            val cust = Warehouse.customer(item.custId)
            Row(
                Modifier
                    .fillMaxWidth()
                    .background(Color.White, RoundedCornerShape(13.dp))
                    .padding(horizontal = 16.dp, vertical = 12.dp)
                    .clickable { vm.pickVoid("in", item.id) }
            ) {
                Column(Modifier.weight(1f)) {
                    Row {
                        Text("入库 · ${item.product}", fontSize = 16.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                        Spacer(Modifier.width(8.dp))
                        Text(cust?.name ?: "", fontSize = 13.sp, color = WmsColors.Dim)
                    }
                    Text("${item.ctns} 箱 / ${Warehouse.num(item.cbm)} 方", fontSize = 13.sp, color = WmsColors.Dim)
                }
                Text(item.id, fontSize = 13.sp, color = WmsColors.Muted)
            }
        }
        outs.forEach { o ->
            val item = vm.inventoryOf(o.invId)
            val cust = item?.let { Warehouse.customer(it.custId) }
            Row(
                Modifier
                    .fillMaxWidth()
                    .background(Color.White, RoundedCornerShape(13.dp))
                    .padding(horizontal = 16.dp, vertical = 12.dp)
                    .clickable { vm.pickVoid("out", o.id) }
            ) {
                Column(Modifier.weight(1f)) {
                    Row {
                        Text("出库 · ${item?.product ?: ""}", fontSize = 16.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                        Spacer(Modifier.width(8.dp))
                        Text(cust?.name ?: "", fontSize = 13.sp, color = WmsColors.Dim)
                    }
                    Text(
                        "仓租 ${Warehouse.money(o.rent)}" + if (o.rateName.isNotBlank()) " · ${o.rateName}" else "",
                        fontSize = 13.sp, color = WmsColors.Dim
                    )
                }
                Text(o.id, fontSize = 13.sp, color = WmsColors.Muted)
            }
        }
        if (ins.isEmpty() && outs.isEmpty()) {
            Text("本仓库今天还没有单据。", fontSize = 13.sp, color = WmsColors.Muted)
        }
    }
}

@Composable
fun VoidOkScreen(vm: WmsViewModel) {
    LaunchedEffect(Unit) {
        delay(2000)
        if (vm.ui.page == Page.VOID_OK) vm.goHome()
    }
    OkPage("✓", "已作废", vm.ui.lastVoidMsg, null, Color(0xFF5B6675))
}
