package com.huarong.wms.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

object WmsColors {
    val Green = Color(0xFF137A4B)
    val Blue = Color(0xFF1D5FBF)
    val Amber = Color(0xFFB06B00)
    val Red = Color(0xFFC0392B)
    val Ink = Color(0xFF12161C)
    val Dim = Color(0xFF6B7684)
    val Muted = Color(0xFF8A94A2)
    val Line = Color(0xFFDDE3EA)
    val ScreenBg = Color(0xFFF7F9FB)
    val Panel = Color(0xFFFFFFFF)
    val StatusBg = Color(0xFF10202F)
    val StatusInk = Color(0xFFDBE7F5)
    val StatusGreen = Color(0xFF7FD6A8)
    val StatusYellow = Color(0xFFFFD479)
    val SoftGreen = Color(0xFFE8F5EE)
    val SoftBlue = Color(0xFFE9F0FC)
    val SoftRed = Color(0xFFFDEcea)
    val SoftAmber = Color(0xFFFDF3E0)
    val TopBg = Color(0xFF0E1319)
}

@Composable
fun WmsTheme(content: @Composable () -> Unit) {
    val scheme = lightColorScheme(
        primary = WmsColors.Green,
        onPrimary = Color.White,
        secondary = WmsColors.Blue,
        onSecondary = Color.White,
        background = WmsColors.ScreenBg,
        onBackground = WmsColors.Ink,
        surface = Color.White,
        onSurface = WmsColors.Ink,
        error = WmsColors.Red
    )
    MaterialTheme(colorScheme = scheme, content = content)
}
