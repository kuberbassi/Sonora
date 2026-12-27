package com.sonora.ui.player

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.CircularProgressIndicator
import com.sonora.ui.theme.Icon
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ButtonDefaults
import com.sonora.ui.theme.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathMeasure
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.clickable
import androidx.compose.ui.unit.sp
import com.sonora.data.NerdStats
import com.sonora.playback.AudioFormatInfo
import java.util.Locale
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.vectorResource
import com.sonora.ui.theme.AppIcons

@Composable
internal fun SourceQualityBadge(mediaId: String, format: AudioFormatInfo?, onClick: () -> Unit, modifier: Modifier = Modifier) {
    // Another of the person's devices playing (Connect): how it sounds there, not here.
    val remote by com.sonora.data.connect.Connect.controlling.collectAsState()
    remote?.let { device -> RemoteQualityBadge(device.state?.quality, modifier); return }
    // While two songs blend, "Mixing" stands where the quality is, then gives way to it again.
    // Only whether a blend is on: its progress changes a hundred times a second, and read
    // here it composed the badge again on every one of them.
    val mixState = com.sonora.playback.MixState.now.collectAsState()
    val mixingNow by remember { androidx.compose.runtime.derivedStateOf { mixState.value != null } }
    var transition by remember { androidx.compose.runtime.mutableStateOf(false) }
    androidx.compose.animation.Crossfade(mixingNow, animationSpec = tween(450), label = "mixBadge") { mixing ->
        if (mixing) MixBadge(modifier, onClick = { transition = true }) else QualityBadge(mediaId, format, onClick, modifier)
    }
    if (transition) AutomixSheet(onDismiss = { transition = false })
}

/**
 * "Mixing" with a beam of light running across it, faster and brighter the
 * nearer the next song is to taking over, so the label itself shows the songs
 * moving into each other.
 */
@Composable
private fun MixBadge(modifier: Modifier, onClick: () -> Unit) {
    // The blend as it was last seen, kept through the fade out once it has ended. Its progress
    // is read only by the beam (each frame, and while drawing); composing reads only the label,
    // which changes once a blend rather than a hundred times a second.
    val mixState = com.sonora.playback.MixState.now.collectAsState()
    val lastMix = remember { arrayOf(mixState.value ?: com.sonora.playback.MixState.Mix("Mixing", 0f)) }
    val shown = remember { androidx.compose.runtime.derivedStateOf { mixState.value?.also { lastMix[0] = it } ?: lastMix[0] } }
    val label by remember { androidx.compose.runtime.derivedStateOf { shown.value.label } }
    val colors = MaterialTheme.colorScheme
    // The system's "Remove animations" holds the beam still too.
    val still = com.sonora.data.settings.AppSettings.ui.collectAsState().value.reduceAnimation ||
        !android.animation.ValueAnimator.areAnimatorsEnabled()
    // The beam's place, moved on each frame by a speed that rises with the blend.
    val beam = remember { androidx.compose.runtime.mutableFloatStateOf(-0.2f) }
    androidx.compose.runtime.LaunchedEffect(still) {
        if (still) return@LaunchedEffect
        var last = 0L
        while (true) {
            androidx.compose.runtime.withFrameNanos { now ->
                if (last != 0L) {
                    val p = shown.value.progress
                    // Slow as the next song starts coming in, racing as it takes over.
                    val sweepsPerSecond = 0.5f + 3.6f * p * p
                    beam.floatValue = ((beam.floatValue + 0.2f + sweepsPerSecond * (now - last) / 1e9f * 1.4f) % 1.4f) - 0.2f
                }
                last = now
            }
        }
    }
    androidx.compose.foundation.layout.Row(
        modifier.widthIn(max = 280.dp).fillMaxWidth().heightIn(min = 40.dp)
            .clickable(onClick = onClick)
            .semantics { contentDescription = com.sonora.i18n.Tr.f("{0}: blending into the next song. Open the transition", label) },
        horizontalArrangement = androidx.compose.foundation.layout.Arrangement.Center,
        verticalAlignment = androidx.compose.ui.Alignment.CenterVertically,
    ) {
        Icon(ImageVector.vectorResource(AppIcons.AutoAwesome), null, Modifier.size(16.dp), tint = colors.primary)
        Spacer(Modifier.width(6.dp))
        Text(label, style = MaterialTheme.typography.labelLarge, color = colors.onSurfaceVariant,
            fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold, letterSpacing = 0.6.sp,
            modifier = Modifier.graphicsLayer { compositingStrategy = androidx.compose.ui.graphics.CompositingStrategy.Offscreen }.drawWithCache {
                onDrawWithContent {
                    drawContent()
                    if (still) return@onDrawWithContent
                    val x = beam.floatValue * size.width
                    // Narrower and keener as it speeds up.
                    val half = size.width * (0.26f - 0.1f * shown.value.progress)
                    // The light, in the accent at its edges and white at its heart, over the letters only.
                    drawRect(androidx.compose.ui.graphics.Brush.horizontalGradient(
                        0f to colors.primary.copy(alpha = 0f),
                        0.3f to colors.primary.copy(alpha = 0.9f),
                        0.5f to colors.onSurface,
                        0.7f to colors.primary.copy(alpha = 0.9f),
                        1f to colors.primary.copy(alpha = 0f),
                        startX = x - half, endX = x + half),
                        blendMode = androidx.compose.ui.graphics.BlendMode.SrcAtop)
                }
            })
    }
}

@Composable
private fun RemoteQualityBadge(label: String?, modifier: Modifier) {
    if (label.isNullOrBlank()) return
    val lossless = label.contains("Lossless", ignoreCase = true)
    androidx.compose.foundation.layout.Row(
        modifier.widthIn(max = 280.dp).heightIn(min = 40.dp).padding(horizontal = 6.dp, vertical = 4.dp),
        verticalAlignment = androidx.compose.ui.Alignment.CenterVertically,
        horizontalArrangement = androidx.compose.foundation.layout.Arrangement.Center,
    ) {
        Icon(if (lossless) ImageVector.vectorResource(AppIcons.GraphicEq) else ImageVector.vectorResource(AppIcons.HighQuality),
            null, Modifier.size(16.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.width(5.dp))
        Text(label, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun QualityBadge(mediaId: String, format: AudioFormatInfo?, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val reported by NerdStats.playbackSource.collectAsState()
    val upgrading by NerdStats.upgrading.collectAsState()
    val isLive = com.sonora.data.innertube.StreamResolver.isLiveStream(mediaId) ||
        com.sonora.data.radio.Radio.isRadio(mediaId)
    val source = reported?.takeIf { it.mediaId == mediaId }
    val label = qualityStatusLabel(source, if (source != null) format else null, upgrading == mediaId && !isLive)
    val colors = MaterialTheme.colorScheme
    val ui by com.sonora.data.settings.AppSettings.ui.collectAsState()
    val dolby = !isLive && source != null && com.sonora.playback.dolbyName(format) != null
    val lossless = !isLive && (isHighestQuality(source, format) || dolby)
    val phase = if (ui.reduceAnimation || !lossless) null else rememberInfiniteTransition(label = "quality light")
        .animateFloat(-0.15f, 1.15f, infiniteRepeatable(tween(2800, easing = LinearEasing)), label = "quality sweep")
    androidx.compose.foundation.layout.Box(
        modifier
            .heightIn(min = 40.dp)
            .clickable(onClick = onClick)
            .semantics { contentDescription = com.sonora.i18n.Tr.f("{0}. Open signal path", label) },
        contentAlignment = androidx.compose.ui.Alignment.Center,
    ) {
        val pillShape = androidx.compose.foundation.shape.RoundedCornerShape(6.dp)
        val pillBg = if (lossless) colors.onSurface.copy(alpha = 0.14f) else colors.onSurface.copy(alpha = 0.08f)
        val pillBorder = colors.onSurface.copy(alpha = if (lossless) 0.32f else 0.22f)
        androidx.compose.foundation.layout.Row(
            Modifier
                .widthIn(max = 220.dp)
                .graphicsLayer { clip = true; shape = pillShape }
                .drawWithCache {
                    val cr = CornerRadius(6.dp.toPx(), 6.dp.toPx())
                    onDrawBehind {
                        drawRoundRect(pillBg, cornerRadius = cr)
                        drawRoundRect(pillBorder, cornerRadius = cr, style = androidx.compose.ui.graphics.drawscope.Stroke(1.dp.toPx()))
                    }
                }
                .padding(horizontal = 8.dp, vertical = 4.dp),
            verticalAlignment = androidx.compose.ui.Alignment.CenterVertically,
            horizontalArrangement = androidx.compose.foundation.layout.Arrangement.Center,
        ) {
            if (upgrading == mediaId && !isLive) {
                UpgradingLabel()
            } else {
                if (lossless) {
                    Icon(
                        ImageVector.vectorResource(if (dolby) AppIcons.Dolby else AppIcons.GraphicEq),
                        null,
                        Modifier.size(if (dolby) 14.dp else 12.dp),
                        tint = colors.onSurface,
                    )
                    Spacer(Modifier.width(4.dp))
                }
                Text(
                    label.uppercase(Locale.ROOT),
                    style = MaterialTheme.typography.labelSmall.copy(
                        fontSize = 10.sp,
                        fontWeight = androidx.compose.ui.text.font.FontWeight.Bold,
                        letterSpacing = 0.65.sp,
                        lineHeight = 10.sp,
                    ),
                    color = colors.onSurface,
                    textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                    modifier = Modifier
                        .graphicsLayer { compositingStrategy = androidx.compose.ui.graphics.CompositingStrategy.Offscreen }
                        .drawWithCache {
                            onDrawWithContent {
                                drawContent()
                                phase?.value?.let { progress ->
                                    val x = progress * size.width
                                    val half = 9.dp.toPx()
                                    drawRect(
                                        androidx.compose.ui.graphics.Brush.horizontalGradient(
                                            0f to colors.onSurface.copy(alpha = 0f),
                                            0.5f to colors.onSurface.copy(alpha = 0.85f),
                                            1f to colors.onSurface.copy(alpha = 0f),
                                            startX = x - half,
                                            endX = x + half,
                                        ),
                                        blendMode = androidx.compose.ui.graphics.BlendMode.SrcAtop,
                                    )
                                }
                            }
                        },
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/**
 * "Upgrading" on its own while the better stream is fetched, lit by the same
 * light sweep the lossless label wears, at a brisker pace (1100 ms against
 * its 2800), so the wait itself is what the badge shows.
 */
@Composable
private fun UpgradingLabel() {
    val colors = MaterialTheme.colorScheme
    val still = com.sonora.data.settings.AppSettings.ui.collectAsState().value.reduceAnimation
    val phase = if (still) null else rememberInfiniteTransition(label = "upgrading light")
        .animateFloat(-0.15f, 1.15f, infiniteRepeatable(tween(1100, easing = LinearEasing)), label = "upgrading sweep")
    Text("UPGRADING", style = MaterialTheme.typography.labelSmall.copy(
            fontSize = 10.sp,
            fontWeight = androidx.compose.ui.text.font.FontWeight.Bold,
            letterSpacing = 0.65.sp,
            lineHeight = 10.sp,
        ),
        color = colors.onSurface,
        textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        modifier = Modifier.graphicsLayer { compositingStrategy = androidx.compose.ui.graphics.CompositingStrategy.Offscreen }.drawWithCache {
            onDrawWithContent {
                drawContent()
                phase?.value?.let { progress ->
                    val x = progress * size.width
                    val half = 9.dp.toPx()
                    drawRect(androidx.compose.ui.graphics.Brush.horizontalGradient(
                        0f to colors.onSurface.copy(alpha = 0f),
                        0.5f to colors.onSurface.copy(alpha = 0.85f),
                        1f to colors.onSurface.copy(alpha = 0f),
                        startX = x - half,
                        endX = x + half),
                        blendMode = androidx.compose.ui.graphics.BlendMode.SrcAtop)
                }
            }
        },
        maxLines = 1, overflow = TextOverflow.Ellipsis)
}

internal fun qualityStatusLabel(source: NerdStats.Source?, format: AudioFormatInfo?, upgrading: Boolean): String {
    if (source == null || source.provider.startsWith("Checking highest")) return if (upgrading) "Upgrading" else "Audio"
    com.sonora.playback.dolbyName(format)?.let { dolby ->
        val layout = when (format?.channels) { 6 -> "5.1"; 8 -> "7.1"; 10 -> "7.1.2"; 12 -> "7.1.4"; 16 -> "9.1.6"; else -> null }
        return listOfNotNull(dolby, layout).joinToString(" · ")
    }
    val lossless = isHighestQuality(source, format)
    val kbps = format?.bitrateKbps ?: source.kbps ?: 0
    return when {
        lossless && ((format?.bitDepth ?: 0) > 16 || (format?.sampleRateHz ?: 0) > 48000) -> "Hi-Res Lossless"
        lossless -> "Lossless"
        kbps >= 256 -> "HQ"
        else -> "Standard"
    }
}

/** A sample rate in Hz as "44.1 kHz" or "96 kHz", trimming a trailing ".0". */
private fun khzLabel(hz: Int): String =
    com.sonora.i18n.Tr.f("{0} kHz", String.format(Locale.ROOT, "%.1f", hz / 1000.0).removeSuffix(".0"))

/** Whether [source] is the best there is: lossless, rather than a lossy stream at any bitrate. */
internal fun isHighestQuality(source: NerdStats.Source?, format: AudioFormatInfo?): Boolean {
    if (source == null || source.provider.startsWith("Checking highest")) return false
    // Some streams (an add-on's DASH or HLS FLAC) name their codec in a way that
    // doesn't say FLAC; no lossy stream runs anywhere near this bitrate, though.
    if ((format?.bitrateKbps ?: 0) >= LOSSLESS_MIN_KBPS) return true
    val codec = format?.codec ?: return false
    return LOSSLESS_CODECS.any { codec.contains(it, ignoreCase = true) }
}

/** Above any lossy codec's top rate (AAC and Opus stop near 512 kbps for stereo). */
private const val LOSSLESS_MIN_KBPS = 700

private val LOSSLESS_CODECS = listOf("FLAC", "ALAC", "WAV", "AIFF", "DSD", "WavPack", "APE")

/**
 * A glowing beam that runs round a pill's border at an even pace: a soft
 * halo in [color], blurred like real light, a bright core that fades into a
 * long tail, and a faint lit rim all the way round. With [still], just the
 * lit rim.
 */
internal fun Modifier.lightBeam(on: Boolean, still: Boolean = false, color: Color = Color.White): Modifier = if (!on) this else composed {
    val phase = if (still) null else rememberInfiniteTransition(label = "beam")
        .animateFloat(0f, 1f, infiniteRepeatable(tween(3_200, easing = LinearEasing)), label = "beamPhase")
    drawWithCache {
        val inset = 0.75.dp.toPx()
        val outline = Path().apply {
            addRoundRect(RoundRect(inset, inset, size.width - inset, size.height - inset, CornerRadius(size.height / 2 - inset)))
        }
        val measure = PathMeasure().apply { setPath(outline, false) }
        val total = measure.length
        val beam = Path()
        val tail = total * 0.32f
        val argb = color.toArgb()
        val clear = color.copy(alpha = 0f).toArgb()
        val white = android.graphics.Color.WHITE
        fun stroke(width: Float, blur: Float = 0f) = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
            style = android.graphics.Paint.Style.STROKE
            strokeWidth = width
            strokeCap = android.graphics.Paint.Cap.ROUND
            strokeJoin = android.graphics.Paint.Join.ROUND
            if (blur > 0f) maskFilter = android.graphics.BlurMaskFilter(blur, android.graphics.BlurMaskFilter.Blur.NORMAL)
        }
        val rim = stroke(1.dp.toPx()).apply { this.color = color.copy(alpha = 0.28f).toArgb() }
        val halo = stroke(7.dp.toPx(), blur = 6.dp.toPx())
        val haze = stroke(3.dp.toPx(), blur = 2.dp.toPx())
        val core = stroke(1.6.dp.toPx())
        val spark = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
            this.color = white
            maskFilter = android.graphics.BlurMaskFilter(3.dp.toPx(), android.graphics.BlurMaskFilter.Blur.NORMAL)
        }
        val native = outline.asAndroidPath()
        onDrawWithContent {
            drawContent()
            drawIntoCanvas { canvas ->
                val c = canvas.nativeCanvas
                c.drawPath(native, rim)
                val p = phase?.value ?: return@drawIntoCanvas
                // The beam: from its tail to its head, one piece of the outline
                // (two when it runs across the outline's start).
                val head = p * total
                val from = head - tail
                beam.reset()
                if (from >= 0f) measure.getSegment(from, head, beam, true)
                else { measure.getSegment(from + total, total, beam, true); measure.getSegment(0f, head, beam, true) }
                val t = measure.getPosition(((from % total) + total) % total)
                val h = measure.getPosition(head.coerceAtMost(total - 0.01f))
                // Light grows from nothing at the tail to full at the head.
                fun shade(start: Int, end: Int) = android.graphics.LinearGradient(t.x, t.y, h.x, h.y, start, end, android.graphics.Shader.TileMode.CLAMP)
                halo.shader = shade(clear, argb)
                haze.shader = shade(clear, argb)
                core.shader = android.graphics.LinearGradient(t.x, t.y, h.x, h.y, intArrayOf(clear, argb, white), floatArrayOf(0f, 0.7f, 1f), android.graphics.Shader.TileMode.CLAMP)
                val path = beam.asAndroidPath()
                c.drawPath(path, halo)
                c.drawPath(path, haze)
                c.drawPath(path, core)
                c.drawCircle(h.x, h.y, 2.4.dp.toPx(), spark)
            }
        }
    }
}

internal fun sourceQualityLabel(source: NerdStats.Source?, format: AudioFormatInfo?): String {
    if (source == null) return "Resolving audio…"
    val provider = source.provider.removePrefix("YouTube · ")
    if (source.provider.startsWith("Checking highest")) return "Checking highest quality…"
    val codec = format?.codec
    val bits = format?.bitDepth ?: source.bits
    val rate = format?.sampleRateHz ?: source.sampleRate
    val quality = if (codec?.contains("FLAC", ignoreCase = true) == true) {
        listOfNotNull("FLAC", bits?.let { "$it-bit" }, rate?.let { khzLabel(it) }).joinToString(" · ")
    } else listOfNotNull(codec, (format?.bitrateKbps ?: source.kbps)?.let { com.sonora.i18n.Tr.f("{0} kbps", it) }).joinToString(" · ")
    return "$provider · ${quality.ifEmpty { "quality pending" }}"
}

/** Jumps to the next chorus; shown beside the source pill while one is still to come. */
@Composable
internal fun SkipToChorus(onClick: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    TextButton(
        onClick = onClick,
        modifier = Modifier.heightIn(min = 40.dp),
        shape = CircleShape,
        colors = ButtonDefaults.textButtonColors(
            containerColor = colors.surfaceContainerHigh.copy(alpha = 0.9f),
            contentColor = colors.onSurface,
        ),
        border = BorderStroke(1.dp, colors.outlineVariant.copy(alpha = 0.6f)),
        contentPadding = PaddingValues(horizontal = 14.dp, vertical = 8.dp),
    ) {
        Icon(ImageVector.vectorResource(AppIcons.FastForward), null, Modifier.size(16.dp))
        Spacer(Modifier.width(6.dp))
        Text("Skip to chorus", style = MaterialTheme.typography.labelMedium, maxLines = 1)
    }
}
