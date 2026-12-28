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

/** The editor itself, given the playlist being changed (null for a new one) and what its count is worked out from. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun SmartEditorPage(
    existing: SmartPlaylist?,
    facts: SmartPlaylists.Facts?,
    contentPadding: PaddingValues,
    onBack: () -> Unit,
    onSave: (String, SmartRules) -> Unit,
    onDelete: (() -> Unit)?,
) {
    val first = SmartPlaylists.presets.first()
    val startName = existing?.name ?: first.first
    val startRules = existing?.rules ?: first.second
    // Both kept through a turn of the phone, so the name and its rules never come apart.
    var name by rememberSaveable { mutableStateOf(startName) }
    var rules by rememberSaveable(stateSaver = RulesSaver) { mutableStateOf(startRules) }
    var choice by remember { mutableStateOf<SmartChoice?>(null) }
    var sheet by remember { mutableStateOf<RuleSheet?>(null) }
    var deleting by remember { mutableStateOf(false) }
    var leaving by remember { mutableStateOf(false) }
    val seed = existing?.id?.hashCode()?.toLong() ?: 0L
    // Counted without the limit, so the count can say how many the limit keeps.
    val matches = rememberSmartSongs(rules.copy(limit = null), seed, facts)
    val cleaned = remember(rules) { rules.copy(conditions = rules.conditions.map { if (it is SmartRule.Artist) SmartRule.Artist(it.name.trim()) else it }) }
    val changed = name.trim() != startName || cleaned != startRules
    val problem = smartProblem(name, rules)
    val presetNames = remember { SmartPlaylists.presets.map { it.first }.toSet() }
    val poster = posterLayout()

    fun save() { if (problem == null) onSave(name.trim(), cleaned) }
    // Leaving with changes asks first, by the back button and by the back gesture alike.
    val leave = { if (changed) leaving = true else onBack() }
    androidx.activity.compose.BackHandler(enabled = changed) { leaving = true }

    Box(Modifier.fillMaxSize()) {
        LazyColumn(
            contentPadding = PaddingValues(top = contentPadding.calculateTopPadding(), bottom = contentPadding.calculateBottomPadding() + PREVIEW_ROOM),
            modifier = Modifier.fillMaxSize(),
        ) {
            item(key = "head") { PageHeader(if (existing == null) "New smart playlist" else "Edit smart playlist", onBack = leave) }
            item(key = "name") {
                OutlinedTextField(
                    name, { name = it }, singleLine = true, label = { Text("Name") },
                    isError = name.isBlank(),
                    supportingText = if (name.isBlank()) { { Text("Give it a name to save it") } } else null,
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp),
                )
            }
            if (existing == null) {
                item(key = "templates-label") { GroupLabel("Start from a template") }
                item(key = "templates") {
                    LazyRow(Modifier.selectableGroup(), contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        items(SmartPlaylists.presets, key = { it.first }) { (presetName, preset) ->
                            TemplateCard(presetName, preset, selected = rules == preset) {
                                // A name of your own stays; one a template gave follows the template.
                                if (name.isBlank() || name.trim() in presetNames) name = presetName
                                rules = preset
                            }
                        }
                    }
                }
            }
            item(key = "source-label") { GroupLabel("Songs from") }
            item(key = "source") { SourcePicker(rules.from) { from -> rules = rules.copy(from = from) } }
            item(key = "rules-label") { GroupLabel("Rules") }
            if (rules.conditions.size >= 2) item(key = "match") {
                Column(Modifier.animateItem().padding(horizontal = 16.dp).padding(bottom = 12.dp)) {
                    com.sonora.ui.components.PillSegmented(
                        listOf(SmartMatch.ALL, SmartMatch.ANY), rules.match,
                        { if (it == SmartMatch.ALL) "Match all rules" else "Match any rule" },
                        { rules = rules.copy(match = it) },
                    )
                }
            }
            val count = rules.conditions.size
            // Keyed by kind and which of that kind, so a rule changed in place keeps its row.
            val ruleKeys = rules.conditions.mapIndexed { i, r -> "rule-${RuleKind.of(r)}-${rules.conditions.take(i).count { RuleKind.of(it) == RuleKind.of(r) }}" }
            val clashing = clashingRules(rules)
            itemsIndexed(rules.conditions, key = { i, _ -> ruleKeys[i] }) { i, rule ->
                RuleRow(
                    rule,
                    position = if (i == 0) CardPosition.TOP else CardPosition.MIDDLE,
                    joiner = if (i == 0) null else if (rules.match == SmartMatch.ALL) "and" else "or",
                    clashes = i in clashing,
                    onEdit = if (RuleKind.of(rule).plain) null else ({ sheet = RuleSheet(i) }),
                    onRemove = { rules = rules.copy(conditions = rules.conditions.filterIndexed { j, _ -> j != i }) },
                    modifier = Modifier.animateItem(),
                )
            }
            item(key = "add-rule") {
                AddRuleRow(
                    position = if (count == 0) CardPosition.ONLY else CardPosition.BOTTOM,
                    hint = if (count == 0) "No rules yet, so all of these songs are in. Add a rule to narrow them down." else null,
                    onClick = { sheet = RuleSheet(null) },
                    modifier = Modifier.animateItem(),
                )
            }
            if (rules.contradictory) item(key = "contradiction") {
                ProblemNote(CONTRADICTION, Modifier.animateItem().padding(top = 12.dp))
            }
            item(key = "order-label") { GroupLabel("Order") }
            item(key = "order") {
                GroupCard {
                    NavRow("Sort by", { choice = SmartChoice.SORT }, value = rules.sort.label(), icon = ImageVector.vectorResource(AppIcons.Sort))
                    RowDivider()
                    NavRow("How many", { choice = SmartChoice.LIMIT }, value = limitLabel(rules.limit), icon = ImageVector.vectorResource(AppIcons.FormatListBulleted))
                }
            }
            if (onDelete != null) item(key = "delete") {
                androidx.compose.material3.TextButton(
                    onClick = { deleting = true },
                    modifier = Modifier.padding(horizontal = if (poster) 16.dp else 20.dp, vertical = 16.dp).heightIn(min = 48.dp),
                ) {
                    Icon(ImageVector.vectorResource(AppIcons.Delete), null, tint = MaterialTheme.colorScheme.error)
                    Text("Delete smart playlist", Modifier.padding(start = 8.dp), color = MaterialTheme.colorScheme.error)
                }
            }
        }
        PreviewBar(
            name = name, matches = matches?.size, limit = rules.limit, problem = problem, covers = matches.orEmpty().take(4).map { it.thumbnailUrl },
            canSave = problem == null, onSave = ::save,
            // Above the dock and mini player, read as it's placed so their easing moves only the bar.
            modifier = Modifier.align(Alignment.BottomCenter).offset { androidx.compose.ui.unit.IntOffset(0, -contentPadding.calculateBottomPadding().roundToPx()) },
        )
    }

    if (deleting && existing != null && onDelete != null) {
        com.sonora.ui.components.FloatingDialog(
            onDismissRequest = { deleting = false },
            title = { Text(Tr.f("Delete {0}?", existing.name)) },
            text = { Text("Only the rules go. Your songs, likes and history stay as they are.") },
            confirmButton = { SheetButton("Delete", tone = SheetTone.Danger, onClick = { deleting = false; onDelete() }) },
            dismissButton = { SheetButton("Cancel", onClick = { deleting = false }, closes = true) },
        )
    }

    if (leaving) {
        com.sonora.ui.components.FloatingDialog(
            onDismissRequest = { leaving = false },
            title = { Text(if (existing == null) "Discard this smart playlist?" else "Discard your changes?") },
            text = { Text(if (existing == null) "It hasn't been saved yet." else "The playlist keeps the rules it had.") },
            confirmButton = { SheetButton("Discard", tone = SheetTone.Danger, onClick = { leaving = false; onBack() }) },
            dismissButton = { SheetButton("Keep editing", onClick = { leaving = false }, closes = true) },
        )
    }

    sheet?.let { open ->
        RuleSheetCard(
            editing = open.index?.let { rules.conditions.getOrNull(it) },
            rules = rules,
            index = open.index,
            facts = facts,
            seed = seed,
            onDone = { rule ->
                val list = rules.conditions.toMutableList()
                if (open.index != null && open.index in list.indices) list[open.index] = rule else list += rule
                rules = rules.copy(conditions = list)
            },
            onDismiss = { sheet = null },
        )
    }

    when (choice) {
        SmartChoice.SORT -> ChoiceSheet("Sort by", SmartSort.entries, rules.sort, { it.label() }, { rules = rules.copy(sort = it) }, { choice = null })
        SmartChoice.LIMIT -> ChoiceSheet("How many", listOf(25, 50, 100, 250, null), rules.limit, ::limitLabel, { rules = rules.copy(limit = it) }, { choice = null })
        null -> {}
    }
}

/** Room kept under the editor's list for the preview bar floating over its foot. */
private val PREVIEW_ROOM = 112.dp

/** Where a row sits in a card made of separate list items, for its corners. */
private enum class CardPosition { ONLY, TOP, MIDDLE, BOTTOM }

/**
 * The card a row of the rules belongs to, drawn piece by piece so each row can be its own list
 * item (and come and go with its own motion): rounded at the card's top and foot, as GroupCard
 * is. The Poster layout has no card, as GroupCard has none there.
 */
@Composable
private fun Modifier.cardPiece(position: CardPosition): Modifier {
    if (posterLayout()) return this.padding(horizontal = 8.dp)
    val r = 28.dp
    val shape = when (position) {
        CardPosition.ONLY -> RoundedCornerShape(r)
        CardPosition.TOP -> RoundedCornerShape(topStart = r, topEnd = r)
        CardPosition.MIDDLE -> RectangleShape
        CardPosition.BOTTOM -> RoundedCornerShape(bottomStart = r, bottomEnd = r)
    }
    return this.padding(horizontal = 16.dp).clip(shape).background(MaterialTheme.colorScheme.surfaceContainer)
}

/** A rule's mark: its icon on a soft tile of the accent. */
@Composable
private fun RuleIcon(icon: Int, tint: Color = MaterialTheme.colorScheme.primary) {
    Box(
        Modifier.size(40.dp).clip(AppShapes.small).background(tint.copy(alpha = 0.14f)),
        contentAlignment = Alignment.Center,
    ) { Icon(ImageVector.vectorResource(icon), null, Modifier.size(22.dp), tint = tint) }
}

/**
 * One rule in words, with "and" or "or" before it saying how it joins the one above. Tapping it
 * opens it to change; the cross takes it out.
 */
@Composable
private fun RuleRow(rule: SmartRule, position: CardPosition, joiner: String?, clashes: Boolean, onEdit: (() -> Unit)?, onRemove: () -> Unit, modifier: Modifier = Modifier) {
    val label = ruleLabel(rule)
    val c = MaterialTheme.colorScheme
    Column(modifier.fillMaxWidth().cardPiece(position)) {
        if (joiner != null) {
            // The join between this rule and the last, on the divider between them.
            Row(Modifier.fillMaxWidth().padding(start = 76.dp, end = 20.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    Tr.t(joiner), style = MaterialTheme.typography.labelSmall, fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(end = 10.dp),
                )
                androidx.compose.material3.HorizontalDivider(
                    Modifier.weight(1f), thickness = 0.75.dp,
                    color = if (posterLayout()) MaterialTheme.colorScheme.onSurface.copy(alpha = 0.09f) else MaterialTheme.colorScheme.outlineVariant,
                )
            }
        }
        Row(
            Modifier.fillMaxWidth().heightIn(min = 64.dp)
                .then(if (onEdit != null) Modifier.clickable(onClickLabel = Tr.t("Change this rule"), role = Role.Button, onClick = onEdit) else Modifier)
                .padding(start = 20.dp, end = 6.dp, top = 8.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // A rule that can't be met with another wears the error colour and says so, where it is.
            if (clashes) RuleIcon(AppIcons.ErrorOutline, c.error) else RuleIcon(RuleKind.of(rule).icon)
            Spacer(Modifier.width(16.dp))
            Column(Modifier.weight(1f)) {
                Text(label, style = MaterialTheme.typography.titleMedium, color = c.onSurface)
                if (clashes || onEdit != null) Text(
                    if (clashes) "Can't be met along with another rule" else "Tap to change",
                    style = MaterialTheme.typography.bodySmall, color = if (clashes) c.error else c.onSurfaceVariant,
                    modifier = Modifier.padding(top = 2.dp),
                )
            }
            IconButton(onClick = onRemove) {
                Icon(ImageVector.vectorResource(AppIcons.Close), Tr.f("Remove rule: {0}", label), tint = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

/** The card's last row: Add a rule, and with no rules yet, what that means. */
@Composable
private fun AddRuleRow(position: CardPosition, hint: String?, onClick: () -> Unit, modifier: Modifier = Modifier) {
    Column(modifier.fillMaxWidth().cardPiece(position)) {
        if (position != CardPosition.ONLY) androidx.compose.material3.HorizontalDivider(
            Modifier.padding(start = 76.dp), thickness = 0.75.dp,
            color = if (posterLayout()) MaterialTheme.colorScheme.onSurface.copy(alpha = 0.09f) else MaterialTheme.colorScheme.outlineVariant,
        )
        if (hint != null) Text(
            hint, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 18.dp, bottom = 2.dp),
        )
        Row(
            Modifier.fillMaxWidth().heightIn(min = 64.dp).clickable(role = Role.Button, onClick = onClick).padding(horizontal = 20.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                Modifier.size(40.dp).clip(AppShapes.small).background(MaterialTheme.colorScheme.onSurface),
                contentAlignment = Alignment.Center,
            ) { Icon(ImageVector.vectorResource(AppIcons.Add), null, Modifier.size(22.dp), tint = MaterialTheme.colorScheme.surface) }
            Spacer(Modifier.width(16.dp))
            Text("Add a rule", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, color = MaterialTheme.colorScheme.onSurface)
        }
    }
}

/** A problem with the rules, said plainly, in the error colours. */
@Composable
private fun ProblemNote(text: String, modifier: Modifier = Modifier) {
    Row(
        modifier.fillMaxWidth().padding(horizontal = 16.dp).clip(AppShapes.large)
            .background(MaterialTheme.colorScheme.errorContainer).padding(16.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        verticalAlignment = Alignment.Top,
    ) {
        Icon(ImageVector.vectorResource(AppIcons.ErrorOutline), null, Modifier.size(22.dp), tint = MaterialTheme.colorScheme.onErrorContainer)
        Spacer(Modifier.width(12.dp))
        Text(text, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onErrorContainer)
    }
}

/** A template to start from: its gradient and mark, its name, and its rules in a sentence. */
@Composable
private fun TemplateCard(name: String, rules: SmartRules, selected: Boolean, onClick: () -> Unit) {
    val ink = MaterialTheme.colorScheme.onSurface
    val reduce = AppSettings.ui.collectAsState().value.reduceAnimation
    val ring by animateColorAsState(if (selected) ink else Color.Transparent, if (reduce) snap() else tween(180), label = "templateRing")
    val shape = AppShapes.large
    Column(
        Modifier.width(176.dp).height(150.dp).clip(shape)
            .background(if (posterLayout()) ink.copy(alpha = 0.06f) else MaterialTheme.colorScheme.surfaceContainer)
            .drawBehind {
                // The ring is drawn, not laid out, so choosing a template moves nothing.
                val w = 2.dp.toPx()
                drawRoundRect(ring, topLeft = androidx.compose.ui.geometry.Offset(w / 2, w / 2), size = androidx.compose.ui.geometry.Size(size.width - w, size.height - w),
                    cornerRadius = CornerRadius(22.dp.toPx() - w / 2), style = androidx.compose.ui.graphics.drawscope.Stroke(w))
            }
            .selectable(selected, role = Role.RadioButton, onClick = onClick)
            .padding(14.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(36.dp).clip(AppShapes.small).background(smartBrush(name)), Alignment.Center) {
                Icon(ImageVector.vectorResource(AppIcons.AutoAwesome), null, Modifier.size(20.dp), tint = Color.White)
            }
            Spacer(Modifier.weight(1f))
            Icon(
                ImageVector.vectorResource(AppIcons.CheckCircle), null, Modifier.size(22.dp).graphicsLayer { alpha = if (selected) 1f else 0f },
                tint = ink,
            )
        }
        Text(name, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 10.dp))
        Text(smartSummary(rules), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 3, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 2.dp))
    }
}

/** Where the songs come from: four choices in a grid, and what the chosen one means. */
@Composable
private fun SourcePicker(from: SmartSource, onPick: (SmartSource) -> Unit) {
    Column(Modifier.padding(horizontal = 16.dp)) {
        Column(Modifier.selectableGroup(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SmartSource.entries.chunked(2).forEach { pair ->
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    pair.forEach { s -> SourceChoice(s, s == from, { onPick(s) }, Modifier.weight(1f)) }
                }
            }
        }
        Text(
            from.about(), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(start = 12.dp, end = 12.dp, top = 10.dp), minLines = 2, maxLines = 2,
        )
    }
}

/** One place songs can come from: the chosen one filled, as the app's segmented pills fill theirs. */
@Composable
private fun SourceChoice(source: SmartSource, selected: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    val reduce = AppSettings.ui.collectAsState().value.reduceAnimation
    val idle = if (posterLayout()) c.onSurface.copy(alpha = 0.06f) else c.surfaceContainer
    val fill by animateColorAsState(if (selected) c.onSurface else idle, if (reduce) snap() else tween(180), label = "sourceFill")
    val ink by animateColorAsState(if (selected) c.surface else c.onSurface, if (reduce) snap() else tween(180), label = "sourceInk")
    val shape = AppShapes.medium
    Row(
        modifier.height(56.dp).clip(shape)
            // The fill is drawn, not composed, so it eases between choices without laying anything out again.
            .drawBehind { drawRect(fill) }
            .selectable(selected, role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(ImageVector.vectorResource(source.icon()), null, Modifier.size(20.dp), tint = ink)
        Spacer(Modifier.width(10.dp))
        Text(source.label(), style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold, color = ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/**
 * The editor's foot, floating over the list: how many songs match the rules right now (rolling
 * to the new number as they change, never shifting the bar), what the limit keeps or what's
 * stopping a save, and Save.
 */
@Composable
private fun PreviewBar(name: String, matches: Int?, limit: Int?, problem: String?, covers: List<String?>, canSave: Boolean, onSave: () -> Unit, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    val headline = when (matches) {
        null -> Tr.t("Counting songs…")
        0 -> Tr.t("No songs match yet")
        1 -> Tr.t("1 song matches")
        else -> Tr.f("{0} songs match", matches)
    }
    val detail = when {
        problem != null -> problem
        matches != null && limit != null && matches > limit -> Tr.f("The playlist keeps the first {0}", limit)
        else -> Tr.t("It updates itself as you listen")
    }
    val shape = AppShapes.extraLarge
    Row(
        modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 10.dp)
            .shadow(12.dp, shape, ambientColor = Color.Black.copy(alpha = 0.25f), spotColor = Color.Black.copy(alpha = 0.25f))
            .clip(shape).background(c.surfaceContainerHigh)
            .border(0.75.dp, c.onSurface.copy(alpha = 0.08f), shape)
            .padding(start = 12.dp, end = 10.dp, top = 10.dp, bottom = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // The cover the playlist will have, from the songs that match now.
        SmartCover(name.ifBlank { "Smart playlist" }, covers, Modifier.size(48.dp), AppShapes.small, markSize = 0.5f)
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f).semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }) {
            RollingText(headline, MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold), c.onSurface)
            RollingText(detail, MaterialTheme.typography.bodySmall, if (problem != null) c.error else c.onSurfaceVariant)
        }
        Spacer(Modifier.width(10.dp))
        androidx.compose.material3.Button(
            onClick = onSave,
            enabled = canSave,
            modifier = Modifier.height(48.dp),
            colors = androidx.compose.material3.ButtonDefaults.buttonColors(containerColor = c.onSurface, contentColor = c.surface),
            contentPadding = PaddingValues(horizontal = 22.dp),
        ) { Text("Save", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold) }
    }
}

/**
 * A smart playlist's cover: its songs' covers made into one, as the app's own playlists have
 * them; with none yet, its own gradient and sparkle, as its tile on Library has. [mark] places
 * the sparkle, kept clear of a hero's words over the cover's foot.
 */
@Composable
internal fun SmartCover(name: String, covers: List<String?>, modifier: Modifier, shape: androidx.compose.ui.graphics.Shape, mark: Alignment = Alignment.Center, markSize: Float = 0.3f) {
    if (covers.any { !it.isNullOrBlank() }) {
        com.sonora.ui.components.PlaylistCover(name, covers, modifier, shape, named = false)
        return
    }
    Box(
        modifier.clip(shape).background(smartBrush(name)).drawBehind {
            // A soft light from the top corner, so the gradient isn't flat.
            val at = androidx.compose.ui.geometry.Offset(size.width * 0.2f, size.height * 0.12f)
            val r = size.maxDimension * 0.7f
            drawCircle(Brush.radialGradient(listOf(Color.White.copy(alpha = 0.26f), Color.White.copy(alpha = 0f)), at, r), r, at)
        },
    ) {
        Icon(
            ImageVector.vectorResource(AppIcons.AutoAwesome), null,
            Modifier.align(mark).fillMaxWidth(markSize).aspectRatio(1f), tint = Color.White.copy(alpha = 0.92f),
        )
    }
}

/**
 * A line that rolls to its new words when they change: the old ones slide up and fade as the
 * new ones come up from below, both moved by their layers only, so nothing is laid out again.
 */
@Composable
private fun RollingText(text: String, style: androidx.compose.ui.text.TextStyle, color: Color, modifier: Modifier = Modifier) {
    val reduce = AppSettings.ui.collectAsState().value.reduceAnimation
    var shown by remember { mutableStateOf(text) }
    var gone by remember { mutableStateOf<String?>(null) }
    val p = remember { Animatable(1f) }
    LaunchedEffect(text) {
        if (text == shown) return@LaunchedEffect
        if (reduce) { shown = text; return@LaunchedEffect }
        gone = shown
        shown = text
        p.snapTo(0f)
        p.animateTo(1f, tween(220))
        gone = null
    }
    Box(modifier.fillMaxWidth().clipToBounds()) {
        gone?.let { old ->
            Text(old, style = style, color = color, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.graphicsLayer {
                alpha = 1f - p.value
                translationY = -p.value * size.height * 0.6f
            })
        }
        Text(shown, style = style, color = color, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.graphicsLayer {
            alpha = p.value
            translationY = (1f - p.value) * size.height * 0.6f
        })
    }
}

// ---- The rule sheet ----

/**
 * Adding a rule or changing one, in a sheet: first what kind of rule (when adding), then its
 * values with pickers, the rule in words as it will read, and how many songs the playlist
 * would hold with it. Nothing changes until Add rule or Done; Cancel leaves the rules as they were.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RuleSheetCard(
    editing: SmartRule?,
    rules: SmartRules,
    index: Int?,
    facts: SmartPlaylists.Facts?,
    seed: Long,
    onDone: (SmartRule) -> Unit,
    onDismiss: () -> Unit,
) {
    var draft by remember { mutableStateOf(editing) }
    val others = rules.conditions.filterIndexed { i, _ -> i != index }
    val current = draft
    // What stops this rule being added as it is, said in the sheet where the count would be.
    val problem = when {
        current is SmartRule.Artist && current.name.isBlank() -> Tr.t("Pick an artist, or type part of a name")
        current != null && current in others -> Tr.t("That rule is already in the list")
        else -> null
    }
    com.sonora.ui.components.FloatingCard(
        onDismiss = onDismiss,
        title = if (editing != null) "Change rule" else if (current == null) "Add a rule" else Tr.t(RuleKind.of(current).title),
        icon = ImageVector.vectorResource(current?.let { RuleKind.of(it).icon } ?: AppIcons.AutoAwesome),
        actions = if (current == null) null else ({
            Box(Modifier.weight(1f)) { SheetButton("Cancel", onClick = onDismiss, tone = SheetTone.Neutral, closes = true) }
            Box(Modifier.weight(1f)) {
                SheetButton(
                    if (editing != null) "Done" else "Add rule",
                    onClick = {
                        val rule = if (current is SmartRule.Artist) SmartRule.Artist(current.name.trim()) else current
                        // Played out first, then the rule lands and the sheet goes.
                        onDone(rule)
                        onDismiss()
                    },
                    tone = SheetTone.Primary, enabled = problem == null, closes = true,
                )
            }
        }),
    ) {
        if (current == null) {
            val card = com.sonora.ui.components.LocalFloatingCard.current
            KindList(rules, onPick = { kind ->
                // Nothing to choose: the rule is added as the sheet plays out.
                if (kind.plain) card?.close { onDone(kind.start()); onDismiss() } ?: run { onDone(kind.start()); onDismiss() }
                else draft = kind.start()
            })
        } else {
            val with = remember(rules, current, index) {
                val list = rules.conditions.toMutableList()
                if (index != null && index in list.indices) list[index] = current else list += current
                rules.copy(conditions = list, limit = null)
            }
            val would = rememberSmartSongs(with, seed, facts)
            RuleValues(current, facts, onChange = { draft = it })
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 14.dp).clip(AppShapes.medium)
                    .background(MaterialTheme.colorScheme.onSurface.copy(alpha = 0.06f)).padding(horizontal = 16.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f).semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }) {
                    RollingText(ruleLabel(current), MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold), MaterialTheme.colorScheme.onSurface)
                    RollingText(
                        problem ?: when (val n = would?.size) {
                            null -> Tr.t("Counting songs…")
                            0 -> Tr.t("No songs would match yet")
                            1 -> Tr.t("1 song would match")
                            else -> Tr.f("{0} songs would match", n)
                        },
                        MaterialTheme.typography.bodySmall, if (problem != null) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
    }
}

/** The kinds of rule, each with what it does; ones that would add nothing say why and can't be picked. */
@Composable
private fun KindList(rules: SmartRules, onPick: (RuleKind) -> Unit) {
    Column(Modifier.padding(bottom = 8.dp)) {
        RuleKind.entries.forEach { kind ->
            val why = when (kind) {
                RuleKind.LIKED -> when {
                    rules.from == SmartSource.LIKED -> "Every song here is liked already"
                    SmartRule.Liked in rules.conditions -> "Already a rule"
                    else -> null
                }
                RuleKind.DOWNLOADED -> when {
                    rules.from == SmartSource.DOWNLOADS -> "Every song here is downloaded already"
                    SmartRule.Downloaded in rules.conditions -> "Already a rule"
                    else -> null
                }
                RuleKind.LOSSLESS -> if (SmartRule.Lossless in rules.conditions) "Already a rule" else null
                else -> null
            }
            val enabled = why == null
            Row(
                Modifier.fillMaxWidth().heightIn(min = 64.dp).clip(AppShapes.medium)
                    .clickable(enabled = enabled, role = Role.Button) { onPick(kind) }
                    .graphicsLayer { alpha = if (enabled) 1f else com.sonora.ui.components.DISABLED_ROW_ALPHA }
                    .padding(horizontal = 10.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                RuleIcon(kind.icon)
                Spacer(Modifier.width(16.dp))
                Column(Modifier.weight(1f)) {
                    Text(kind.title, style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.onSurface)
                    Text(why ?: kind.about, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                if (!kind.plain && enabled) Icon(ImageVector.vectorResource(AppIcons.KeyboardArrowRight), null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

/** The values of one rule, with a picker for each. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RuleValues(rule: SmartRule, facts: SmartPlaylists.Facts?, onChange: (SmartRule) -> Unit) {
    Column(Modifier.padding(horizontal = 6.dp)) {
        when (rule) {
            is SmartRule.Plays -> {
                PickerLabel("At least")
                ChipRow(listOf(1, 2, 3, 5, 10, 20, 50), rule.atLeast, { if (it == 1) Tr.t("Once") else Tr.f("{0} times", it) }) { onChange(rule.copy(atLeast = it)) }
                PickerLabel("In")
                ChipRow(listOf(7, 30, 90, 180, 365, null), rule.withinDays, { if (it == null) Tr.t("Any time") else Tr.f("The last {0}", spanChoice(it).lowercase()) }) { onChange(rule.copy(withinDays = it)) }
            }
            is SmartRule.NotPlayedFor -> {
                PickerLabel("Not played in")
                ChipRow(listOf(7, 30, 90, 180, 365), rule.days, { Tr.f("The last {0}", spanChoice(it).lowercase()) }) { onChange(SmartRule.NotPlayedFor(it)) }
                PickerNote("Songs you've never played count too.")
            }
            is SmartRule.NewWithin -> {
                PickerLabel("First played or downloaded in")
                ChipRow(listOf(7, 30, 90, 180, 365), rule.days, { Tr.f("The last {0}", spanChoice(it).lowercase()) }) { onChange(SmartRule.NewWithin(it)) }
            }
            is SmartRule.Artist -> {
                OutlinedTextField(
                    rule.name, { onChange(SmartRule.Artist(it)) }, singleLine = true,
                    label = { Text("Artist") }, placeholder = { Text("Type part of a name") },
                    supportingText = { Text("Part of the name is enough. Case and accents don't matter") },
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                )
                val known = remember(facts) { facts?.let { SmartPlaylists.artists(it) }.orEmpty() }
                val typed = SmartPlaylists.fold(rule.name.trim())
                val offered = remember(known, typed) {
                    known.filter { typed.isEmpty() || SmartPlaylists.fold(it).contains(typed) }.filter { !it.equals(rule.name.trim(), true) }.take(12)
                }
                if (offered.isNotEmpty()) {
                    PickerLabel("Artists you play")
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        offered.forEach { a -> PickerChip(a, selected = false) { onChange(SmartRule.Artist(a)) } }
                    }
                }
            }
            else -> {}
        }
    }
}

@Composable
private fun PickerLabel(text: String) {
    Text(
        text, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold, color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(top = 14.dp, bottom = 4.dp).semantics { heading() },
    )
}

@Composable
private fun PickerNote(text: String) {
    Text(text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 6.dp))
}

/** A row of choices that wraps, the chosen one filled. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun <T> ChipRow(options: List<T>, selected: T, label: (T) -> String, onPick: (T) -> Unit) {
    FlowRow(Modifier.selectableGroup(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        options.forEach { o -> PickerChip(label(o), selected = o == selected) { onPick(o) } }
    }
}

/** One choice: 40dp to the eye, 48dp to the finger. */
@Composable
private fun PickerChip(text: String, selected: Boolean, onClick: () -> Unit) {
    val c = MaterialTheme.colorScheme
    val reduce = AppSettings.ui.collectAsState().value.reduceAnimation
    // The Material look: the picked one a filled tonal pill (secondary container).
    val expressive = com.sonora.ui.theme.expressiveLook()
    val fill by animateColorAsState(if (selected) (if (expressive) c.secondaryContainer else c.onSurface) else c.onSurface.copy(alpha = 0.08f), if (reduce) snap() else tween(160), label = "chipFill")
    val ink by animateColorAsState(if (selected) (if (expressive) c.onSecondaryContainer else c.surface) else c.onSurface, if (reduce) snap() else tween(160), label = "chipInk")
    Box(
        Modifier.minimumInteractiveComponentSize()
            .selectable(selected, role = Role.RadioButton, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier.height(40.dp).clip(CircleShape).drawBehind { drawRect(fill) }.padding(horizontal = 16.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(text, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold, color = ink, maxLines = 1)
        }
    }
}
