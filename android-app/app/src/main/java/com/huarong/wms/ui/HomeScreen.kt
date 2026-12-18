package com.huarong.wms.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.Warehouse
import com.huarong.wms.startInbound
import com.huarong.wms.startOutbound
import com.huarong.wms.openStocktake
import com.huarong.wms.openRecent
import com.huarong.wms.openVoidFlow

@Composable
fun HomeScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val wh = vm.data.device.wh
    val mine = vm.data.inventory.filter { it.wh == wh }
    val inToday = mine.count { it.inDate == ui.today && it.status != "void" }
    val outToday = vm.data.outs.count { it.wh == wh && it.date == ui.today && !it.voided }

    Column(Modifier.fillMaxSize().padding(horizontal = 24.dp, vertical = 18.dp)) {
        Column {
            KTitle("今天要做什么？")
            KSub(ui.today + " " + DateUtil.weekdayCn(ui.today) + " · " + Warehouse.whName(wh))
        }
        Spacer(Modifier.height(12.dp))
        if (ui.offline) {
            Box(
                Modifier
                    .fillMaxWidth()
                    .background(WmsColors.WarningSoft, RoundedCornerShape(9.dp))
                    .padding(horizontal = 12.dp, vertical = 8.dp)
            ) {
                Text(
                    "离线中 · ${ui.pending} 笔待上传，联网后自动上传",
                    fontSize = 13.sp, color = WmsColors.Warning
                )
            }
        } else {
            Text(
                "● 已连接云端 · 今天已录 $inToday 入库 / $outToday 出库",
                fontSize = 13.5.sp, color = WmsColors.Muted
            )
        }
        Spacer(Modifier.height(12.dp))
        Row(Modifier.weight(1f).fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            BigAction("📦", "入库", WmsColors.Brand, Modifier.weight(1f)) { vm.startInbound(false) }
            BigAction("🚚", "出库", WmsColors.Accent, Modifier.weight(1f)) { vm.startOutbound() }
        }
        Spacer(Modifier.height(12.dp))
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            SoftButton(if (ui.offline) "模拟恢复联网" else "模拟断网", { vm.toggleOffline() }, fontSize = 13)
            Spacer(Modifier.weight(1f))
            SoftButton("最近录入 $inToday", { vm.openRecent() }, fontSize = 14)
            Spacer(Modifier.width(8.dp))
            SoftButton("补录", { vm.startInbound(true) }, fontSize = 14)
            Spacer(Modifier.width(8.dp))
            SoftButton("库位", { vm.go(com.huarong.wms.Page.SLOT_VIEW) }, fontSize = 14)
            Spacer(Modifier.width(8.dp))
            SoftButton("盘点", { vm.openStocktake() }, fontSize = 14)
            Spacer(Modifier.width(12.dp))
            Box(
                Modifier
                    .background(Color.Transparent, RoundedCornerShape(9.dp))
                    .clickable { vm.openVoidFlow() }
                    .padding(horizontal = 10.dp, vertical = 7.dp)
            ) {
                Text("作废", fontSize = 12.5.sp, color = WmsColors.Muted)
            }
        }
    }
}

@Composable
private fun BigAction(
    icon: String,
    label: String,
    color: Color,
    modifier: Modifier,
    onClick: () -> Unit
) {
    Box(
        modifier
            .fillMaxHeight()
            .background(color, RoundedCornerShape(16.dp))
            .clickable { onClick() },
        contentAlignment = Alignment.Center
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text(icon, fontSize = 76.sp)
            Text(label, fontSize = 24.sp, fontWeight = FontWeight.ExtraBold, color = Color.White)
        }
    }
}
