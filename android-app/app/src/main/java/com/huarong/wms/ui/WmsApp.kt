package com.huarong.wms.ui

import androidx.compose.foundation.background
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
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewmodel.compose.viewModel
import com.huarong.wms.Page
import com.huarong.wms.WmsViewModel
import com.huarong.wms.data.DateUtil
import com.huarong.wms.data.Warehouse
import kotlinx.coroutines.delay

@Composable
fun WmsApp(vm: WmsViewModel = viewModel()) {
    WmsTheme {
        LaunchedEffect(vm.ui.toast) {
            if (vm.ui.toast != null) {
                delay(1600)
                vm.clearToast()
            }
        }
        BoxWithConstraints(Modifier.fillMaxSize().background(WmsColors.TopBg)) {
            val factor = (maxWidth.value / 960f).coerceIn(0.85f, 1.6f)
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
    var clock by remember { mutableStateOf(DateUtil.nowDateTime()) }
    LaunchedEffect(Unit) {
        while (true) {
            clock = DateUtil.nowDateTime()
            delay(1000)
        }
    }
    BoxWithConstraints(
        Modifier
            .fillMaxWidth()
            .height(52.dp)
            .background(WmsColors.TopBg)
    ) {
        val narrow = maxWidth < 620.dp
        Row(
            Modifier
                .fillMaxSize()
                .padding(horizontal = if (narrow) 12.dp else 20.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                "华荣仓库 · 出入库",
                fontSize = if (narrow) 13.sp else 14.sp,
                fontWeight = FontWeight.ExtraBold,
                color = WmsColors.TopInk
            )
            if (!narrow) {
                Spacer(Modifier.width(10.dp))
                Text(clock, fontSize = 11.5.sp, color = WmsColors.TopDim)
            }
            Spacer(Modifier.weight(1f))
            if (ui.page == Page.BIND) {
                Text("未绑定设备", fontSize = 15.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.DangerOnDark)
            } else {
                Text(
                    Warehouse.whName(vm.data.device.wh),
                    fontSize = 15.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.TopInk
                )
                if (!narrow) {
                    Spacer(Modifier.width(10.dp))
                    Text(
                        "设备 " + vm.data.device.no,
                        fontSize = 12.sp, fontWeight = FontWeight.Bold, color = WmsColors.TopMuted
                    )
                }
            }
            Spacer(Modifier.width(if (narrow) 8.dp else 16.dp))
            GhostButton("重置演示", onClick = { vm.resetDemo() })
            Spacer(Modifier.width(8.dp))
            GhostButton("解绑演示", onClick = { vm.simulateUnbound() })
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
        Page.BIND -> BindScreen(vm)
        Page.HOME -> HomeScreen(vm)
        Page.SLOT_VIEW -> SlotViewScreen(vm)
        Page.ST_START -> StocktakeStartScreen(vm)
        Page.STOCKTAKE -> StocktakeScreen(vm)
        Page.ST_TYPE -> StocktakeTypeScreen(vm)
        Page.ST_QTY -> StocktakeQtyScreen(vm)
        Page.ST_SLOT_PICK -> StocktakeSlotScreen(vm)
        Page.ST_OK -> StocktakeOkScreen(vm)
        Page.RECENT -> RecentScreen(vm)
        Page.EDIT_IN -> EditInScreen(vm)
        Page.IN_CUST -> InCustScreen(vm)
        Page.IN_ITEM -> InItemScreen(vm)
        Page.IN_CONFIRM -> InConfirmScreen(vm)
        Page.IN_OK -> InOkScreen(vm)
        Page.OUT_CUST -> OutCustScreen(vm)
        Page.OUT_LIST -> OutListScreen(vm)
        Page.OUT_CONFIRM -> OutConfirmScreen(vm)
        Page.OUT_OK -> OutOkScreen(vm)
        Page.VOID_PWD -> VoidPwdScreen(vm)
        Page.VOID_LIST -> VoidListScreen(vm)
        Page.VOID_OK -> VoidOkScreen(vm)
    }
}
