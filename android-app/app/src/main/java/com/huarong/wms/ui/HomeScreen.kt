package com.huarong.wms.ui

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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.Page
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.Fmt

@Composable
fun HomeScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val warehouse = vm.currentWarehouse
    val dashboard = ui.dashboard
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                KTitle("今天要做什么？")
                KSub(ui.today + " " + DateUtil.weekdayCn(ui.today) + " · " + Fmt.warehouseLabel(warehouse))
            }
            SoftButton("退出登录", { vm.logout() }, fontSize = 13)
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                "● 已连接 ${ui.baseUrl.trimEnd('/')}",
                fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Success
            )
            Spacer(Modifier.width(10.dp))
            Text(
                "用户 ${ui.user?.displayName ?: "-"}（${roleLabel(ui.user?.role)}）· 设备 ${ui.deviceCode}",
                fontSize = 12.5.sp, color = WmsColors.Muted
            )
        }
        if (dashboard != null) {
            Row(
                Modifier
                    .fillMaxWidth()
                    .background(Color.White, RoundedCornerShape(12.dp))
                    .border(1.dp, WmsColors.Line, RoundedCornerShape(12.dp))
                    .padding(horizontal = 16.dp, vertical = 11.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("全仓在库", fontSize = 12.5.sp, color = WmsColors.Muted)
                Spacer(Modifier.width(8.dp))
                Text(
                    "${dashboard.inStockBatches} 批 · ${dashboard.inStockBoxes} 箱 · ${Fmt.num(dashboard.inStockCbm)} 方",
                    fontSize = 15.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Ink
                )
                Spacer(Modifier.weight(1f))
                Text("今日出库 ${dashboard.todayOutbound} 单", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = WmsColors.Brand)
            }
        }
        if (ui.warehouses.isNotEmpty()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("当前仓库", fontSize = 12.5.sp, color = WmsColors.Muted)
                Spacer(Modifier.width(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                    ui.warehouses.forEach { wh ->
                        val on = wh.id == ui.warehouseId
                        Box(
                            Modifier
                                .background(if (on) WmsColors.Brand else Color.White, RoundedCornerShape(20.dp))
                                .border(1.dp, if (on) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(20.dp))
                                .clickable { vm.selectWarehouse(wh.id) }
                                .padding(horizontal = 12.dp, vertical = 6.dp)
                        ) {
                            Text(
                                wh.code, fontSize = 12.5.sp, fontWeight = FontWeight.Bold,
                                color = if (on) Color.White else WmsColors.Dim
                            )
                        }
                    }
                }
                Spacer(Modifier.weight(1f))
                Text(
                    if (warehouse != null) "${warehouse.name} · 可用 ${Fmt.num(warehouse.availableCbm)} 方"
                    else "加载仓库中…",
                    fontSize = 12.sp, color = WmsColors.Muted
                )
            }
        }
        ErrorBanner(ui.loadError.ifBlank { null }, onRetry = { vm.reload() })
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val fourAcross = maxWidth >= 760.dp
            if (fourAcross) {
                Row(Modifier.fillMaxWidth().height(230.dp), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                    BigAction("📦", "入库", "录入新到货", WmsColors.Brand, Modifier.weight(1f)) { vm.startInbound() }
                    BigAction("🚚", "出库", "提货与结算", WmsColors.Accent, Modifier.weight(1f)) { vm.startOutbound() }
                    BigAction("📊", "库存", "实时在库", WmsColors.Success, Modifier.weight(1f)) { vm.openStock() }
                    BigAction("🗂", "基础资料", "客户/品名/库位", WmsColors.Warning, Modifier.weight(1f)) { vm.openBasic() }
                }
            } else {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Row(Modifier.fillMaxWidth().height(150.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        BigAction("📦", "入库", "录入新到货", WmsColors.Brand, Modifier.weight(1f)) { vm.startInbound() }
                        BigAction("🚚", "出库", "提货与结算", WmsColors.Accent, Modifier.weight(1f)) { vm.startOutbound() }
                    }
                    Row(Modifier.fillMaxWidth().height(150.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        BigAction("📊", "库存", "实时在库", WmsColors.Success, Modifier.weight(1f)) { vm.openStock() }
                        BigAction("🗂", "基础资料", "客户/品名/库位", WmsColors.Warning, Modifier.weight(1f)) { vm.openBasic() }
                    }
                }
            }
        }
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            SoftButton("库位情况", { vm.go(Page.SLOTS) }, fontSize = 13)
            Spacer(Modifier.width(8.dp))
            SoftButton("刷新", { vm.reload() }, fontSize = 13)
            Spacer(Modifier.weight(1f))
            Text("数据来自办公室后台 /api/v1", fontSize = 12.sp, color = WmsColors.Muted)
        }
    }
}

@Composable
private fun BigAction(
    icon: String,
    label: String,
    hint: String,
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
            Text(icon, fontSize = 54.sp)
            Text(label, fontSize = 22.sp, fontWeight = FontWeight.ExtraBold, color = Color.White)
            Text(hint, fontSize = 12.5.sp, color = Color.White.copy(alpha = 0.78f))
        }
    }
}

private fun roleLabel(role: String?): String = when (role) {
    "admin" -> "管理员"
    "clerk" -> "文员"
    else -> role ?: "-"
}
