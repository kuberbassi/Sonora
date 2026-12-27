package com.sonora.ui.settings

import android.content.Context
import android.content.Intent
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.vectorResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import com.sonora.ui.components.Artwork
import com.sonora.ui.components.NavRow
import com.sonora.ui.theme.AppIcons
import com.sonora.ui.theme.Icon
import com.sonora.ui.theme.Text

/** One searchable row: what it's called and the words it can be found by. */
internal class Entry(val title: String, val summary: String = "", val content: @Composable () -> Unit)

internal class Section(val title: String, val entries: List<Entry>)

/** A setting placed on its page: the category it's on and the subsection under it. */
internal class Placed(val entry: Entry, val category: SettingsCategory, val group: String)

@Composable
internal fun audioSourcesSummary(): String {
    val addons by com.sonora.data.addons.AddonStore.addons.collectAsState()
    val on = addons.count { it.enabled && !it.ownerOff }
    return when {
        addons.isEmpty() -> com.sonora.i18n.Tr.t("Add lossless sources and choose their order")
        on == 1 -> com.sonora.i18n.Tr.t("1 lossless source on · choose the order")
        else -> com.sonora.i18n.Tr.f("{0} lossless sources on · choose the order", on)
    }
}

@Composable
internal fun DeveloperCard(name: String, avatarUrl: String, profileUrl: String) {
    val context = LocalContext.current
    Row(
        modifier = Modifier.fillMaxWidth()
            .clickable { runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, profileUrl.toUri())) } }
            .padding(horizontal = 20.dp, vertical = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box {
            Artwork(avatarUrl, Modifier.size(60.dp), CircleShape)
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .size(30.dp)
                    .clip(CircleShape)
                    .background(MaterialTheme.colorScheme.surfaceContainerHighest, CircleShape)
                    .border(2.dp, MaterialTheme.colorScheme.surfaceContainer, CircleShape),
            ) {
                Icon(githubLogo, null, Modifier.size(17.dp), tint = MaterialTheme.colorScheme.onSurface)
            }
        }
        Column(Modifier.weight(1f).padding(start = 16.dp)) {
            Text(name, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
            Text("GitHub", style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Icon(ImageVector.vectorResource(AppIcons.OpenInNew), null, Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
internal fun SeeMoreRow(open: Boolean, hidden: Int, onClick: () -> Unit) {
    val turn by animateFloatAsState(if (open) 180f else 0f, spring(dampingRatio = 1f, stiffness = Spring.StiffnessMediumLow), label = "seeMore")
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onClick).padding(start = 72.dp, end = 24.dp, top = 16.dp, bottom = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            if (open) "See less" else com.sonora.i18n.Tr.f("See {0} more", hidden),
            style = MaterialTheme.typography.titleMedium,
            color = MaterialTheme.colorScheme.primary,
            modifier = Modifier.weight(1f),
        )
        Icon(ImageVector.vectorResource(AppIcons.ExpandMore), null, Modifier.graphicsLayer { rotationZ = turn }, tint = MaterialTheme.colorScheme.primary)
    }
}

internal fun place(sections: List<Section>): List<Placed> {
    val byTitle = sections.flatMap { s -> s.entries.map { it to s.title } }.associateBy { it.first.title }
    val used = mutableSetOf<String>()
    val out = mutableListOf<Placed>()
    SETTINGS_CATEGORIES.forEach { c ->
        c.groups.forEach { (group, titles) ->
            titles.forEach { t -> byTitle[t]?.let { (e, _) -> out += Placed(e, c, group); used += t } }
        }
    }
    SETTINGS_CATEGORIES.forEach { c ->
        byTitle.values.filter { (e, section) -> e.title !in used && SECTION_HOME[section] == c.key }
            .forEach { (e, _) -> out += Placed(e, c, "More"); used += e.title }
    }
    val about = SETTINGS_CATEGORIES.last()
    byTitle.values.filter { (e, _) -> e.title !in used }.forEach { (e, _) -> out += Placed(e, about, "More") }
    return out
}

internal fun followEntries(links: com.sonora.data.config.AppConfig, context: Context): List<Entry> {
    fun open(url: String) = runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, url.toUri())) }
    fun shown(url: String) = url.removePrefix("https://").removePrefix("www.").trimEnd('/')
    val named = listOfNotNull(
        links.website?.let { Triple("Website", it, AppIcons.Public) },
    ) + links.socials.map { (key, url) -> Triple(SOCIAL_NAMES[key] ?: key, url, AppIcons.OpenInNew) } + listOfNotNull(
        links.donate?.let { Triple("Donate", it, AppIcons.Favorite) },
        links.privacy?.let { Triple("Privacy policy", it, AppIcons.Lock) },
    )
    return named.map { (name, url, icon) ->
        Entry(name, "follow social link $name website community") {
            NavRow(name, { open(url) }, summary = shown(url), icon = ImageVector.vectorResource(icon))
        }
    }
}

private val SOCIAL_NAMES = mapOf(
    "x" to "X",
    "instagram" to "Instagram",
    "youtube" to "YouTube",
    "telegram" to "Telegram",
    "reddit" to "Reddit",
)

internal fun fadeSeconds(ms: Int): String = "%.1f".format(ms / 1000f)

internal fun formatMb(mb: Int): String =
    if (mb >= 1024) "%.1f GB".format(mb / 1024f) else com.sonora.i18n.Tr.f("{0} MB", mb)

@Composable
internal fun CentredAction(label: String, danger: Boolean = false, onClick: () -> Unit) {
    Box(
        Modifier.fillMaxWidth().clickable(onClick = onClick).padding(vertical = 18.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            style = MaterialTheme.typography.titleMedium,
            color = if (danger) MaterialTheme.colorScheme.error else Color.Unspecified,
        )
    }
}
