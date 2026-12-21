package com.huarong.wms.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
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
import com.huarong.wms.data.Fmt
import com.huarong.wms.data.Warehouse

/**
 * 登录后的仓库入口：后台没有可用仓时停留在此页并提示，
 * 只有一个仓时由 ViewModel 自动选中，不会进入本页。
 */
@Composable
fun WarehouseSelectScreen(vm: WmsViewModel) {
    val ui = vm.ui
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val columns = if (maxWidth >= 640.dp) 2 else 1
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 24.dp, vertical = 18.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Column {
                KTitle("选择仓库")
                KSub("登录成功。请选择本机所在仓库，选择结果会保存在本机；多仓时可在顶栏切换。")
            }
            if (ui.loadError.isNotBlank()) {
                ErrorBanner(ui.loadError, onRetry = { vm.reload() })
            }
            when {
                ui.loading && ui.warehouses.isEmpty() -> EmptyHint("正在加载仓库…")
                ui.warehouses.isEmpty() -> {
                    EmptyHint("后台未返回可用仓库，请联系管理员检查仓库档案后重试")
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        SoftButton("重试", { vm.reload() })
                        SoftButton("退出登录", { vm.logout() })
                    }
                }
                else -> ui.warehouses.chunked(columns).forEach { row ->
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        row.forEach { warehouse ->
                            WarehouseCard(
                                warehouse = warehouse,
                                current = warehouse.id == ui.warehouseId,
                                modifier = Modifier.weight(1f),
                                onPick = { vm.selectWarehouse(warehouse.id) }
                            )
                        }
                        repeat(columns - row.size) { Spacer(Modifier.weight(1f)) }
                    }
                }
            }
            Spacer(Modifier.height(4.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "设备 ${ui.deviceCode} · ${ui.user?.displayName ?: "-"}",
                    fontSize = 12.5.sp, color = WmsColors.Muted
                )
                Spacer(Modifier.weight(1f))
                if (ui.warehouses.isNotEmpty()) {
                    SoftButton("退出登录", { vm.logout() })
                }
            }
        }
    }
}

@Composable
private fun WarehouseCard(
    warehouse: Warehouse,
    current: Boolean,
    modifier: Modifier = Modifier,
    onPick: () -> Unit
) {
    val active = warehouse.status == "active"
    Column(
        modifier
            .background(if (current) WmsColors.BrandSoft else Color.White, RoundedCornerShape(14.dp))
            .border(
                2.dp,
                if (current) WmsColors.Brand else WmsColors.Line,
                RoundedCornerShape(14.dp)
            )
            .clickable(enabled = active) { onPick() }
            .padding(horizontal = 18.dp, vertical = 14.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(warehouse.name, fontSize = 19.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Ink)
            Spacer(Modifier.weight(1f))
            when {
                current -> Badge("当前", WmsColors.Brand, Color.White)
                !active -> Badge("停用")
                else -> Text(
                    warehouse.code,
                    fontSize = 12.5.sp, fontWeight = FontWeight.Bold, color = WmsColors.Brand
                )
            }
        }
        Spacer(Modifier.height(3.dp))
        Text(
            "${warehouse.code} · ${warehouse.address.ifBlank { "地址未填" }}",
            fontSize = 12.5.sp, color = WmsColors.Dim
        )
        Text(
            "库位 ${warehouse.slotCount} 个 · 可用 ${Fmt.num(warehouse.availableCbm)} 方",
            fontSize = 12.5.sp, color = WmsColors.Muted
        )
    }
}
