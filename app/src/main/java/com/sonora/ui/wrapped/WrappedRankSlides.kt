package com.sonora.ui.wrapped

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.vectorResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sonora.data.history.Wrapped
import com.sonora.i18n.Tr
import com.sonora.ui.components.Haptics.Cue
import com.sonora.ui.theme.AppIcons
import com.sonora.ui.theme.Icon
import com.sonora.ui.theme.Outfit
import com.sonora.ui.theme.Text
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.random.Random

@Composable
internal fun GenresSlide(s: Wrapped.Summary, look: Palette, still: Boolean) {
    val list = s.genres.take(5)
    val top = (list.maxOfOrNull { it.second } ?: 1L).coerceAtLeast(1L)
    val t = timeline(3_200, still) { list.indices.forEach { at(350 + it * 320, if (it == 0) Cue.CLICK else Cue.TICK) } }
    StoryLayout(heading = { room -> Heading("The genres you played most", t, room.k) }) { room ->
        val k = room.k
        val rowH = maxHeight / list.size.coerceAtLeast(1)
        val nameW = maxWidth - 34.dp * k
        Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.SpaceEvenly) {
            list.forEachIndexed { i, (genre, mins) ->
                val v = step(t, 350 + i * 320, 700)
                val lead = i == 0
                Column(
                    Modifier.fillMaxWidth().graphicsLayer {
                        alpha = v
                        translationX = -(1f - v) * size.width * 0.5f
                    },
                ) {
                    Row(verticalAlignment = Alignment.Bottom) {
                        Text("${i + 1}", style = type(20.sp * k, FontWeight.SemiBold, if (lead) look.accent else Soft), modifier = Modifier.width(34.dp * k).padding(bottom = 8.dp * k))
                        // A long name is set smaller rather than cut short.
                        val size = fitted(genre, FontWeight.Bold, nameW, rowH * 0.5f, cap = (if (lead) 78.sp else 52.sp) * k, floor = 24f)
                        Text(genre, style = type(size, FontWeight.Bold, if (lead) look.accent else Color.White), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    Spacer(Modifier.height(8.dp * k))
                    Row(Modifier.padding(start = 34.dp * k), verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.weight(1f).height(6.dp * k)) {
                            Box(Modifier.fillMaxHeight().fillMaxWidth(mins.toFloat() / top * step(t, 450 + i * 320, 900)).clip(CircleShape).background(if (lead) look.accent else Color.White.copy(alpha = 0.55f)))
                        }
                        Spacer(Modifier.width(12.dp * k))
                        Text(Tr.f("{0} min", "%,d".format(mins)), style = type(14.sp * k, FontWeight.Medium, Soft), maxLines = 1)
                    }
                }
            }
        }
    }
}

// ---- 6. The top artist, revealed ---------------------------------------------

@Composable
internal fun TopArtistSlide(s: Wrapped.Summary, look: Palette, still: Boolean) {
    val top = s.topArtists.firstOrNull() ?: return
    // A name or two from further down goes by before the first is shown.
    val teasers = s.topArtists.drop(1).take(2).mapIndexed { i, e -> i + 2 to e }.reversed()
    val reveal = 500 + teasers.size * 850
    val t = timeline(reveal + 2_400, still) {
        teasers.indices.forEach { at(500 + it * 850, Cue.TICK) }
        // The photo lands with a thud, its specks scatter, the name comes up.
        at(reveal, Cue.THUD)
        at(reveal + 250, Cue.SPARKLE)
        at(reveal + 500, Cue.TICK)
    }
    val orbit = loop(16_000, still)
    StoryLayout(
        heading = { room -> Heading("The artist you played most", t, room.k) },
        foot = { room ->
            val k = room.k
            Text(
                top.title, style = type(fitted(top.title, FontWeight.Bold, room.width, cap = 56.sp * k, floor = 32f), FontWeight.Bold),
                maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.rise(step(t, reveal + 500, 700)),
            )
            Spacer(Modifier.height(6.dp * k))
            Text("${minutes(top.minutes)} · ${plays(top.plays)}", style = type(18.sp * k, FontWeight.Medium, Soft), modifier = Modifier.rise(step(t, reveal + 800, 700)))
        },
    ) { room ->
        val k = room.k
        val side = minOf(maxWidth * 1.02f, maxHeight)
        teasers.forEachIndexed { i, (rank, e) ->
            val at = 500 + i * 850
            val a = step(t, at, 250) * (1f - step(t, at + 600, 250))
            if (a > 0f) {
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    modifier = Modifier.graphicsLayer { alpha = a; translationX = (1f - a) * 16.dp.toPx() * if (t > at + 600) -1 else 1 },
                ) {
                    Text("#$rank", style = type(72.sp * k, FontWeight.ExtraBold, look.accent))
                    Text(e.title, style = type(34.sp * k, FontWeight.SemiBold, Color.White.copy(alpha = 0.85f)), maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
        val photo = step(t, reveal, 800, Overshoot)
        val ring = step(t, reveal + 150, 1_100)
        Box(Modifier.size(side), contentAlignment = Alignment.Center) {
            Canvas(Modifier.fillMaxSize()) {
                val w = 1.5.dp.toPx()
                val r = size.minDimension / 2f - w
                if (ring > 0f) {
                    drawCircle(Brush.radialGradient(listOf(look.accent.copy(alpha = 0.28f * ring), Color.Transparent), center, r), r, center)
                    drawArc(Color.White.copy(alpha = 0.5f), orbit * 360f - 90f, 300f * ring, false, Offset(center.x - r, center.y - r), Size(r * 2, r * 2), style = Stroke(w, cap = StrokeCap.Round))
                    val r2 = r * 0.95f
                    drawArc(look.accent.copy(alpha = 0.6f), -orbit * 540f + 40f, 120f * ring, false, Offset(center.x - r2, center.y - r2), Size(r2 * 2, r2 * 2), style = Stroke(w, cap = StrokeCap.Round))
                }
            }
            ArtTile(
                hiRes(top.thumbnailUrl), top.title,
                Modifier.fillMaxSize(0.88f).graphicsLayer {
                    alpha = step(t, reveal, 300)
                    val z = 0.6f + 0.4f * photo
                    scaleX = z
                    scaleY = z
                },
                CircleShape,
            )
            Canvas(Modifier.fillMaxSize()) {
                burst(Offset(center.x, size.height * 0.8f), size.minDimension * 0.62f, (t - reveal - 250f) / 1_500f, listOf(look.accent, Color.White, look.glow), 11)
            }
        }
    }
}

// ---- 7. The top artists, 9. more songs, 10. the albums -------------------------

@Composable
internal fun TopArtistsSlide(s: Wrapped.Summary, look: Palette, still: Boolean) {
    val items = s.topArtists.take(5).map { Rank(it.title, "${minutes(it.minutes)} · ${plays(it.plays)}", it.thumbnailUrl) }
    RankSlide("Your top artists", items, 1, round = true, lead = true, look, still, Tr.f("{0} artists in all.", "%,d".format(s.artists)))
}

@Composable
internal fun MoreSongsSlide(s: Wrapped.Summary, look: Palette, still: Boolean) {
    val items = s.topSongs.drop(1).take(4).map { Rank(it.title, "${it.subtitle} · ${plays(it.plays)}", it.thumbnailUrl) }
    RankSlide("More songs you kept playing", items, 2, round = false, lead = false, look, still, Tr.f("{0} songs in all.", "%,d".format(s.songs)))
}

@Composable
internal fun AlbumsSlide(s: Wrapped.Summary, look: Palette, still: Boolean) {
    val items = s.topAlbums.take(5).map { Rank(it.title, "${it.subtitle} · ${plays(it.plays)}", it.thumbnailUrl) }
    RankSlide("Your top albums", items, 1, round = false, lead = true, look, still, null)
}

private class Rank(val title: String, val line: String?, val image: String?)

/** When row [i] of a ranked list comes in. */
private fun rowAt(i: Int) = 250 + i * 170

/**
 * A ranked list over the page's whole height: each row as tall as its share of the room,
 * its picture sized to the row, the first (with [lead]) taller still and its number in the
 * accent; each row comes in after the one above with a tick, the first with a click.
 */
@Composable
private fun RankSlide(title: String, items: List<Rank>, firstRank: Int, round: Boolean, lead: Boolean, look: Palette, still: Boolean, foot: String?) {
    val t = timeline(2_600, still) {
        items.indices.forEach { at(rowAt(it), if (it == 0) Cue.CLICK else Cue.TICK) }
        if (foot != null) at(rowAt(items.size) + 200, Cue.TICK)
    }
    StoryLayout(
        heading = { room -> Heading(title, t, room.k) },
        foot = { room -> if (foot != null) Text(foot, style = type(17.sp * room.k, FontWeight.Medium, Soft), modifier = Modifier.rise(step(t, rowAt(items.size) + 200, 600))) },
    ) { room ->
        val k = room.k
        Column(Modifier.fillMaxSize()) {
            items.forEachIndexed { i, item ->
                val big = lead && i == 0
                val v = step(t, rowAt(i), 650)
                BoxWithConstraints(
                    Modifier.weight(if (big) 1.6f else 1f).fillMaxWidth().graphicsLayer {
                        alpha = v
                        translationX = (1f - v) * 32.dp.toPx()
                    },
                    contentAlignment = Alignment.CenterStart,
                ) {
                    val art = minOf(maxHeight * 0.84f, maxWidth * (if (big) 0.42f else 0.3f))
                    val shape = if (round) CircleShape else RoundedCornerShape(art * 0.08f)
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            "${firstRank + i}",
                            style = type(if (big) 40.sp * k else 26.sp * k, FontWeight.SemiBold, if (big) look.accent else Color.White),
                            modifier = Modifier.widthIn(min = 44.dp * k),
                        )
                        ArtTile(hiRes(item.image), item.title, Modifier.size(art).shadow(if (round) 0.dp else 10.dp, shape), shape)
                        Spacer(Modifier.width(16.dp * k))
                        Column(Modifier.weight(1f)) {
                            Text(item.title, style = type(if (big) 30.sp * k else 22.sp * k, if (big) FontWeight.Bold else FontWeight.SemiBold), maxLines = 2, overflow = TextOverflow.Ellipsis)
                            if (!item.line.isNullOrBlank()) {
                                Spacer(Modifier.height(3.dp * k))
                                Text(item.line, style = type(15.sp * k, FontWeight.Normal, Soft), maxLines = if (big) 2 else 1, overflow = TextOverflow.Ellipsis)
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---- 8. The song, revealed ---------------------------------------------------

@Composable
internal fun TopSongSlide(s: Wrapped.Summary, look: Palette, still: Boolean) {
    val song = s.topSongs.firstOrNull() ?: return
    val flipAt = 2_300
    val t = timeline(flipAt + 2_200, still) {
        // The card turns over with a quick rise into a click.
        at(flipAt, Cue.RISE)
        at(flipAt + 500, Cue.TICK)
    }
    val wobble = loop(1_100, still || t >= flipAt, 0f)
    val orbit = loop(20_000, still)
    val flip = step(t, flipAt, 750)
    val after = step(t, flipAt + 400, 1_000)
    StoryLayout(
        heading = { room -> Heading("The song you played most", t, room.k) },
        foot = { room ->
            val k = room.k
            Text(
                song.title, style = type(fitted(song.title, FontWeight.Bold, room.width, cap = 50.sp * k, floor = 30f), FontWeight.Bold),
                maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.rise(step(t, flipAt + 500, 700)),
            )
            Spacer(Modifier.height(4.dp * k))
            Text(song.subtitle, style = type(20.sp * k, FontWeight.Medium, look.accent), maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.rise(step(t, flipAt + 700, 700)))
            Spacer(Modifier.height(4.dp * k))
            Text(
                if (song.plays == 1) Tr.t("Played once") else Tr.f("Played {0} times", song.plays),
                style = type(17.sp * k, FontWeight.Medium, Soft),
                modifier = Modifier.rise(step(t, flipAt + 900, 700)),
            )
        },
    ) { room ->
        val k = room.k
        val side = minOf(maxWidth * 1.04f, maxHeight)
        Box(Modifier.size(side), contentAlignment = Alignment.Center) {
            // A glow and two thin rings once the cover's shown.
            Canvas(Modifier.fillMaxSize()) {
                if (after <= 0f) return@Canvas
                drawCircle(Brush.radialGradient(listOf(look.accent.copy(alpha = 0.32f * after), Color.Transparent), center, size.minDimension * 0.55f), size.minDimension * 0.55f, center)
                val w = 1.5.dp.toPx()
                listOf(0.48f to 1f, 0.5f to -0.7f).forEachIndexed { i, (f, speed) ->
                    val r = size.minDimension * f * (0.92f + 0.08f * after)
                    drawArc(look.accent.copy(alpha = 0.5f * after), orbit * 360f * speed + i * 160f, if (i == 0) 250f else 150f, false, Offset(center.x - r, center.y - r), Size(r * 2, r * 2), style = Stroke(w, cap = StrokeCap.Round))
                }
            }
            val angle = 180f * flip
            val corner = RoundedCornerShape(14.dp * k)
            Box(
                Modifier.fillMaxSize(0.86f).graphicsLayer {
                    rotationY = angle
                    cameraDistance = 14f * density
                    rotationZ = if (t < flipAt) sin(wobble * 2f * PI.toFloat()) * 5f else 0f
                    val z = if (t < flipAt) 1f + 0.03f * sin(wobble * 4f * PI.toFloat()) else 1f
                    scaleX = z
                    scaleY = z
                    alpha = step(t, 150, 450)
                },
            ) {
                if (angle < 90f) {
                    Box(
                        Modifier.fillMaxSize().clip(corner).background(Color.White.copy(alpha = 0.14f)).border(1.dp, Color.White.copy(alpha = 0.2f), corner),
                        contentAlignment = Alignment.Center,
                    ) { Text("?", style = type(120.sp * k, FontWeight.Bold, Color.White.copy(alpha = 0.85f))) }
                } else {
                    ArtTile(
                        hiRes(song.thumbnailUrl), song.title,
                        Modifier.fillMaxSize().graphicsLayer { rotationY = 180f }.shadow(28.dp, corner),
                        corner,
                    )
                }
            }
        }
    }
}

// ---- The end: the whole year on one page -------------------------------------

/**
 * The year on one full page: the title, a collage of the top artist's photo and the top
 * songs' covers, the five artists and five songs, the minutes, the kind of listener and the
 * top genre, and at the foot Play, Shuffle and Share (left out of the shared picture).
 */
@Composable
internal fun SummarySlide(title: String, s: Wrapped.Summary, look: Palette, still: Boolean, onPlay: () -> Unit, onShuffle: () -> Unit, onShare: () -> Unit, onAgain: () -> Unit) {
    val sharing = LocalStoryMode.current.sharing
    val rows = maxOf(s.topArtists.size, s.topSongs.size).coerceAtMost(5)
    val t = timeline(2_000, still) {
        at(100, Cue.CLICK)
        each(450, 70, rows)
        count(800, 900, notches = 12)
        if (!sharing) at(1_200, Cue.TICK)
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val room = Room(maxWidth, maxHeight)
        val k = room.k
        Column(Modifier.fillMaxSize()) {
            Text(Tr.f("Your {0} Wrapped", title), style = type(36.sp * k), maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.rise(step(t, 0, 600)))
            Spacer(Modifier.height(16.dp * k))
            // The collage: the top artist's photo, and the top songs' covers beside it.
            BoxWithConstraints(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                val gap = 8.dp * k
                val h = minOf(maxHeight, maxWidth * 0.95f)
                val corner = RoundedCornerShape(18.dp * k)
                val artist = s.topArtists.firstOrNull()
                val covers = s.topSongs.take(4)
                Row(
                    Modifier.fillMaxWidth().height(h).graphicsLayer {
                        val v = step(t, 100, 800)
                        alpha = v
                        scaleX = 0.94f + 0.06f * v
                        scaleY = 0.94f + 0.06f * v
                    },
                    horizontalArrangement = Arrangement.spacedBy(gap),
                ) {
                    Box(Modifier.weight(1f).fillMaxHeight().shadow(18.dp, corner).clip(corner)) {
                        ArtTile(hiRes(artist?.thumbnailUrl ?: s.covers.firstOrNull()), artist?.title ?: title, Modifier.matchParentSize(), RoundedCornerShape(0.dp))
                        if (artist != null) {
                            Box(Modifier.matchParentSize().background(Brush.verticalGradient(0.5f to Color.Transparent, 1f to Color.Black.copy(alpha = 0.7f))))
                            Column(Modifier.align(Alignment.BottomStart).padding(14.dp * k)) {
                                Text(Tr.t("Top artist"), style = type(13.sp * k, FontWeight.Medium, Soft))
                                Text(artist.title, style = type(22.sp * k, FontWeight.Bold), maxLines = 2, overflow = TextOverflow.Ellipsis)
                            }
                        }
                    }
                    if (covers.isNotEmpty()) {
                        Column(Modifier.weight(1f).fillMaxHeight(), verticalArrangement = Arrangement.spacedBy(gap)) {
                            covers.chunked(2).forEach { pair ->
                                Row(Modifier.weight(1f).fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap)) {
                                    pair.forEach { song -> ArtTile(hiRes(song.thumbnailUrl), song.title, Modifier.weight(1f).fillMaxHeight(), RoundedCornerShape(12.dp * k)) }
                                }
                            }
                        }
                    }
                }
            }
            Spacer(Modifier.height(20.dp * k))
            Row(Modifier.fillMaxWidth()) {
                SummaryList("Top artists", s.topArtists.map { it.title }, look, k, t, Modifier.weight(1f))
                Spacer(Modifier.width(16.dp * k))
                SummaryList("Top songs", s.topSongs.map { it.title }, look, k, t, Modifier.weight(1f))
            }
            Spacer(Modifier.height(18.dp * k))
            Box(Modifier.fillMaxWidth().height(1.dp).background(Color.White.copy(alpha = 0.16f)))
            Spacer(Modifier.height(14.dp * k))
            Row(Modifier.fillMaxWidth().rise(step(t, 700, 700))) {
                Stat(Tr.t("Minutes"), "%,d".format((s.minutes * step(t, 800, 900)).toLong()), look.accent, k, Modifier.weight(1f))
                Stat(Tr.t("Listener"), s.clock.title, Color.White, k, Modifier.weight(1.2f))
                s.genres.firstOrNull()?.let { Stat(Tr.t("Top genre"), it.first, Color.White, k, Modifier.weight(1.1f)) }
            }
            if (!sharing) {
                Spacer(Modifier.height(20.dp * k))
                // Buttons take their own taps (and the gaps between them), so the story doesn't turn.
                Row(
                    Modifier.fillMaxWidth().rise(step(t, 1_200, 700)).pointerInput(Unit) { detectTapGestures { } },
                    horizontalArrangement = Arrangement.spacedBy(8.dp * k),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Pill("Play", ImageVector.vectorResource(AppIcons.PlayArrow), filled = true, look, k, onPlay, Modifier.weight(1f))
                    Pill("Shuffle", ImageVector.vectorResource(AppIcons.Shuffle), filled = false, look, k, onShuffle, Modifier.weight(1.1f))
                    Pill("Share", ImageVector.vectorResource(AppIcons.Share), filled = false, look, k, onShare, Modifier.weight(1f))
                }
                Text(
                    "Watch again",
                    style = type(16.sp * k, FontWeight.Medium, Soft),
                    modifier = Modifier.padding(top = 6.dp * k).rise(step(t, 1_200, 700)).clip(CircleShape).clickable(onClick = onAgain).padding(horizontal = 4.dp, vertical = 10.dp * k),
                )
            }
        }
    }
}

@Composable
private fun Stat(label: String, value: String, color: Color, k: Float, modifier: Modifier) {
    BoxWithConstraints(modifier.padding(end = 8.dp * k)) {
        // A long word ("Sunset chaser") is set a little smaller rather than cut short.
        val size = fitted(value, FontWeight.Bold, maxWidth, cap = 24.sp * k, floor = 15f)
        Column {
            Text(label, style = type(14.sp * k, FontWeight.Medium, Soft), maxLines = 1)
            Text(value, style = type(size, FontWeight.Bold, color), maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 2.dp * k))
        }
    }
}

@Composable
private fun SummaryList(label: String, names: List<String>, look: Palette, k: Float, t: Float, modifier: Modifier) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(7.dp * k)) {
        Text(label, style = type(14.sp * k, FontWeight.Medium, Soft), modifier = Modifier.rise(step(t, 400, 600)))
        names.take(5).forEachIndexed { i, name ->
            Row(Modifier.rise(step(t, 450 + i * 70, 600))) {
                Text("${i + 1}", style = type(17.sp * k, FontWeight.Bold, if (i == 0) look.accent else Soft), modifier = Modifier.widthIn(min = 22.dp * k))
                Text(name, style = type(17.sp * k, FontWeight.SemiBold), maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

@Composable
private fun Pill(text: String, icon: ImageVector?, filled: Boolean, look: Palette, k: Float, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val ink = if (filled) look.bottom else Color.White
    Row(
        modifier
            .clip(CircleShape)
            .then(if (filled) Modifier.background(Color.White) else Modifier.border(1.dp, Color.White.copy(alpha = 0.4f), CircleShape))
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp * k, vertical = 13.dp * k),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        if (icon != null) {
            Icon(icon, null, tint = ink, modifier = Modifier.size(20.dp * k))
            Spacer(Modifier.width(6.dp))
        }
        Text(text, style = type(16.sp * k, FontWeight.SemiBold, ink), maxLines = 1)
    }
}
