package com.uesteibar.ortzi

import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziTheme
import com.uesteibar.ortzi.ui.ChatScreen
import com.uesteibar.ortzi.ui.DraftScreen
import com.uesteibar.ortzi.ui.HomeScreen
import com.uesteibar.ortzi.ui.ModelSheet
import com.uesteibar.ortzi.ui.PlaceSheet
import com.uesteibar.ortzi.ui.SearchScreen
import uniffi.ortzi_core.PlaceRef

class MainActivity : ComponentActivity() {
    private val ortziState: OrtziState
        get() = (application as OrtziApp).ortziState

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT),
        )
        super.onCreate(savedInstanceState)
        setContent {
            OrtziTheme {
                OrtziRoot(state = ortziState)
            }
        }
    }

    override fun onStart() {
        super.onStart()
        ortziState.onForeground()
    }

    override fun onStop() {
        super.onStop()
        ortziState.onBackground()
    }
}

private sealed interface RootScreen {
    data object Home : RootScreen
    data object Search : RootScreen
    data object Draft : RootScreen
    data class Chat(val conversationId: String) : RootScreen
}

@Composable
fun OrtziRoot(state: OrtziState) {
    val openId = state.openConversationId
    val draft = state.activeDraft
    val currentScreen: RootScreen = when {
        openId != null -> RootScreen.Chat(openId)
        draft != null -> RootScreen.Draft
        state.searchOpen -> RootScreen.Search
        else -> RootScreen.Home
    }

    BackHandler(enabled = currentScreen != RootScreen.Home) {
        when (currentScreen) {
            is RootScreen.Chat -> state.closeConversation()
            RootScreen.Draft -> state.closeDraft()
            RootScreen.Search -> state.closeSearch()
            RootScreen.Home -> Unit
        }
    }

    Crossfade(
        targetState = currentScreen,
        animationSpec = tween(durationMillis = 160),
        label = "screen_transition",
    ) { screen ->
        when (screen) {
            is RootScreen.Chat -> {
                val conv = state.conversation
                if (conv != null && conv.id == screen.conversationId) {
                    ChatScreen(
                        conversation = conv,
                        state = state,
                        onBack = { state.closeConversation() },
                        onNewSessionHere = { place ->
                            state.openDraft(place, returnToConversationId = conv.id)
                        },
                        onOpenModelSheet = { state.openModelSheet() },
                    )
                } else {
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .background(OrtziColors.Bg),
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
                        onOpenPlaceSheet = { state.openPlaceSheet() },
                        onOpenModelSheet = { state.openModelSheet() },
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
                    onOpenPlace = { place ->
                        state.openDraft(
                            PlaceRef(botId = place.botId, projectId = place.projectId),
                        )
                    },
                )
            }

            RootScreen.Home -> {
                HomeScreen(
                    state = state,
                    onOpenConversation = { id -> state.openConversation(id) },
                    onOpenSearch = { state.openSearch() },
                    onOpenDraft = { place -> state.openDraft(place) },
                    onOpenPlaceSheet = { state.openPlaceSheet() },
                )
            }
        }
    }

    if (state.showPlaceSheet) {
        PlaceSheet(
            state = state,
            onDismiss = { state.closePlaceSheet() },
            onPickPlace = { place -> state.pickPlace(place) },
        )
    }

    if (state.showModelSheet) {
        val currentModelId = state.conversation?.composer?.modelId
            ?: state.activeDraft?.modelId
        val currentEffort = state.conversation?.composer?.effort
            ?: state.activeDraft?.effort
        if (currentModelId != null && currentEffort != null) {
            ModelSheet(
                state = state,
                currentModelId = currentModelId,
                currentEffort = currentEffort,
                onDismiss = { state.closeModelSheet() },
                onSelectModel = { model -> state.selectModel(model) },
                onSelectEffort = { effort -> state.selectEffort(effort) },
            )
        }
    }
}
