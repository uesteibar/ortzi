package com.uesteibar.ortzi

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import androidx.lifecycle.Lifecycle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziMotion
import com.uesteibar.ortzi.theme.OrtziTheme
import com.uesteibar.ortzi.theme.OrtziWeights
import com.uesteibar.ortzi.ui.PageViewer
import com.uesteibar.ortzi.ui.snackLook
import com.uesteibar.ortzi.ui.InAndOut
import com.uesteibar.ortzi.ui.AllSessionsScreen
import com.uesteibar.ortzi.ui.AttachHost
import com.uesteibar.ortzi.ui.ChatScreen
import com.uesteibar.ortzi.ui.ConnectScreen
import com.uesteibar.ortzi.ui.ConnectionBanner
import com.uesteibar.ortzi.ui.DraftScreen
import com.uesteibar.ortzi.ui.ControlsSheet
import com.uesteibar.ortzi.ui.HomeScreen
import com.uesteibar.ortzi.ui.LocalPictureSource
import com.uesteibar.ortzi.ui.ModelSheet
import com.uesteibar.ortzi.ui.OrtziIconButton
import com.uesteibar.ortzi.ui.PictureViewer
import com.uesteibar.ortzi.ui.ReturnSign
import com.uesteibar.ortzi.ui.SearchScreen
import com.uesteibar.ortzi.ui.UpdateSheet
import com.uesteibar.ortzi.ui.WhatsNewSheet
import com.uesteibar.ortzi.ui.rememberCover
import kotlinx.coroutines.delay
import uniffi.ortzi_core.ConnectionState
import uniffi.ortzi_core.PlaceRef

class MainActivity : ComponentActivity() {
    private val ortziState: OrtziState
        get() = (application as OrtziApp).ortziState

    private val screenReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            when (intent?.action) {
                Intent.ACTION_SCREEN_OFF -> ortziState.onActivityFront(false)
                Intent.ACTION_SCREEN_ON -> {
                    if (lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) {
                        ortziState.onActivityFront(isScreenInteractive())
                    }
                }
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT),
        )
        super.onCreate(savedInstanceState)
        registerReceiver(
            screenReceiver,
            IntentFilter().apply {
                addAction(Intent.ACTION_SCREEN_OFF)
                addAction(Intent.ACTION_SCREEN_ON)
            },
        )
        if (intent?.getBooleanExtra(EXTRA_DEMO_MODE, false) == true) {
            ortziState.enterDemoModeIfDisconnected()
        }
        if (savedInstanceState == null) {
            handleLaunchIntent(intent)
        }
        setContent {
            OrtziTheme {
                CompositionLocalProvider(LocalPictureSource provides ortziState.pictureSource) {
                    AttachHost(ortziState) { OrtziRoot(state = ortziState) }
                }
            }
        }
    }

    override fun onDestroy() {
        try {
            unregisterReceiver(screenReceiver)
        } catch (_: IllegalArgumentException) {
        }
        super.onDestroy()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (intent.getBooleanExtra(EXTRA_DEMO_MODE, false)) {
            ortziState.enterDemoModeIfDisconnected()
        }
        handleLaunchIntent(intent)
    }

    internal fun deliverNewIntentForTest(intent: Intent) {
        onNewIntent(intent)
    }

    private fun handleLaunchIntent(intent: Intent?) {
        if (intent == null) return
        // From Recents, Android gives a task's first intent again once its activity is gone: it was used.
        if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        val pushConv = intent.getStringExtra(PushNotifications.EXTRA_CONVERSATION_ID)
            ?.takeIf { it.isNotBlank() }
        if (pushConv != null) {
            ortziState.openConversationFromPush(pushConv)
            return
        }
        ortziState.receiveShare(extractSharedUris(intent), extractSharedText(intent))
    }

    override fun onStart() {
        super.onStart()
        ortziState.onForeground()
    }

    override fun onResume() {
        super.onResume()
        ortziState.refreshPushEnvironment()
        ortziState.onActivityFront(isScreenInteractive())
    }

    override fun onPause() {
        ortziState.onActivityFront(false)
        super.onPause()
    }

    override fun onStop() {
        super.onStop()
        ortziState.onBackground()
    }

    override fun onUserInteraction() {
        super.onUserInteraction()
        ortziState.onUserInput()
    }

    private fun isScreenInteractive(): Boolean {
        val pm = getSystemService(PowerManager::class.java)
        return pm?.isInteractive ?: true
    }

    companion object {
        const val EXTRA_DEMO_MODE = "com.uesteibar.ortzi.DEMO_MODE"

        fun demoIntent(context: Context): Intent =
            Intent(context, MainActivity::class.java).putExtra(EXTRA_DEMO_MODE, true)

        private fun extractSharedText(intent: Intent): String? {
            if (intent.action != Intent.ACTION_SEND && intent.action != Intent.ACTION_SEND_MULTIPLE) return null
            return intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()?.trim()?.takeIf { it.isNotEmpty() }
        }

        private fun extractSharedUris(intent: Intent): List<String> {
            val result = LinkedHashSet<String>()
            when (intent.action) {
                Intent.ACTION_SEND -> {
                    val streamUri: Uri? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
                    } else {
                        @Suppress("DEPRECATION")
                        intent.getParcelableExtra(Intent.EXTRA_STREAM)
                    }
                    if (streamUri != null) {
                        result.add(streamUri.toString())
                    }
                }

                Intent.ACTION_SEND_MULTIPLE -> {
                    val streamUris: List<Uri>? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java)
                    } else {
                        @Suppress("DEPRECATION")
                        intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM)
                    }
                    streamUris?.forEach { uri -> result.add(uri.toString()) }
                }

                else -> return emptyList()
            }
            // Beside a shared text, the clip holds only a picture for the share sheet.
            val textShare = intent.type?.startsWith("text/") == true && extractSharedText(intent) != null
            if (result.isEmpty() && !textShare) {
                val clip = intent.clipData
                if (clip != null) {
                    for (i in 0 until clip.itemCount) {
                        val uri = clip.getItemAt(i)?.uri
                        if (uri != null) {
                            result.add(uri.toString())
                        }
                    }
                }
            }
            return result.toList()
        }
    }
}

private sealed interface RootScreen {
    data object Connect : RootScreen
    data object Home : RootScreen
    data object Search : RootScreen
    data class All(val sessions: AllSessions) : RootScreen
    data object Draft : RootScreen
    data class Chat(val conversationId: String) : RootScreen
}

@Composable
fun OrtziRoot(state: OrtziState) {
    // Outside the crossfade: the first real screen comes at once, not faded in from nothing.
    if (state.sessionMode == SessionMode.Restoring) {
        Box(Modifier.fillMaxSize().background(OrtziColors.Bg))
        return
    }
    val openId = state.openConversationId
    val draft = state.activeDraft
    val allSessions = state.allSessions
    val currentScreen: RootScreen = when {
        state.sessionMode == SessionMode.Disconnected -> RootScreen.Connect
        openId != null -> RootScreen.Chat(openId)
        draft != null -> RootScreen.Draft
        state.searchOpen -> RootScreen.Search
        allSessions != null -> RootScreen.All(allSessions)
        else -> RootScreen.Home
    }

    LaunchedEffect(state.selfUpdateEnabled) {
        if (!state.selfUpdateEnabled) return@LaunchedEffect
        while (true) {
            delay(UpdatePolicy.CHECK_INTERVAL_MS)
            state.checkForUpdates(userInitiated = false)
        }
    }

    val snackbar = state.snackbar
    LaunchedEffect(snackbar?.id) {
        if (snackbar != null) {
            delay(5_000L)
            state.dismissSnackbar()
        }
    }

    val modelRefusal = state.modelRefusal
    LaunchedEffect(modelRefusal) {
        if (modelRefusal != null) {
            delay(5_000L)
            state.dismissModelRefusal()
        }
    }

    BackHandler(enabled = currentScreen != RootScreen.Home && currentScreen != RootScreen.Connect) {
        if (state.voiceRecording != null) {
            state.discardVoiceRecording()
            return@BackHandler
        }
        when (currentScreen) {
            is RootScreen.Chat -> state.back()
            RootScreen.Draft -> state.closeDraft()
            RootScreen.Search -> state.closeSearch()
            is RootScreen.All -> state.closeAllSessions()
            RootScreen.Home, RootScreen.Connect -> Unit
        }
    }

    val viewed = state.viewed
    Box(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(state) {
                awaitPointerEventScope {
                    while (true) {
                        val event = awaitPointerEvent(PointerEventPass.Initial)
                        if (event.changes.any { it.pressed && !it.previousPressed }) {
                            state.onUserInput()
                        }
                    }
                }
            }
            .onPreviewKeyEvent {
                if (it.type == KeyEventType.KeyDown) {
                    state.onUserInput()
                }
                false
            },
    ) {
        Crossfade(
            targetState = currentScreen,
            // Under the viewer a screen reader and a keyboard find nothing.
            modifier = if (viewed == null) {
                Modifier
            } else {
                Modifier.clearAndSetSemantics {}.focusProperties { canFocus = false }
            },
            animationSpec = tween(durationMillis = 160),
            label = "screen_transition",
        ) { screen ->
            when (screen) {
                RootScreen.Connect -> {
                    ConnectScreen(state = state)
                }

                is RootScreen.Chat -> {
                    val conv = state.conversation
                    if (conv != null && conv.id == screen.conversationId) {
                        ChatScreen(
                            conversation = conv,
                            state = state,
                            onBack = { state.back() },
                        )
                    } else {
                        ChatLoadingScaffold(
                            state = state,
                            onBack = { state.back() },
                        )
                    }
                }

                RootScreen.Draft -> {
                    val active = state.activeDraft
                    if (active != null) {
                        DraftScreen(
                            activeDraft = active,
                            state = state,
                            onBack = { state.closeDraft() },
                            onChangePlace = { ref -> state.changeDraftPlace(ref) },
                        )
                    } else {
                        Box(
                            modifier = Modifier
                                .fillMaxSize()
                                .background(OrtziColors.Bg),
                        )
                    }
                }

                RootScreen.Search -> {
                    SearchScreen(
                        state = state,
                        onBack = { state.closeSearch() },
                        onOpenConversation = { id -> state.openConversation(id) },
                        onOpenFound = { row -> state.openFound(row) },
                        onOpenPlace = { place ->
                            state.openDraft(
                                PlaceRef(botId = place.botId, projectId = place.projectId),
                            )
                        },
                    )
                }

                is RootScreen.All -> {
                    AllSessionsScreen(
                        sessions = screen.sessions,
                        state = state,
                        onBack = { state.closeAllSessions() },
                        onOpenConversation = { id -> state.openConversation(id) },
                        onOpenDraft = { place -> state.openDraft(place) },
                    )
                }

                RootScreen.Home -> {
                    HomeScreen(
                        state = state,
                        onOpenConversation = { id -> state.openConversation(id) },
                        onOpenSearch = { state.openSearch() },
                        onOpenDraft = { place -> state.openDraft(place) },
                        onOpenNewDraft = { state.openDefaultDraft() },
                        onOpenAllSessions = { botId -> state.openAllSessions(botId) },
                    )
                }
            }
        }

        Crossfade(
            targetState = viewed,
            animationSpec = tween(OrtziMotion.CHANGE_MS, easing = OrtziMotion.Out),
            label = "viewer",
        ) { seen ->
            if (seen != null) {
                PictureViewer(
                    viewed = seen,
                    files = state.files,
                    there = seen === viewed,
                    onClose = { state.viewed = null },
                )
            }
        }

        state.paged?.let { shown ->
            PageViewer(shown = shown, widgets = state.widgets, files = state.files, onClose = { state.paged = null })
        }

        val bottomOffset = when (currentScreen) {
            is RootScreen.Chat, RootScreen.Draft -> 124.dp
            else -> 10.dp
        }
        // It rises as it comes, and sinks as it goes.
        InAndOut(
            snackbar,
            OrtziMotion.CHANGE_MS,
            SNACK_OUT_MS,
            look = { come, gone -> snackLook(come, gone) },
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .navigationBarsPadding()
                .imePadding()
                .padding(start = 12.dp, end = 12.dp, bottom = bottomOffset),
        ) { notice ->
            OrtziSnackbar(notice = notice, onUndo = { state.undoArchive() })
        }
    }

    if (state.showModelSheet || state.showControlsSheet) {
        val openConv = state.conversation
        val activeDraft = state.activeDraft
        val currentModelId = openConv?.composer?.modelId ?: activeDraft?.modelId
        val currentEffort = openConv?.composer?.effort ?: activeDraft?.effort
        val scopeConversationId = openConv?.id
        val scopeBotId = if (scopeConversationId == null) activeDraft?.draft?.place?.botId else null
        if (currentModelId == null || currentEffort == null) {
            // Nothing is offered any more: the sheet does not come back by itself.
            LaunchedEffect(Unit) { state.closeControls() }
        } else if (state.showModelSheet) {
            // "All models" stands for the sheet: a pick or Back there returns to it.
            ModelSheet(
                state = state,
                currentModelId = currentModelId,
                draftEffort = activeDraft?.effort.takeIf { openConv == null },
                botId = scopeBotId,
                conversationId = scopeConversationId,
                onDismiss = { state.closeModelSheet() },
                onSelectModel = { model -> state.selectModel(model) },
                onKeepModel = { modelId, kept -> state.keepModel(modelId, kept) },
            )
        } else {
            ControlsSheet(
                state = state,
                modelId = currentModelId,
                effort = currentEffort,
                // A conversation's own value, never the draft's: unknown is not Ask.
                approvals = if (openConv != null) openConv.composer.approvals else activeDraft?.approvals,
                confirm = openConv?.composer?.confirm,
                refusal = state.modelRefusal,
                botId = scopeBotId,
                conversationId = scopeConversationId,
                onDismiss = { state.closeControls() },
                onSelectModel = { model -> state.selectModel(model) },
                onAllModels = { state.openModelSheet() },
                onSelectEffort = { effort -> state.selectEffort(effort) },
                onSelectApproval = { choice -> state.selectApproval(choice) },
                onUseModel = { state.confirmModel() },
            )
        }
    }

    val activeUpdate = state.availableUpdate
    if (state.selfUpdateEnabled && state.showUpdateSheet && activeUpdate != null) {
        UpdateSheet(
            update = activeUpdate,
            downloadState = state.updateDownloadState,
            canInstallPackages = state.canInstallUpdates,
            onUpdateClick = { state.startUpdateDownloadOrInstall() },
            onLaterClick = { state.dismissUpdateLater() },
            onDismiss = { state.closeUpdateSheet() },
        )
    }

    val whatsNew = state.whatsNewReleases
    if (whatsNew != null) {
        WhatsNewSheet(
            releases = whatsNew,
            onDismiss = { state.dismissWhatsNew() },
        )
    }
}

@Composable
private fun ChatLoadingScaffold(
    state: OrtziState,
    onBack: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(OrtziColors.Bg)
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(64.dp)
                .padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OrtziIconButton(
                resId = R.drawable.ic_arrow_left,
                contentDescription = "Back",
                onClick = onBack,
                iconSize = 24.dp,
                tint = OrtziColors.Ink,
                modifier = Modifier.testTag("chat_up"),
            )
            Spacer(modifier = Modifier.weight(1f))
            ReturnSign(state.roster?.connection, Modifier.padding(end = 12.dp))
        }
        ConnectionBanner(connection = state.roster?.connection, onRetry = state::retryConnection)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 96.dp),
            contentAlignment = Alignment.Center,
        ) {
            val offline = state.roster?.connection?.state == ConnectionState.OFFLINE
            Text(
                text = if (offline) "This chat opens when the gateway answers." else "Loading messages…",
                fontSize = 13.5.sp,
                color = OrtziColors.Ink3,
                modifier = Modifier.testTag("chat_loading"),
            )
        }
    }
}

/** A snackbar goes in this long: a little slower than a menu. */
private const val SNACK_OUT_MS = 160

@Composable
private fun OrtziSnackbar(
    notice: SnackbarNotice,
    onUndo: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            // In a chat it floats over the transcript: no message's time stands under it.
            .then(rememberCover())
            .testTag("home_snackbar"),
        shape = RoundedCornerShape(24.dp),
        color = OrtziColors.Ink,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 20.dp, end = if (notice.undoConversationId != null) 4.dp else 20.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                modifier = Modifier
                    .weight(1f)
                    .padding(vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = notice.label,
                    fontSize = 14.5.sp,
                    lineHeight = 20.sp,
                    fontWeight = OrtziWeights.MediumStrong,
                    color = OrtziColors.Bg,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                if (notice.title.isNotEmpty()) {
                    Text(
                        text = notice.title,
                        fontSize = 14.5.sp,
                        lineHeight = 20.sp,
                        color = OrtziColors.OnInk2,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            if (notice.undoConversationId != null) {
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .height(48.dp)
                        .widthIn(min = 64.dp)
                        .clip(RoundedCornerShape(24.dp))
                        .clickable(role = Role.Button, onClick = onUndo)
                        .padding(horizontal = 14.dp)
                        .testTag("snackbar_undo"),
                ) {
                    Text(
                        text = "Undo",
                        fontSize = 14.5.sp,
                        fontWeight = OrtziWeights.SemiBold,
                        color = OrtziColors.Bg,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}
