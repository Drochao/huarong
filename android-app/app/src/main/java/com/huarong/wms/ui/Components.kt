package com.huarong.wms.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.data.Customer

@Composable
fun KTitle(text: String, modifier: Modifier = Modifier) {
    Text(
        text,
        modifier = modifier,
        fontSize = 26.sp,
        fontWeight = FontWeight.ExtraBold,
        color = WmsColors.Ink,
        lineHeight = 32.sp
    )
}

@Composable
fun KSub(text: String, modifier: Modifier = Modifier) {
    Text(text, modifier = modifier, fontSize = 14.sp, color = WmsColors.Dim)
}

@Composable
fun BackButton(text: String = "← 返回", onClick: () -> Unit) {
    Box(
        Modifier
            .background(WmsColors.LineSoft, RoundedCornerShape(9.dp))
            .clickable { onClick() }
            .padding(horizontal = 16.dp, vertical = 9.dp)
    ) {
        Text(text, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Dim)
    }
}

@Composable
fun GhostButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    hPadding: Int = 12,
    fontSize: Int = 12
) {
    Box(
        modifier
            .border(BorderStroke(1.dp, WmsColors.TopAccent), RoundedCornerShape(8.dp))
            .clickable { onClick() }
            .padding(horizontal = hPadding.dp, vertical = 7.dp)
    ) {
        Text(text, fontSize = fontSize.sp, color = WmsColors.TopDim, maxLines = 1)
    }
}

@Composable
fun PrimaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    color: Color = WmsColors.Brand,
    enabled: Boolean = true,
    height: Int = 64,
    fontSize: Int = 21
) {
    Button(
        onClick = onClick,
        modifier = modifier.fillMaxWidth().height(height.dp),
        enabled = enabled,
        shape = RoundedCornerShape(12.dp),
        colors = ButtonDefaults.buttonColors(
            containerColor = color,
            contentColor = Color.White,
            disabledContainerColor = WmsColors.Disabled,
            disabledContentColor = Color.White
        )
    ) {
        Text(text, fontSize = fontSize.sp, fontWeight = FontWeight.ExtraBold)
    }
}

@Composable
fun SoftButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    bg: Color = WmsColors.LineSoft,
    fg: Color = WmsColors.Dim,
    fontSize: Int = 14
) {
    Box(
        modifier
            .background(bg, RoundedCornerShape(9.dp))
            .clickable { onClick() }
            .padding(horizontal = 14.dp, vertical = 9.dp)
    ) {
        Text(text, fontSize = fontSize.sp, fontWeight = FontWeight.Bold, color = fg)
    }
}

@Composable
fun Badge(text: String, bg: Color = WmsColors.LineSoft, fg: Color = WmsColors.Muted) {
    Box(
        Modifier.background(bg, RoundedCornerShape(20.dp)).padding(horizontal = 9.dp, vertical = 2.dp)
    ) {
        Text(text, fontSize = 12.sp, fontWeight = FontWeight.Bold, color = fg)
    }
}

@Composable
fun CustomerGrid(customers: List<Customer>, onPick: (Long) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val columns = if (maxWidth >= 560.dp) 2 else 1
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            customers.chunked(columns).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.fillMaxWidth()) {
                    row.forEach { c ->
                        Box(
                            Modifier
                                .weight(1f)
                                .height(96.dp)
                                .background(Color.White, RoundedCornerShape(14.dp))
                                .border(2.dp, WmsColors.Line, RoundedCornerShape(14.dp))
                                .clickable { onPick(c.id) }
                                .padding(horizontal = 20.dp, vertical = 14.dp),
                            contentAlignment = Alignment.CenterStart
                        ) {
                            Column {
                                Text(c.name, fontSize = 20.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                                Text(
                                    listOf(c.alias, c.code).filter { it.isNotBlank() }.joinToString(" · "),
                                    fontSize = 13.sp,
                                    color = WmsColors.Dim
                                )
                            }
                        }
                    }
                    repeat(columns - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
fun LabeledField(
    label: String,
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    password: Boolean = false,
    keyboardType: KeyboardType = KeyboardType.Text
) {
    Column(modifier) {
        Text(label, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Dim)
        Spacer(Modifier.height(5.dp))
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = true,
            textStyle = TextStyle(
                fontSize = 18.sp,
                fontWeight = FontWeight.SemiBold,
                color = WmsColors.Ink
            ),
            visualTransformation = if (password) PasswordVisualTransformation() else VisualTransformation.None,
            keyboardOptions = KeyboardOptions(keyboardType = keyboardType),
            modifier = Modifier
                .fillMaxWidth()
                .background(Color.White, RoundedCornerShape(10.dp))
                .border(2.dp, WmsColors.Line, RoundedCornerShape(10.dp))
                .padding(horizontal = 14.dp, vertical = 14.dp),
            decorationBox = { inner ->
                Box {
                    if (value.isEmpty() && placeholder.isNotEmpty()) {
                        Text(placeholder, fontSize = 15.sp, color = WmsColors.Muted)
                    }
                    inner()
                }
            }
        )
    }
}

@Composable
fun ErrorBanner(message: String?, onRetry: (() -> Unit)? = null) {
    if (message.isNullOrBlank()) return
    Row(
        Modifier
            .fillMaxWidth()
            .background(WmsColors.DangerSoft, RoundedCornerShape(10.dp))
            .border(1.dp, WmsColors.Danger, RoundedCornerShape(10.dp))
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(message, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Danger, modifier = Modifier.weight(1f))
        if (onRetry != null) {
            Spacer(Modifier.width(8.dp))
            SoftButton("重试", onRetry, bg = WmsColors.DangerSoft, fg = WmsColors.Danger, fontSize = 12)
        }
    }
}

@Composable
fun EmptyHint(text: String) {
    Column(
        Modifier.fillMaxWidth().padding(vertical = 36.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Text("—", fontSize = 30.sp, color = WmsColors.Muted)
        Text(text, fontSize = 14.sp, color = WmsColors.Muted, textAlign = TextAlign.Center)
    }
}

@Composable
fun SummaryCard(content: @Composable ColumnScope.() -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .background(Color.White, RoundedCornerShape(13.dp))
            .border(1.dp, WmsColors.Line, RoundedCornerShape(13.dp))
            .padding(horizontal = 18.dp, vertical = 6.dp)
    ) {
        content()
    }
}

@Composable
fun ColumnScope.SummaryRow(label: String, value: String, note: String? = null) {
    Row(
        Modifier.fillMaxWidth().padding(vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(label, fontSize = 15.sp, color = WmsColors.Dim, modifier = Modifier.weight(1f))
        Text(value, fontSize = 17.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
        if (note != null) {
            Spacer(Modifier.width(6.dp))
            Text(note, fontSize = 11.5.sp, color = WmsColors.Muted)
        }
    }
    Box(Modifier.fillMaxWidth().height(1.dp).background(WmsColors.LineSoft))
}

@Composable
fun OkPage(
    mark: String,
    title: String,
    line1: String,
    line2: String? = null,
    color: Color = WmsColors.Success
) {
    Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
        Column(
            Modifier
                .fillMaxSize()
                .background(color, RoundedCornerShape(18.dp))
                .padding(28.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center
        ) {
            Text(mark, fontSize = 84.sp, color = Color.White)
            Text(title, fontSize = 27.sp, fontWeight = FontWeight.ExtraBold, color = Color.White)
            Spacer(Modifier.height(8.dp))
            Text(line1, fontSize = 16.5.sp, color = Color.White, textAlign = TextAlign.Center, lineHeight = 24.sp)
            if (line2 != null) {
                Spacer(Modifier.height(4.dp))
                Text(line2, fontSize = 16.5.sp, color = Color.White, textAlign = TextAlign.Center, lineHeight = 24.sp)
            }
            Spacer(Modifier.height(14.dp))
            Text("稍后自动返回首页", fontSize = 13.sp, color = Color.White.copy(alpha = 0.72f))
        }
    }
}

@Composable
fun DividerLine() {
    Box(Modifier.fillMaxWidth().height(1.dp).background(WmsColors.LineSoft))
}
