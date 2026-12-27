package com.sonora.playback

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.log10
import kotlin.math.sin
import kotlin.math.sqrt

/** Per-slice spectrum/onset analyzer (two Hann FFTs, 12 log bands, 3 damped macro springs). */
object AudioLevels {
    @Volatile var listening = false

    /** Measures only when an effect holds a listener and the app is visible. */
    val measuring: Boolean get() = listening && AppOnScreen.shown.value

    private var holders = 0

    @Synchronized
    fun hold() {
        holders++
        listening = true
    }

    @Synchronized
    fun release() {
        holders = (holders - 1).coerceAtLeast(0)
        listening = holders > 0
    }

    private const val SLICE_FRAMES = 1024
    private const val SLOTS = 256
    private const val READ_WINDOW_US = 700_000L
    private const val CONTINUITY_US = 25_000.0

    // Bands 0-2 use the 4096 bass FFT; band 3 takes max; rest use the 1024 main FFT.
    private const val FFT_MAIN = 1024
    private const val FFT_BASS = 4096
    private const val BANDS = 12
    private val EDGES = floatArrayOf(35f, 58f, 97f, 162f, 270f, 450f, 750f, 1250f, 2080f, 3470f, 5780f, 9630f, 16000f)
    private val TILT_DB = FloatArray(BANDS) { b -> (7.0 * log10((EDGES[b + 1] / EDGES[1]).toDouble())).toFloat() }
    private val KNEE_DB = floatArrayOf(6f, 4f, 3.5f, 3.5f, 2.5f, 2.5f, 2.5f, 2.5f, 2.5f, 2.5f, 2.5f, 2.5f)
    private val MACRO_W = arrayOf(
        floatArrayOf(1f, 1f, 0.8f, 0.6f),
        floatArrayOf(0.7f, 1f, 1f, 0.9f),
        floatArrayOf(1f, 0.9f, 0.7f, 0.5f),
    )
    private const val SILENCE_RMS = 0.00316f
    private const val BAND_SILENCE_DB = -60f
    private const val BAND_RELATIVE_DB = 55f
    private const val HIST = 5

    private val starts = LongArray(SLOTS)
    private val levels = FloatArray(SLOTS)
    private val basses = FloatArray(SLOTS)
    private val hits = FloatArray(SLOTS)
    private val dances = FloatArray(SLOTS)
    private val lows = FloatArray(SLOTS)
    private val mids = FloatArray(SLOTS)
    private val highs = FloatArray(SLOTS)
    private val tLows = FloatArray(SLOTS)
    private val tMids = FloatArray(SLOTS)
    private val tHighs = FloatArray(SLOTS)
    private val paces = FloatArray(SLOTS)
    private val epochs = IntArray(SLOTS)
    private var head = -1
    private var epoch = 0

    private val sliceBuf = FloatArray(SLICE_FRAMES)
    private val ring = FloatArray(FFT_BASS)
    private var ringPos = 0
    private var ringFill = 0
    private var sum = 0.0
    private var count = 0
    private var rate = 0
    // Kept as Double to avoid integer-ms drift across 44.1 kHz slices (~23.22 ms).
    private var sliceStartUs = 0.0

    private val fftMain = Fft(FFT_MAIN)
    private val fftBass = Fft(FFT_BASS)
    private val mainBins = IntArray(BANDS * 2)
    private val bassBins = IntArray(BANDS * 2)
    private val dbHist = Array(BANDS) { FloatArray(HIST) { -100f } }
    private var histIdx = 0

    private val bandDb = FloatArray(BANDS)
    private val bandN = FloatArray(BANDS)
    private val floorDb = FloatArray(BANDS) { -60f }
    private val avgDb = FloatArray(BANDS)
    private val avgInit = BooleanArray(BANDS)
    private val onsetEnv = FloatArray(BANDS)
    private val macroOut = FloatArray(3)
    private val springX = FloatArray(3)
    private val springV = FloatArray(3)
    private val targetSm = FloatArray(3)
    private var sens = 1f
    private var paceSm = 0f

    /** Snapshot for visualizers (`tLow`/`tMid`/`tHigh` let frame-rate readers smooth directly). */
    data class Level(
        val level: Float,
        val bass: Float,
        val hit: Float,
        val dance: Float = 0f,
        val low: Float = 0f,
        val mid: Float = 0f,
        val high: Float = 0f,
        val pace: Float = 0f,
        val tLow: Float = 0f,
        val tMid: Float = 0f,
        val tHigh: Float = 0f,
    )

    inline fun measure(startPositionUs: Long, frames: Int, channels: Int, sampleRate: Int, sample: (Int) -> Float) {
        if (!measuring || channels <= 0 || sampleRate <= 0 || frames <= 0) return
        begin(startPositionUs, sampleRate)
        for (f in 0 until frames) {
            var mono = 0f
            for (c in 0 until channels) mono += sample(f * channels + c)
            mono /= channels
            add(mono, sampleRate)
        }
    }

    @PublishedApi
    internal fun begin(startPositionUs: Long, sampleRate: Int) {
        if (sampleRate != rate) {
            rate = sampleRate
            buildBins(FFT_MAIN, mainBins)
            buildBins(FFT_BASS, bassBins)
        }
        if (count == 0) {
            sliceStartUs = startPositionUs.toDouble()
            return
        }
        val expected = sliceStartUs + count * 1_000_000.0 / sampleRate
        if (abs(startPositionUs - expected) > CONTINUITY_US) {
            sum = 0.0
            count = 0
            ringFill = 0
            for (h in dbHist) h.fill(-100f)
            sliceStartUs = startPositionUs.toDouble()
        }
    }

    private fun buildBins(nfft: Int, out: IntArray) {
        val binHz = rate.toFloat() / nfft
        for (b in 0 until BANDS) {
            val lo = Math.round(EDGES[b] / binHz).coerceIn(1, nfft / 2)
            val hi = Math.round(EDGES[b + 1] / binHz).coerceIn(lo, nfft / 2)
            out[b * 2] = lo
            out[b * 2 + 1] = hi
        }
    }

    @PublishedApi
    internal fun add(mono: Float, sampleRate: Int) {
        sliceBuf[count] = mono
        ring[ringPos] = mono
        ringPos = (ringPos + 1) % FFT_BASS
        if (ringFill < FFT_BASS) ringFill++
        sum += mono * mono
        count++
        if (count >= SLICE_FRAMES) {
            push(sliceStartUs.toLong(), sqrt(sum / count).toFloat())
            sliceStartUs += count * 1_000_000.0 / sampleRate
            sum = 0.0
            count = 0
        }
    }

    private fun bandMean(mags: FloatArray, bins: IntArray, b: Int): Float {
        val lo = bins[b * 2]
        val hi = bins[b * 2 + 1]
        var s = 0f
        for (k in lo..hi) s += mags[k]
        return s / (hi - lo + 1)
    }

    @Synchronized
    private fun push(startUs: Long, level: Float) {
        val dt = SLICE_FRAMES.toFloat() / rate
        fftMain.run(sliceBuf, 0)
        val haveBass = ringFill >= FFT_BASS
        if (haveBass) fftBass.run(ring, ringPos)

        // 4/N compensates Hann window coherent gain.
        var maxDb = Float.NEGATIVE_INFINITY
        for (b in 0 until BANDS) {
            val main = bandMean(fftMain.mags, mainBins, b) * (4f / FFT_MAIN)
            val m = when {
                b <= 2 && haveBass -> bandMean(fftBass.mags, bassBins, b) * (4f / FFT_BASS)
                b == 3 && haveBass -> maxOf(main, bandMean(fftBass.mags, bassBins, b) * (4f / FFT_BASS))
                else -> main
            }
            val db = 20f * log10(m + 1e-7f) + TILT_DB[b]
            bandDb[b] = db
            if (db > maxDb) maxDb = db
        }

        // Freeze floor/average trackers during silence so noise floor isn't learned as music.
        if (level >= SILENCE_RMS) {
            val alpha = 1f - exp(-dt / 2.5f)
            for (b in 0 until BANDS) {
                val db = bandDb[b]
                if (db < BAND_SILENCE_DB) continue
                floorDb[b] = if (db < floorDb[b]) maxOf(db, -78f) else minOf(floorDb[b] + 0.5f * dt, db)
                if (!avgInit[b]) {
                    avgDb[b] = db
                    avgInit[b] = true
                } else {
                    avgDb[b] += (db - avgDb[b]) * alpha
                }
            }
        }

        for (b in 0 until BANDS) {
            val db = bandDb[b]
            val silent = db < BAND_SILENCE_DB || db < maxDb - BAND_RELATIVE_DB
            bandN[b] = if (silent || !avgInit[b]) 0f else (0.5f + (db - avgDb[b]) / 13f).coerceIn(0f, 1f)
            var ref = Float.NEGATIVE_INFINITY
            for (h in 0 until HIST) if (dbHist[b][h] > ref) ref = dbHist[b][h]
            val knee = KNEE_DB[b]
            val span = if (b == 0) 9f else 7.5f
            var raw = ((db - ref - knee) / span).coerceIn(0f, 1f)
            if (silent || db < floorDb[b] + 3f) raw = 0f
            val decayed = onsetEnv[b] * exp(-dt / 0.09f)
            onsetEnv[b] = if (raw > decayed) raw else decayed
            dbHist[b][histIdx] = db
        }
        histIdx = (histIdx + 1) % HIST

        var hit = 0f
        for (b in 0 until BANDS) if (onsetEnv[b] > hit) hit = onsetEnv[b]
        paceSm += (hit - paceSm) * (1f - exp(-dt / 2.5f))
        val pace = (paceSm / 0.30f).coerceIn(0f, 1f)
        val out = macroOut
        for (g in 0 until 3) {
            val base = g * 4
            var mx = 0f
            var vsum = 0f
            var wsum = 0f
            var omx = 0f
            for (i in 0 until 4) {
                val b = base + i
                val w = MACRO_W[g][i]
                if (bandN[b] > mx) mx = bandN[b]
                vsum += bandN[b] * w
                wsum += w
                if (onsetEnv[b] > omx) omx = onsetEnv[b]
            }
            val target = (0.88f * omx + 0.09f * (0.75f * mx + 0.25f * vsum / wsum)).coerceIn(0f, 1f)
            // Soft attack/release glide filters micro-trembles before the damped spring.
            if (target > targetSm[g]) targetSm[g] += (target - targetSm[g]) * (1f - exp(-dt / 0.02f))
            else targetSm[g] += (target - targetSm[g]) * (1f - exp(-dt / 0.06f))
            val goal = targetSm[g]
            val omega = 16f + 26f * ((goal - springX[g]) / 0.12f).coerceIn(0f, 1f)
            val a = springX[g] - goal
            val b = springV[g] + omega * a
            val e = exp(-omega * dt)
            springX[g] = goal + (a + b * dt) * e
            springV[g] = (b - omega * (a + b * dt)) * e
            out[g] = springX[g].coerceIn(0f, 1f)
        }
        if (maxOf(out[0], out[1], out[2]) > 1f) sens *= 0.98f
        else if (level >= SILENCE_RMS) sens = (sens * 1.001f).coerceIn(0.25f, 4f)
        val low = (out[0] * sens).coerceIn(0f, 1f)
        val mid = (out[1] * sens).coerceIn(0f, 1f)
        val high = (out[2] * sens).coerceIn(0f, 1f)

        head = (head + 1) % SLOTS
        starts[head] = startUs
        levels[head] = level
        basses[head] = low
        hits[head] = hit
        dances[head] = maxOf(low, mid, high)
        lows[head] = low
        mids[head] = mid
        highs[head] = high
        tLows[head] = targetSm[0]
        tMids[head] = targetSm[1]
        tHighs[head] = targetSm[2]
        paces[head] = pace
        epochs[head] = epoch
    }

    @Synchronized
    fun flush() {
        epoch++
        head = -1
        sum = 0.0
        count = 0
        ringPos = 0
        ringFill = 0
        for (h in dbHist) h.fill(-100f)
        histIdx = 0
        floorDb.fill(-60f)
        avgDb.fill(0f)
        avgInit.fill(false)
        onsetEnv.fill(0f)
        springX.fill(0f)
        springV.fill(0f)
        targetSm.fill(0f)
        sens = 1f
        paceSm = 0f
    }

    @Volatile
    private var pendingPositionUs: Long? = null

    @Volatile
    private var pendingAtNs = 0L

    fun notePosition(positionUs: Long) {
        pendingPositionUs = positionUs
        pendingAtNs = System.nanoTime()
    }

    /** Returns pending jump position once if claimed within 2s. */
    fun takePendingPosition(): Long? {
        val p = pendingPositionUs
        pendingPositionUs = null
        return if (p != null && System.nanoTime() - pendingAtNs <= 2_000_000_000L) p else null
    }

    @Synchronized
    fun at(positionMs: Long): Level? {
        if (head < 0) return null
        val positionUs = positionMs * 1_000L
        var best = -1
        var bestDist = Long.MAX_VALUE
        var i = head
        repeat(SLOTS) {
            if (epochs[i] == epoch) {
                val d = abs(starts[i] - positionUs)
                if (d < bestDist) {
                    bestDist = d
                    best = i
                }
            }
            i = (i - 1 + SLOTS) % SLOTS
        }
        return if (best >= 0 && bestDist <= READ_WINDOW_US) {
            Level(levels[best], basses[best], hits[best], dances[best], lows[best], mids[best], highs[best], paces[best], tLows[best], tMids[best], tHighs[best])
        } else null
    }

    /** Interpolated level between neighboring slices for smooth visual motion. */
    @Synchronized
    fun atSmooth(positionMs: Long): Level? {
        if (head < 0) return null
        val positionUs = positionMs * 1_000L
        var i = head
        var found = -1
        for (n in 0 until SLOTS) {
            if (epochs[i] == epoch && starts[i] <= positionUs) {
                found = i
                break
            }
            i = (i - 1 + SLOTS) % SLOTS
        }
        if (found < 0) return at(positionMs)
        val next = (found + 1) % SLOTS
        if (epochs[next] != epoch) return Level(levels[found], basses[found], hits[found], dances[found], lows[found], mids[found], highs[found], paces[found], tLows[found], tMids[found], tHighs[found])
        val span = starts[next] - starts[found]
        if (span <= 0L || span > 100_000L) return Level(levels[found], basses[found], hits[found], dances[found], lows[found], mids[found], highs[found], paces[found], tLows[found], tMids[found], tHighs[found])
        val t = ((positionUs - starts[found]).toFloat() / span).coerceIn(0f, 1f)
        fun glide(a: FloatArray) = a[found] + (a[next] - a[found]) * t
        return Level(glide(levels), glide(basses), glide(hits), glide(dances), glide(lows), glide(mids), glide(highs), glide(paces), glide(tLows), glide(tMids), glide(tHighs))
    }
}

/** Allocation-free iterative radix-2 real FFT with Hann window. */
private class Fft(private val size: Int) {
    private val rev = IntArray(size)
    private val win = FloatArray(size)
    private val re = FloatArray(size)
    private val im = FloatArray(size)
    private val cosT = FloatArray(size / 2)
    private val sinT = FloatArray(size / 2)
    val mags = FloatArray(size / 2 + 1)

    init {
        var bits = 0
        var n = size
        while (n > 1) {
            n = n shr 1
            bits++
        }
        for (i in 0 until size) {
            var r = 0
            var x = i
            repeat(bits) {
                r = (r shl 1) or (x and 1)
                x = x shr 1
            }
            rev[i] = r
            win[i] = (0.5 - 0.5 * cos(2.0 * PI * i / (size - 1))).toFloat()
        }
        for (i in 0 until size / 2) {
            val a = -2.0 * PI * i / size
            cosT[i] = cos(a).toFloat()
            sinT[i] = sin(a).toFloat()
        }
    }

    fun run(src: FloatArray, start: Int) {
        for (i in 0 until size) {
            val j = rev[i]
            re[j] = src[(start + i) % size] * win[i]
            im[j] = 0f
        }
        var len = 2
        while (len <= size) {
            val half = len / 2
            val step = size / len
            var base = 0
            while (base < size) {
                var j = 0
                while (j < half) {
                    val wr = cosT[j * step]
                    val wi = sinT[j * step]
                    val a = base + j
                    val b = a + half
                    val xr = re[b] * wr - im[b] * wi
                    val xi = re[b] * wi + im[b] * wr
                    re[b] = re[a] - xr
                    im[b] = im[a] - xi
                    re[a] += xr
                    im[a] += xi
                    j++
                }
                base += len
            }
            len = len shl 1
        }
        for (k in 0..size / 2) mags[k] = sqrt(re[k] * re[k] + im[k] * im[k])
    }
}
