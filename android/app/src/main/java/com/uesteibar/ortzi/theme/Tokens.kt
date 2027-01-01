package com.uesteibar.ortzi.theme

import androidx.compose.animation.core.CubicBezierEasing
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
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.R

/** Every value is that of docs/mocks/r4/tokens.css. */
object OrtziColors {
    val Bg = Color(0xFFFFFFFF)
    val Sunk = Color(0xFFF5F5F5)
    /** A request. */
    val Tray = Color(0xFFF3F3F3)
    val Sunk2 = Color(0xFFECECEC)
    val Line = Color(0xFFE8E8E8)
    val Line2 = Color(0xFFEFEFEF)

    val Ink = Color(0xFF0F0F0F)
    val Ink2 = Color(0xFF5A5A5A)
    val Ink3 = Color(0xFF808080)
    val Ink4 = Color(0xFFBDBDBD)

    /** The accent is grey: ink at low alpha. */
    val Hov = Color(0x090F0F0F)
    val Sel = Color(0x110F0F0F)

    /** Magenta has one meaning: something needs you. */
    val Att = Color(0xFFC000B8)
    val Work = Color(0xFFE2E2E2)
    val WorkInk = Color(0xFF3A3A3A)

    /** A quota with less leeway: 50 % used or more. A tight one is [Bad]. */
    val Mid = Color(0xFFA86400)
    val Bad = Color(0xFFC43A1F)

    val SpinnerTrack = Color(0xFFCFCFCF)

    /** What is behind a sheet. */
    val Scrim = Color(0x4D141414)

    /** Buttons: the fill of a secondary one, and the fills under a finger. */
    val Second = Color(0x120F0F0F)
    val SecondPressed = Color(0x1F0F0F0F)
    val InkPressed = Color(0xFF2B2B2B)

    /** The line around the composer, and its shadow. */
    val FieldLine = Color(0x140F0F0F)
    val FieldShadow = Color(0x0A000000)

    /** Under what opens over the page, as the list of skills. */
    val PopShadow = Color(0x1A000000)

    /** On an ink ground: quiet words, code and selected text. */
    val OnInk2 = Color(0xFFBDBDBD)
    val OnInkCode = Color(0x29FFFFFF)
    val OnInkSelection = Color(0x52FFFFFF)

    /** The handles of a selection in a bubble of his stand partly on white and partly on ink. */
    val OnInkHandle = Color(0xFF808080)

    val DimMore = Color(0xFFA6A6A6)
}

object OrtziRadii {
    val R1 = 6.dp
    val R2 = 10.dp
    val R3 = 14.dp
    val R4 = 22.dp

    /** The white sheet in a request. */
    val Paper = 11.dp

    /** A button on the phone. */
    val Button = 13.dp

    /** A message of his. */
    val Bubble = 19.dp

    /** The composer. */
    val Composer = 28.dp

    /** The tray of "Needs you". */
    val Tray = 20.dp
}

object OrtziMotion {
    val Out = CubicBezierEasing(0.22f, 1f, 0.36f, 1f)

    /** The signs. */
    val Soft = CubicBezierEasing(0.3f, 0.9f, 0.4f, 1f)

    /** What leaves, and an icon that becomes another: the Mac's --t1. */
    const val QUICK_MS = 120
    const val PRESS_MS = 140
    const val CHANGE_MS = 200

    /** What opens in place: a fold, the request card. */
    const val FOLD_MS = 220
    const val SIGN_MS = 300
    const val ROW_MS = 320
    const val WORK_MS = 1800
}

object OrtziWeights {
    val Regular = FontWeight(400)

    /** A name at rest, a heading of a section. */
    val Medium = FontWeight(480)

    /** A button. */
    val MediumStrong = FontWeight(540)

    /** A title. */
    val SemiBold = FontWeight(600)

    /** A name that is unread or needs you, and the name of the app. */
    val Strong = FontWeight(640)
}

object OrtziRoundness {
    const val Ui = 40f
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

// A weight that is not here falls back to the nearest one.
private fun alloFamily(roundness: Float): FontFamily = FontFamily(
    with(OrtziWeights) { listOf(Regular, Medium, MediumStrong, SemiBold, Strong) }
        .map { alloFont(it.weight, roundness) },
)

val AlloFontFamily: FontFamily = alloFamily(OrtziRoundness.Ui)

/** The text of the messages, and the name "Ortzi". */
val AlloChatFontFamily: FontFamily = alloFamily(OrtziRoundness.Chat)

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
    titleLarge = OrtziBaseTextStyle.copy(fontSize = 22.sp, lineHeight = 28.sp, fontWeight = OrtziWeights.SemiBold),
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
