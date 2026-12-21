package com.huarong.wms.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewmodel.compose.viewModel
import com.huarong.wms.Page
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.Fmt
import kotlinx.coroutines.delay

@Composable
fun WmsApp(vm: WmsViewModel = viewModel()) {
    WmsTheme {
        LaunchedEffect(Unit) { vm.bootstrap() }
        LaunchedEffect(vm.ui.toast) {
            if (vm.ui.toast != null) {
                delay(1800)
                vm.clearToast()
            }
        }
        if (vm.ui.page == Page.LOGIN) {
            LoginScreen(vm)
            return@WmsTheme
        }
        BoxWithConstraints(Modifier.fillMaxSize().background(WmsColors.TopBg)) {
            val factor = (maxWidth.value / 960f).coerceIn(0.85f, 1.5f)
            val density = LocalDensity.current
            CompositionLocalProvider(
                LocalDensity provides Density(density.density * factor, density.fontScale)
            ) {
                Column(Modifier.fillMaxSize()) {
                    TopBar(vm)
                    Box(Modifier.weight(1f).fillMaxWidth().background(WmsColors.ScreenBg)) {
                        ScreenRouter(vm)
                        ToastOverlay(vm)
                    }
                }
            }
        }
    }
}

@Composable
private fun TopBar(vm: WmsViewModel) {
    val ui = vm.ui
    val canSwitch = ui.warehouses.count { it.status == "active" } > 1
    var clock by remember { mutableStateOf(DateUtil.nowDateTime()) }
    LaunchedEffect(Unit) {
        while (true) {
            clock = DateUtil.nowDateTime()
            delay(1000)
        }
    }
    BoxWithConstraints(Modifier.fillMaxWidth().height(52.dp).background(WmsColors.TopBg)) {
        val narrow = maxWidth < 700.dp
        Row(
            Modifier.fillMaxSize().padding(start = if (narrow) 12.dp else 18.dp, end = if (narrow) 10.dp else 18.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                if (narrow) "华荣仓库" else "华荣仓库 · 出入库",
                fontSize = 14.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.TopInk
            )
            if (!narrow) {
                Spacer(Modifier.width(10.dp))
                Text(clock, fontSize = 11.5.sp, color = WmsColors.TopDim)
            }
            if (narrow) {
                // 竖屏：仓库码占剩余宽度并右对齐，退出按钮先量好，避免右侧被裁切。
                // 多仓时可点仓库码回到选仓页切换。
                Row(
                    Modifier
                        .weight(1f)
                        .clickable(enabled = canSwitch) { vm.openWarehousePicker() }
                        .padding(horizontal = 8.dp),
                    horizontalArrangement = Arrangement.End,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        vm.currentWarehouse?.code ?: "—",
                        fontSize = 13.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.TopInk,
                        textAlign = TextAlign.End, maxLines = 1
                    )
                    if (canSwitch) {
                        Text(" ⇄", fontSize = 13.sp, color = WmsColors.TopAccent)
                    }
                }
            } else {
                Spacer(Modifier.weight(1f))
                Row(
                    Modifier.clickable(enabled = canSwitch) { vm.openWarehousePicker() },
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        Fmt.warehouseLabel(vm.currentWarehouse),
                        fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.TopInk
                    )
                    if (canSwitch) {
                        Spacer(Modifier.width(6.dp))
                        Text("切换", fontSize = 11.sp, fontWeight = FontWeight.Bold, color = WmsColors.TopAccent)
                    }
                }
                Spacer(Modifier.width(10.dp))
                Text(
                    "${ui.user?.displayName ?: "-"} · 设备 ${ui.deviceCode}",
                    fontSize = 12.sp, fontWeight = FontWeight.Bold, color = WmsColors.TopMuted
                )
                Spacer(Modifier.width(14.dp))
            }
            GhostButton(
                if (narrow) "退出" else "退出登录",
                onClick = { vm.logout() },
                hPadding = if (narrow) 9 else 12,
                fontSize = if (narrow) 11 else 12
            )
        }
    }
}

@Composable
private fun ToastOverlay(vm: WmsViewModel) {
    val msg = vm.ui.toast ?: return
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
        Box(
            Modifier
                .padding(start = 22.dp, end = 22.dp, bottom = 22.dp)
                .background(WmsColors.BrandStrong, RoundedCornerShape(11.dp))
                .padding(horizontal = 18.dp, vertical = 13.dp)
        ) {
            Text(msg, fontSize = 14.5.sp, color = Color.White)
        }
    }
}

@Composable
private fun ScreenRouter(vm: WmsViewModel) {
    when (vm.ui.page) {
        Page.LOGIN -> LoginScreen(vm)
        Page.SELECT_WAREHOUSE -> WarehouseSelectScreen(vm)
        Page.HOME -> HomeScreen(vm)
        Page.BASIC -> BasicDataScreen(vm)
        Page.SLOTS -> SlotListScreen(vm)
        Page.STOCK -> StockScreen(vm)
        Page.IN_CUST -> InCustScreen(vm)
        Page.IN_ITEM -> InItemScreen(vm)
        Page.IN_CONFIRM -> InConfirmScreen(vm)
        Page.IN_SLOT -> InSlotScreen(vm)
        Page.IN_OK -> InOkScreen(vm)
        Page.OUT_CUST -> OutCustScreen(vm)
        Page.OUT_LIST -> OutListScreen(vm)
        Page.OUT_CONFIRM -> OutConfirmScreen(vm)
        Page.OUT_OK -> OutOkScreen(vm)
        Page.RECENT -> RecentScreen(vm)
        Page.EDIT_IN -> EditInScreen(vm)
        Page.VOID_PWD -> VoidPasswordScreen(vm)
        Page.VOID_LIST -> VoidListScreen(vm)
        Page.VOID_OK -> VoidOkScreen(vm)
        Page.ST_START -> StocktakeStartScreen(vm)
        Page.ST_ITEM -> StocktakeItemScreen(vm)
        Page.ST_OK -> StocktakeOkScreen(vm)
    }
}
