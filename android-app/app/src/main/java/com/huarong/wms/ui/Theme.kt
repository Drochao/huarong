package com.huarong.wms.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

/**
 * 与 admin-web/src/styles.css、docs/UI设计规范.md 对齐的现场端色板。
 * 主色负责品牌与交互，墨绿只表达成功，橙色表达需关注，红色表达阻断。
 */
object WmsColors {
    /* ---------- 品牌色（后台同源） ---------- */
    val Brand = Color(0xFF0C1B55)
    val BrandStrong = Color(0xFF091240)
    val BrandSoft = Color(0xFFE9EDF8)
    val BrandLine = Color(0xFFC9D3EC)
    val Accent = Color(0xFF1F4A9E)
    val AccentSoft = Color(0xFFEAEEF8)

    /* ---------- 语义色（docs/UI设计规范.md §2.5） ---------- */
    val Success = Color(0xFF245B33)
    val SuccessStrong = Color(0xFF1A4526)
    val SuccessSoft = Color(0xFFE7F0E9)
    val Warning = Color(0xFF9C5C00)
    val WarningSoft = Color(0xFFFDF4E3)
    val Danger = Color(0xFFC0392B)
    val DangerSoft = Color(0xFFFDECEA)

    /* ---------- 中性色与底板 ---------- */
    val Ink = Color(0xFF151A21)
    val Dim = Color(0xFF5B6572)
    val Muted = Color(0xFF656E7A)
    val Line = Color(0xFFE4E8EF)
    val LineSoft = Color(0xFFEEF1F6)
    val ScreenBg = Color(0xFFF4F6F9)
    val Panel = Color(0xFFFFFFFF)
    val Disabled = Color(0xFFA8B1BD)

    /* ---------- 深色顶栏 / 设备绑定页 ---------- */
    val TopBg = Color(0xFF091240)
    val TopPanel = Color(0xFF131C4E)
    val TopInk = Color(0xFFFFFFFF)
    val TopDim = Color(0xFFB4C1D4)
    val TopMuted = Color(0xFF8E9DB1)
    val TopAccent = Color(0xFF8FA4E8)
    val DangerOnDark = Color(0xFFFFB3A7)
}

@Composable
fun WmsTheme(content: @Composable () -> Unit) {
    val scheme = lightColorScheme(
        primary = WmsColors.Brand,
        onPrimary = Color.White,
        primaryContainer = WmsColors.BrandSoft,
        onPrimaryContainer = WmsColors.Brand,
        secondary = WmsColors.Accent,
        onSecondary = Color.White,
        secondaryContainer = WmsColors.AccentSoft,
        onSecondaryContainer = WmsColors.Accent,
        tertiary = WmsColors.Success,
        onTertiary = Color.White,
        background = WmsColors.ScreenBg,
        onBackground = WmsColors.Ink,
        surface = WmsColors.Panel,
        onSurface = WmsColors.Ink,
        surfaceVariant = WmsColors.LineSoft,
        onSurfaceVariant = WmsColors.Dim,
        outline = WmsColors.Line,
        error = WmsColors.Danger,
        onError = Color.White,
        errorContainer = WmsColors.DangerSoft,
        onErrorContainer = WmsColors.Danger
    )
    MaterialTheme(colorScheme = scheme, content = content)
}
