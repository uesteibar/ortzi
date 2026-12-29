package com.uesteibar.ortzi.theme

import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.R

object OrtziColors {
    val Bg = Color(0xFFFFFFFF)
    val Sunk = Color(0xFFF6F6F6)
    val Sunk2 = Color(0xFFEEEEEE)
    val Line = Color(0xFFE7E7E7)
    val Line2 = Color(0xFFF0F0F0)

    val Ink = Color(0xFF141414)
    val Ink2 = Color(0xFF555555)
    val Ink3 = Color(0xFF8B8B8B)
    val Ink4 = Color(0xFFC7C7C7)

    val Sel = Color(0x0F141414)
    val Sel2 = Color(0x1A141414)

    val Att = Color(0xFFC000B8)
    val AttSoft = Color(0x12C000B8)
    val AttLine = Color(0x47C000B8)

    val Bad = Color(0xFFC43A1F)

    val SpinnerTrack = Color(0xFFCFCFCF)
    val ChevronMuted = Color(0xFFADADAD)
    val BubbleInlineCodeBg = Color(0xFFE9E9E9)
    val DimMore = Color(0xFFA6A6A6)
}

object OrtziWeights {
    val Regular = FontWeight(400)
    val Medium = FontWeight(500)
    val MediumStrong = FontWeight(560)
    val SemiBold = FontWeight(600)
    val BoldTitle = FontWeight(650)
}

object OrtziRoundness {
    const val Ui = 30f
    const val Chat = 100f
}

@OptIn(ExperimentalTextApi::class)
private fun alloFont(weight: Int, roundness: Float): Font = Font(
    resId = R.font.allo_variable,
    weight = FontWeight(weight),
    variationSettings = FontVariation.Settings(
        FontVariation.weight(weight),
        FontVariation.Setting("ROND", roundness),
    ),
)

val AlloFontFamily: FontFamily = FontFamily(
    alloFont(400, OrtziRoundness.Ui),
    alloFont(500, OrtziRoundness.Ui),
    alloFont(560, OrtziRoundness.Ui),
    alloFont(600, OrtziRoundness.Ui),
    alloFont(650, OrtziRoundness.Ui),
    alloFont(700, OrtziRoundness.Ui),
)

val AlloChatFontFamily: FontFamily = FontFamily(
    alloFont(400, OrtziRoundness.Chat),
    alloFont(500, OrtziRoundness.Chat),
    alloFont(560, OrtziRoundness.Chat),
    alloFont(600, OrtziRoundness.Chat),
    alloFont(650, OrtziRoundness.Chat),
    alloFont(700, OrtziRoundness.Chat),
)

val OrtziBaseTextStyle = TextStyle(
    fontFamily = AlloFontFamily,
    fontWeight = OrtziWeights.Regular,
    fontSize = 16.sp,
    lineHeight = 24.sp,
    color = OrtziColors.Ink,
    fontFeatureSettings = "tnum",
)

private val OrtziLightColors = lightColorScheme(
    primary = OrtziColors.Ink,
    onPrimary = OrtziColors.Bg,
    secondary = OrtziColors.Ink2,
    onSecondary = OrtziColors.Bg,
    background = OrtziColors.Bg,
    onBackground = OrtziColors.Ink,
    surface = OrtziColors.Bg,
    onSurface = OrtziColors.Ink,
    surfaceVariant = OrtziColors.Sunk,
    onSurfaceVariant = OrtziColors.Ink2,
    surfaceContainer = OrtziColors.Bg,
    surfaceContainerLow = OrtziColors.Bg,
    surfaceContainerHigh = OrtziColors.Sunk,
    outline = OrtziColors.Line,
    outlineVariant = OrtziColors.Line2,
    error = OrtziColors.Bad,
    onError = OrtziColors.Bg,
)

private val OrtziTypography = Typography(
    bodyLarge = OrtziBaseTextStyle,
    bodyMedium = OrtziBaseTextStyle.copy(fontSize = 14.sp, lineHeight = 20.sp),
    bodySmall = OrtziBaseTextStyle.copy(fontSize = 13.sp, lineHeight = 18.sp),
    titleLarge = OrtziBaseTextStyle.copy(fontSize = 22.sp, lineHeight = 28.sp, fontWeight = OrtziWeights.BoldTitle),
    titleMedium = OrtziBaseTextStyle.copy(fontSize = 17.sp, lineHeight = 22.sp, fontWeight = OrtziWeights.SemiBold),
    labelLarge = OrtziBaseTextStyle.copy(fontSize = 15.sp, lineHeight = 20.sp, fontWeight = OrtziWeights.MediumStrong),
    labelMedium = OrtziBaseTextStyle.copy(fontSize = 13.sp, lineHeight = 18.sp, fontWeight = OrtziWeights.MediumStrong),
)

@Composable
fun OrtziTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = OrtziLightColors,
        typography = OrtziTypography,
    ) {
        CompositionLocalProvider(
            LocalTextStyle provides OrtziBaseTextStyle,
            LocalContentColor provides OrtziColors.Ink,
            content = content,
        )
    }
}
