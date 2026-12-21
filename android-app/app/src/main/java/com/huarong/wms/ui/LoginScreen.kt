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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.WmsViewModel

@Composable
fun LoginScreen(vm: WmsViewModel) {
    val ui = vm.ui
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .background(WmsColors.BrandStrong)
    ) {
        val compact = maxWidth < 720.dp
        val dense = maxHeight < 620.dp
        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 24.dp, vertical = if (dense) 10.dp else 22.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center
        ) {
            if (!compact) {
                Row(
                    Modifier.fillMaxWidth().widthIn(max = 980.dp),
                    horizontalArrangement = Arrangement.spacedBy(40.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    BrandPanel(Modifier.weight(1f))
                    LoginCard(vm, Modifier.widthIn(max = 460.dp), dense)
                }
            } else {
                BrandPanel(Modifier.fillMaxWidth(), compact = true)
                Spacer(Modifier.height(16.dp))
                LoginCard(vm, Modifier.fillMaxWidth(), dense)
            }
        }
    }
}

@Composable
private fun BrandPanel(modifier: Modifier, compact: Boolean = false) {
    Column(modifier) {
        Text("华荣仓储", fontSize = if (compact) 30.sp else 40.sp, fontWeight = FontWeight.ExtraBold, color = Color.White)
        Spacer(Modifier.height(4.dp))
        Text(
            "仓库出入库 · 现场端",
            fontSize = if (compact) 16.sp else 20.sp,
            fontWeight = FontWeight.Bold,
            color = WmsColors.TopAccent
        )
    }
}

@Composable
private fun LoginCard(vm: WmsViewModel, modifier: Modifier = Modifier, dense: Boolean = false) {
    val ui = vm.ui
    Column(
        modifier
            .background(Color.White, RoundedCornerShape(18.dp))
            .padding(horizontal = 26.dp, vertical = if (dense) 12.dp else 24.dp),
        verticalArrangement = Arrangement.spacedBy(if (dense) 8.dp else 14.dp)
    ) {
        Column {
            Text("登录", fontSize = if (dense) 21.sp else 24.sp, fontWeight = FontWeight.ExtraBold, color = WmsColors.Ink)
        }
        LabeledField(
            label = "用户名",
            value = ui.username,
            onValueChange = vm::onUsernameChange,
            placeholder = "请输入用户名",
            keyboardType = KeyboardType.Text
        )
        LabeledField(
            label = "密码",
            value = ui.password,
            onValueChange = vm::onPasswordChange,
            placeholder = "请输入密码",
            password = true,
            keyboardType = KeyboardType.Password
        )
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier
                    .background(
                        if (ui.remember) WmsColors.BrandSoft else WmsColors.LineSoft,
                        RoundedCornerShape(7.dp)
                    )
                    .border(
                        1.dp,
                        if (ui.remember) WmsColors.BrandLine else WmsColors.Line,
                        RoundedCornerShape(7.dp)
                    )
                    .padding(horizontal = 10.dp, vertical = 6.dp)
                    .clickable { vm.onRememberChange(!ui.remember) }
            ) {
                Text(
                    (if (ui.remember) "✓ " else "") + "保持登录",
                    fontSize = 12.5.sp,
                    fontWeight = FontWeight.Bold,
                    color = if (ui.remember) WmsColors.Brand else WmsColors.Muted
                )
            }
        }
        if (ui.loginError.isNotBlank()) {
            Box(
                Modifier
                    .fillMaxWidth()
                    .background(WmsColors.DangerSoft, RoundedCornerShape(9.dp))
                    .padding(horizontal = 12.dp, vertical = 9.dp)
            ) {
                Text(ui.loginError, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Danger)
            }
        }
        PrimaryButton(
            if (ui.loginBusy) "正在登录…" else "登录",
            onClick = { vm.login() },
            enabled = !ui.loginBusy,
            height = if (dense) 50 else 58,
            fontSize = if (dense) 17 else 19
        )
    }
}
