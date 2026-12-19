package com.sonora.ui.account

import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import com.sonora.ui.theme.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.sonora.data.Pills
import com.sonora.data.account.AccountStore
import com.sonora.data.account.Lan
import com.sonora.data.account.PairingExtras
import com.sonora.data.account.PairingOffer
import com.sonora.data.account.PairingReceiver
import com.sonora.data.account.PairingSender
import com.sonora.data.account.WebShareOffer
import com.sonora.data.discord.DiscordRpc
import com.sonora.data.innertube.Innertube
import com.sonora.data.lastfm.LastFm
import com.sonora.data.remote.LanNetworks
import com.sonora.data.remote.TvDiscovery
import com.sonora.i18n.Tr
import com.sonora.ui.components.FloatingCard
import com.sonora.ui.components.SheetButton
import com.sonora.ui.components.SheetTone
import com.sonora.ui.together.QrCode
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Holds only an unapproved QR offer. Receiving an intent never sends credentials. */
object PairingLinks {
    val pending = MutableStateFlow<PairingOffer?>(null)
    /** A watch's or TV's pairing code, waiting for the person to add it. */
    val watch = MutableStateFlow<com.sonora.data.connect.WatchCode?>(null)
    /** The web player's "Sign in with your phone" code, waiting for approval. */
    val pendingWeb = MutableStateFlow<WebShareOffer?>(null)
    /** Why the last sign-in code scanned couldn't be used, until it's read. */
    val problem = MutableStateFlow<String?>(null)
    /**
     * The web player's codes already put away (signed in, cancelled or swiped down), by tag:
     * the same link coming in again doesn't bring its sheet back. A fresh code has a new key,
     * so a new tag.
     */
    private val doneWeb = object : LinkedHashMap<String, Unit>(16, .75f, false) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, Unit>?) = size > 32
    }

    fun receive(intent: Intent?): Boolean {
        val uri = intent?.data ?: return false
        if (uri.scheme == "sonora" && (uri.host == "watch" || uri.host == "tv")) {
            watch.value = com.sonora.data.connect.WatchCode.parse(uri.toString())
            return true
        }
        val own = uri.scheme == "sonora" && uri.host == "pair"
        val site = uri.scheme == "https" && uri.host == "sonora.kuberbassi.com" && uri.path == "/pair/"
        if (!own && !site) return false
        // Opened again from Recents, Android hands back the link the app was first opened
        // with: a code already dealt with (or run out), not a new scan.
        if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return true
        if (own && uri.path == "/web") {
            val offer = runCatching { WebShareOffer.parse(uri.fragment.orEmpty()) }.getOrNull()
            if (offer != null && synchronized(doneWeb) { offer.tag in doneWeb }) return true
            pendingWeb.value = offer
            if (offer == null) problem.value = WebSignIn.EXPIRED
            return true
        }
        val read = runCatching {
            PairingOffer.parse(
                uri.fragment.orEmpty(),
                take = uri.getQueryParameter("take"),
                also = uri.getQueryParameter("also"),
                kind = uri.getQueryParameter("kind"),
            )
        }
        pending.value = read.getOrNull()
        val devName = if (uri.getQueryParameter("kind") == "desktop") "computer" else "TV"
        read.exceptionOrNull()?.let { e ->
            problem.value = if (e is Lan.OffHomeNetwork) Tr.f("That code points to {0}, which isn't on your home network. Make a new code on the {1}.", e.host, devName)
            else Tr.f("That code didn't scan whole. Make a new one on the {0} and scan it again, holding the phone steady.", devName)
        }
        return true
    }
    fun dismiss() { pending.value = null }

    /** Puts [offer]'s sheet away for good: only a fresh code from the web player opens one again. */
    fun dismissWeb(offer: WebShareOffer? = pendingWeb.value) {
        if (offer == null) return
        synchronized(doneWeb) { doneWeb[offer.tag] = Unit }
        pendingWeb.compareAndSet(offer, null)
    }
    fun dismissWatch() { watch.value = null }
}

/**
 * A watch's or TV's code was scanned: adds it to this phone's devices, and
 * signs it in to YouTube Music too if the person ticks that (ticked at first
 * for a TV, which is mostly there to play the account's music).
 */
@Composable
fun ConfirmWatch() {
    val key by PairingLinks.watch.collectAsState()
    val current = key ?: return
    val context = androidx.compose.ui.platform.LocalContext.current
    val signedIn by AccountStore.signedIn.collectAsState()
    val scope = rememberCoroutineScope()
    var busy by remember(current) { mutableStateOf(false) }
    var status by remember(current) { mutableStateOf<String?>(null) }
    val tv = current.kind == com.sonora.data.connect.WatchCode.TV
    var withAccount by remember(current) { mutableStateOf(tv) }
    FloatingCard(onDismiss = { if (!busy) PairingLinks.dismissWatch() }, title = if (tv) "Add your TV" else "Add your watch") {
        Column(Modifier.padding(4.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Text(
                if (tv) "Add this TV to your devices? It will see and control what your other devices play. Approve only if you just scanned the code on your own TV."
                else "Add this watch to your devices? It will see and control what your other devices play. Approve only if you just scanned the code on your own watch."
            )
            if (signedIn) Row(verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                androidx.compose.material3.Checkbox(checked = withAccount, onCheckedChange = { if (!busy) withAccount = it })
                Text(if (tv) "Also sign the TV in to YouTube Music" else "Also sign the watch in to YouTube Music")
            }
            status?.let { Text(it) }
            if (!busy) SheetButton(if (tv) "Add TV" else "Add watch", tone = SheetTone.Primary, onClick = {
                busy = true; status = if (tv) "Now choose Pair on your TV…" else "Now tap Pair on your watch…"
                scope.launch {
                    try {
                        val name = com.sonora.data.connect.Connect.addWatch(current, withAccount)
                        if (name != null) {
                            // A TV's code also pairs this phone as its trackpad, when both are on one Wi-Fi.
                            current.remoteInvite?.let { pairTrackpad(context, it) }
                            status = null
                            PairingLinks.dismissWatch()
                            com.sonora.data.Pills.info(com.sonora.i18n.Tr.f("{0} is one of your devices now", name.ifBlank { com.sonora.i18n.Tr.t(if (tv) "Your TV" else "Your watch") }))
                        } else status = if (tv) "The TV didn't pair. Make a fresh code on it and scan that." else "The watch didn't pair. Scan a fresh code from it."
                    } catch (e: kotlinx.coroutines.CancellationException) { throw e }
                    catch (_: Exception) { status = if (tv) "Couldn't reach the TV. Check this phone's connection and try again." else "Couldn't reach the watch. Check this phone's connection and try again." }
                    finally { busy = false }
                }
            })
            if (!busy) SheetButton("Cancel", onClick = { PairingLinks.dismissWatch() }, closes = true)
        }
    }
}

/**
 * Pairs this phone as the TV's trackpad with the invite that came in the TV's pairing code.
 * Best effort: it needs the same Wi-Fi, and Connect already works without it.
 */
private suspend fun pairTrackpad(context: android.content.Context, link: String) {
    val invite = com.sonora.data.remote.RemoteInvite.parse(link) ?: return
    val app = context.applicationContext
    val name = android.provider.Settings.Global.getString(app.contentResolver, "device_name")?.takeIf { it.isNotBlank() } ?: android.os.Build.MODEL
    val tv = withContext(Dispatchers.IO) {
        runCatching { com.sonora.data.remote.RemoteClient(LanNetworks.sockets(app)) { name }.use { it.pair(invite) } }.getOrNull()
    } ?: return
    com.sonora.data.remote.PairedTvs(com.sonora.data.remote.PrefsStorage(app, "remote_tvs")).add(tv)
}

/** What the phone says when it couldn't sign a device in, in plain words for each reason. */
internal fun sendProblem(e: Throwable, status: LanNetworks.Status?, host: String, isDesktop: Boolean = false): String {
    val reason = (e as? PairingSender.Failed)?.reason
    val device = if (isDesktop) "computer" else "TV"
    val isolation = "If Sonora still shows the code there, your router may be keeping devices on Wi-Fi apart (AP or client isolation, common on guest networks). Turn that off, or turn on this phone's hotspot, connect the device to it and make a new code."
    return when (reason) {
        PairingSender.Failed.Reason.EXPIRED -> Tr.f("This code has run out. Make a new one on the {0} and scan it again.", device)
        PairingSender.Failed.Reason.EXPIRED_THERE -> Tr.f("The {0} says this code has run out. Make a new one there and scan it again.", device)
        PairingSender.Failed.Reason.OFF_NETWORK -> Tr.f("That code points to {0}, which isn't on your home network. Make a new code on the {1}.", host, device)
        PairingSender.Failed.Reason.NOT_LISTENING -> Tr.f("The {0} is on this network but isn't waiting for this code any more. Make a new code there and scan it again.", device)
        PairingSender.Failed.Reason.REJECTED -> Tr.f("The {0} didn't take this code. It may have been used already, or a newer code is showing.", device)
        PairingSender.Failed.Reason.BAD_SESSION -> Tr.f("The {0} says this phone's YouTube Music sign-in isn't complete. Sign out and in again on this phone, then try again.", device)
        PairingSender.Failed.Reason.NO_REPLY -> Tr.f("The {0} got the sign-in but didn't confirm it. If it doesn't show your account, make a new code there and try again.", device)
        PairingSender.Failed.Reason.NO_ROUTE, PairingSender.Failed.Reason.NO_ANSWER, null -> when {
            status != null && !status.onLan -> Tr.f("This phone isn't on Wi-Fi. Connect it to the same Wi-Fi as the {0} and try again.", device)
            status?.sameSubnet == false -> Tr.f("This phone and the {0} are on different networks ({1}). Connect both to the same Wi-Fi, not a guest network, and try again.", device, host)
            status?.vpn == true -> Tr.f("The {0} at {1} didn't answer. Turn off the VPN on this phone, or let it allow local network access, and try again.", device, host)
            else -> Tr.f("The {0} at {1} didn't answer.", device, host) + " " + Tr.t(isolation)
        }
    }
}

/** Readable list of extra sign-in kinds shared during pairing. */
private fun names(kinds: Set<String>): String =
    listOfNotNull(
        "Spotify".takeIf { PairingExtras.SPOTIFY in kinds },
        "Discord".takeIf { PairingExtras.DISCORD in kinds },
        "Last.fm".takeIf { PairingExtras.LASTFM in kinds },
        "Your devices".takeIf { PairingExtras.CONNECT in kinds },
    ).joinToString(" and ")

/**
 * The phone's other sign-ins a code asked for, each a tick that starts on: nothing more than
 * the ticked ones leaves the phone, and only for this one scan.
 */
private class ShareChoices(
    take: Set<String>,
    private val discordAccount: DiscordRpc.Account?,
    lastFm: LastFm.Account?,
    private val spotifyCookie: String?,
) {
    val hasDiscord = discordAccount != null && PairingExtras.DISCORD in take
    /** Whose Discord it is, for its tick ([discordLabel]); null when there's nothing to name it by. */
    val discordName = discordAccount?.takeIf { hasDiscord }?.let(::discordLabel)
    val lastFmName = lastFm?.user?.takeIf { PairingExtras.LASTFM in take && LastFm.shared() != null }
    val hasSpotify = !spotifyCookie.isNullOrBlank() && PairingExtras.SPOTIFY in take
    val hasConnect = PairingExtras.CONNECT in take && com.sonora.data.connect.Connect.enabled.value
    var connect by mutableStateOf(false)
    var discord by mutableStateOf(hasDiscord)
    var lastFm by mutableStateOf(lastFmName != null)
    var spotify by mutableStateOf(hasSpotify)
    val offered: Boolean get() = hasDiscord || lastFmName != null || hasSpotify || hasConnect
    /** Something ticked to send. */
    val any: Boolean get() = (discord && hasDiscord) || (lastFm && lastFmName != null) || (spotify && hasSpotify) || (connect && hasConnect)

    fun extras() = PairingExtras(
        discordAccount?.token?.takeIf { discord && hasDiscord }?.let(PairingExtras::Discord),
        if (lastFm && lastFmName != null) LastFm.shared() else null,
        spotifyCookie?.takeIf { spotify && hasSpotify }?.let(PairingExtras::Spotify),
        if (connect && hasConnect) com.sonora.data.connect.Connect.ensureGroup().encoded else null,
    )
}

/**
 * The phone's Discord account as its owner knows it: the display name with the @handle
 * (only one of them when they're the same, or one is missing), or null with neither.
 */
internal fun discordLabel(account: DiscordRpc.Account): String? {
    val name = account.name.trim()
    val handle = account.username.trim().removePrefix("@")
    return when {
        handle.isEmpty() -> name.ifEmpty { null }
        name.isEmpty() || name.equals(handle, ignoreCase = true) -> "@$handle"
        else -> "$name · @$handle"
    }
}

@Composable
private fun rememberShareChoices(
    key: Any,
    take: Set<String>,
    discord: DiscordRpc.Account? = DiscordRpc.account.collectAsState().value,
): ShareChoices {
    val lastFm by LastFm.account.collectAsState()
    val spotifyCookie = remember(key) {
        if (PairingExtras.SPOTIFY in take) runCatching { com.sonora.ui.spotify.SpotifyConnection.cookie() }.getOrNull() else null
    }
    return remember(key, discord, lastFm?.user, spotifyCookie) { ShareChoices(take, discord, lastFm, spotifyCookie) }
}

@Composable
private fun AlsoShare(label: String, checked: Boolean, enabled: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(enabled = enabled, role = Role.Checkbox) { onChange(!checked) },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(checked = checked, onCheckedChange = onChange, enabled = enabled)
        Text(label, style = MaterialTheme.typography.bodyLarge)
    }
}

@Composable
private fun ShareChoiceRows(choices: ShareChoices, enabled: Boolean) {
    if (choices.hasConnect) {
        AlsoShare("Share encrypted listening history with Your devices", choices.connect, enabled) { on -> choices.connect = on }
    }
    if (choices.hasSpotify) {
        AlsoShare("Also connect Spotify", choices.spotify, enabled) { on -> choices.spotify = on }
    }
    if (choices.hasDiscord) {
        val label = choices.discordName?.let { Tr.f("Also sign in to Discord ({0})", it) } ?: Tr.t("Also sign in to Discord")
        AlsoShare(label, choices.discord, enabled) { on -> choices.discord = on }
    }
    choices.lastFmName?.let { AlsoShare(com.sonora.i18n.Tr.f("Also sign in to Last.fm ({0})", it), choices.lastFm, enabled) { on -> choices.lastFm = on } }
}

@Composable
fun ConfirmPairing() {
    ConfirmWebShare()
    val problem by PairingLinks.problem.collectAsState()
    problem?.let { text ->
        FloatingCard(onDismiss = { PairingLinks.problem.value = null }, title = "Couldn't use that code") {
            Column(Modifier.padding(4.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                Text(text)
                SheetButton("OK", onClick = { PairingLinks.problem.value = null }, tone = SheetTone.Primary, closes = true)
            }
        }
        return
    }
    val offer by PairingLinks.pending.collectAsState()
    val current = offer ?: return
    val signedIn by AccountStore.signedIn.collectAsState()
    val account by AccountStore.account.collectAsState()
    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current
    // TVs announcing themselves on this network: if none of the code's addresses answers, the TV
    // may still answer at the one it announced (its sign-in code listens on all of them).
    val discovery = remember { TvDiscovery(context) }
    DisposableEffect(discovery) { discovery.start(); onDispose { discovery.stop() } }
    val choices = rememberShareChoices(current, current.take)
    var busy by remember(current) { mutableStateOf(false) }
    var status by remember(current) { mutableStateOf<String?>(null) }
    var login by remember(current) { mutableStateOf(false) }
    if (login) {
        androidx.compose.ui.window.Dialog(onDismissRequest = { login = false }, properties = androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false)) {
            androidx.compose.material3.Surface(Modifier.fillMaxSize()) { LoginScreen { login = false } }
        }
        return
    }
    val isDesktop = current.kind == "desktop"
    val deviceWord = if (isDesktop) "computer" else "TV"
    FloatingCard(onDismiss = { if (!busy) PairingLinks.dismiss() }, title = if (isDesktop) "Connect your computer" else "Connect your TV") {
        Column(Modifier.padding(4.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Text(com.sonora.i18n.Tr.f("Share your YouTube Music session with Sonora at {0}? Approve only if you just scanned the QR code on your own {1}.", current.host, deviceWord))
            Text(account?.email?.takeIf { it.isNotBlank() } ?: if (signedIn) "Your signed-in YouTube Music account" else "Sign in on this phone first.", color = MaterialTheme.colorScheme.onSurfaceVariant)
            if (signedIn && choices.offered) Column { ShareChoiceRows(choices, enabled = !busy) }
            status?.let { Text(it) }
            if (!signedIn) SheetButton("Sign in to YouTube Music", onClick = { login = true }, tone = SheetTone.Primary)
            else if (!busy) SheetButton(if (isDesktop) "Sign this computer in" else "Sign this TV in", tone = SheetTone.Primary, onClick = {
                busy = true; status = "Connecting securely…"
                scope.launch {
                    try {
                        val cookie = Innertube.cookie?.takeIf { AccountStore.hasSession(it) }
                        if (cookie == null) { status = "This phone's YouTube Music sign-in isn't complete. Sign out and in again on this phone, then try again."; return@launch }
                        val extras = choices.extras()
                        val announced = discovery.found.value.map { it.host }
                        val took = withContext(Dispatchers.IO) {
                            PairingSender.send(current, cookie, extras.takeUnless { it.isEmpty }, also = announced, sockets = LanNetworks.sockets(context))
                        }
                        val missed = extras.kinds - took
                        when {
                            missed.isNotEmpty() -> Pills.info(Tr.f("Signed in. {0} couldn't be shared: sign in to it on the device itself.", names(missed)), context)
                            took.isNotEmpty() -> Pills.done(Tr.f("Signed in, with {0} too.", names(took)), context)
                            else -> Pills.done(Tr.f("Signed in. Your account is on the {0} now.", deviceWord), context)
                        }
                        status = Tr.f("Your {0} is signed in.", deviceWord); PairingLinks.dismiss()
                    } catch (e: kotlinx.coroutines.CancellationException) { throw e }
                    catch (e: Exception) {
                        val network = withContext(Dispatchers.IO) { runCatching { LanNetworks.status(context, current.hosts) }.getOrNull() }
                        status = sendProblem(e, network, current.host, isDesktop = isDesktop)
                    }
                    finally { busy = false }
                }
            })
            if (!busy) SheetButton("Cancel", onClick = { PairingLinks.dismiss() }, closes = true)
        }
    }
}

/**
 * The web player's code: it has no YouTube Music session to take (it uses the browser's own),
 * only the integrations it asks for, sealed for the Sonora extension in that browser.
 */
@Composable
internal fun ConfirmWebShare(
    send: WebSender = WebSignIn.OVER_RELAYS,
    discord: DiscordRpc.Account? = DiscordRpc.account.collectAsState().value,
) {
    val offer by PairingLinks.pendingWeb.collectAsState()
    val current = offer ?: return
    val scope = rememberCoroutineScope()
    val sheet = remember(current) { WebSignIn(current, scope, send) }
    val step by sheet.step.collectAsState()
    val choices = rememberShareChoices(current, current.take, discord)
    val sending = step == WebSignIn.Step.Sending
    // A swipe down, back or a tap outside is Cancel, whatever the sheet is doing: never kept
    // open (the card would come straight back), and the code isn't asked about again.
    FloatingCard(onDismiss = sheet::cancel, title = "Sign in the web player") {
        Column(Modifier.padding(4.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            when (val now = step) {
                is WebSignIn.Step.Done -> {
                    val card = com.sonora.ui.components.LocalFloatingCard.current
                    LaunchedEffect(now) {
                        kotlinx.coroutines.delay(WebSignIn.DONE_SHOWN_MS)
                        card?.close() ?: sheet.cancel()
                    }
                    Text("Signed in", style = MaterialTheme.typography.titleMedium)
                    Text(Tr.f("The web player is signed in to {0}.", names(now.took)), color = MaterialTheme.colorScheme.onSurfaceVariant)
                    SheetButton("Done", onClick = sheet::cancel, tone = SheetTone.Primary, closes = true)
                }
                else -> {
                    Text("Share this phone's sign-ins with the Sonora web player? Approve only if you just scanned the code in your own browser.")
                    if (choices.offered) Column { ShareChoiceRows(choices, enabled = !sending) }
                    else Text("This phone isn't signed in to anything the web player asked for. Sign in to Discord on this phone first.", color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Text(
                        "Sealed so that only the Sonora extension in that browser can open it. The web page and the relays that carry it see none of it.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    if (sending) Text("Connecting securely…")
                    (now as? WebSignIn.Step.Failed)?.let { Text(it.message) }
                    val canSend = choices.offered && (now == WebSignIn.Step.Asking || (now is WebSignIn.Step.Failed && now.retry))
                    if (canSend) SheetButton("Sign it in", tone = SheetTone.Primary, enabled = choices.any, onClick = { sheet.approve(choices.extras()) })
                    SheetButton(if (now is WebSignIn.Step.Failed && !now.retry) "OK" else "Cancel", onClick = sheet::cancel, closes = true)
                }
            }
        }
    }
}
