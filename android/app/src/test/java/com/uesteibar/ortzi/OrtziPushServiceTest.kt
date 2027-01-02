package com.uesteibar.ortzi

import android.app.Notification
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.core.app.NotificationCompat
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.google.firebase.messaging.RemoteMessage
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.Shadows
import uniffi.ortzi_core.PushKind
import uniffi.ortzi_core.encryptPushBytes

@RunWith(AndroidJUnit4::class)
class OrtziPushServiceTest {
    private lateinit var context: Context
    private lateinit var nm: NotificationManager
    private lateinit var keyStore: InMemoryPushKeyStore
    private lateinit var identity: PushIdentity

    @Before
    fun setUp() {
        context = ApplicationProvider.getApplicationContext()
        nm = context.getSystemService(NotificationManager::class.java)
        nm.cancelAll()
        keyStore = InMemoryPushKeyStore()
        identity = keyStore.getOrCreate()
        OrtziMessagingService.keyStoreOverrideForTest = keyStore
    }

    @After
    fun tearDown() {
        OrtziMessagingService.keyStoreOverrideForTest = null
        nm.cancelAll()
    }

    private fun deliverEncrypted(json: String, target: PushIdentity = identity) {
        val dataP = encryptPushBytes(json.toByteArray(Charsets.UTF_8), target.p256dh, target.auth)
        assertNotNull("payload should encrypt", dataP)
        val service = Robolectric.setupService(OrtziMessagingService::class.java)
        val msg = RemoteMessage.Builder("sender@fcm.googleapis.com")
            .setMessageId("msg-${System.nanoTime()}")
            .addData("p", dataP!!)
            .build()
        service.onMessageReceived(msg)
    }

    @Test
    fun encryptedPayloadsShowReplaceSilenceAndClearInRightChannels() {
        // 1. Approval arrives -> "Needs you" channel, tagged with conversation id, under summary.
        deliverEncrypted(
            """{"v":1,"type":"show","conversation":"s_mer377","profile":"orbit","bot":"Orbit","title":"MER-377","bot_chat":false,"kind":"approval","text":"git push --force-with-lease","count":1,"alert":true,"at":1798497600000}""",
        )

        val shadowNm = Shadows.shadowOf(nm)
        val approvalNotif = shadowNm.getNotification("s_mer377", PushNotifications.NOTIF_ID_CONVERSATION)
        assertNotNull("approval notification shown", approvalNotif)
        assertEquals(PushNotifications.CHANNEL_NEEDS_YOU, approvalNotif.channelId)
        assertEquals(PushNotifications.GROUP_KEY, approvalNotif.group)
        assertEquals("Orbit wants approval", approvalNotif.extras.getString(Notification.EXTRA_TITLE))
        assertEquals("git push --force-with-lease", approvalNotif.extras.getString(Notification.EXTRA_TEXT))
        assertEquals("MER-377", approvalNotif.extras.getString(Notification.EXTRA_SUB_TEXT))
        assertEquals(NotificationCompat.GROUP_ALERT_CHILDREN, approvalNotif.groupAlertBehavior)

        // Tap intent targets MainActivity with conversation id.
        val tapIntent = Shadows.shadowOf(approvalNotif.contentIntent).savedIntent
        assertEquals("s_mer377", tapIntent.getStringExtra(PushNotifications.EXTRA_CONVERSATION_ID))
        assertEquals(PushKind.APPROVAL.name, tapIntent.getStringExtra(PushNotifications.EXTRA_KIND))

        // Summary notification exists under the same group.
        val summary = shadowNm.getNotification(PushNotifications.SUMMARY_TAG, PushNotifications.NOTIF_ID_SUMMARY)
        assertNotNull("summary notification shown", summary)
        assertEquals(PushNotifications.GROUP_KEY, summary.group)
        assertTrue((summary.flags and Notification.FLAG_GROUP_SUMMARY) != 0)

        // Channels registered with exact names.
        val needsChannel = nm.getNotificationChannel(PushNotifications.CHANNEL_NEEDS_YOU)
        val repliesChannel = nm.getNotificationChannel(PushNotifications.CHANNEL_BOT_REPLIES)
        assertEquals("Needs you", needsChannel.name.toString())
        assertEquals("Bot replies", repliesChannel.name.toString())

        // 2. Second show for the same conversation with alert:false replaces silently.
        deliverEncrypted(
            """{"v":1,"type":"show","conversation":"s_mer377","profile":"orbit","bot":"Orbit","title":"MER-377","bot_chat":false,"kind":"question","text":"Which branch?","count":2,"alert":false,"at":1798497610000}""",
        )
        val replaced = shadowNm.getNotification("s_mer377", PushNotifications.NOTIF_ID_CONVERSATION)
        assertNotNull(replaced)
        assertEquals(PushNotifications.CHANNEL_NEEDS_YOU, replaced.channelId)
        assertEquals("Orbit asks (2)", replaced.extras.getString(Notification.EXTRA_TITLE))
        assertEquals("Which branch?", replaced.extras.getString(Notification.EXTRA_TEXT))
        // NotificationCompat.Builder.setSilent(true) sets GROUP_ALERT_SUMMARY on the notification.
        assertEquals(NotificationCompat.GROUP_ALERT_SUMMARY, replaced.groupAlertBehavior)

        // 3. Bot chat reply goes to "Bot replies" channel alongside the approval notification.
        deliverEncrypted(
            """{"v":1,"type":"show","conversation":"c_orbit","profile":"orbit","bot":"Orbit","title":"Bot chat","bot_chat":true,"kind":"reply","text":"Both reports are in.","count":1,"alert":true,"at":1798497620000}""",
        )
        val replyNotif = shadowNm.getNotification("c_orbit", PushNotifications.NOTIF_ID_CONVERSATION)
        assertNotNull("reply notification shown", replyNotif)
        assertEquals(PushNotifications.CHANNEL_BOT_REPLIES, replyNotif.channelId)
        assertEquals("Orbit", replyNotif.extras.getString(Notification.EXTRA_TITLE))
        assertEquals("Both reports are in.", replyNotif.extras.getString(Notification.EXTRA_TEXT))

        // 4. Clear s_mer377 -> removes s_mer377, keeps c_orbit and summary.
        deliverEncrypted("""{"v":1,"type":"clear","conversation":"s_mer377"}""")
        assertNull(shadowNm.getNotification("s_mer377", PushNotifications.NOTIF_ID_CONVERSATION))
        assertNotNull(shadowNm.getNotification("c_orbit", PushNotifications.NOTIF_ID_CONVERSATION))
        assertNotNull(shadowNm.getNotification(PushNotifications.SUMMARY_TAG, PushNotifications.NOTIF_ID_SUMMARY))

        // 5. Clear c_orbit -> removes c_orbit and the summary.
        deliverEncrypted("""{"v":1,"type":"clear","conversation":"c_orbit"}""")
        assertNull(shadowNm.getNotification("c_orbit", PushNotifications.NOTIF_ID_CONVERSATION))
        assertNull(shadowNm.getNotification(PushNotifications.SUMMARY_TAG, PushNotifications.NOTIF_ID_SUMMARY))
    }

    @Test
    fun unknownVersionTypeKindOrWrongKeysShowNothing() {
        val shadowNm = Shadows.shadowOf(nm)

        // Unknown version
        deliverEncrypted("""{"v":2,"type":"show","conversation":"s_1","profile":"o","bot":"O","title":"T","bot_chat":false,"kind":"approval","text":"x","count":1,"alert":true,"at":1}""")
        // Unknown type
        deliverEncrypted("""{"v":1,"type":"badge","conversation":"s_1"}""")
        // Unknown kind
        deliverEncrypted("""{"v":1,"type":"show","conversation":"s_1","profile":"o","bot":"O","title":"T","bot_chat":false,"kind":"mystery","text":"x","count":1,"alert":true,"at":1}""")
        // Wrong key pair
        val other = InMemoryPushKeyStore().getOrCreate()
        deliverEncrypted(
            """{"v":1,"type":"show","conversation":"s_1","profile":"o","bot":"O","title":"T","bot_chat":false,"kind":"approval","text":"x","count":1,"alert":true,"at":1}""",
            target = other,
        )

        assertTrue("no notifications should be posted", shadowNm.allNotifications.isEmpty())
    }
}

@RunWith(AndroidJUnit4::class)
class OrtziPushTapTest {
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    @Test
    fun tapIntentOpensPromptWithCardDockedAndBotChatOverOpenApp() {
        // Start in demo mode (simulating signed-in app).
        val demo = MainActivity.demoIntent(rule.activity)
        rule.runOnUiThread { rule.activity.deliverNewIntentForTest(demo) }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("home_list")).fetchSemanticsNodes().isNotEmpty()
        }

        // 1. Tap approval notification for s_mer377 -> opens chat with approval card docked.
        val approvalTap = PushNotifications.tapIntent(rule.activity, "s_mer377", PushKind.APPROVAL)
        rule.runOnUiThread { rule.activity.deliverNewIntentForTest(approvalTap) }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("request_card").assertIsDisplayed()
        assertEquals("s_mer377", (rule.activity.application as OrtziApp).ortziState.openConversationId)

        // 2. Tap bot chat reply notification for c_orbit while another chat is open -> switches to bot chat.
        val replyTap = PushNotifications.tapIntent(rule.activity, "c_orbit", PushKind.REPLY)
        rule.runOnUiThread { rule.activity.deliverNewIntentForTest(replyTap) }
        rule.waitUntil(5_000) {
            (rule.activity.application as OrtziApp).ortziState.openConversationId == "c_orbit" &&
                rule.onAllNodes(hasTestTag("transcript_list")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("transcript_list").assertIsDisplayed()
    }
}

@RunWith(AndroidJUnit4::class)
class OrtziPushColdStartTapTest {
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    @Test
    fun coldStartWithPushIntentOpensConversationOnceReady() {
        // Simulate a killed app receiving a tap intent before credentials/core finish loading.
        val state = (rule.activity.application as OrtziApp).ortziState
        rule.runOnUiThread {
            state.openConversationFromPush("s_mer377")
            // Then demo/session finishes restoring.
            state.enterDemoModeIfDisconnected()
        }
        rule.waitUntil(5_000) {
            rule.onAllNodes(hasTestTag("request_card")).fetchSemanticsNodes().isNotEmpty()
        }
        rule.onNodeWithTag("request_card").assertIsDisplayed()
        assertEquals("s_mer377", state.openConversationId)
    }
}
