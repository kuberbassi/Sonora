package com.sonora.ui.together

import com.sonora.ui.theme.AppShapes

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.ui.semantics.selected
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.HorizontalDivider
import com.sonora.ui.theme.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import com.sonora.ui.theme.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.constrainHeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.offset
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import com.sonora.data.settings.AppSettings
import com.sonora.data.together.Member
import com.sonora.data.together.RoomCode
import com.sonora.data.together.Together
import com.sonora.ui.KeepChromeOut
import com.sonora.ui.components.Artwork
import com.sonora.ui.components.GlassPage
import com.sonora.ui.components.PageHeader
import com.sonora.ui.components.RowDivider
import com.sonora.ui.components.SectionHeader
import com.sonora.ui.components.ToggleRow
import com.sonora.ui.components.glass
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.vectorResource
import com.sonora.ui.theme.AppIcons
import com.sonora.ui.theme.SonoraColors
import com.sonora.ui.theme.matteMetallicLook

/**
 * Listen together: start a room or join one by code, then see who's in,
 * what's playing, and chat. [code] fills in the join box, from an invite link.
 */
@Composable
fun TogetherScreen(contentPadding: PaddingValues, code: String?, onBack: () -> Unit) {
    val room by Together.room.collectAsState()
    val r = room
    var handled by rememberSaveable(code) { mutableStateOf(false) }
    var switchRoom by rememberSaveable(code) { mutableStateOf(false) }
    val invite = RoomCode.parse(code)
    val inviteName = Together.savedName.ifBlank { com.sonora.data.account.AccountStore.account.value?.name.orEmpty() }
    LaunchedEffect(code) {
        if (!handled && invite != null) {
            handled = true
            if (r != null && r.code != invite) switchRoom = true
        }
    }
    if (switchRoom && invite != null) {
        androidx.compose.material3.AlertDialog(
            onDismissRequest = { switchRoom = false },
            title = { com.sonora.ui.components.FrostBehind(enabled = !com.sonora.data.settings.AppSettings.ui.collectAsState().value.reduceBlur); Text("Join the invited room?") },
            text = { Text("This leaves your current room.") },
            confirmButton = { androidx.compose.material3.TextButton(onClick = {
                switchRoom = false
                Together.join(invite, inviteName.ifBlank { "Listener" })
            }) { Text("Join room") } },
            dismissButton = { androidx.compose.material3.TextButton(onClick = { switchRoom = false }) { Text("Stay here") } },
        )
    }
    // A new room stays on the Start button, as a spinner, until a relay
    // answers (or a few seconds pass), so the room opens ready to share,
    // with its invite on top.
    val still = AppSettings.ui.collectAsState().value.reduceAnimation
    var opening by rememberSaveable { mutableStateOf(false) }
    var inviteFor by rememberSaveable { mutableStateOf<String?>(null) }
    LaunchedEffect(opening) {
        if (!opening) return@LaunchedEffect
        val since = System.currentTimeMillis()
        withTimeoutOrNull(OPENING_MAX_MS) { Together.room.first { it == null || it.phase != Together.Phase.Connecting } }
        // Long enough to see what happened, when the relays answer at once.
        if (!still) delay((OPENING_MIN_MS - (System.currentTimeMillis() - since)).coerceAtLeast(0))
        val now = Together.room.value
        if (now != null && now.hosting) inviteFor = now.code.raw
        opening = false
    }
    // Both pages scroll behind the dock and stop short of it; the room's
    // island sits on top of the dock.
    if (r == null || (opening && r.hosting)) {
        StartRoom(code, onBack, contentPadding, opening = opening && r != null, onStart = { name ->
            Together.create(name)
            opening = true
        })
    } else {
        RoomView(r, onBack, contentPadding, openInvite = inviteFor == r.code.raw)
    }
}

/** The longest a new room waits on the Start button for a relay, and the shortest it shows there. */
internal const val OPENING_MAX_MS = 5_000L
internal const val OPENING_MIN_MS = 700L

@Composable
internal fun StartRoom(
    code: String?,
    onBack: () -> Unit,
    contentPadding: PaddingValues = PaddingValues(),
    opening: Boolean = false,
    onStart: (name: String) -> Unit = { Together.create(it) },
) {
    val invite = remember(code) { RoomCode.parse(code) }
    var name by rememberSaveable {
        mutableStateOf(Together.savedName.ifBlank {
            com.sonora.data.account.AccountStore.account.value?.name.orEmpty()
        }.ifBlank { if (invite != null) "Listener" else "" })
    }
    var typed by rememberSaveable(code) { mutableStateOf(invite?.raw ?: "") }
    var shake by remember { mutableIntStateOf(0) }
    var turnedAway by remember { mutableStateOf(false) }
    val parsed = if (invite != null) invite else CodeEntry.code(typed)
    val canJoin = parsed != null && name.isNotBlank() && !opening
    val join = { parsed?.let { Together.join(it, name) } }
    // One task at a time: start a room or join one. An invite opens straight on joining.
    var joining by rememberSaveable { mutableStateOf(false) }
    val clipboard = androidx.compose.ui.platform.LocalClipboardManager.current
    val context = LocalContext.current
    val paste: () -> Unit = {
        val text = clipboard.getText()?.text.orEmpty()
        if (text.isBlank()) com.sonora.data.Pills.info(com.sonora.i18n.Tr.t("Nothing to paste"), context)
        else {
            val edit = CodeEntry.accept("", text)
            if (edit.raw.isEmpty() || edit.rejected && CodeEntry.code(edit.raw) == null) { turnedAway = true; shake++ }
            else { typed = edit.raw; turnedAway = false }
        }
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = contentPadding) {
        item { PageHeader(if (invite != null) "You’re invited" else "Listen together", onBack = onBack) }
        item {
            Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Hero(height = 148.dp)
                Text(
                    if (invite != null) "Listen with your friends in Sonora. Tap Join when you’re ready."
                    else "Start a room and friends hear what you play, in step, on their own phones. Or join a friend's room with their code.",
                    style = MaterialTheme.typography.bodyLarge,
                    // Body text at full strength: the grey it had read faint on black.
                    color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.82f),
                    textAlign = TextAlign.Center,
                    modifier = Modifier.widthIn(max = 420.dp),
                )
            }
        }
        item {
            Column(Modifier.padding(horizontal = 24.dp)) {
                Spacer(Modifier.height(24.dp))
                if (invite == null) {
                    ModeSwitch(joining, onPick = { joining = it }, enabled = !opening)
                    Spacer(Modifier.height(24.dp))
                }
                FieldLabel("Your name")
                NameField(name, { name = it.take(30) }, enabled = !opening)
                Spacer(Modifier.height(20.dp))
                if (invite != null) {
                    FieldLabel("Room")
                    Text(
                        invite.pretty,
                        Modifier.fillMaxWidth().roomCard(inset = 0.dp).padding(vertical = 18.dp),
                        style = MaterialTheme.typography.headlineSmall.copy(fontFamily = FontFamily.Monospace, letterSpacing = 3.sp),
                        fontWeight = FontWeight.SemiBold,
                        textAlign = TextAlign.Center,
                    )
                    Spacer(Modifier.height(16.dp))
                    val matteBtn = matteMetallicLook()
                    Button(
                        onClick = { join() },
                        enabled = canJoin,
                        colors = if (matteBtn) ButtonDefaults.buttonColors(containerColor = SonoraColors.AluminumBase, contentColor = SonoraColors.InkDark) else ButtonDefaults.buttonColors(),
                        modifier = Modifier.fillMaxWidth().height(56.dp),
                        shape = CircleShape,
                    ) { Text("Join") }
                } else {
                    val still = AppSettings.ui.collectAsState().value.reduceAnimation
                    AnimatedContent(
                        joining,
                        transitionSpec = {
                            val way = if (targetState) 1 else -1
                            if (still) fadeIn(snap()) togetherWith fadeOut(snap())
                            else (fadeIn(tween(200, 60)) + slideInHorizontally(tween(240)) { it / 10 * way }) togetherWith
                                (fadeOut(tween(120)) + slideOutHorizontally(tween(200)) { -it / 12 * way })
                        },
                        label = "mode",
                    ) { join_ ->
                        if (!join_) {
                            StartButton(opening = opening, enabled = name.isNotBlank()) { onStart(name) }
                        } else Column {
                            Row(Modifier.padding(bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                                Box(Modifier.weight(1f)) { FieldLabel("Room code", bottom = 0.dp) }
                                androidx.compose.material3.TextButton(onClick = paste, enabled = !opening) {
                                    Icon(ImageVector.vectorResource(AppIcons.ContentPaste), null, Modifier.size(18.dp))
                                    Spacer(Modifier.width(6.dp))
                                    Text("Paste")
                                }
                            }
                            CodeField(
                                typed,
                                onChange = { edit ->
                                    typed = edit.raw
                                    if (edit.rejected) { turnedAway = true; shake++ } else turnedAway = false
                                },
                                onGo = { if (canJoin) join() else if (parsed == null) { turnedAway = false; shake++ } },
                                shake = shake,
                                enabled = !opening,
                            )
                            Text(
                                when {
                                    turnedAway -> "Room codes never use 0, 1, I or O"
                                    parsed != null && name.isBlank() -> "Add your name above to join"
                                    parsed != null -> com.sonora.i18n.Tr.f("Ready to join {0}", parsed.pretty)
                                    else -> "Type the code, or paste the code or invite link"
                                },
                                Modifier.padding(start = 4.dp, top = 8.dp),
                                style = MaterialTheme.typography.bodySmall,
                                color = when {
                                    turnedAway -> MaterialTheme.colorScheme.error
                                    parsed != null -> MaterialTheme.colorScheme.primary
                                    else -> MaterialTheme.colorScheme.onSurfaceVariant
                                },
                            )
                            Spacer(Modifier.height(16.dp))
                            // Joining is this side's one action, so it's the main button here.
                            val matteBtn = matteMetallicLook()
                            Button(
                                onClick = { join() },
                                enabled = canJoin,
                                colors = if (matteBtn) ButtonDefaults.buttonColors(containerColor = SonoraColors.AluminumBase, contentColor = SonoraColors.InkDark) else ButtonDefaults.buttonColors(),
                                modifier = Modifier.fillMaxWidth().height(56.dp),
                                shape = CircleShape,
                            ) {
                                Text("Join a room", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                            }
                            Text(
                                "If the host has approval on, you wait for them to let you in.",
                                Modifier.fillMaxWidth().padding(top = 10.dp),
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                textAlign = TextAlign.Center,
                            )
                        }
                    }
                }
                Spacer(Modifier.height(36.dp))
                PrivacyNote()
                Spacer(Modifier.height(32.dp))
            }
        }
    }
}

/**
 * Start a room or join one, as two halves of one control; the lit half slides across.
 * Like a pair of tabs, it shows one task at a time instead of both stacked down the page.
 */
@Composable
private fun ModeSwitch(joining: Boolean, onPick: (Boolean) -> Unit, enabled: Boolean) {
    val scheme = MaterialTheme.colorScheme
    val still = AppSettings.ui.collectAsState().value.reduceAnimation
    val haptics = com.sonora.ui.components.rememberHaptics()
    val at by animateFloatAsState(if (joining) 1f else 0f, if (still) snap() else spring(dampingRatio = 0.85f, stiffness = 520f), label = "mode")
    androidx.compose.foundation.layout.BoxWithConstraints(
        Modifier.fillMaxWidth().height(48.dp).clip(CircleShape).background(scheme.surfaceContainerHigh).padding(4.dp),
    ) {
        val half = maxWidth / 2
        Box(
            Modifier.width(half).fillMaxHeight().graphicsLayer { translationX = at * half.toPx() }
                .clip(CircleShape).background(scheme.primary.copy(alpha = 0.18f)),
        )
        Row(Modifier.fillMaxSize()) {
            listOf(false to "Host", true to "Join").forEach { (side, label) ->
                val chosen = side == joining
                Box(
                    Modifier.weight(1f).fillMaxHeight().clip(CircleShape)
                        .clickable(enabled = enabled && !chosen, role = Role.Tab) { haptics.press(); onPick(side) }
                        .semantics { selected = chosen },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        label,
                        style = MaterialTheme.typography.labelLarge,
                        fontWeight = if (chosen) FontWeight.SemiBold else FontWeight.Medium,
                        color = if (chosen) scheme.primary else scheme.onSurfaceVariant,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}

/**
 * The group icon with rings that keep spreading out from it and fading, and
 * three friends drifting round it. Still, with reduce animation on.
 */
@Composable
private fun Hero(height: Dp = 176.dp) {
    val still = AppSettings.ui.collectAsState().value.reduceAnimation
    val scheme = MaterialTheme.colorScheme
    val time = if (still) null else rememberInfiniteTransition(label = "hero")
    val pulse = time?.animateFloat(0f, 1f, infiniteRepeatable(tween(3_600, easing = LinearEasing), RepeatMode.Restart), label = "rings")
    val turn = time?.animateFloat(0f, 360f, infiniteRepeatable(tween(24_000, easing = LinearEasing), RepeatMode.Restart), label = "orbit")
    Box(
        Modifier.fillMaxWidth().height(height).drawBehind {
            val inner = 40.dp.toPx()
            val outer = 84.dp.toPx()
            val p = pulse?.value ?: 0f
            for (i in 0 until RINGS) {
                val f = (p + i.toFloat() / RINGS) % 1f
                // Fades in from the icon, out at the edge.
                val alpha = (if (f < 0.15f) f / 0.15f else (1f - f) / 0.85f) * 0.28f
                drawCircle(scheme.primary.copy(alpha = alpha), radius = inner + (outer - inner) * f, style = Stroke(1.5.dp.toPx()))
            }
            val orbit = inner + (outer - inner) * 0.55f
            val start = turn?.value ?: 20f
            ORBIT_COLORS.forEachIndexed { i, c ->
                val a = Math.toRadians((start + i * 120.0) % 360.0)
                val at = Offset(center.x + orbit * kotlin.math.cos(a).toFloat(), center.y + orbit * kotlin.math.sin(a).toFloat())
                drawCircle(Color(c).copy(alpha = 0.9f), radius = (5 + i).dp.toPx(), center = at)
            }
        },
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier.size(76.dp).background(scheme.primaryContainer, CircleShape),
            contentAlignment = Alignment.Center,
        ) { Icon(ImageVector.vectorResource(AppIcons.Groups), null, Modifier.size(40.dp), tint = scheme.onPrimaryContainer) }
    }
}

private const val RINGS = 3
private val ORBIT_COLORS = listOf(0xFF4FC3F7, 0xFFFFD54F, 0xFFF06292)

@Composable
internal fun FieldLabel(text: String, bottom: Dp = 8.dp) {
    Text(
        text,
        Modifier.padding(start = 4.dp, bottom = bottom),
        style = MaterialTheme.typography.labelLarge,
        fontWeight = FontWeight.SemiBold,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

/** A soft rounded field with a person icon; its edge lights up while typing. */
@Composable
internal fun NameField(name: String, onChange: (String) -> Unit, enabled: Boolean) {
    val scheme = MaterialTheme.colorScheme
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val edge by animateColorAsState(if (focused) scheme.primary else scheme.outlineVariant.copy(alpha = 0.7f), label = "edge")
    val shape = AppShapes.medium
    BasicTextField(
        name, onChange,
        enabled = enabled,
        singleLine = true,
        interactionSource = interaction,
        textStyle = MaterialTheme.typography.titleMedium.copy(color = scheme.onSurface),
        cursorBrush = SolidColor(scheme.primary),
        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words, imeAction = ImeAction.Done),
        modifier = Modifier.fillMaxWidth().height(56.dp)
            .background(scheme.surfaceContainerHigh, shape)
            .border(if (focused) 2.dp else 1.dp, edge, shape)
            .semantics { contentDescription = "Your name" },
        decorationBox = { field ->
            Row(Modifier.padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(ImageVector.vectorResource(AppIcons.Person), null, Modifier.size(22.dp), tint = if (focused) scheme.primary else scheme.onSurfaceVariant)
                Spacer(Modifier.width(12.dp))
                Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                    if (name.isEmpty()) Text("How friends will see you", style = MaterialTheme.typography.titleMedium, color = scheme.onSurfaceVariant.copy(alpha = 0.7f))
                    field()
                }
            }
        },
    )
}

/** Start a room: while the room opens, the button draws in and turns into a spinner. */
@Composable
private fun StartButton(opening: Boolean, enabled: Boolean, onClick: () -> Unit) {
    val still = AppSettings.ui.collectAsState().value.reduceAnimation
    val scheme = MaterialTheme.colorScheme
    val haptics = com.sonora.ui.components.rememberHaptics()
    val narrow by animateFloatAsState(
        if (opening) 1f else 0f,
        if (still) snap() else spring(dampingRatio = 0.8f, stiffness = 380f),
        label = "morph",
    )
    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
        Box(
            Modifier.fillMaxWidth(1f - 0.28f * narrow).height(56.dp)
                .graphicsLayer { alpha = if (enabled || opening) 1f else 0.4f }
                .clip(CircleShape)
                .background(scheme.primary)
                .clickable(enabled = enabled && !opening, role = Role.Button) { haptics.press(); onClick() }
                .semantics { if (opening) stateDescription = "Opening the room" },
            contentAlignment = Alignment.Center,
        ) {
            AnimatedContent(
                opening,
                transitionSpec = { if (still) fadeIn(snap()) togetherWith fadeOut(snap()) else fadeIn(tween(180, 80)) togetherWith fadeOut(tween(120)) },
                label = "start",
            ) { busy ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (busy) CircularProgressIndicator(Modifier.size(20.dp), color = scheme.onPrimary, strokeWidth = 2.dp)
                    else Icon(ImageVector.vectorResource(AppIcons.Groups), null, Modifier.size(22.dp), tint = scheme.onPrimary)
                    Spacer(Modifier.width(10.dp))
                    Text(
                        if (busy) "Opening the room…" else "Start a room",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                        color = scheme.onPrimary,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}

/** What rooms are and what travels through them, a line each with its own mark, quietly under the actions. */
@Composable
private fun PrivacyNote() {
    val scheme = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().padding(horizontal = 4.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text("How rooms work", style = MaterialTheme.typography.titleSmall, color = scheme.onSurface)
        listOf(
            AppIcons.Lock to "Music, chat and voice messages are encrypted.",
            AppIcons.Podcasts to "Rooms run over public Nostr relays, which only pass messages along and don't keep them.",
            AppIcons.PhoneAndroid to "Each phone plays the music itself.",
        ).forEach { (icon, line) ->
            Row(verticalAlignment = Alignment.Top) {
                Icon(ImageVector.vectorResource(icon), null, Modifier.padding(top = 1.dp).size(18.dp), tint = scheme.onSurfaceVariant)
                Spacer(Modifier.width(12.dp))
                Text(line, style = MaterialTheme.typography.bodyMedium, color = scheme.onSurfaceVariant)
            }
        }
    }
}

/**
 * The room's glass: a film of the surface, lit a little along the top, with
 * a bright hairline edge, as on the app's popups. [inset] is the gap to the
 * screen edge.
 */
@Composable
internal fun Modifier.roomCard(inset: Dp = 16.dp): Modifier {
    val scheme = MaterialTheme.colorScheme
    val dark = scheme.surface.luminance() <= 0.5f
    val shape = AppShapes.large
    return this.fillMaxWidth().padding(horizontal = inset).clip(shape)
        .background(scheme.surfaceContainerHigh.copy(alpha = if (dark) 0.78f else 0.88f))
        .background(Brush.verticalGradient(0f to Color.White.copy(alpha = if (dark) 0.06f else 0.16f), 0.4f to Color.White.copy(alpha = 0f)))
        .border(1.dp, Brush.verticalGradient(listOf(Color.White.copy(alpha = if (dark) 0.16f else 0.5f), Color.White.copy(alpha = 0.03f))), shape)
}
