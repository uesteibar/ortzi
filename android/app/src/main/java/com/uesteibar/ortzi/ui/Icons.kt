package com.uesteibar.ortzi.ui

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.clickable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.semantics.Role
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors

@Composable
fun OrtziIcon(
    @DrawableRes resId: Int,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    size: Dp = 18.dp,
    tint: Color = OrtziColors.Ink,
) {
    Icon(
        painter = painterResource(resId),
        contentDescription = contentDescription,
        tint = tint,
        modifier = modifier.size(size),
    )
}

@Composable
fun OrtziIconButton(
    @DrawableRes resId: Int,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    iconSize: Dp = 22.dp,
    tint: Color = OrtziColors.Ink,
    shape: Shape = CircleShape,
    enabled: Boolean = true,
) {
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier
            .size(48.dp)
            .clip(shape)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
    ) {
        OrtziIcon(
            resId = resId,
            contentDescription = contentDescription,
            size = iconSize,
            tint = tint,
        )
    }
}

@Composable
fun PathInline(
    path: String,
    modifier: Modifier = Modifier,
    fontSize: TextUnit = 13.sp,
    color: Color = OrtziColors.Ink3,
    chevronSize: Dp = 12.dp,
) {
    val parts = Formatting.splitPath(path)
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(1.dp),
    ) {
        parts.forEachIndexed { index, part ->
            if (index > 0) {
                OrtziIcon(
                    resId = R.drawable.ic_chevron_right,
                    contentDescription = null,
                    size = chevronSize,
                    tint = OrtziColors.Ink4,
                )
            }
            Text(
                text = part,
                fontSize = fontSize,
                lineHeight = fontSize * 1.3f,
                color = color,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
