package com.huarong.wms.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun KeyButton(
    text: String,
    modifier: Modifier = Modifier,
    height: Dp = 52.dp,
    onClick: () -> Unit
) {
    Box(
        modifier
            .height(height)
            .background(Color.White, RoundedCornerShape(10.dp))
            .border(1.dp, WmsColors.Line, RoundedCornerShape(10.dp))
            .clickable { onClick() },
        contentAlignment = Alignment.Center
    ) {
        Text(text, fontSize = 24.sp, fontWeight = FontWeight.Bold, color = WmsColors.Ink)
    }
}

@Composable
fun NumberKeypad(
    modifier: Modifier = Modifier,
    withDot: Boolean = true,
    keyHeight: Dp = 52.dp,
    gap: Dp = 9.dp,
    wideHeight: Dp = 56.dp,
    onKey: (String) -> Unit,
    wideText: String? = null,
    onWide: (() -> Unit)? = null
) {
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(gap)) {
        listOf(
            listOf("1", "2", "3"),
            listOf("4", "5", "6"),
            listOf("7", "8", "9"),
            listOf(".", "0", "⌫")
        ).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(gap)) {
                row.forEach { k ->
                    if (k == "." && !withDot) {
                        Box(Modifier.weight(1f))
                    } else {
                        KeyButton(k, Modifier.weight(1f), keyHeight) { onKey(k) }
                    }
                }
            }
        }
        if (wideText != null && onWide != null) {
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(wideHeight)
                    .background(WmsColors.Brand, RoundedCornerShape(10.dp))
                    .clickable { onWide() },
                contentAlignment = Alignment.Center
            ) {
                Text(wideText, fontSize = 18.sp, fontWeight = FontWeight.Bold, color = Color.White)
            }
        }
    }
}

@Composable
fun QuantityField(
    label: String,
    value: String,
    active: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    fieldHeight: Int = 62
) {
    Column(modifier) {
        Text(label, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, color = WmsColors.Dim)
        Box(
            Modifier
                .fillMaxWidth()
                .height(fieldHeight.dp)
                .background(if (active) WmsColors.BrandSoft else Color.White, RoundedCornerShape(11.dp))
                .border(
                    (if (active) 2 else 2).dp,
                    if (active) WmsColors.Brand else WmsColors.Line,
                    RoundedCornerShape(11.dp)
                )
                .clickable { onClick() }
                .padding(horizontal = 18.dp),
            contentAlignment = Alignment.CenterEnd
        ) {
            Text(
                if (value.isBlank()) "0" else value,
                fontSize = 29.sp,
                fontWeight = FontWeight.ExtraBold,
                color = WmsColors.Ink
            )
        }
    }
}

@Composable
fun AmountField(value: Double, onValueChange: (Double) -> Unit, modifier: Modifier = Modifier) {
    val text = remember {
        mutableStateOf(if (value == Math.floor(value)) value.toInt().toString() else value.toString())
    }
    BasicTextField(
        value = text.value,
        onValueChange = { s ->
            text.value = s
            onValueChange(s.toDoubleOrNull() ?: 0.0)
        },
        modifier = modifier,
        textStyle = TextStyle(
            fontSize = 13.sp, fontWeight = FontWeight.Bold,
            color = WmsColors.Ink, textAlign = TextAlign.End
        ),
        singleLine = true,
        decorationBox = { inner ->
            Box(
                Modifier
                    .background(Color.White, RoundedCornerShape(6.dp))
                    .border(1.dp, WmsColors.Line, RoundedCornerShape(6.dp))
                    .padding(horizontal = 5.dp, vertical = 3.dp)
            ) {
                if (text.value.isEmpty()) {
                    Text("0", fontSize = 13.sp, color = WmsColors.Muted, modifier = Modifier.fillMaxWidth(), textAlign = TextAlign.End)
                }
                inner()
            }
        }
    )
}
