package com.uesteibar.ortzi

import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.ortzi_core.ItemBody

private typealias Demo = AndroidComposeTestRule<*, MainActivity>

private val Demo.state: OrtziState get() = (activity.application as OrtziApp).ortziState

private fun Demo.shows(tag: String) = onAllNodes(hasTestTag(tag)).fetchSemanticsNodes().isNotEmpty()

private fun Demo.openCivic() {
    onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_civic"))
    onNodeWithTag("bot_hit_civic").performClick()
    waitUntil(5_000) { shows("composer_input") }
    // The chat is put where he reads from.
    mainClock.advanceTimeBy(1_000)
    waitForIdle()
}

/** He types [text] and sends it, with the clock held: the test moves it. */
private fun Demo.sendHeld(text: String) {
    onNodeWithTag("composer_input").performTextInput(text)
    waitForIdle()
    mainClock.autoAdvance = false
    onNodeWithContentDescription("Send").performClick()
    waitUntil(5_000) { state.conversation?.items.orEmpty().any { (it.body as? ItemBody.User)?.text == text } }
    mainClock.advanceTimeByFrame()
    waitForIdle()
}

/** How far the lower edge of the text [words] stands over the lower edge of the transcript. */
private fun Demo.bottomOf(words: String): Dp {
    val said = hasText(words) and hasAnyAncestor(hasTestTag("transcript_list"))
    val list = onNodeWithTag("transcript_list").getUnclippedBoundsInRoot().bottom
    return list - onAllNodes(said, useUnmergedTree = true)[0].getUnclippedBoundsInRoot().bottom
}

private fun Demo.frames(ms: Long) {
    mainClock.advanceTimeBy(ms)
    waitForIdle()
}

private fun Demo.turnEnds() {
    waitUntil(20_000) {
        state.conversation?.status == null &&
            state.conversation?.items.orEmpty().any { it.body is ItemBody.Worked && it.id in state.conversation!!.came }
    }
    mainClock.advanceTimeByFrame()
    waitForIdle()
}

/** The room that the Worked line takes: from its top to the top of the reply under it. */
private fun Demo.workedRoom(): Dp {
    val items = state.conversation!!.items
    val at = items.indexOfLast { it.body is ItemBody.Worked }
    val worked = onNodeWithTag("worked_${items[at].id}").getUnclippedBoundsInRoot()
    val reply = onNodeWithTag("msg_${items[at + 1].id}").getUnclippedBoundsInRoot()
    return reply.top - worked.top
}

/** Where the card's upper edge stands. */
private fun Demo.cardTop(): Dp = onNodeWithTag("request_card").getUnclippedBoundsInRoot().top

private fun Demo.cardComes() {
    waitUntil(5_000) { state.conversation?.request != null }
    mainClock.advanceTimeByFrame()
    waitForIdle()
}

private fun Demo.height(tag: String): Dp = onNodeWithTag(tag).getUnclippedBoundsInRoot().let { it.bottom - it.top }

/** Opens Orbit's chat and gives the tag of its message from another bot, closed. */
private fun Demo.peerOfOrbit(): String {
    onNodeWithTag("home_list").performScrollToNode(hasTestTag("bot_hit_orbit"))
    onNodeWithTag("bot_hit_orbit").performClick()
    waitUntil(5_000) { state.conversation?.id == "c_orbit" }
    frames(1_000)
    return state.conversation!!.items.first { it.body is ItemBody.Peer }.id
}

@RunWith(AndroidJUnit4::class)
class OrtziMomentsTest {
    @get:Rule
    val rule = createDemoComposeRule()

    @Test
    fun hisMessage_comesUpOutOfTheComposer_andTheEndStaysInSight() {
        rule.openCivic()
        rule.sendHeld("Made-up words to send")
        val first = rule.bottomOf("Made-up words to send")
        rule.frames(60)
        val between = rule.bottomOf("Made-up words to send")
        rule.frames(190)
        val end = rule.bottomOf("Made-up words to send")
        assertTrue("it comes up from below: $first, $between, $end", first < between && between + 1.dp < end)
        // At the end of the chat it stands in sight, over the lower edge.
        assertTrue("$end", end >= 0.dp)
    }

    @Test
    fun aRequest_risesIntoItsRoom_andLeavesForItsReceipt() {
        rule.openCivic()
        rule.sendHeld("ask edit")
        rule.cardComes()
        val first = rule.cardTop()
        rule.frames(80)
        val between = rule.cardTop()
        rule.frames(300)
        val end = rule.cardTop()
        assertTrue("it rises into its room: $first, $between, $end", first > between && between > end + 1.dp)

        rule.onNodeWithText("Allow once").performClick()
        rule.waitUntil(5_000) { rule.state.conversation?.request == null }
        rule.mainClock.advanceTimeByFrame()
        rule.frames(60)
        assertTrue("the answered card is on its way out", rule.shows("request_card"))
        rule.frames(300)
        assertFalse(rule.shows("request_card"))
        val receipt = rule.state.conversation!!.items.last { it.body is ItemBody.Receipt }
        assertTrue(rule.shows("receipt_${receipt.id}"))
    }

    @Test
    fun aRequestThatWaitsWhenTheChatOpens_standsStill() {
        rule.openCivic()
        rule.sendHeld("ask edit")
        rule.cardComes()
        rule.frames(400)
        rule.mainClock.autoAdvance = true
        rule.pressBack()
        rule.waitUntil(5_000) { rule.shows("home_list") }
        rule.mainClock.autoAdvance = false
        rule.onNodeWithTag("bot_hit_civic").performClick()
        rule.waitUntil(5_000) { rule.state.conversation?.request != null }
        rule.frames(32)
        val first = rule.cardTop()
        rule.frames(400)
        assertEquals(first.value, rule.cardTop().value, 0.5f)
    }

    @Test
    fun theMicrophone_becomesSend_inItsPlace_andTheLetterIsThereAtOnce() {
        rule.openCivic()
        assertTrue(rule.shows("composer_mic"))
        rule.mainClock.autoAdvance = false
        rule.onNodeWithTag("composer_input").performTextInput("S")
        assertEquals("S", rule.state.draftFor("c_civic"))
        rule.frames(48)
        assertTrue("the microphone is on its way out", rule.shows("composer_mic"))
        assertTrue(rule.shows("composer_action"))
        rule.frames(300)
        assertFalse(rule.shows("composer_mic"))
        assertTrue(rule.shows("composer_action"))
    }

    @Test
    fun theAttachMenu_closesInPlace() {
        rule.openCivic()
        rule.onNodeWithTag("composer_attach").performClick()
        rule.waitUntil(5_000) { rule.shows("attach_menu") }
        rule.mainClock.autoAdvance = false
        rule.pressBack()
        rule.frames(48)
        assertTrue("on its way out", rule.shows("attach_menu"))
        rule.frames(300)
        assertFalse(rule.shows("attach_menu"))
    }

    @Test
    fun theSlashList_closesInPlace() {
        rule.openCivic()
        rule.onNodeWithTag("composer_input").performTextInput("/")
        rule.waitUntil(5_000) { rule.shows("slash_list") }
        rule.mainClock.autoAdvance = false
        rule.runOnUiThread { rule.state.updateDraft("c_civic", "") }
        rule.frames(48)
        assertTrue("on its way out", rule.shows("slash_list"))
        rule.frames(300)
        assertFalse(rule.shows("slash_list"))
    }

    @Test
    fun aMessageFromAnotherBot_foldsOpenAndShut() {
        val peer = rule.peerOfOrbit()
        val closed = rule.height("peer_$peer")
        rule.mainClock.autoAdvance = false
        rule.onNodeWithTag("peer_toggle_$peer").performClick()
        rule.frames(64)
        val opening = rule.height("peer_$peer")
        rule.frames(400)
        val open = rule.height("peer_$peer")
        assertTrue("it folds open: $closed, $opening, $open", closed < opening && opening + 10.dp < open)

        rule.onNodeWithTag("peer_toggle_$peer").performClick()
        rule.frames(64)
        assertTrue("it folds shut", rule.height("peer_$peer") in (closed + 1.dp)..(open - 1.dp))
        rule.frames(400)
        assertFalse(rule.shows("peer_body_$peer"))
    }

    @Test
    fun aQueuedMessage_opensTheTray() {
        rule.openCivic()
        rule.sendHeld("work 8")
        rule.frames(100)
        rule.runOnUiThread {
            rule.state.updateDraft("c_civic", "Made-up next step")
            rule.state.queueComposer("c_civic")
        }
        rule.waitUntil(5_000) { rule.state.conversation?.queue?.messages?.isNotEmpty() == true }
        // Its room: from its upper edge to the composer under it.
        val room = {
            rule.onNodeWithTag("composer_box").getUnclippedBoundsInRoot().top -
                rule.onNodeWithTag("queue_tray").getUnclippedBoundsInRoot().top
        }
        rule.frames(64)
        val opening = room()
        rule.frames(400)
        val open = room()
        assertTrue("the tray folds open: $opening, $open", opening + 10.dp < open)
    }

    @Test
    fun aNotice_risesAndSinks() {
        rule.waitUntil(5_000) { rule.state.roster != null }
        rule.mainClock.autoAdvance = false
        rule.runOnUiThread { rule.state.archiveConversation("s_mer366", "MER-366") }
        rule.waitUntil(5_000) { rule.state.snackbar != null }
        rule.frames(32)
        val coming = rule.onNodeWithTag("home_snackbar").getUnclippedBoundsInRoot().top
        rule.frames(300)
        val there = rule.onNodeWithTag("home_snackbar").getUnclippedBoundsInRoot().top
        assertTrue("it rises: $coming, then $there", coming > there + 1.dp)

        rule.runOnUiThread { rule.state.dismissSnackbar() }
        rule.frames(64)
        assertTrue("it sinks as it goes", rule.onNodeWithTag("home_snackbar").getUnclippedBoundsInRoot().top > there + 1.dp)
        rule.frames(300)
        assertFalse(rule.shows("home_snackbar"))
    }

    @Test
    fun aTurnThatEnds_letsItsStatusLineGo_andOpensItsWorkedLine() {
        rule.openCivic()
        rule.sendHeld("work 2")
        rule.turnEnds()
        val opening = rule.workedRoom()
        rule.frames(50)
        assertTrue("the status line is still leaving", rule.shows("status_line"))
        rule.frames(400)
        assertFalse(rule.shows("status_line"))
        val open = rule.workedRoom()
        assertTrue("the Worked line opens: $opening, then $open", opening + 10.dp < open)
    }

    @Test
    fun aTurnThatFails_letsItsStatusLineGo_andOpensItsFailedLine() {
        rule.openCivic()
        rule.sendHeld("fail")
        rule.waitUntil(20_000) {
            rule.state.conversation?.status == null &&
                rule.state.conversation?.items?.lastOrNull()?.body is ItemBody.Failed
        }
        rule.mainClock.advanceTimeByFrame()
        rule.waitForIdle()
        // Its room: from its upper edge to the status line under it, which is on its way out.
        val id = rule.state.conversation!!.items.last().id
        val room = {
            rule.onNodeWithTag("status_line").getUnclippedBoundsInRoot().top -
                rule.onNodeWithTag("failed_toggle_$id").getUnclippedBoundsInRoot().top
        }
        val opening = room()
        rule.frames(100)
        val open = room()
        assertTrue("the Failed line opens: $opening, then $open", opening + 10.dp < open)
        rule.frames(400)
        assertFalse(rule.shows("status_line"))

        // What the provider said folds open and shut under it.
        val shut = rule.height("failed_$id")
        rule.onNodeWithTag("failed_toggle_$id").performClick()
        rule.frames(64)
        val unfolding = rule.height("failed_$id")
        rule.frames(400)
        val unfolded = rule.height("failed_$id")
        assertTrue("it folds open: $shut, $unfolding, $unfolded", shut < unfolding && unfolding + 10.dp < unfolded)
        rule.onNodeWithTag("failed_toggle_$id").performClick()
        rule.frames(64)
        assertTrue("it folds shut: ${rule.height("failed_$id")}", rule.height("failed_$id") in (shut + 1.dp)..(unfolded - 1.dp))
        rule.frames(400)
        assertFalse(rule.shows("failed_said_$id"))
    }
}

/** The system's animations are off: each moment is where it ends at once. */
@RunWith(AndroidJUnit4::class)
class OrtziMomentsWithoutMotionTest {
    private object NoMotion : MotionDurationScale {
        override val scaleFactor = 0f
    }

    @get:Rule
    val rule = createDemoComposeRule(NoMotion)

    @Test
    fun hisMessage_standsAtOnce() {
        rule.openCivic()
        rule.sendHeld("Made-up words to send")
        val first = rule.bottomOf("Made-up words to send")
        rule.frames(250)
        assertEquals(rule.bottomOf("Made-up words to send").value, first.value, 0.5f)
    }

    @Test
    fun theMicrophone_isSendAtOnce() {
        rule.openCivic()
        rule.mainClock.autoAdvance = false
        rule.onNodeWithTag("composer_input").performTextInput("S")
        rule.frames(48)
        assertFalse(rule.shows("composer_mic"))
        assertTrue(rule.shows("composer_action"))
    }

    @Test
    fun theAttachMenuAndAFold_areThereAndGoneAtOnce() {
        rule.openCivic()
        rule.onNodeWithTag("composer_attach").performClick()
        rule.waitUntil(5_000) { rule.shows("attach_menu") }
        rule.mainClock.autoAdvance = false
        rule.pressBack()
        rule.frames(48)
        assertFalse(rule.shows("attach_menu"))
        rule.mainClock.autoAdvance = true
        rule.pressBack()

        val peer = rule.peerOfOrbit()
        rule.mainClock.autoAdvance = false
        rule.onNodeWithTag("peer_toggle_$peer").performClick()
        rule.frames(48)
        val first = rule.height("peer_$peer")
        rule.frames(400)
        assertEquals(rule.height("peer_$peer").value, first.value, 0.5f)
    }

    @Test
    fun theStatusLine_isGoneAtOnce() {
        rule.openCivic()
        rule.sendHeld("work 2")
        rule.turnEnds()
        rule.frames(50)
        assertFalse(rule.shows("status_line"))
    }
}

/** How far Juno's "Needs you" row stands below where it ends, and what it says of its sign. */
private fun Demo.juno(): Pair<Dp, List<String>> =
    onNodeWithTag("need_c_juno").getUnclippedBoundsInRoot().top to spokenOn("need_c_juno")

/** Signs in on the Connect screen, with the demo, the clock held. */
private fun Demo.signIn() {
    waitUntil(5_000) { shows("connect_demo_button") }
    mainClock.autoAdvance = false
    onNodeWithTag("connect_demo_button").performClick()
    waitUntil(5_000) { state.roster != null }
    mainClock.advanceTimeByFrame()
    waitForIdle()
}

/** Moment 7: the bots of a first connect. The app starts on the Connect screen. */
@RunWith(AndroidJUnit4::class)
class OrtziFirstConnectTest {
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    @Test
    fun afterASignIn_theBotsComeInOneAfterTheOther_thenTheirSigns() {
        rule.signIn()
        rule.frames(112)
        val (early, earlySign) = rule.juno()
        val bots = rule.onNodeWithTag("bot_row_civic").getUnclippedBoundsInRoot().top
        rule.frames(700)
        val (there, sign) = rule.juno()
        assertTrue("it comes up: $early, then $there", early > there + 1.dp)
        assertTrue("its sign waits for the rows", earlySign.isEmpty())
        assertEquals(listOf("Needs you"), sign)
        assertTrue("a later row comes later", bots - rule.onNodeWithTag("bot_row_civic").getUnclippedBoundsInRoot().top > early - there)

        // Opening a chat and coming back plays nothing.
        rule.mainClock.autoAdvance = true
        rule.openCivic()
        rule.pressBack()
        rule.waitUntil(5_000) { rule.shows("need_c_juno") }
        rule.mainClock.autoAdvance = false
        val (back, backSign) = rule.juno()
        rule.frames(700)
        assertEquals(rule.juno().first.value, back.value, 0.5f)
        assertEquals(listOf("Needs you"), backSign)

        // After a Disconnect, the next sign-in plays it again.
        rule.mainClock.autoAdvance = true
        rule.runOnUiThread { rule.state.disconnect() }
        rule.signIn()
        rule.frames(32)
        assertTrue(rule.juno().second.isEmpty())
        rule.frames(700)
        assertEquals(listOf("Needs you"), rule.juno().second)
    }

    @Test
    fun aStartWithTheListKept_showsItAtOnce() {
        rule.signIn()
        rule.frames(1_000)
        rule.mainClock.autoAdvance = true
        rule.activityRule.scenario.recreate()
        rule.waitUntil(5_000) { rule.shows("need_c_juno") }
        rule.mainClock.autoAdvance = false
        val (first, sign) = rule.juno()
        rule.frames(700)
        assertEquals(rule.juno().first.value, first.value, 0.5f)
        assertEquals(listOf("Needs you"), sign)
    }
}

@RunWith(AndroidJUnit4::class)
class OrtziFirstConnectWithoutMotionTest {
    private object NoMotion : MotionDurationScale {
        override val scaleFactor = 0f
    }

    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>(NoMotion)

    @Test
    fun theBotsAndTheirSigns_areThereAtOnce() {
        rule.signIn()
        val (first, sign) = rule.juno()
        rule.frames(700)
        assertEquals(rule.juno().first.value, first.value, 0.5f)
        assertEquals(listOf("Needs you"), sign)
    }
}
