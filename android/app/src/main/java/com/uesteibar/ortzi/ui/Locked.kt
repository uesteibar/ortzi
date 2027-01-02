package com.uesteibar.ortzi.ui

import android.annotation.SuppressLint
import android.content.Context
import android.net.Uri
import androidx.webkit.ProxyConfig
import androidx.webkit.ProxyController
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlin.coroutines.resume
import android.os.SystemClock
import android.view.KeyEvent
import android.view.MotionEvent
import android.webkit.CookieManager
import android.webkit.GeolocationPermissions
import android.webkit.PermissionRequest
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebMessageCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import com.uesteibar.ortzi.ChatFiles
import com.uesteibar.ortzi.CoreClient
import com.uesteibar.ortzi.FileAct
import com.uesteibar.ortzi.FileOf
import com.uesteibar.ortzi.FileWork
import com.uesteibar.ortzi.PlayFailed
import com.uesteibar.ortzi.R
import com.uesteibar.ortzi.theme.OrtziColors
import com.uesteibar.ortzi.theme.OrtziWeights
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONException
import org.json.JSONObject
import uniffi.ortzi_core.FileRef
import uniffi.ortzi_core.LockedPage
import uniffi.ortzi_core.OrtziException
import uniffi.ortzi_core.Page
import uniffi.ortzi_core.PageKind
import uniffi.ortzi_core.WidgetTheme
import uniffi.ortzi_core.lockedPage
import java.security.MessageDigest

// A bot's HTML on the phone: a widget runs in a web view of its own where the file stands in its
// reply, and a page that the bot opened shows over the window. Each is locked: the core's policy
// keeps it off the network until he allows a host, the web view has no file, content, storage,
// window or permission, and its one door is a message listener that takes three messages: its
// size, what it asks the bot and what was kept from it. docs/design.md, "A bot's HTML".

/** The origin that a locked page is served at. Nothing is there: the web view answers it. */
internal const val WIDGET_ORIGIN = "https://widget.ortzi.invalid"

/** The height of a widget, in dp: it follows its content between these. */
internal const val LOWEST = 120
internal const val HIGHEST = 1200
private const val WIDEST = 960

/** How many widgets run at once. Another one keeps its place and height, and runs when one goes. */
internal const val MOST_LIVE = 3

/** A widget may ask the bot this long after his press in it, once. */
internal const val PRESS_MS = 5_000L
private const val LONGEST = 500
private const val MOST_BYTES = 2L * 1024 * 1024

internal const val NOT_PRESSED = "Press a button in it to ask"
internal const val TOO_LONG = "It is longer than $LONGEST characters"
private const val NOT_A_WIDGET = "Only a widget in a reply can ask the bot"

private val HOST = Regex("^(?=.{1,253}(:\\d{1,5})?$)[a-z0-9-]+(\\.[a-z0-9-]+)+(:\\d{1,5})?$", RegexOption.IGNORE_CASE)

/** Runs in every frame before its page: what makes a peer connection is gone, for good. */
private const val NO_PEERS = """(() => {
  for (const name of ["RTCPeerConnection", "webkitRTCPeerConnection", "RTCIceTransport",
      "RTCDtlsTransport", "RTCSctpTransport", "RTCRtpSender", "RTCRtpReceiver",
      "RTCRtpTransceiver", "RTCDataChannel", "RTCSessionDescription", "RTCIceCandidate"]) {
    try { Object.defineProperty(window, name, { value: undefined, configurable: false, writable: false }); } catch (_) {}
  }
})();"""

/** A page that the bot opened, over the whole window. */
internal data class PageShown(val conversationId: String, val itemId: String, val label: String, val file: FileRef)

/** A locked page, and a digest that is the same for the same file. */
internal class ShownPage(val page: LockedPage, val digest: String, val hosts: List<String>)

/** A load that the page's policy kept from it. */
internal data class Blocked(val host: String, val secure: Boolean)

/** What a page says through its door. Nothing else comes through. */
internal sealed interface Said {
    data class Size(val height: Int) : Said
    data class Send(val id: Long, val text: String) : Said
    data class Blocked(val host: String, val secure: Boolean) : Said
}

/**
 * The door of one page: it reads what the page says, and knows whether he has just pressed in it.
 * A script cannot press: a press is a touch or a key that the web view itself got.
 */
internal class Door(private val now: () -> Long = SystemClock::uptimeMillis) {
    private var pressedAt = 0L
    private var pressed = false

    fun press() {
        pressedAt = now()
        pressed = true
    }

    /** One of the three messages from the page's own frame, or `null`. */
    fun read(data: String?, mainFrame: Boolean): Said? {
        if (!mainFrame || data == null || data.length > LONGEST * 8) return null
        val message = try {
            JSONObject(data)
        } catch (_: JSONException) {
            return null
        }
        return when (message.optString("ortzi")) {
            "size" -> message.optDouble("height").takeIf { it.isFinite() }?.let {
                Said.Size(it.toInt().coerceIn(LOWEST, HIGHEST))
            }
            "send" -> {
                val id = message.opt("id") as? Number ?: return null
                val text = message.opt("text") as? String ?: return null
                Said.Send(id.toLong(), text)
            }
            "blocked" -> message.optString("host").lowercase().takeIf { HOST.matches(it) }?.let {
                Said.Blocked(it, message.optBoolean("secure"))
            }
            else -> null
        }
    }

    /** Why the page may not ask now, or `null`: then his press is spent. */
    fun refusal(text: String): String? = when {
        text.length > LONGEST -> TOO_LONG
        !pressed || now() - pressedAt > PRESS_MS -> NOT_PRESSED
        else -> {
            pressed = false
            null
        }
    }
}

/** The widgets of the chats: what he allowed, how high each was, and which run now. */
internal class Widgets(private val files: () -> ChatFiles, private val core: () -> CoreClient?) {
    /** The hosts that he allowed, by file, until the app starts again. */
    private val allowed = mutableStateMapOf<String, List<String>>()
    private val heights = mutableStateMapOf<String, Int>()
    internal val live = mutableStateListOf<String>()

    /** Seals the web views, all but the hosts that he allowed (see [sealWebViews]). */
    internal var seal: suspend (Set<String>) -> Unit = ::sealWebViews
    private var sealed: Set<String>? = null
    private val sealing = Mutex()

    fun allowed(file: String): List<String> = allowed[file].orEmpty()

    fun allow(file: String, host: String) {
        allowed[file] = allowed(file) + host
    }

    fun heightOf(place: String): Int = heights[place] ?: LOWEST

    fun keep(place: String, height: Int) {
        heights[place] = height
    }

    /** Gets the file anew and locks it. Throws [PlayFailed] with the words of why not. */
    suspend fun show(of: FileOf, hosts: List<String>): ShownPage {
        val bytes = files().toShow(of, MOST_BYTES)
        val digest = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
        val page = withContext(Dispatchers.Default) { lockedPage(bytes.decodeToString(), theme(), hosts) }
        sealing.withLock {
            val open = allowed.values.flatten().toSet()
            if (open != sealed) {
                sealed = null
                seal(open)
                sealed = open
            }
        }
        return ShownPage(page, digest, hosts)
    }

    /** Asks the bot in a turn with no bubble; why not, or `null`. */
    suspend fun ask(conversationId: String, itemId: String, text: String): String? {
        val core = core() ?: return "Not connected"
        return withContext(Dispatchers.IO) {
            try {
                core.widgetSend(conversationId, itemId, text)
                null
            } catch (e: OrtziException.Refused) {
                e.reason
            } catch (_: OrtziException) {
                NOT_A_WIDGET
            }
        }
    }
}

/** A proxy that leads nowhere: a closed port of the phone itself. */
private const val NOWHERE = "127.0.0.1:1"

internal const val NOT_SEALED = "This phone's web view cannot be locked"

/**
 * Every web view of the app reaches the network only through [NOWHERE], but for the hosts in
 * [open]. Only a proxy stops what no request asks for: a preconnect link that a script added opened
 * connections that shouldInterceptRequest, blockNetworkLoads and the policy never saw.
 */
internal suspend fun sealWebViews(open: Set<String>) {
    if (!WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE)) throw PlayFailed(NOT_SEALED)
    val config = ProxyConfig.Builder()
        .addProxyRule(NOWHERE)
        .apply { open.forEach(::addBypassRule) }
        .removeImplicitRules()
        .build()
    withContext(Dispatchers.Main) {
        suspendCancellableCoroutine { done ->
            ProxyController.getInstance().setProxyOverride(config, { it.run() }) { done.resume(Unit) }
        }
    }
}

private fun css(color: Color) = "#%06X".format(color.toArgb() and 0xFFFFFF)

internal fun theme() = WidgetTheme(
    foreground = css(OrtziColors.Ink),
    mutedForeground = css(OrtziColors.Ink3),
    accent = css(OrtziColors.Ink2),
    border = css(OrtziColors.Line),
    card = css(OrtziColors.Sunk),
    font = "Allo, system-ui, sans-serif",
    dark = false,
)

/** Holds a web view. Nothing in the page keeps a drag from the chat. */
@SuppressLint("ViewConstructor")
internal class Holder(context: Context, val web: LockedWebView) : FrameLayout(context) {
    init {
        addView(web, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
    }

    override fun requestDisallowInterceptTouchEvent(disallowIntercept: Boolean) {}
}

/** A web view that tells its door of his presses. */
@SuppressLint("ViewConstructor")
internal class LockedWebView(context: Context, val door: Door) : WebView(context) {
    /** The page that it shows, and its number: each load has an address of its own. */
    internal var page: LockedPage? = null
    private var loads = 0
    internal var hosts: List<String> = emptyList()

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_UP) door.press()
        return super.onTouchEvent(event)
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val presses = event.keyCode in setOf(
            KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_SPACE, KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_NUMPAD_ENTER,
        )
        if (presses && event.action == KeyEvent.ACTION_UP) door.press()
        return super.dispatchKeyEvent(event)
    }

    fun show(shown: ShownPage) {
        page = shown.page
        hosts = shown.hosts
        settings.blockNetworkLoads = shown.hosts.isEmpty()
        loads += 1
        loadUrl("$WIDGET_ORIGIN/$loads")
    }
}

/** The answer to all that the page may not load. */
private fun kept() = WebResourceResponse("text/plain", "utf-8", 403, "Kept", emptyMap(), "".byteInputStream())

/** The page itself, with the headers that lock it. */
internal fun served(page: LockedPage) = WebResourceResponse(
    "text/html", "utf-8", 200, "OK",
    mapOf(
        "Content-Security-Policy" to page.policy,
        "Permissions-Policy" to page.permissions,
        "X-Content-Type-Options" to "nosniff",
        "Referrer-Policy" to "no-referrer",
        "Cache-Control" to "no-store",
        "X-DNS-Prefetch-Control" to "off",
    ),
    page.html.byteInputStream(),
)

/** What the web view answers for a request of its page. */
internal fun answer(web: LockedWebView, url: Uri): WebResourceResponse? {
    if ("${url.scheme}://${url.authority}" == WIDGET_ORIGIN) return web.page?.let(::served) ?: kept()
    // Only what he allowed goes to the network; the page's policy says the same.
    if (url.scheme == "https" && url.authority?.lowercase() in web.hosts) return null
    return kept()
}

/** Locks a web view: it reaches nothing of the phone, and its one door is [heard]. */
@SuppressLint("SetJavaScriptEnabled", "RequiresFeature")
internal fun LockedWebView.lock(openOutside: (Uri) -> Unit, heard: (Said, JavaScriptReplyProxy) -> Unit) {
    settings.apply {
        javaScriptEnabled = true
        allowFileAccess = false
        allowContentAccess = false
        domStorageEnabled = false
        setGeolocationEnabled(false)
        javaScriptCanOpenWindowsAutomatically = false
        setSupportMultipleWindows(false)
        mediaPlaybackRequiresUserGesture = true
        cacheMode = WebSettings.LOAD_NO_CACHE
        blockNetworkLoads = true
        safeBrowsingEnabled = false
        saveFormData = false
        useWideViewPort = false
        loadWithOverviewMode = false
        textZoom = 100
    }
    CookieManager.getInstance().setAcceptThirdPartyCookies(this, false)
    isVerticalScrollBarEnabled = false
    // The chat's ground: a clear web view draws nothing on some phones.
    setBackgroundColor(OrtziColors.Bg.toArgb())
    setDownloadListener { _, _, _, _, _ -> }
    webViewClient = object : WebViewClient() {
        override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest) =
            answer(this@lock, request.url)

        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
            // It goes nowhere. A web page that he pressed a link to opens outside.
            val url = request.url
            val web = url.scheme == "https" || url.scheme == "http"
            if (web && request.isForMainFrame && request.hasGesture()) openOutside(url)
            return true
        }
    }
    webChromeClient = object : WebChromeClient() {
        override fun onPermissionRequest(request: PermissionRequest) = request.deny()

        override fun onGeolocationPermissionsShowPrompt(origin: String?, callback: GeolocationPermissions.Callback) =
            callback.invoke(origin, false, false)
    }
    if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
        WebViewCompat.addDocumentStartJavaScript(this, NO_PEERS, setOf("*"))
    }
    if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
        WebViewCompat.addWebMessageListener(this, "ortzi", setOf("*")) { _, message: WebMessageCompat, _, mainFrame, reply ->
            door.read(message.data, mainFrame)?.let { heard(it, reply) }
        }
    }
}

private fun JavaScriptReplyProxy.answer(id: Long, refused: String?) {
    val said = JSONObject().put("ortzi", "sent").put("id", id).put("ok", refused == null)
    if (refused != null) said.put("error", refused)
    postMessage(said.toString())
}

/** The place of a widget, for its height; the file, for what he allowed. */
private fun fileKey(conversationId: String, file: FileRef) = "$conversationId\n${file.id}"

/** A locked web view, with what its page tells and what he does about it. */
@Composable
private fun LockedView(
    shown: ShownPage?,
    modifier: Modifier,
    ask: suspend (String) -> String?,
    onSize: (Int) -> Unit,
    onBlocked: (Blocked) -> Unit,
    onAsked: (String?) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val uri = LocalUriHandler.current
    val latestAsk by rememberUpdatedState(ask)
    val latestSize by rememberUpdatedState(onSize)
    val latestBlocked by rememberUpdatedState(onBlocked)
    val latestAsked by rememberUpdatedState(onAsked)
    AndroidView(
        modifier = modifier,
        factory = { context ->
            val web = LockedWebView(context, Door())
            web.lock(openOutside = { uri.openUri(it.toString()) }) { said, reply ->
                when (said) {
                    is Said.Size -> latestSize(said.height)
                    is Said.Blocked -> latestBlocked(Blocked(said.host, said.secure))
                    is Said.Send -> scope.launch {
                        val refused = web.door.refusal(said.text) ?: latestAsk(said.text)
                        reply.answer(said.id, refused)
                        latestAsked(refused)
                    }
                }
            }
            Holder(context, web)
        },
        update = { holder -> if (shown != null && holder.web.page !== shown.page) holder.web.show(shown) },
        onRelease = { holder -> holder.web.destroy() },
    )
}

/** What was kept from a page, and how he lets it in; and why the bot was not asked. */
@Composable
private fun Lines(blocked: List<Blocked>, refused: String?, onAllow: (String) -> Unit) {
    for (b in blocked) {
        Row(modifier = Modifier.padding(top = 6.dp).testTag("needs_${b.host}"), verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = if (b.secure) "Needs ${b.host} · " else "Needs ${b.host} · not https",
                fontSize = 13.sp, lineHeight = 18.sp, color = OrtziColors.Ink3,
                maxLines = 1, overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            if (b.secure) {
                Text(
                    text = "Allow",
                    fontSize = 13.sp, lineHeight = 18.sp, color = OrtziColors.Ink,
                    textDecoration = TextDecoration.Underline,
                    modifier = Modifier.clickable(onClickLabel = "Allow ${b.host}") { onAllow(b.host) }
                        .testTag("allow_${b.host}"),
                )
            }
        }
    }
    if (refused != null) {
        Text(
            text = refused,
            fontSize = 13.sp, lineHeight = 18.sp, color = OrtziColors.Ink3,
            modifier = Modifier.padding(top = 6.dp).semantics { liveRegion = LiveRegionMode.Polite }.testTag("widget_refused"),
        )
    }
}

/** A bot's HTML where the file stands in its reply, live. It follows the height of its content. */
@Composable
internal fun WidgetPart(itemId: String, file: FileRef, reads: UInt) {
    val acts = LocalMessageActs.current
    val widgets = acts.widgets
    val key = fileKey(acts.conversationId, file)
    val place = "$key\n$itemId"
    val hosts = widgets.allowed(key)
    var shown by remember(place) { mutableStateOf<ShownPage?>(null) }
    var failed by remember(place) { mutableStateOf(false) }
    val blocked = remember(place) { mutableStateListOf<Blocked>() }
    var refused by remember(place) { mutableStateOf<String?>(null) }
    LaunchedEffect(place, reads, hosts) {
        try {
            val got = widgets.show(FileOf(acts.conversationId, itemId, file), hosts)
            val before = shown
            if (before == null || before.digest != got.digest || before.hosts != got.hosts) shown = got
        } catch (_: PlayFailed) {
            failed = true
        }
    }
    if (failed) return FileChip(itemId, file, plays = false)
    // Only so many run at once: another one keeps its place.
    val live = widgets.live
    val runs = place in live
    if (!runs && live.size < MOST_LIVE) SideEffect { if (place !in live && live.size < MOST_LIVE) live.add(place) }
    DisposableEffect(place) { onDispose { live.remove(place) } }
    Column(modifier = Modifier.fillMaxWidth().widthIn(max = WIDEST.dp).testTag("widget_${file.name}").offersCopyMessage()) {
        val height = widgets.heightOf(place)
        if (runs) {
            LockedView(
                shown = shown,
                modifier = Modifier.fillMaxWidth().height(height.dp),
                ask = { text -> widgets.ask(acts.conversationId, itemId, text) },
                onSize = { widgets.keep(place, it) },
                onBlocked = { b -> if (blocked.none { it.host == b.host }) blocked.add(b) },
                onAsked = { refused = it },
            )
        } else {
            Box(modifier = Modifier.fillMaxWidth().height(height.dp).testTag("widget_waiting_${file.name}"))
        }
        Lines(blocked.filter { it.host !in hosts }, refused) { host -> widgets.allow(key, host) }
    }
}

/** A page that the bot opened, where it opened it. An HTML file opens over the window. */
@Composable
internal fun PageCard(itemId: String, page: Page, modifier: Modifier = Modifier) {
    val acts = LocalMessageActs.current
    val uri = LocalUriHandler.current
    val tagged = modifier.testTag("page_${page.label}")
    when (val kind = page.kind) {
        is PageKind.File -> FileChip(itemId, kind.file, tagged, plays = false)
        is PageKind.Html -> {
            val of = FileOf(acts.conversationId, itemId, kind.file)
            val work = acts.files.workOn(of)
            Chip(
                icon = R.drawable.ic_app_window,
                name = page.label,
                small = wordsOf(work) ?: "Page",
                busy = work is FileWork.Getting,
                told = work != null,
                onClick = { acts.showPage(PageShown(acts.conversationId, itemId, page.label, kind.file)) },
                clickLabel = "Open",
                modifier = tagged,
            ) {
                IconPlace(work is FileWork.Saved) { saved ->
                    OrtziIconButton(
                        resId = if (saved) R.drawable.ic_check else R.drawable.ic_arrow_down_to_line,
                        contentDescription = "Save ${page.label}",
                        onClick = { acts.files.start(FileAct.SAVE, of) },
                        iconSize = 18.dp,
                        tint = OrtziColors.Ink3,
                        modifier = Modifier.testTag("save_page_${page.label}"),
                    )
                }
            }
        }
        is PageKind.Web -> Chip(
            icon = R.drawable.ic_globe,
            name = page.label,
            small = Uri.parse(kind.address).authority,
            onClick = { uri.openUri(kind.address) },
            clickLabel = "Open",
            modifier = tagged,
        )
        is PageKind.Local -> Chip(
            icon = R.drawable.ic_globe,
            name = page.label,
            small = "On the gateway’s machine",
            modifier = tagged,
        )
    }
}

/** The page that he opened, over the whole window. Back closes it. */
@Composable
internal fun PageViewer(shown: PageShown, widgets: Widgets, files: ChatFiles, onClose: () -> Unit) {
    BackHandler(onBack = onClose)
    val key = fileKey(shown.conversationId, shown.file)
    val hosts = widgets.allowed(key)
    val of = FileOf(shown.conversationId, shown.itemId, shown.file)
    var page by remember(shown) { mutableStateOf<ShownPage?>(null) }
    var failed by remember(shown) { mutableStateOf<String?>(null) }
    val blocked = remember(shown) { mutableStateListOf<Blocked>() }
    var refused by remember(shown) { mutableStateOf<String?>(null) }
    LaunchedEffect(shown, hosts) {
        try {
            page = widgets.show(of, hosts)
        } catch (e: PlayFailed) {
            failed = e.reason
        }
    }
    Box(modifier = Modifier.fillMaxSize().background(OrtziColors.Tray).testTag("page_viewer")) {
        Column(modifier = Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding()) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(start = 4.dp, end = 8.dp, top = 5.dp, bottom = 5.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OrtziIconButton(
                    resId = R.drawable.ic_x,
                    contentDescription = "Close",
                    onClick = onClose,
                    tint = OrtziColors.Ink2,
                    modifier = Modifier.testTag("page_close"),
                )
                Text(
                    text = shown.label,
                    fontSize = 15.sp, lineHeight = 20.sp, fontWeight = OrtziWeights.SemiBold, color = OrtziColors.Ink,
                    maxLines = 1, overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                Text(text = "  Page", fontSize = 13.sp, color = OrtziColors.Ink3, modifier = Modifier.weight(1f))
                val work = files.workOn(of)
                IconPlace(work is FileWork.Saved) { saved ->
                    OrtziIconButton(
                        resId = if (saved) R.drawable.ic_check else R.drawable.ic_arrow_down_to_line,
                        contentDescription = "Save ${shown.label}",
                        onClick = { files.start(FileAct.SAVE, of) },
                        tint = OrtziColors.Ink2,
                        modifier = Modifier.testTag("page_save"),
                    )
                }
            }
            val reason = failed
            if (reason != null) {
                Text(text = reason, color = OrtziColors.Ink3, modifier = Modifier.padding(20.dp))
            } else {
                LockedView(
                    shown = page,
                    modifier = Modifier.weight(1f).fillMaxWidth().background(OrtziColors.Bg).testTag("page_web"),
                    ask = { NOT_A_WIDGET },
                    onSize = {},
                    onBlocked = { b -> if (blocked.none { it.host == b.host }) blocked.add(b) },
                    onAsked = { refused = it },
                )
            }
            Column(modifier = Modifier.padding(horizontal = 16.dp)) {
                Lines(blocked.filter { it.host !in hosts }, refused) { host -> widgets.allow(key, host) }
            }
        }
    }
}
