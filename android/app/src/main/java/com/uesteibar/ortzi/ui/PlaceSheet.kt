package com.uesteibar.ortzi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziBaseTextStyle
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.Place

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PlaceSheet(
    state: OrtziState,
    onDismiss: () -> Unit,
    onPickPlace: (Place) -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var query by remember { mutableStateOf("") }
    val rosterRevision = state.roster?.revision
    val places = remember(query, rosterRevision) { state.places(query) }
    val trimmed = query.trim()

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = OrtziColors.Bg,
        scrimColor = Color(0x4D141414),
        shape = RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp),
        dragHandle = { SheetDragHandle() },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .fillMaxHeight(0.86f)
                .navigationBarsPadding()
                .imePadding()
                .testTag("place_sheet"),
        ) {
            SheetSearchField(
                value = query,
                onValueChange = { query = it },
                placeholder = "New session in…",
                inputTestTag = "place_search_input",
                clearTestTag = "place_search_clear",
            )

            LazyColumn(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp)
                    .testTag("place_list"),
                contentPadding = PaddingValues(top = 4.dp, bottom = 24.dp),
            ) {
                if (trimmed.isEmpty()) {
                    if (places.recent.isNotEmpty()) {
                        item(key = "h_recent") {
                            SheetGroupLabel("Recent")
                        }
                        items(
                            items = places.recent,
                            key = { "rec_${it.botId}_${it.projectId ?: "none"}" },
                        ) { place ->
                            PlaceOptionRow(
                                place = place,
                                highlighted = false,
                                testTag = "place_recent_${place.botId}_${place.projectId ?: "none"}",
                                onClick = { onPickPlace(place) },
                            )
                        }
                    }

                    item(key = "h_all") {
                        SheetGroupLabel("All")
                    }
                    items(
                        items = places.all,
                        key = { "all_${it.botId}_${it.projectId ?: "none"}" },
                    ) { place ->
                        PlaceOptionRow(
                            place = place,
                            highlighted = false,
                            testTag = "place_all_${place.botId}_${place.projectId ?: "none"}",
                            onClick = { onPickPlace(place) },
                        )
                    }
                } else if (places.all.isEmpty()) {
                    item(key = "empty") {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 28.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = "No bot or project matches “$trimmed”",
                                fontSize = 15.sp,
                                color = OrtziColors.Ink3,
                                textAlign = TextAlign.Center,
                            )
                        }
                    }
                } else {
                    itemsIndexed(
                        items = places.all,
                        key = { _, it -> "match_${it.botId}_${it.projectId ?: "none"}" },
                    ) { index, place ->
                        PlaceOptionRow(
                            place = place,
                            highlighted = index == 0,
                            testTag = "place_match_${place.botId}_${place.projectId ?: "none"}",
                            onClick = { onPickPlace(place) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
internal fun SheetDragHandle() {
    Box(
        modifier = Modifier
            .padding(top = 12.dp, bottom = 10.dp)
            .size(width = 32.dp, height = 4.dp)
            .clip(RoundedCornerShape(2.dp))
            .background(OrtziColors.Ink4),
    )
}

@Composable
internal fun SheetSearchField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    inputTestTag: String,
    clearTestTag: String,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 12.dp, end = 12.dp, bottom = 4.dp)
            .height(48.dp)
            .clip(RoundedCornerShape(14.dp))
            .background(OrtziColors.Sunk)
            .padding(start = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        OrtziIcon(
            resId = R.drawable.ic_search,
            contentDescription = null,
            size = 18.dp,
            tint = OrtziColors.Ink3,
        )
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = true,
            textStyle = OrtziBaseTextStyle.copy(
                fontSize = 16.sp,
                color = OrtziColors.Ink,
            ),
            cursorBrush = SolidColor(OrtziColors.Ink),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            decorationBox = { innerTextField ->
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 48.dp),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    if (value.isEmpty()) {
                        Text(
                            text = placeholder,
                            fontSize = 16.sp,
                            color = OrtziColors.Ink3,
                        )
                    }
                    innerTextField()
                }
            },
            modifier = Modifier
                .weight(1f)
                .heightIn(min = 48.dp)
                .testTag(inputTestTag),
        )
        if (value.isNotEmpty()) {
            OrtziIconButton(
                resId = R.drawable.ic_x,
                contentDescription = "Clear the search",
                onClick = { onValueChange("") },
                iconSize = 18.dp,
                tint = OrtziColors.Ink3,
                modifier = Modifier.testTag(clearTestTag),
            )
        }
    }
}

@Composable
internal fun SheetGroupLabel(title: String) {
    Text(
        text = title,
        fontSize = 13.sp,
        lineHeight = 18.sp,
        fontWeight = OrtziWeights.MediumStrong,
        color = OrtziColors.Ink3,
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 14.dp, top = 12.dp, end = 14.dp, bottom = 4.dp),
    )
}

@Composable
private fun PlaceOptionRow(
    place: Place,
    highlighted: Boolean,
    testTag: String,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(52.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (highlighted) OrtziColors.Sel else Color.Transparent)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 14.dp)
            .testTag(testTag),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        BotFace(face = place.face, size = 20.dp)
        Row(
            modifier = Modifier.weight(1f),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            PathInline(
                path = place.label,
                fontSize = 16.sp,
                color = OrtziColors.Ink,
                chevronSize = 13.dp,
            )
            if (place.projectId == null) {
                Text(
                    text = "No project",
                    fontSize = 14.sp,
                    lineHeight = 18.sp,
                    color = OrtziColors.Ink3,
                    maxLines = 1,
                )
            }
        }
    }
}
