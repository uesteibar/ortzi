package com.uesteibar.ortzi.ui

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.AllSessions
import com.uesteibar.ortzi.Formatting
import com.uesteibar.ortzi.OrtziState
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.SessionFilter
import com.uesteibar.ortzi.theme.OrtziBaseTextStyle
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import uniffi.ortzi_core.BotRow
import uniffi.ortzi_core.Connection
import uniffi.ortzi_core.Mark
import uniffi.ortzi_core.PlaceRef
import uniffi.ortzi_core.ProjectRow

private const val FILTER_LABEL = "Filter sessions"

/** Where the titles start: under the name of their project. */
private val TextStart = 43.dp

/** Every project of a bot with all its sessions. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun AllSessionsScreen(
    sessions: AllSessions,
    state: OrtziState,
    onBack: () -> Unit,
    onOpenConversation: (String) -> Unit,
    onOpenDraft: (PlaceRef) -> Unit,
    modifier: Modifier = Modifier,
) {
    val bot = state.roster?.bots?.firstOrNull { it.id == sessions.botId }
    var menuTarget by remember { mutableStateOf<RowMenuTarget?>(null) }
    val nowMs = rememberNowMs()

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(OrtziColors.Bg)
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding()
            .testTag("all_sessions"),
    ) {
        // The bot can be gone while the screen fades out.
        if (bot == null) return@Column

        AllSessionsTopBar(
            bot = bot,
            connection = state.roster?.connection,
            onBack = onBack,
            onNewSession = { onOpenDraft(PlaceRef(botId = bot.id, projectId = null)) },
        )
        ConnectionBanner(connection = state.roster?.connection)
        FilterField(value = sessions.filter, onValueChange = sessions::updateFilter)

        val query = sessions.filter.trim()
        val filtering = query.isNotEmpty()
        val projects = remember(bot.projects, query) { SessionFilter.apply(bot.projects, query) }
        LazyColumn(
            state = sessions.list,
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .testTag("all_list"),
            contentPadding = PaddingValues(bottom = 32.dp),
        ) {
            if (filtering && projects.isEmpty()) {
                item(key = "no_match") {
                    Text(
                        text = "No session matches “$query”.",
                        fontSize = 15.sp,
                        lineHeight = 21.sp,
                        color = OrtziColors.Ink3,
                        textAlign = TextAlign.Center,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 20.dp, vertical = 28.dp)
                            .testTag("all_no_match"),
                    )
                }
            }
            projects.forEach { project ->
                val projectKey = Formatting.projectKey(bot.id, project.id)
                val collapsed = !filtering && state.isProjectCollapsed(bot.id, project.id)
                stickyHeader(key = "proj_$projectKey") {
                    ProjectHeaderRow(
                        botName = bot.name,
                        project = project,
                        projectKey = projectKey,
                        collapsed = collapsed,
                        canCollapse = !filtering,
                        onToggleCollapse = { state.toggleProjectCollapsed(bot.id, project.id) },
                        onNewSession = {
                            onOpenDraft(PlaceRef(botId = bot.id, projectId = project.id))
                        },
                    )
                }
                if (!collapsed) {
                    items(
                        items = project.sessions,
                        key = { "ses_${it.conversationId}" },
                    ) { session ->
                        SessionListRow(
                            session = session,
                            state = state,
                            textStart = TextStart,
                            time = Formatting.formatRelativeTime(session.timeMs, nowMs),
                            onClick = { onOpenConversation(session.conversationId) },
                            onLongPress = { menuTarget = sessionMenu(session, bot.face) },
                            modifier = Modifier.animateItem(),
                        )
                    }
                }
            }
        }
    }

    RowMenu(
        target = menuTarget,
        state = state,
        onDismiss = { menuTarget = null },
        onOpenConversation = onOpenConversation,
        onOpenDraft = onOpenDraft,
    )
}

@Composable
private fun AllSessionsTopBar(
    bot: BotRow,
    connection: Connection?,
    onBack: () -> Unit,
    onNewSession: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(64.dp)
            .padding(horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        OrtziIconButton(
            resId = R.drawable.ic_arrow_left,
            contentDescription = "Back",
            onClick = onBack,
            iconSize = 24.dp,
            tint = OrtziColors.Ink,
            modifier = Modifier.testTag("all_up"),
        )
        Box(
            modifier = Modifier.padding(start = 2.dp, end = 8.dp),
            contentAlignment = Alignment.Center,
        ) {
            BotFace(face = bot.face, size = 24.dp)
        }
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = bot.name,
                fontSize = 17.sp,
                lineHeight = 22.sp,
                fontWeight = OrtziWeights.SemiBold,
                color = OrtziColors.Ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Row {
                Text(
                    text = "All sessions",
                    fontSize = 13.sp,
                    lineHeight = 17.sp,
                    color = OrtziColors.Ink3,
                    maxLines = 1,
                    modifier = Modifier.weight(1f),
                )
                ReturnSign(connection)
            }
        }
        OrtziIconButton(
            resId = R.drawable.ic_plus,
            contentDescription = "New session in ${bot.name}",
            onClick = onNewSession,
            iconSize = 22.dp,
            tint = OrtziColors.Ink,
            modifier = Modifier.testTag("all_plus"),
        )
    }
}

@Composable
private fun FilterField(
    value: String,
    onValueChange: (String) -> Unit,
) {
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        singleLine = true,
        textStyle = OrtziBaseTextStyle.copy(lineHeight = 22.sp),
        cursorBrush = SolidColor(OrtziColors.Ink),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        decorationBox = { innerTextField ->
            Row(
                modifier = Modifier
                    .background(OrtziColors.Sunk, RoundedCornerShape(14.dp))
                    .heightIn(min = 48.dp)
                    .padding(horizontal = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                OrtziIcon(
                    resId = R.drawable.ic_search,
                    contentDescription = null,
                    size = 18.dp,
                    tint = OrtziColors.Ink3,
                )
                Box(
                    modifier = Modifier.weight(1f),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    if (value.isEmpty()) {
                        Text(
                            text = FILTER_LABEL,
                            lineHeight = 22.sp,
                            color = OrtziColors.Ink3,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            // The field has the label itself, also when text stands in it.
                            modifier = Modifier.clearAndSetSemantics {},
                        )
                    }
                    innerTextField()
                }
            }
        },
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 12.dp, end = 12.dp, bottom = 4.dp)
            .semantics { contentDescription = FILTER_LABEL }
            .testTag("all_filter"),
    )
}

@Composable
private fun ProjectHeaderRow(
    botName: String,
    project: ProjectRow,
    projectKey: String,
    collapsed: Boolean,
    canCollapse: Boolean,
    onToggleCollapse: () -> Unit,
    onNewSession: () -> Unit,
) {
    val chevronRotation by animateFloatAsState(
        targetValue = if (collapsed) 0f else 90f,
        animationSpec = tween(durationMillis = 180, easing = FastOutSlowInEasing),
        label = "project_chevron_$projectKey",
    )

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(48.dp)
            .background(OrtziColors.Bg)
            .testTag("project_row_$projectKey"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            modifier = Modifier
                .weight(1f)
                .height(48.dp)
                .clickable(enabled = canCollapse, role = Role.Button, onClick = onToggleCollapse)
                .padding(start = 20.dp, end = 4.dp)
                .semantics {
                    stateDescription = if (collapsed) "Collapsed" else "Expanded"
                }
                .testTag("project_toggle_$projectKey"),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            OrtziIcon(
                resId = R.drawable.ic_chevron_right,
                contentDescription = null,
                size = 14.dp,
                tint = OrtziColors.ChevronMuted,
                modifier = Modifier
                    .padding(end = 3.dp)
                    .rotate(chevronRotation),
            )
            Text(
                text = project.name,
                fontSize = 13.sp,
                fontWeight = OrtziWeights.MediumStrong,
                color = OrtziColors.Ink3,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            Text(
                text = project.count.toString(),
                fontSize = 12.5.sp,
                fontWeight = OrtziWeights.Regular,
                color = OrtziColors.Ink3,
                maxLines = 1,
            )
            if (collapsed && project.mark != Mark.NONE) {
                Box(
                    modifier = Modifier.padding(start = 4.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    StatusMark(
                        mark = project.mark,
                        modifier = Modifier.testTag("project_mark_$projectKey"),
                    )
                }
            }
        }

        if (project.id != null) {
            ProjectPlus(
                botName = botName,
                projectName = project.name,
                projectKey = projectKey,
                onClick = onNewSession,
            )
        }
    }
}

/** Starts a session in a project, on the home and in "See all". */
@Composable
internal fun ProjectPlus(
    botName: String,
    projectName: String,
    projectKey: String,
    onClick: () -> Unit,
) {
    OrtziIconButton(
        resId = R.drawable.ic_plus,
        contentDescription = "New session in $botName › $projectName",
        onClick = onClick,
        iconSize = 18.dp,
        tint = OrtziColors.Ink3,
        modifier = Modifier
            .padding(end = 6.dp)
            .testTag("project_plus_$projectKey"),
    )
}
