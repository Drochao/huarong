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
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.Fmt

@Composable
fun HomeScreen(vm: WmsViewModel) {
    val ui = vm.ui
    val dashboard = ui.dashboard
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val landscape = maxWidth > maxHeight
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 22.dp, vertical = 14.dp)
        ) {
            // 顶栏只保留日期与仓库切换（品牌、用户与退出登录在全局顶栏）。
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(ui.today, fontSize = 18.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Ink)
                    Text(
                        "${DateUtil.weekdayCn(ui.today)} · ${vm.currentWarehouse?.name ?: "—"}",
                        fontSize = 12.5.sp, color = WmsColors.Dim
                    )
                }
                ui.warehouses.forEach { wh ->
                    val on = wh.id == ui.warehouseId
                    Box(
                        Modifier
                            .padding(start = 6.dp)
                            .background(if (on) WmsColors.Brand else Color.White, RoundedCornerShape(16.dp))
                            .border(1.dp, if (on) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(16.dp))
                            .clickable { vm.selectWarehouse(wh.id) }
                            .padding(horizontal = 11.dp, vertical = 5.dp)
                    ) {
                        Text(
                            wh.name, fontSize = 12.sp, fontWeight = FontWeight.Bold,
                            color = if (on) Color.White else WmsColors.Dim
                        )
                    }
                }
            }

            Spacer(Modifier.height(10.dp))
            Text(
                "今天已录 ${dashboard?.todayInbound ?: 0} 入库 / ${dashboard?.todayOutbound ?: 0} 出库" +
                    " · 在库 ${dashboard?.inStockBatches ?: 0} 批",
                fontSize = 13.sp, fontWeight = FontWeight.Bold, color = WmsColors.Dim
            )
            Spacer(Modifier.height(12.dp))

            // 两个大按钮：入库 / 出库
            Row(
                Modifier
                    .fillMaxWidth()
                    .height(if (landscape) 150.dp else 210.dp),
                horizontalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                BigAction(
                    title = "入库",
                    note = "收货 → 核对 → 确认库位",
                    color = WmsColors.Brand,
                    modifier = Modifier.weight(1f)
                ) { vm.startInbound() }
                BigAction(
                    title = "出库",
                    note = "选货 → 数量 → 应收合计",
                    color = WmsColors.Ink,
                    modifier = Modifier.weight(1f)
                ) { vm.startOutbound() }
            }

            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
                EntryCard(
                    title = "最近录入",
                    note = "本仓最近 ${ui.recent.size.coerceAtLeast(0)} 批 · 可改单",
                    modifier = Modifier.weight(1f)
                ) { vm.openRecent() }
                EntryCard(
                    title = "补录",
                    note = "昨天的货今天录",
                    modifier = Modifier.weight(1f),
                    accent = WmsColors.Warning
                ) { vm.startInbound(backfill = true) }
                EntryCard(
                    title = "库位",
                    note = "占用 ${ui.slots.count { it.usedCbm > 0.0 }}/${ui.slots.size}",
                    modifier = Modifier.weight(1f)
                ) { vm.openSlots() }
                EntryCard(
                    title = "盘点",
                    note = if ((dashboard?.lockedStocktakes ?: 0) > 0) "盘点进行中" else "开始月度盘点",
                    modifier = Modifier.weight(1f)
                ) { vm.openStocktake() }
            }

            Spacer(Modifier.height(8.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                SoftButton("库存查询", { vm.openStock() }, fontSize = 13)
                Spacer(Modifier.width(8.dp))
                SoftButton("基础资料", { vm.openBasic() }, fontSize = 13)
                Spacer(Modifier.weight(1f))
                // 作废是小入口：不做成大按钮，避免误触。
                Box(
                    Modifier
                        .clickable { vm.openVoid() }
                        .padding(horizontal = 8.dp, vertical = 6.dp)
                ) {
                    Text("作废单据 ›", fontSize = 12.sp, color = WmsColors.Danger, fontWeight = FontWeight.Bold)
                }
            }
            if (ui.loadError.isNotBlank()) {
                Spacer(Modifier.height(8.dp))
                ErrorBanner(ui.loadError, onRetry = { vm.reload() })
            }
        }
    }
}

@Composable
private fun BigAction(
    title: String,
    note: String,
    color: Color,
    modifier: Modifier = Modifier,
    onClick: () -> Unit
) {
    Box(
        modifier
            .fillMaxHeight()
            .background(color, RoundedCornerShape(18.dp))
            .clickable { onClick() }
            .padding(24.dp)
    ) {
        Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.Center) {
            Text(title, fontSize = 46.sp, fontWeight = FontWeight.ExtraBold, color = Color.White)
            Spacer(Modifier.height(6.dp))
            Text(note, fontSize = 14.sp, color = Color.White.copy(alpha = 0.78f))
        }
    }
}

@Composable
private fun EntryCard(
    title: String,
    note: String,
    modifier: Modifier = Modifier,
    accent: Color = WmsColors.Dim,
    onClick: () -> Unit
) {
    Column(
        modifier
            .height(76.dp)
            .background(Color.White, RoundedCornerShape(13.dp))
            .border(1.dp, WmsColors.Line, RoundedCornerShape(13.dp))
            .clickable { onClick() }
            .padding(horizontal = 14.dp, vertical = 11.dp),
        verticalArrangement = Arrangement.Center
    ) {
        Text(title, fontSize = 17.sp, fontWeight = FontWeight.ExtraBold, color = accent)
        Spacer(Modifier.height(2.dp))
        Text(note, fontSize = 11.5.sp, color = WmsColors.Muted, maxLines = 2)
    }
}

/** 首页与库存页共用的小统计条。 */
@Composable
fun HomeStat(label: String, value: String, modifier: Modifier = Modifier) {
    Column(modifier) {
        Text(label, fontSize = 11.5.sp, color = WmsColors.Muted)
        Text(value, fontSize = 17.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
    }
}

fun fmtMoney(v: Double): String = Fmt.money(v)
