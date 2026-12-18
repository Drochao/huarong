package com.huarong.wms.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.Page
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.Warehouse

@Composable
fun BindScreen(vm: WmsViewModel) {
    val ui = vm.ui
    Column(
        Modifier
            .fillMaxSize()
            .background(WmsColors.BrandStrong)
            .verticalScroll(rememberScrollState())
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center
    ) {
        Text("🔒", fontSize = 62.sp)
        Spacer(Modifier.height(10.dp))
        Text("这台设备还没绑定仓库", fontSize = 25.sp, fontWeight = FontWeight.Bold, color = WmsColors.TopInk)
        Spacer(Modifier.height(8.dp))
        Text(
            "请输入办公室提供的 6 位绑定码\n绑定码 24 小时内有效，只能用一次",
            fontSize = 14.5.sp, color = WmsColors.TopDim, textAlign = TextAlign.Center, lineHeight = 22.sp
        )
        Spacer(Modifier.height(16.dp))
        Box(
            Modifier
                .width(250.dp)
                .height(62.dp)
                .background(WmsColors.TopPanel, RoundedCornerShape(11.dp))
                .border(2.dp, WmsColors.TopAccent, RoundedCornerShape(11.dp)),
            contentAlignment = Alignment.Center
        ) {
            Text(
                if (ui.bindInput.isEmpty()) "······" else ui.bindInput,
                fontSize = 28.sp,
                fontWeight = FontWeight.ExtraBold,
                color = Color.White,
                letterSpacing = 6.sp
            )
        }
        if (ui.bindError.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text(ui.bindError, fontSize = 14.sp, fontWeight = FontWeight.Bold, color = WmsColors.DangerOnDark)
        }
        Spacer(Modifier.height(8.dp))
        Text(
            "演示提示：办公室当前有效绑定码 " + Warehouse.BIND_CODE,
            fontSize = 12.5.sp, color = WmsColors.TopMuted
        )
        Spacer(Modifier.height(14.dp))
        Column(Modifier.width(340.dp), verticalArrangement = Arrangement.spacedBy(9.dp)) {
            listOf(
                listOf("1", "2", "3"), listOf("4", "5", "6"),
                listOf("7", "8", "9"), listOf("", "0", "⌫")
            ).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                    row.forEach { k ->
                        if (k.isEmpty()) {
                            Spacer(Modifier.weight(1f))
                        } else {
                            KeyButton(k, Modifier.weight(1f)) { vm.bindKey(k) }
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun SlotViewScreen(vm: WmsViewModel) {
    val wh = vm.data.device.wh ?: ""
    val list = vm.data.slots.filter { it.wh == wh }
    val free = list.count { (it.cap <= 0 || it.used / it.cap < 0.9) && (it.wcap <= 0 || it.wused.toDouble() / it.wcap < 0.9) }

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        BackButton { vm.go(Page.HOME) }
        Column {
            KTitle("库位情况")
            KSub(Warehouse.whName(wh) + " · 剩余 $free / ${list.size} 位可用 · 只读")
        }
        if (list.isEmpty()) {
            Text("本仓暂无库位档案", fontSize = 13.5.sp, color = WmsColors.Muted)
        } else {
            list.chunked(2).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    row.forEach { s ->
                        SlotCard(vm, s.code, Modifier.weight(1f))
                    }
                    if (row.size == 1) Spacer(Modifier.weight(1f))
                }
            }
        }
    }
}

@Composable
private fun SlotCard(vm: WmsViewModel, code: String, modifier: Modifier) {
    val s = vm.data.slots.firstOrNull { it.code == code } ?: return
    val vr = if (s.cap > 0) Math.round(s.used / s.cap * 100) else 0
    val wr = if (s.wcap > 0) Math.round(s.wused.toDouble() / s.wcap * 100) else 0
    val status = when {
        s.used <= 0 && s.wused <= 0 -> "空置"
        vr > 100 || wr > 100 -> "超限"
        Math.max(vr, wr) >= 90 -> "满载"
        else -> "部分"
    }
    val color = when (status) {
        "超限" -> WmsColors.Danger
        "满载" -> WmsColors.Warning
        "空置" -> WmsColors.Muted
        else -> WmsColors.Success
    }
    val cust = s.cust?.let { Warehouse.customer(it) }

    Column(
        modifier
            .background(Color.White, RoundedCornerShape(13.dp))
            .border(2.dp, WmsColors.Line, RoundedCornerShape(13.dp))
            .padding(horizontal = 16.dp, vertical = 12.dp)
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text("$code 位", fontSize = 17.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
            Spacer(Modifier.weight(1f))
            Text("$status · ${Math.max(vr, wr)}%", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = color)
        }
        Spacer(Modifier.height(5.dp))
        Row(Modifier.fillMaxWidth()) {
            Text(s.shelf(), fontSize = 13.sp, color = WmsColors.Dim, modifier = Modifier.weight(1f))
            Text("${String.format("%.1f", s.used)} / ${String.format("%.1f", s.cap)} 方", fontSize = 13.sp, color = WmsColors.Dim)
        }
        Spacer(Modifier.height(3.dp))
        Row(Modifier.fillMaxWidth()) {
            Text(
                if (cust != null) cust.name + " · " + (s.mark ?: "无唛头") else "空位，可整批入",
                fontSize = 12.5.sp, color = WmsColors.Dim, modifier = Modifier.weight(1f), maxLines = 1
            )
            Text(
                "承重 ${String.format("%.2f", s.wused / 1000.0)} / ${String.format("%.1f", s.wcap / 1000.0)} 吨",
                fontSize = 12.5.sp, color = WmsColors.Dim
            )
        }
    }
}
