package com.sonora.ui.library

import com.sonora.ui.theme.AppShapes

import com.sonora.ui.pageBleed
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.vectorResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sonora.data.download.Downloads
import com.sonora.data.history.History
import com.sonora.data.library.LibraryStore
import com.sonora.data.library.SmartMatch
import com.sonora.data.library.SmartPlaylist
import com.sonora.data.library.SmartPlaylists
import com.sonora.data.library.SmartRule
import com.sonora.data.library.SmartRules
import com.sonora.data.library.SmartRulesSerializer
import com.sonora.data.library.SmartSort
import com.sonora.data.library.SmartSource
import com.sonora.data.library.SongRef
import com.sonora.data.model.Song
import com.sonora.data.settings.AppSettings
import com.sonora.i18n.Tr
import com.sonora.ui.browse.SongActions
import com.sonora.ui.components.ChoiceSheet
import com.sonora.ui.components.GroupCard
import com.sonora.ui.components.GroupLabel
import com.sonora.ui.components.MessageState
import com.sonora.ui.components.NavRow
import com.sonora.ui.components.PageHeader
import com.sonora.ui.components.RowDivider
import com.sonora.ui.components.SectionHeader
import com.sonora.ui.components.SheetButton
import com.sonora.ui.components.SheetTone
import com.sonora.ui.components.SongListItem
import com.sonora.ui.components.glass
import com.sonora.ui.components.menuClickable
import com.sonora.ui.components.pageButtonFace
import com.sonora.ui.components.pageButtonInk
import com.sonora.ui.components.posterLayout
import com.sonora.ui.theme.AppIcons
import com.sonora.ui.theme.Icon
import com.sonora.ui.theme.Text
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.withContext

// ---- What a smart playlist is worked out from ----

/** What a smart playlist's songs are worked out from, kept up to date as they change. */
@Composable
internal fun rememberSmartFacts(): SmartPlaylists.Facts? {
    val flow = remember {
        // Only finished downloads count, so one on its way (whose progress ticks many times
        // a second) doesn't work the whole list out again with every tick.
        val finished = Downloads.entries
            .map { all -> all.filterValues { it.state == com.sonora.data.download.DownloadState.DONE } }
            .distinctUntilChanged()
        combine(History.records, LibraryStore.liked, finished, LibraryStore.playlists) { h, l, d, p ->
            SmartPlaylists.Facts(h, l, d, p)
        }
    }
    return flow.collectAsState(null).value
}

/** The songs [rules] pick from [facts] right now, worked out off the main thread; null until then. */
@Composable
internal fun rememberSmartSongs(rules: SmartRules, seed: Long, facts: SmartPlaylists.Facts?): List<SongRef>? =
    produceState<List<SongRef>?>(null, rules, facts, seed) {
        val f = facts ?: return@produceState
        value = withContext(Dispatchers.Default) { SmartPlaylists.songs(rules, f, seed = seed) }
    }.value

/** Rules kept through a turn of the phone or the app being put away, as the JSON they're saved in. */
internal val rulesJson = kotlinx.serialization.json.Json { ignoreUnknownKeys = true }
internal val RulesSaver = androidx.compose.runtime.saveable.Saver<SmartRules, String>(
    save = { rulesJson.encodeToString(SmartRulesSerializer, it) },
    restore = { runCatching { rulesJson.decodeFromString(SmartRulesSerializer, it) }.getOrNull() },
)

// ---- The rules in words ----

internal fun SmartSource.label() = when (this) {
    SmartSource.EVERYTHING -> "Everything"
    SmartSource.HISTORY -> "Played"
    SmartSource.LIKED -> "Liked"
    SmartSource.DOWNLOADS -> "Downloads"
}

internal fun SmartSource.about() = when (this) {
    SmartSource.EVERYTHING -> "Every song you've played, liked, downloaded or put in a playlist"
    SmartSource.HISTORY -> "Songs you've played at least once"
    SmartSource.LIKED -> "Songs you've liked"
    SmartSource.DOWNLOADS -> "Songs downloaded to this phone"
}

internal fun SmartSource.icon() = when (this) {
    SmartSource.EVERYTHING -> AppIcons.AllInclusive
    SmartSource.HISTORY -> AppIcons.History
    SmartSource.LIKED -> AppIcons.Favorite
    SmartSource.DOWNLOADS -> AppIcons.Download
}

internal fun SmartSort.label() = when (this) {
    SmartSort.MOST_PLAYED -> "Most played"
    SmartSort.RECENTLY_PLAYED -> "Recently played"
    SmartSort.LONGEST_UNPLAYED -> "Longest since played"
    SmartSort.NEWEST -> "Newest to you"
    SmartSort.TITLE -> "Title, A to Z"
    SmartSort.ARTIST -> "Artist, A to Z"
    SmartSort.SHUFFLE -> "Shuffled each day"
}

internal fun limitLabel(limit: Int?): String =
    limit?.let { Tr.f("{0} songs", it) } ?: Tr.t("No limit")

/** A span of days as it ends "in …": "the last month", "the last 3 months". */
internal fun span(days: Int): String = when (days) {
    7 -> Tr.t("the last week")
    30 -> Tr.t("the last month")
    90 -> Tr.t("the last 3 months")
    180 -> Tr.t("the last 6 months")
    365 -> Tr.t("the last year")
    else -> Tr.f("the last {0} days", days)
}

/** A span of days on its own, for a picker: "Week", "3 months". */
internal fun spanChoice(days: Int?): String = when (days) {
    null -> Tr.t("Any time")
    7 -> Tr.t("Week")
    30 -> Tr.t("Month")
    90 -> Tr.t("3 months")
    180 -> Tr.t("6 months")
    365 -> Tr.t("Year")
    else -> Tr.f("{0} days", days)
}

/** One rule in plain words, as it reads on its own: "Played 10+ times in the last month". */
internal fun ruleLabel(rule: SmartRule): String = when (rule) {
    is SmartRule.Plays -> {
        val days = rule.withinDays
        when {
            days == null && rule.atLeast <= 1 -> Tr.t("Played at least once")
            days == null -> Tr.f("Played {0}+ times", rule.atLeast)
            rule.atLeast <= 1 -> Tr.f("Played in {0}", span(days))
            else -> Tr.f("Played {0}+ times in {1}", rule.atLeast, span(days))
        }
    }
    is SmartRule.NotPlayedFor -> Tr.f("Not played in {0}", span(rule.days))
    is SmartRule.NewWithin -> Tr.f("New to you in {0}", span(rule.days))
    SmartRule.Liked -> Tr.t("Liked")
    SmartRule.Downloaded -> Tr.t("Downloaded")
    SmartRule.Lossless -> Tr.t("Downloaded in lossless")
    is SmartRule.Artist -> if (rule.name.isBlank()) Tr.t("By an artist you choose") else Tr.f("By {0}", rule.name.trim())
}

/** One rule as it follows "Songs": "you played 10+ times in the last month". */
private fun ruleClause(rule: SmartRule): String = when (rule) {
    is SmartRule.Plays -> {
        val days = rule.withinDays
        when {
            days == null && rule.atLeast <= 1 -> Tr.t("you've played")
            days == null -> Tr.f("you've played {0}+ times", rule.atLeast)
            rule.atLeast <= 1 -> Tr.f("you played in {0}", span(days))
            else -> Tr.f("you played {0}+ times in {1}", rule.atLeast, span(days))
        }
    }
    is SmartRule.NotPlayedFor -> Tr.f("you haven't played in {0}", span(rule.days))
    is SmartRule.NewWithin -> Tr.f("new to you in {0}", span(rule.days))
    SmartRule.Liked -> Tr.t("you liked")
    SmartRule.Downloaded -> Tr.t("you downloaded")
    SmartRule.Lossless -> Tr.t("downloaded in lossless")
    is SmartRule.Artist -> Tr.f("by {0}", rule.name.trim())
}

/**
 * The rules in one plain sentence, for under the playlist's name: "Songs you played 10+ times
 * in the last month", "Liked songs you haven't played in the last 3 months".
 */
internal fun smartSummary(rules: SmartRules): String {
    val conditions = rules.conditions.filterNot { it is SmartRule.Artist && it.name.isBlank() }
    val all = rules.match == SmartMatch.ALL || conditions.size <= 1
    // Under All, liked, downloaded and lossless describe the songs themselves: "Liked lossless downloads".
    fun folds(rule: SmartRule) = all && conditions.contains(rule)
    val liked = rules.from == SmartSource.LIKED || folds(SmartRule.Liked)
    val lossless = folds(SmartRule.Lossless)
    val downloaded = rules.from == SmartSource.DOWNLOADS || folds(SmartRule.Downloaded) || lossless
    val clauses = conditions
        .filterNot { all && (it == SmartRule.Liked || it == SmartRule.Downloaded || it == SmartRule.Lossless) }
        // "Songs by Moss Lantern you played…" reads better than the artist trailing behind.
        .sortedBy { if (it is SmartRule.Artist) 0 else 1 }
    val played = clauses.any { it is SmartRule.Plays }
    val subject = when {
        liked && lossless -> Tr.t("Liked lossless downloads")
        lossless -> Tr.t("Lossless downloads")
        liked && downloaded -> Tr.t("Liked downloads")
        liked -> Tr.t("Liked songs")
        downloaded -> Tr.t("Downloads")
        rules.from == SmartSource.HISTORY && !played -> Tr.t("Songs you've played")
        clauses.isEmpty() -> Tr.t("Every song on this phone")
        else -> Tr.t("Songs")
    }
    if (clauses.isEmpty()) return subject
    val words = clauses.map(::ruleClause)
    val last = if (all) Tr.t("and") else Tr.t("or")
    val joined = if (words.size == 1) words[0] else words.dropLast(1).joinToString(", ") + " $last " + words.last()
    return "$subject $joined"
}

// ---- Library's tiles ----

/** Smart playlists as a row of tiles on Library, with one to make a new one. */
@Composable
internal fun SmartPlaylistsRow(onOpen: (String) -> Unit, onNew: () -> Unit, tileWidth: androidx.compose.ui.unit.Dp) {
    val smart by LibraryStore.smartPlaylists.collectAsState()
    SectionHeader("Smart playlists")
    LazyRow(
        contentPadding = PaddingValues(horizontal = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
    ) {
        items(smart, key = { it.id }) { p -> SmartTile(p.name, smartSummary(p.rules), { onOpen(p.id) }, Modifier.width(tileWidth)) }
        item(key = "new-smart") {
            SmartTile("New smart playlist", "Fills itself from rules", onNew, Modifier.width(tileWidth), icon = ImageVector.vectorResource(AppIcons.Add))
        }
    }
}

/** A gradient of a smart playlist's own, from its name. */
internal fun smartBrush(title: String): Brush {
    val hue = (title.lowercase().hashCode().toUInt() % 360u).toFloat()
    return Brush.linearGradient(listOf(Color.hsv(hue, 0.55f, 0.75f), Color.hsv((hue + 50f) % 360f, 0.65f, 0.45f)))
}

/** A smart playlist's tile: a gradient of its own from its name, and the sparkle mark. */
@Composable
internal fun SmartTile(title: String, subtitle: String, onClick: () -> Unit, modifier: Modifier, icon: ImageVector = ImageVector.vectorResource(AppIcons.AutoAwesome)) {
    Column(modifier.clip(MaterialTheme.shapes.medium).menuClickable(onClick = onClick, onLongClick = null).padding(6.dp)) {
        Box(Modifier.fillMaxWidth().aspectRatio(1f).clip(MaterialTheme.shapes.medium).background(smartBrush(title)), Alignment.Center) {
            Icon(icon, null, Modifier.size(56.dp), tint = Color.White)
        }
        Text(title, Modifier.padding(top = 8.dp), style = MaterialTheme.typography.titleSmall, maxLines = 2, overflow = TextOverflow.Ellipsis)
        Text(subtitle, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

// ---- The playlist's page ----

/** A smart playlist: its songs as its rules pick them now, to play, shuffle or keep as an ordinary playlist. */
@Composable
fun SmartPlaylistScreen(id: String, contentPadding: PaddingValues, actions: SongActions, onBack: () -> Unit, onEdit: () -> Unit, onOpenPlaylist: (String) -> Unit) {
    val all by LibraryStore.smartPlaylists.collectAsState()
    val playlist = all.firstOrNull { it.id == id }
    if (playlist == null) {
        LaunchedEffect(Unit) { onBack() }
        return
    }
    val context = LocalContext.current
    val refs = rememberSmartSongs(playlist.rules, playlist.id.hashCode().toLong(), rememberSmartFacts())
    SmartPlaylistPage(
        playlist, refs, contentPadding, actions, onBack, onEdit,
        onSaveAsPlaylist = { songs ->
            // A copy that stays as it is now: an ordinary playlist made in the app.
            val copy = LibraryStore.createPlaylist(playlist.name)
            LibraryStore.addAllToPlaylist(copy, songs)
            com.sonora.data.Pills.done("Saved as a playlist", context)
            onOpenPlaylist(copy)
        },
        onDelete = {
            LibraryStore.deleteSmartPlaylist(playlist.id)
            com.sonora.data.Pills.done("Smart playlist deleted", context)
            // The page sees it gone and leaves.
        },
    )
}

/** The page itself, given the playlist and its songs ([refs] null while they're worked out). */
@Composable
internal fun SmartPlaylistPage(
    playlist: SmartPlaylist,
    refs: List<SongRef>?,
    contentPadding: PaddingValues,
    actions: SongActions,
    onBack: () -> Unit,
    onEdit: () -> Unit,
    onSaveAsPlaylist: (List<Song>) -> Unit,
    onDelete: () -> Unit,
) {
    val context = LocalContext.current
    val songs = remember(refs) { refs.orEmpty().map { it.toSong() } }
    val keys = remember(songs) { songKeys(songs) }
    val listState = rememberLazyListState()
    val band = com.sonora.ui.components.rememberRubberBand()
    val selection = com.sonora.ui.components.rememberSongSelection()
    var moreOpen by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf(false) }
    val source = playlist.name
    val ours = actions.queueSource == source && actions.currentVideoId != null

    if (deleting) {
        com.sonora.ui.components.FloatingDialog(
            onDismissRequest = { deleting = false },
            title = { Text(Tr.f("Delete {0}?", playlist.name)) },
            text = { Text("Only the rules go. Your songs, likes and history stay as they are.") },
            confirmButton = { SheetButton("Delete", tone = SheetTone.Danger, onClick = { deleting = false; onDelete() }) },
            dismissButton = { SheetButton("Cancel", onClick = { deleting = false }, closes = true) },
        )
    }
    // The page's background as Settings ask for it, from the first song's cover.
    com.sonora.ui.browse.ListPageTint(coverUrl = songs.firstOrNull()?.thumbnailUrl) {
        // Composed inside the tint, so its sheet wears the page's colours.
        if (moreOpen) SmartMoreSheet(
            playlist, songs, actions,
            onEdit = onEdit,
            onSaveAsPlaylist = { onSaveAsPlaylist(songs) },
            onShare = { com.sonora.ui.share.ListShare.shareLocal(context, playlist.name, songs) },
            onDelete = { deleting = true },
            onDismiss = { moreOpen = false },
        )
        CompositionLocalProvider(com.sonora.ui.components.LocalSongSelection provides selection) { com.sonora.ui.components.PageBackdropScope {
            com.sonora.ui.components.GlassPage(Modifier.fillMaxSize(), overlay = {
                val density = LocalDensity.current
                val heroPx = with(density) { com.sonora.ui.browse.collectionHeroHeight().roundToPx() }
                val barPx = with(density) { 56.dp.roundToPx() }
                val pastHero by remember(listState, heroPx, barPx) {
                    derivedStateOf { listState.firstVisibleItemIndex > 0 || listState.firstVisibleItemScrollOffset > heroPx - barPx }
                }
                TopNavBar(playlist.name, pastHero, onBack) {
                    Row(
                        Modifier.height(48.dp).then(if (pastHero) Modifier else Modifier.glass(CircleShape)).padding(horizontal = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        IconButton(onClick = onEdit) { Icon(ImageVector.vectorResource(AppIcons.Edit), "Edit rules") }
                        IconButton(onClick = { moreOpen = true }) { Icon(ImageVector.vectorResource(AppIcons.MoreHoriz), "More") }
                    }
                }
                com.sonora.ui.components.SongSelectionBar(
                    selection,
                    rows = songs.map { it.videoId to it },
                    onAddToQueue = { picked -> picked.forEach(actions.addToQueue) },
                    modifier = Modifier.align(Alignment.TopCenter),
                )
            }) {
                // The cover's blur and fade behind the songs, when Settings ask for the cover-coloured page.
                com.sonora.ui.browse.ListPageWash()
                // As wide as the window on a wide one, its rows padded back into the page,
                // so the hero's cover can run on under the rail (see ListPageList).
                LazyColumn(
                    state = listState,
                    overscrollEffect = band,
                    contentPadding = com.sonora.ui.rememberBleedPadding(PaddingValues(bottom = contentPadding.calculateBottomPadding() + 16.dp)),
                    modifier = Modifier.fillMaxSize().pageBleed(),
                ) {
                    item(key = "hero") {
                        SmartHero(
                            playlist, songs, loading = refs == null,
                            onPlay = { actions.playAll(songs, 0, false, source) },
                            onShuffle = { actions.playAll(songs, 0, true, source) },
                            onSmartShuffle = { actions.smartShuffle(songs, source) },
                            showPause = ours && actions.isSounding,
                            onToggle = if (ours) actions.togglePlayPause else null,
                            busy = ours && actions.isPlaying && !actions.isSounding,
                            onEdit = onEdit,
                            onSaveAsPlaylist = { onSaveAsPlaylist(songs) },
                            band = band, listState = listState,
                        )
                    }
                    when {
                        // Worked out in a moment: the rows' shapes, so nothing jumps when they land.
                        refs == null -> items(8, key = { "skeleton-$it" }) { com.sonora.ui.components.SongRowPlaceholder() }
                        songs.isEmpty() -> item(key = "empty") { SmartEmpty(playlist.rules, onEdit, Modifier.animateItem()) }
                        // Keys that stay unique even if a song shows up twice.
                        else -> itemsIndexed(songs, key = { i, _ -> keys[i] }) { i, song ->
                            SongListItem(
                                song = song,
                                onClick = { actions.playAll(songs, i, false, source) },
                                modifier = Modifier.animateItem(),
                                isCurrent = song.videoId == actions.currentVideoId,
                                isPlaying = actions.isPlaying,
                                onPlayNext = { actions.playNext(song) },
                                onAddToQueue = { actions.addToQueue(song) },
                            )
                        }
                    }
                }
            }
        } }
    }
}

/**
 * The smart playlist's hero, as the other playlist pages have it: the cover made from its songs,
 * "Smart playlist", the name, its rules in a sentence, how many songs and how long, the play
 * buttons, then Edit rules and Save as playlist.
 */
@Composable
private fun SmartHero(
    playlist: SmartPlaylist,
    songs: List<Song>,
    loading: Boolean,
    onPlay: () -> Unit,
    onShuffle: () -> Unit,
    onSmartShuffle: () -> Unit,
    showPause: Boolean,
    onToggle: (() -> Unit)?,
    busy: Boolean,
    onEdit: () -> Unit,
    onSaveAsPlaylist: () -> Unit,
    band: com.sonora.ui.components.RubberBandOverscroll?,
    listState: androidx.compose.foundation.lazy.LazyListState,
) {
    val poster = posterLayout()
    val covers = remember(songs) { songs.map { it.thumbnailUrl } }
    val meta = if (loading) null else com.sonora.ui.browse.playlistMeta(songs)
    val summary = remember(playlist.rules, Tr.language) { smartSummary(playlist.rules) }
    val fullCover = com.sonora.ui.browse.fullListCover()
    com.sonora.ui.browse.ListHero(
        // Across the top, the sparkle sits clear of the name and buttons over the cover's foot.
        cover = { m -> SmartCover(playlist.name, covers, m, RectangleShape, mark = if (fullCover) androidx.compose.ui.BiasAlignment(0f, -0.45f) else Alignment.Center, markSize = if (fullCover) 0.24f else 0.3f) },
        band = band,
        listState = listState,
    ) {
        if (!poster) SmartKindLabel()
        Text(
            playlist.name,
            style = if (poster) MaterialTheme.typography.displaySmall.copy(fontWeight = FontWeight.Black)
            else MaterialTheme.typography.displaySmall.copy(fontWeight = FontWeight.Bold),
            color = MaterialTheme.colorScheme.onSurface, textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(top = if (poster) 0.dp else 6.dp).semantics { heading() },
        )
        Text(
            summary,
            style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center, maxLines = 3, overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(top = 6.dp),
        )
        if (!poster) {
            // One line tall whether counted yet or not, so nothing below moves when the count lands.
            Box(Modifier.padding(top = 8.dp).heightIn(min = 20.dp), contentAlignment = Alignment.Center) {
                if (meta == null) com.sonora.ui.components.Placeholder(Modifier.width(120.dp).height(14.dp))
                else Text(meta, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
            }
        }
        Spacer(Modifier.height(if (poster) 24.dp else 20.dp))
        com.sonora.ui.browse.ListPlayRow(
            enabled = songs.isNotEmpty(),
            saved = false,
            onPlay = onPlay,
            onShuffle = onShuffle,
            onSmartShuffle = onSmartShuffle,
            showPause = showPause,
            onToggle = onToggle,
            busy = busy,
            onSave = null,
            modifier = Modifier.fillMaxWidth(),
        )
        Row(
            Modifier.fillMaxWidth().padding(top = 14.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
        ) {
            SmartToolPill(AppIcons.Tune, "Edit rules", onClick = onEdit)
            SmartToolPill(AppIcons.PlaylistAdd, "Save as playlist", enabled = songs.isNotEmpty(), onClick = onSaveAsPlaylist)
        }
        if (poster) {
            // The Poster layout's counts, in its spaced capitals over a hairline where the songs begin.
            val counts = meta?.replace(" • ", " · ")?.replace(Regex("""(\d+)m\b"""), "$1 min")?.replace(Regex("""(\d+)h\b"""), "$1 hr")
            Box(Modifier.padding(top = 22.dp).heightIn(min = 20.dp), contentAlignment = Alignment.Center) {
                com.sonora.ui.components.PosterCaps(listOfNotNull(Tr.t("Smart playlist"), counts).joinToString(" · "))
            }
            androidx.compose.material3.HorizontalDivider(Modifier.padding(top = 20.dp, bottom = 6.dp), color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.12f))
        } else {
            Spacer(Modifier.height(16.dp))
        }
    }
}

/** "✦ Smart playlist", above the name: what kind of list this is. */
@Composable
private fun SmartKindLabel() {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Icon(ImageVector.vectorResource(AppIcons.AutoAwesome), null, Modifier.size(16.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.width(6.dp))
        Text("Smart playlist", style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

/**
 * A pill under the play buttons, in the page buttons' own face: glass, or the page's
 * accent when Settings ask for it. 48dp tall, so it is easy to hit.
 */
@Composable
private fun SmartToolPill(icon: Int, label: String, enabled: Boolean = true, onClick: () -> Unit) {
    val haptics = com.sonora.ui.components.rememberHaptics()
    val shape = CircleShape
    val face = if (posterLayout() || com.sonora.ui.components.LocalPageAccent.current != null) Modifier.pageButtonFace(shape)
    else Modifier.clip(shape).background(MaterialTheme.colorScheme.surfaceContainerHighest)
    val ink = if (posterLayout() || com.sonora.ui.components.LocalPageAccent.current != null) pageButtonInk() else MaterialTheme.colorScheme.onSurface
    Row(
        Modifier.height(48.dp).graphicsLayer { alpha = if (enabled) 1f else 0.4f }.then(face)
            .clickable(enabled = enabled, role = Role.Button) { haptics.tick(); onClick() }
            .padding(horizontal = 18.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(ImageVector.vectorResource(icon), null, Modifier.size(20.dp), tint = ink)
        Spacer(Modifier.width(8.dp))
        Text(label, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold, color = ink, maxLines = 1)
    }
}

/** Why the page is empty, and the way to change that. */
@Composable
private fun SmartEmpty(rules: SmartRules, onEdit: () -> Unit, modifier: Modifier = Modifier) {
    MessageState(
        ImageVector.vectorResource(AppIcons.AutoAwesome),
        if (rules.contradictory) "These rules can't all be met" else "Nothing matches yet",
        modifier.padding(top = 8.dp),
        message = if (rules.contradictory) CONTRADICTION
        else when (rules.from) {
            SmartSource.LIKED -> "Songs show up here once you've liked some that fit the rules. You can also loosen the rules."
            SmartSource.DOWNLOADS -> "Songs show up here once you've downloaded some that fit the rules. You can also loosen the rules."
            else -> "Songs show up here as soon as they fit the rules. Keep listening, or loosen the rules."
        },
        action = {
            androidx.compose.material3.FilledTonalButton(onClick = onEdit, modifier = Modifier.heightIn(min = 48.dp)) {
                Icon(ImageVector.vectorResource(AppIcons.Tune), null, Modifier.size(18.dp))
                Spacer(Modifier.width(8.dp))
                Text("Edit rules")
            }
        },
    )
}

/** The page's own menu: the cover and name, then what can be done with the whole list. */
@Composable
private fun SmartMoreSheet(
    playlist: SmartPlaylist,
    songs: List<Song>,
    actions: SongActions,
    onEdit: () -> Unit,
    onSaveAsPlaylist: () -> Unit,
    onShare: () -> Unit,
    onDelete: () -> Unit,
    onDismiss: () -> Unit,
) {
    com.sonora.ui.components.FloatingCard(
        onDismiss = onDismiss,
        contentPadding = PaddingValues(0.dp),
        header = {
            Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                SmartCover(playlist.name, remember(songs) { songs.map { it.thumbnailUrl } }, Modifier.size(56.dp), AppShapes.medium, markSize = 0.45f)
                Spacer(Modifier.width(14.dp))
                Column(Modifier.weight(1f)) {
                    Text(playlist.name, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(com.sonora.ui.share.ListShare.countLine(songs.size), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
                }
            }
            androidx.compose.material3.HorizontalDivider(Modifier.padding(vertical = 6.dp), color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.4f))
        },
    ) {
        val card = com.sonora.ui.components.LocalFloatingCard.current
        // The sheet plays out and goes, then the action runs, as the other pages' menus do.
        val close: (() -> Unit) -> Unit = { then -> card?.close { onDismiss(); then() } ?: run { onDismiss(); then() } }
        Column {
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.Tune), "Edit rules") { close(onEdit) }
            if (songs.isNotEmpty()) {
                com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.PlaylistPlay), "Play next") { close { songs.asReversed().forEach(actions.playNext) } }
                com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.QueueMusic), "Add to queue") { close { songs.forEach(actions.addToQueue) } }
                com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.PlaylistAdd), "Save as playlist", summary = "A copy that keeps these songs as they are now") { close(onSaveAsPlaylist) }
                com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.Share), "Share") { close(onShare) }
            }
            com.sonora.ui.components.MenuGroupBreak()
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.Delete), "Delete smart playlist") { close(onDelete) }
            Spacer(Modifier.height(8.dp))
        }
    }
}

// ---- The rule editor ----

/** Why rules that ask for a song both played and not played over the same days match nothing. */
internal const val CONTRADICTION =
    "A song can't be played in a span of time and also not played in the same span or a longer one. Shorten the \"Not played\" rule, or lengthen the \"Played\" one."

/** The kinds of rule there are, in the order the Add a rule sheet offers them. */
internal enum class RuleKind(val title: String, val about: String, val icon: Int) {
    PLAYS("Play count", "How often you've played it, ever or lately", AppIcons.Repeat),
    NOT_PLAYED("Not played lately", "Songs you haven't played for a while", AppIcons.Bedtime),
    NEW("New to you", "First played or downloaded lately", AppIcons.FiberNew),
    ARTIST("Artist", "Songs by an artist you choose", AppIcons.Person),
    LIKED("Liked", "Songs you've liked", AppIcons.Favorite),
    DOWNLOADED("Downloaded", "Songs downloaded to this phone", AppIcons.Download),
    LOSSLESS("Lossless", "Downloaded in lossless quality", AppIcons.HighQuality),
    ;

    /** A rule of this kind to start the sheet from. */
    fun start(): SmartRule = when (this) {
        PLAYS -> SmartRule.Plays(5, 30)
        NOT_PLAYED -> SmartRule.NotPlayedFor(90)
        NEW -> SmartRule.NewWithin(30)
        ARTIST -> SmartRule.Artist("")
        LIKED -> SmartRule.Liked
        DOWNLOADED -> SmartRule.Downloaded
        LOSSLESS -> SmartRule.Lossless
    }

    /** Nothing to choose: added as soon as it's picked. */
    val plain: Boolean get() = this == LIKED || this == DOWNLOADED || this == LOSSLESS

    companion object {
        fun of(rule: SmartRule) = when (rule) {
            is SmartRule.Plays -> PLAYS
            is SmartRule.NotPlayedFor -> NOT_PLAYED
            is SmartRule.NewWithin -> NEW
            is SmartRule.Artist -> ARTIST
            SmartRule.Liked -> LIKED
            SmartRule.Downloaded -> DOWNLOADED
            SmartRule.Lossless -> LOSSLESS
        }
    }
}

/** Which choice sheet is open in the editor. */
internal enum class SmartChoice { SORT, LIMIT }

/** The rule sheet: adding a new rule ([index] null) or changing the one at [index]. */
internal data class RuleSheet(val index: Int?)

/** What stops the rules being saved as they are, in plain words; null when nothing does. */
internal fun smartProblem(name: String, rules: SmartRules): String? = when {
    name.isBlank() -> Tr.t("Give it a name to save it")
    rules.contradictory -> Tr.t("Two rules can't both be met")
    rules.conditions.any { it is SmartRule.Artist && it.name.isBlank() } -> Tr.t("An artist rule has no name")
    else -> null
}

/** Which of the rules (by place) can't be met along with another: what [SmartRules.contradictory] found. */
internal fun clashingRules(rules: SmartRules): Set<Int> {
    if (!rules.contradictory) return emptySet()
    val list = rules.conditions
    return buildSet {
        list.forEachIndexed { i, p ->
            val within = (p as? SmartRule.Plays)?.withinDays ?: return@forEachIndexed
            list.forEachIndexed { j, n -> if (n is SmartRule.NotPlayedFor && n.days >= within) { add(i); add(j) } }
        }
    }
}

/**
 * Making a smart playlist ([id] null) or changing one: a name, a template to start from (new
 * ones), where its songs come from, the rules in words, their order and how many, and how
 * many songs match right now.
 */
@Composable
fun SmartPlaylistEditor(id: String?, contentPadding: PaddingValues, onBack: () -> Unit, onSaved: (String) -> Unit) {
    val existing: SmartPlaylist? = remember(id) { id?.let(LibraryStore::smartPlaylist) }
    if (id != null && existing == null) {
        // Deleted while the editor was on its way: there's nothing left to change.
        LaunchedEffect(Unit) { onBack() }
        return
    }
    val context = LocalContext.current
    SmartEditorPage(
        existing, rememberSmartFacts(), contentPadding, onBack,
        onSave = { name, rules ->
            val saved = if (existing == null) LibraryStore.createSmartPlaylist(name, rules)
            else existing.id.also { LibraryStore.updateSmartPlaylist(it, name, rules) }
            onSaved(saved)
        },
        onDelete = if (existing == null) null else ({
            LibraryStore.deleteSmartPlaylist(existing.id)
            com.sonora.data.Pills.done("Smart playlist deleted", context)
            // Its page, under the editor, sees it gone and leaves too.
            onBack()
        }),
    )
}
