package com.uesteibar.ortzi.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziMotion
import com.uesteibar.ortzi.theme.OrtziRadii
import com.uesteibar.ortzi.theme.OrtziWeights
import kotlinx.coroutines.currentCoroutineContext

private const val PRESSED_SCALE = 0.98f

/** A finger reaches 48 dp; the button is 44 dp high to the eye. */
private val TARGET = 48.dp
private val UNSEEN = 2.dp

/** A press makes it 2 % smaller. With the system's animations off nothing moves. */
@Composable
internal fun Modifier.shrinksUnderAFinger(source: InteractionSource): Modifier {
    val pressed by source.collectIsPressedAsState()
    val scale = remember { Animatable(1f) }
    LaunchedEffect(pressed) {
        val moves = (currentCoroutineContext()[MotionDurationScale]?.scaleFactor ?: 1f) > 0f
        val target = if (pressed && moves) PRESSED_SCALE else 1f
        if (scale.value != target) scale.animateTo(target, tween(OrtziMotion.PRESS_MS, easing = OrtziMotion.Out))
    }
    return graphicsLayer {
        scaleX = scale.value
        scaleY = scale.value
    }
}

/** Under a finger, or where the keys of a keyboard are: both look the same. */
@Composable
internal fun InteractionSource.isHeld(): Boolean {
    val pressed by collectIsPressedAsState()
    val focused by collectIsFocusedAsState()
    return pressed || focused
}

/** An ink fill: the one thing to do. */
@Composable
internal fun PrimaryButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    horizontalPadding: Dp = 16.dp,
) = OrtziButton(
    label = label,
    onClick = onClick,
    modifier = modifier,
    enabled = enabled,
    horizontalPadding = horizontalPadding,
    fill = if (enabled) OrtziColors.Ink else OrtziColors.Sunk2,
    pressedFill = OrtziColors.InkPressed,
    color = if (enabled) OrtziColors.Bg else OrtziColors.Ink3,
)

/** A grey fill. */
@Composable
internal fun SecondaryButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    horizontalPadding: Dp = 16.dp,
) = OrtziButton(
    label = label,
    onClick = onClick,
    modifier = modifier,
    horizontalPadding = horizontalPadding,
    fill = OrtziColors.Second,
    pressedFill = OrtziColors.SecondPressed,
    color = OrtziColors.Ink,
)

/** No fill. [pressedColor]: the words of what refuses or removes are red under a finger. */
@Composable
internal fun QuietButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    horizontalPadding: Dp = 16.dp,
    pressedColor: Color = OrtziColors.Ink2,
) = OrtziButton(
    label = label,
    onClick = onClick,
    modifier = modifier,
    enabled = enabled,
    horizontalPadding = horizontalPadding,
    fill = Color.Transparent,
    pressedFill = OrtziColors.Hov,
    color = if (enabled) OrtziColors.Ink2 else OrtziColors.Ink4,
    pressedColor = pressedColor,
)

@Composable
private fun OrtziButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier,
    horizontalPadding: Dp,
    fill: Color,
    pressedFill: Color,
    color: Color,
    pressedColor: Color = color,
    enabled: Boolean = true,
) {
    val source = remember { MutableInteractionSource() }
    val pressed = source.isHeld()
    Box(
        propagateMinConstraints = true,
        modifier = modifier
            .heightIn(min = TARGET)
            .widthIn(min = TARGET)
            .clickable(
                interactionSource = source,
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            ),
    ) {
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .padding(vertical = UNSEEN)
                .shrinksUnderAFinger(source)
                .background(if (pressed) pressedFill else fill, RoundedCornerShape(OrtziRadii.Button))
                .padding(horizontal = horizontalPadding),
        ) {
            Text(
                text = label,
                fontSize = 14.5.sp,
                lineHeight = 20.sp,
                fontWeight = OrtziWeights.MediumStrong,
                color = if (pressed) pressedColor else color,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/** The one round ink button of a composer or a field: send, the microphone or stop. */
@Composable
internal fun InkCircleButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    /** It keeps its ink while it is off, as when a message is on its way. */
    inked: Boolean = enabled,
    size: Dp = 40.dp,
    content: @Composable () -> Unit,
) {
    val source = remember { MutableInteractionSource() }
    val pressed = source.isHeld()
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier
            .size(TARGET)
            .clickable(
                interactionSource = source,
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            ),
    ) {
        val fill = when {
            !inked -> OrtziColors.Sunk2
            pressed -> OrtziColors.InkPressed
            else -> OrtziColors.Ink
        }
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .size(size)
                .shrinksUnderAFinger(source)
                .background(fill, CircleShape),
        ) { content() }
    }
}

/** The box of a row that can be picked. The row takes the press. */
@Composable
internal fun CheckBox(on: Boolean, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(OrtziRadii.R1)
    val look = if (on) {
        Modifier.background(OrtziColors.Ink, shape)
    } else {
        Modifier.border(1.5.dp, OrtziColors.Ink4, shape)
    }
    Box(contentAlignment = Alignment.Center, modifier = modifier.size(18.dp).then(look)) {
        if (on) {
            OrtziIcon(resId = R.drawable.ic_check, contentDescription = null, size = 12.dp, tint = OrtziColors.Bg)
        }
    }
}
