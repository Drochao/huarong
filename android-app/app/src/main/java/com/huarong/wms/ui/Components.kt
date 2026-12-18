package com.huarong.wms.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.data.Customer

@Composable
fun KTitle(text: String, modifier: Modifier = Modifier, fontSize: Int = 26) {
    Text(
        text,
        modifier = modifier,
        fontSize = fontSize.sp,
        fontWeight = FontWeight.ExtraBold,
        color = WmsColors.Ink,
        lineHeight = (fontSize + 6).sp
    )
}

@Composable
fun KSub(text: String, modifier: Modifier = Modifier, fontSize: Int = 14) {
    Text(text, modifier = modifier, fontSize = fontSize.sp, color = WmsColors.Dim)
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
fun GhostButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    Box(
        modifier
            .border(BorderStroke(1.dp, WmsColors.TopAccent), RoundedCornerShape(8.dp))
            .clickable { onClick() }
            .padding(horizontal = 12.dp, vertical = 7.dp)
    ) {
        Text(text, fontSize = 12.sp, color = WmsColors.TopDim)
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
fun CustomerGrid(customers: List<Customer>, onPick: (Int) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        customers.chunked(2).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                row.forEach { c ->
                    Box(
                        Modifier
                            .weight(1f)
                            .height(104.dp)
                            .background(Color.White, RoundedCornerShape(14.dp))
                            .border(2.dp, WmsColors.Line, RoundedCornerShape(14.dp))
                            .clickable { onPick(c.id) }
                            .padding(horizontal = 20.dp, vertical = 16.dp),
                        contentAlignment = Alignment.CenterStart
                    ) {
                        Column {
                            Text(c.name, fontSize = 21.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
                            Text(c.alias, fontSize = 13.5.sp, color = WmsColors.Dim)
                        }
                    }
                }
                if (row.size == 1) Spacer(Modifier.weight(1f))
            }
        }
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
        Modifier.fillMaxWidth().padding(vertical = 9.dp),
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
