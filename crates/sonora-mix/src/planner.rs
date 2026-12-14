//! Automix transition planner, beat/bar phase alignment, bass swap curves, and silence guards.

use crate::features::{Beat, Ending, LevelCurve, Opening, KEY_SURE_CONFIDENCE};
use serde::{Deserialize, Serialize};

pub const GUARD_SILENT_MS: i64 = 600;
pub const GUARD_FULL_MS: i64 = 1_500;
pub const GUARD_GONE_MS: i64 = 2_500;

const GUARD_END_SILENT_MS: i64 = 150;
const GUARD_END_FULL_MS: i64 = 400;
const GUARD_NEAR_END_MS: i64 = 700;
const FILL_LOOK_AHEAD_MS: i64 = 2_500;
const IN_SILENT_LEVEL: f32 = 0.03;
const FILL_FROM: f32 = 0.84;
const MIN_KICK_GAP_MS: i64 = 90;
const BODY_SLACK_MS: f64 = 100.0;
const SWAP_CLEAR_MS: i64 = 60;
const OUT_LET_GO: f32 = 0.97;

const MAX_FADE_BLEND_MS: i64 = 20_000;
const INTRO_LEAD_MS: i64 = 500;
const UNMATCHED_BLEND_MS: i64 = 2_500;
const FADE_OUT_MS: i64 = 2_500;
const MIN_AUTOMIX_MS: i64 = 4_000;
const MAX_AUTOMIX_MS: i64 = 12_000;
const DEFAULT_AUTOMIX_MS: i64 = 6_000;
const EASED_AUTOMIX_MS: i64 = 6_000;
const HARD_STOP_AUTOMIX_MS: i64 = 3_500;
const MIN_BLEND_MS: i64 = 1_500;
const NO_STRETCH: f64 = 0.004;
const UNSURE_BEAT: f32 = 1.4;
const CLASH_BLEND_MS: i64 = 2_500;
const MAX_LEVEL_DB: f32 = 9.0;
const VOCAL_MARGIN_MS: i64 = 1_500;
const INTRO_OVER_STOP_MS: i64 = 8_000;
const INTRO_OUTLASTS_SLACK_MS: i64 = 1_500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MixPlan {
    pub mix_at_ms: i64,
    pub out_end_ms: i64,
    pub in_from_ms: i64,
    pub blend_ms: i64,
    pub beat_ms: Option<f64>,
    pub out_beat_ms: i64,
    pub in_beat_ms: i64,
    pub bass_swap: bool,
    pub in_beat_period_ms: Option<f64>,
    pub out_speed: f32,
    pub align_beats: usize,
    pub out_fades: bool,
    pub in_eases: bool,
    pub swap_at: f32,
    pub swap_width: f32,
    pub level_db: f32,
    pub out_levels: Option<LevelCurve>,
    pub in_levels: Option<LevelCurve>,
    pub notes: Vec<String>,
    pub hold_out: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutomixOptions {
    pub length_ms: Option<i64>,
    pub tempo_stretch: f64,
    pub always_mix: bool,
}

impl Default for AutomixOptions {
    fn default() -> Self {
        Self {
            length_ms: None,
            tempo_stretch: 0.08,
            always_mix: false,
        }
    }
}

fn unread_notes(ending: Option<&Ending>, opening: Option<&Opening>) -> Vec<String> {
    let mut notes = Vec::new();
    if ending.is_none() {
        notes.push("ending not read".to_string());
    }
    if opening.is_none() {
        notes.push("opening not read".to_string());
    }
    notes
}

pub fn crossfade_plan(
    duration_ms: i64,
    fade_ms: i64,
    ending: Option<&Ending>,
    opening: Option<&Opening>,
) -> MixPlan {
    let end = ending
        .map(|e| e.end_ms.min(duration_ms))
        .unwrap_or(duration_ms);
    let blend = fade_ms.min(end / 3).max(0);
    MixPlan {
        mix_at_ms: end - blend,
        out_end_ms: end,
        in_from_ms: opening.map(|o| o.start_ms).unwrap_or(0),
        blend_ms: blend,
        beat_ms: None,
        out_beat_ms: end - blend,
        in_beat_ms: opening.map(|o| o.start_ms).unwrap_or(0),
        bass_swap: false,
        in_beat_period_ms: None,
        out_speed: 1.0,
        align_beats: 1,
        out_fades: false,
        in_eases: false,
        swap_at: 0.5,
        swap_width: 0.25,
        level_db: 0.0,
        out_levels: ending.and_then(|e| e.levels.clone()),
        in_levels: opening.and_then(|o| o.levels.clone()),
        notes: unread_notes(ending, opening),
        hold_out: true,
    }
}

/// Folds `beat` to half or double time if that aligns closely with `period_ms`.
pub fn same_pulse(beat: &Beat, period_ms: f64) -> Beat {
    let mut best_k = 1.0f64;
    let mut best_diff = f64::INFINITY;
    for k in [0.5, 1.0, 2.0] {
        let diff = ((beat.period_ms * k) / period_ms.max(1e-6)).ln().abs();
        if diff < best_diff {
            best_diff = diff;
            best_k = k;
        }
    }
    if (best_k - 1.0).abs() < 1e-9 {
        return beat.clone();
    }
    let groups = if best_k < 1.0 {
        beat.group_beats * 2
    } else {
        (beat.group_beats / 2).max(1)
    };
    Beat {
        period_ms: beat.period_ms * best_k,
        group_beats: if beat.downbeat_ms.is_some() {
            groups.clamp(2, 4)
        } else {
            1
        },
        ..beat.clone()
    }
}

pub fn automix_plan(
    duration_ms: i64,
    ending: Option<&Ending>,
    opening: Option<&Opening>,
    options: &AutomixOptions,
) -> MixPlan {
    let mut notes = unread_notes(ending, opening);
    let end = ending
        .map(|e| e.end_ms.min(duration_ms))
        .unwrap_or(duration_ms);
    let outro = ending.map(Ending::outro_length_ms).unwrap_or(0);
    let fixed = options
        .length_ms
        .map(|v| v.clamp(MIN_BLEND_MS, MAX_AUTOMIX_MS + 4_000));

    let mut blend = match fixed {
        Some(v) => v,
        None if ending.is_none() => DEFAULT_AUTOMIX_MS,
        None if outro >= FADE_OUT_MS => outro.clamp(MIN_AUTOMIX_MS, MAX_AUTOMIX_MS),
        None if opening.is_some_and(|o| o.quiet_intro) => EASED_AUTOMIX_MS,
        None => HARD_STOP_AUTOMIX_MS,
    };

    if let Some(tail) = ending.and_then(|e| e.tail_to_ms) {
        notes.push(format!("quiet tail after music excluded (to {tail} ms)"));
    }

    let intro_length = opening.and_then(|o| o.body_at_ms.map(|b| b - o.start_ms));
    let intro_over = fixed.is_none()
        && ending.is_some()
        && intro_length.is_some_and(|len| len >= MIN_AUTOMIX_MS / 2);
    if let (true, Some(len)) = (intro_over, intro_length) {
        let lead = ending
            .and_then(|e| e.beat.as_ref())
            .map(|b| b.period_ms.round() as i64)
            .unwrap_or(INTRO_LEAD_MS);
        let cap = if outro >= FADE_OUT_MS {
            MAX_AUTOMIX_MS + 4_000
        } else {
            INTRO_OVER_STOP_MS + lead
        };
        blend = (len + lead).min(cap);
    }

    let usable = |b: Option<&Beat>| -> Option<Beat> {
        b.filter(|x| x.is_sure() || (options.always_mix && x.confidence >= UNSURE_BEAT))
            .cloned()
    };
    let out_beat = usable(ending.and_then(|e| e.beat.as_ref()));
    let in_read = if opening.is_some_and(|o| o.beat_of_intro) {
        if opening.and_then(|o| o.beat.as_ref()).is_some() {
            notes.push("incoming beat read from its intro alone: not matched".to_string());
        }
        None
    } else {
        usable(opening.and_then(|o| o.beat.as_ref()))
    };
    let in_beat = in_read.as_ref().map(|b| match out_beat.as_ref() {
        Some(ob) => same_pulse(b, ob.period_ms),
        None => b.clone(),
    });
    if let (Some(raw), Some(matched)) = (&in_read, &in_beat) {
        if (matched.period_ms - raw.period_ms).abs() > 1e-6 {
            let label = if matched.period_ms < raw.period_ms {
                "double"
            } else {
                "half"
            };
            notes.push(format!(
                "incoming beat taken at {label} its read tempo ({:.1} -> {:.1} BPM)",
                raw.bpm(),
                matched.bpm()
            ));
        }
    }

    let mut mix_at = end - blend;
    let mut beat_ms: Option<f64> = None;
    if let Some(ref ob) = out_beat {
        let bar = ob.period_ms * 4.0;
        if let Some(fx) = fixed {
            let n_bars = (fx as f64 / bar).round().max(1.0);
            blend = (n_bars * bar)
                .round()
                .clamp(MIN_BLEND_MS as f64, (MAX_AUTOMIX_MS + 4_000) as f64) as i64;
        } else if !intro_over {
            let mut best_bars = 1i32;
            let mut best_dist = f64::INFINITY;
            for bars in [1i32, 2, 4, 8] {
                let d = ((bars as f64 * bar) / blend.max(1) as f64).ln().abs();
                if d < best_dist {
                    best_dist = d;
                    best_bars = bars;
                }
            }
            blend = (best_bars as f64 * bar)
                .round()
                .clamp((MIN_AUTOMIX_MS / 2) as f64, (MAX_AUTOMIX_MS + 2_000) as f64)
                as i64;
        }
        mix_at = if intro_over {
            ob.group_at_or_before(end - blend, None)
        } else {
            ob.group_nearest(end - blend, None)
        };
        if mix_at > end - MIN_BLEND_MS {
            mix_at -= (ob.period_ms * ob.group_beats as f64).round() as i64;
        }
        blend = if intro_over {
            end - mix_at
        } else {
            blend.min(end - mix_at)
        };
        if let Some(ref ib) = in_beat {
            if (ib.period_ms / ob.period_ms - 1.0).abs() <= options.tempo_stretch {
                beat_ms = Some(ob.period_ms);
            } else {
                notes.push(format!(
                    "tempos {:.1} and {:.1} BPM too far apart to match",
                    ob.bpm(),
                    ib.bpm()
                ));
            }
        }
    } else if let Some(b) = ending.and_then(|e| e.beat.as_ref()) {
        notes.push(format!("outgoing beat unsure ({:.2})", b.confidence));
    }

    if fixed.is_none() && !intro_over && outro >= FADE_OUT_MS {
        if let Some(e) = ending {
            let from = out_beat
                .as_ref()
                .map(|b| b.group_at_or_before(e.outro_ms, None))
                .unwrap_or(e.outro_ms);
            mix_at = from.max(end - MAX_FADE_BLEND_MS);
            if let Some(ref ob) = out_beat {
                if mix_at != from {
                    mix_at = ob.group_at_or_after(mix_at, None);
                }
            }
            blend = end - mix_at;
        }
    }

    let both_clear = ending.and_then(|e| e.beat.as_ref()).is_some_and(Beat::is_sure)
        && opening.and_then(|o| o.beat.as_ref()).is_some_and(Beat::is_sure);
    if beat_ms.is_none()
        && both_clear
        && outro < FADE_OUT_MS
        && !opening.is_some_and(|o| o.quiet_intro)
        && fixed.is_none()
        && !options.always_mix
        && blend > UNMATCHED_BLEND_MS
    {
        blend = UNMATCHED_BLEND_MS;
        mix_at = out_beat
            .as_ref()
            .map(|b| b.group_nearest(end - blend, None))
            .unwrap_or(end - blend);
        if mix_at > end - MIN_BLEND_MS {
            mix_at = end - blend;
        }
        blend = blend.min(end - mix_at);
        notes.push("beats out of step: short blend".to_string());
    }

    if let (Some(ek), Some(ok)) = (
        ending.and_then(|e| e.key.as_ref()),
        opening.and_then(|o| o.key.as_ref()),
    ) {
        let clash = ek.distance(ok) > 1
            && ek.confidence.min(ok.confidence) > KEY_SURE_CONFIDENCE;
        if clash && outro < FADE_OUT_MS && !options.always_mix {
            let two_bars = out_beat
                .as_ref()
                .map(|b| (b.period_ms * 8.0).round() as i64)
                .unwrap_or(CLASH_BLEND_MS);
            blend = blend.min(two_bars);
            mix_at = out_beat
                .as_ref()
                .map(|b| b.group_nearest(end - blend, None))
                .unwrap_or(end - blend)
                .min(end - MIN_BLEND_MS);
            notes.push(format!(
                "keys clash ({} -> {}): short blend",
                ek.camelot(),
                ok.camelot()
            ));
        }
    }

    mix_at = mix_at.clamp(end / 2, (end - MIN_BLEND_MS).max(end / 2));
    blend = (end - mix_at).min(blend).max(MIN_BLEND_MS);

    if let Some(vocals) = ending.and_then(|e| e.vocals_end_ms) {
        if vocals + VOCAL_MARGIN_MS > mix_at {
            let margin = out_beat
                .as_ref()
                .map(|b| (b.period_ms * 4.0).round() as i64)
                .unwrap_or(VOCAL_MARGIN_MS);
            let after = vocals + margin;
            let on_bar = out_beat
                .as_ref()
                .map(|b| b.group_at_or_after(after, None))
                .unwrap_or(after);
            let on_beat = out_beat
                .as_ref()
                .map(|b| b.at_or_after(vocals + b.period_ms.round() as i64));
            let candidates = [Some(on_bar), on_beat, Some(vocals + VOCAL_MARGIN_MS / 3)];
            mix_at = candidates
                .into_iter()
                .flatten()
                .find(|&t| end - t >= MIN_BLEND_MS)
                .unwrap_or(end - MIN_BLEND_MS);
            blend = (end - mix_at).min(blend).max(MIN_BLEND_MS);
            notes.push(format!("waits for vocals to end ({vocals} ms)"));
        }
    }

    let align = match (&beat_ms, &out_beat, &in_beat) {
        (Some(_), Some(ob), Some(ib))
            if ob.downbeat_ms.is_some()
                && ib.downbeat_ms.is_some()
                && (mix_at - ob.group_nearest(mix_at, None)).abs() <= 2 =>
        {
            ob.group_beats.min(ib.group_beats).max(1)
        }
        _ => 1,
    };

    let start = opening.map(|o| o.start_ms).unwrap_or(0);
    let in_from = if align > 1 {
        in_beat
            .as_ref()
            .map(|b| b.group_at_or_after(start, Some(align)))
            .unwrap_or(start)
    } else if beat_ms.is_some() {
        in_beat.as_ref().map(|b| b.at_or_after(start)).unwrap_or(start)
    } else {
        start
    };

    let speed = match (&beat_ms, &out_beat, &in_beat) {
        (Some(_), Some(ob), Some(ib)) => (ob.period_ms / ib.period_ms) as f32,
        _ => 1.0,
    };
    let out_speed = if (speed - 1.0).abs() < 0.004 || options.tempo_stretch <= NO_STRETCH {
        1.0
    } else {
        speed
    };

    let level = match (
        ending.and_then(|e| e.level_db),
        opening.and_then(|o| o.level_db),
    ) {
        (Some(el), Some(ol)) => (ol - el).clamp(-MAX_LEVEL_DB, MAX_LEVEL_DB),
        _ => 0.0,
    };

    let intro_outlasts = opening.is_some_and(|o| o.quiet_intro)
        && opening
            .and_then(|o| o.body_at_ms)
            .is_none_or(|b| {
                (b as f64) > (in_from as f64 + blend as f64 / out_speed as f64 + INTRO_OUTLASTS_SLACK_MS as f64)
            });
    if intro_outlasts {
        notes.push("intro longer than blend: outgoing song fades over it".to_string());
    }

    let mut planned = MixPlan {
        mix_at_ms: mix_at,
        out_end_ms: end,
        in_from_ms: in_from,
        blend_ms: blend,
        beat_ms,
        out_beat_ms: mix_at,
        in_beat_ms: if align > 1 {
            in_from
        } else {
            in_beat
                .as_ref()
                .map(|b| b.at_or_after(in_from))
                .unwrap_or(in_from)
        },
        bass_swap: !intro_outlasts,
        in_beat_period_ms: if beat_ms.is_some() {
            in_beat.as_ref().map(|b| b.period_ms)
        } else {
            None
        },
        out_speed,
        align_beats: align,
        out_fades: outro >= FADE_OUT_MS,
        in_eases: opening.is_some_and(|o| o.quiet_intro),
        swap_at: 0.5,
        swap_width: 0.25,
        level_db: level,
        out_levels: ending.and_then(|e| e.levels.clone()),
        in_levels: opening.and_then(|o| o.levels.clone()),
        notes,
        hold_out: !intro_outlasts,
    };

    let crossing = crossing_point(&planned, 1.0 / planned.out_speed as f64);
    let (swap_at, swap_width) = match out_beat.as_ref() {
        None => (crossing, 0.25f32),
        Some(ob) => {
            let beat_length = ob.period_ms;
            let group = if ob.downbeat_ms.is_some() {
                ob.group_beats
            } else {
                1
            };
            let first = mix_at + beat_length.round() as i64;
            let last = (mix_at + blend - (beat_length / 2.0).round() as i64).max(first);
            let target = (mix_at + (blend as f32 * crossing).round() as i64).clamp(first, last);
            let line = Some(ob.group_nearest(target, Some(group)))
                .filter(|&l| l >= first && l <= last)
                .or_else(|| {
                    let n = ob.nearest(target);
                    (n >= first && n <= last).then_some(n)
                })
                .unwrap_or(target);

            let mut last_out = line as f64 - beat_length;
            let in_speed = 1.0 / planned.out_speed as f64;
            let mut next_in = match (beat_ms, in_beat.as_ref()) {
                (None, Some(ib)) => {
                    let from = in_from as f64 + (last_out + MIN_KICK_GAP_MS as f64 - mix_at as f64) * in_speed;
                    mix_at as f64 + (ib.at_or_after(from.round() as i64) - in_from) as f64 / in_speed
                }
                _ => line as f64,
            };

            let body_arrives = opening
                .filter(|o| o.quiet_intro)
                .and_then(|o| o.body_at_ms)
                .map(|b| mix_at as f64 + (b - in_from) as f64 / in_speed);
            let mut out_of_step = beat_ms.is_none() && in_beat.is_some();
            if let Some(arrives) = body_arrives {
                if arrives < (mix_at + blend) as f64
                    && (beat_ms.is_none() || next_in < arrives - SWAP_CLEAR_MS as f64)
                {
                    let sure = arrives + BODY_SLACK_MS;
                    let snapped = ob.at_or_after(sure.round() as i64) as f64;
                    last_out = if snapped > sure {
                        snapped - beat_length
                    } else {
                        snapped
                    };
                    next_in = last_out + beat_length;
                    out_of_step = true;
                }
            }

            let gap = (next_in - last_out).clamp(MIN_KICK_GAP_MS as f64, beat_length * 1.5);
            let width = if out_of_step {
                (gap - SWAP_CLEAR_MS as f64).clamp(SWAP_CLEAR_MS as f64 / 2.0, beat_length / 2.0)
            } else {
                beat_length / 2.0
            };
            let centre = if out_of_step {
                last_out + SWAP_CLEAR_MS as f64 / 2.0 + width / 2.0
            } else {
                last_out + beat_length / 2.0
            };
            let w = ((width / blend.max(1) as f64) as f32).clamp(0.01, 0.4);
            let center_q = (((centre - mix_at as f64) / blend.max(1) as f64) as f32)
                .clamp(w / 2.0, 1.0 - w / 2.0);
            (center_q, w)
        }
    };
    planned.swap_at = swap_at;
    planned.swap_width = swap_width;
    planned
}

pub(crate) fn crossing_point(plan: &MixPlan, in_speed: f64) -> f32 {
    if plan.out_levels.is_none() && plan.in_levels.is_none() {
        return 0.5;
    }
    for i in 1..=100 {
        let q = i as f32 / 100.0;
        let out_ms = plan.mix_at_ms + (plan.blend_ms as f32 * q).round() as i64;
        let in_ms = plan.in_from_ms + (plan.blend_ms as f64 * q as f64 * in_speed).round() as i64;
        let (go, gi) = mix_gains(plan, q, out_ms, in_ms, true, false);
        let heard_out = go * plan.out_levels.as_ref().map(|c| c.at(out_ms)).unwrap_or(1.0);
        let heard_in = gi * plan.in_levels.as_ref().map(|c| c.at(in_ms)).unwrap_or(1.0);
        if heard_in >= heard_out {
            return q.clamp(0.1, 0.9);
        }
    }
    0.5
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BlendTargets {
    pub out_bass: f32,
    pub out_rest: f32,
    pub in_bass: f32,
    pub in_rest: f32,
}

impl BlendTargets {
    pub fn out_volume(&self) -> f32 {
        self.out_bass.max(self.out_rest)
    }

    pub fn in_volume(&self) -> f32 {
        self.in_bass.max(self.in_rest)
    }

    pub fn out_bands(&self) -> (f32, f32) {
        bands(self.out_bass, self.out_rest)
    }

    pub fn in_bands(&self) -> (f32, f32) {
        bands(self.in_bass, self.in_rest)
    }
}

fn bands(bass: f32, rest: f32) -> (f32, f32) {
    let v = bass.max(rest);
    if v <= 1e-4 {
        (1.0, 1.0)
    } else {
        ((bass / v).clamp(0.0, 1.0), (rest / v).clamp(0.0, 1.0))
    }
}

#[allow(clippy::too_many_arguments)]
pub fn blend_targets(
    plan: &MixPlan,
    q: f32,
    out_ms: i64,
    in_ms: i64,
    level: bool,
    urgent: bool,
    out_silent_ms: i64,
    in_silent_ms: i64,
    out_ended: bool,
) -> BlendTargets {
    let (go, gi) = mix_gains(plan, q, out_ms, in_ms, level, urgent);
    let (ro, ri) = guard_gains(
        go,
        gi,
        q,
        out_silent_ms,
        in_silent_ms,
        out_ended || (urgent && out_silent_ms > 0),
        out_ms >= plan.out_end_ms - GUARD_NEAR_END_MS,
    );
    if !plan.bass_swap {
        return BlendTargets {
            out_bass: ro,
            out_rest: ro,
            in_bass: ri,
            in_rest: ri,
        };
    }
    let (to, ti) = if level {
        level_trims(plan.level_db, q)
    } else {
        (1.0, 1.0)
    };
    let at_song = if out_ended {
        1.0
    } else {
        ((out_ms - plan.mix_at_ms) as f32 / plan.blend_ms.max(1) as f32).clamp(0.0, 1.0)
    };
    let (bo_raw, bi_raw) = bass_gains(plan, at_song);
    let mut bo = bo_raw * to;
    let mut bi = bi_raw * ti;
    if ri > gi {
        bi = bi.max(ri);
        bo = bo.min(ro);
    }
    if ro > go {
        bo = bo.max(ro);
    }
    BlendTargets {
        out_bass: bo.clamp(0.0, 1.0),
        out_rest: ro.clamp(0.0, 1.0),
        in_bass: bi.clamp(0.0, 1.0),
        in_rest: ri.clamp(0.0, 1.0),
    }
}

/// Phase correction (ms) needed to snap the incoming beat/bar onto the outgoing beat/bar.
pub fn step_correction(plan: &MixPlan, out_position_ms: i64, in_position_ms: i64) -> i64 {
    let group = plan.align_beats.max(1) as f64;
    let Some(beat_ms) = plan.beat_ms else {
        return 0;
    };
    let out_beat = beat_ms * group;
    let in_beat = plan.in_beat_period_ms.unwrap_or(beat_ms) * group;
    let out_raw = (out_position_ms - plan.out_beat_ms) as f64 / out_beat;
    let in_raw = (in_position_ms - plan.in_beat_ms) as f64 / in_beat;
    let out_phase = out_raw - out_raw.floor();
    let in_phase = in_raw - in_raw.floor();
    let mut e = in_phase - out_phase;
    if e > 0.5 {
        e -= 1.0;
    }
    if e < -0.5 {
        e += 1.0;
    }
    (-e * in_beat).round() as i64
}

pub fn blend_gains(p: f32, out_fades: bool, in_eases: bool) -> (f32, f32) {
    let q = p.clamp(0.0, 1.0);
    let qo = if out_fades {
        smoothstep(0.35, 1.0, q)
    } else {
        q
    };
    let qi = if in_eases {
        smoothstep(0.0, 0.6, q)
    } else {
        q
    };
    let out = (qo as f64 * std::f64::consts::FRAC_PI_2).cos() as f32;
    let into = (qi as f64 * std::f64::consts::FRAC_PI_2).sin() as f32;
    (out.clamp(0.0, 1.0), into.clamp(0.0, 1.0))
}

pub fn mix_gains(
    plan: &MixPlan,
    q: f32,
    out_ms: i64,
    in_ms: i64,
    level: bool,
    urgent: bool,
) -> (f32, f32) {
    let p = q.clamp(0.0, 1.0);
    let (bo, bi) = blend_gains(p, plan.out_fades && !urgent, plan.in_eases && !urgent);
    let (to, ti) = if level {
        level_trims(plan.level_db, p)
    } else {
        (1.0, 1.0)
    };
    let mut go = bo * to;
    let mut gi = bi * ti;
    let lo = plan
        .out_levels
        .as_ref()
        .map(|c| outgoing_level(plan, c, out_ms))
        .unwrap_or(1.0);
    let li = plan.in_levels.as_ref().map(|c| c.at(in_ms)).unwrap_or(1.0);
    let heard = |o: f32, i: f32| -> f32 {
        let a = o * lo;
        let b = i * li;
        a * a + b * b
    };
    if heard(go, gi) < 1.0 && li > 0.02 {
        let rem = (1.0 - (go * lo) * (go * lo)).max(0.0).sqrt() / li;
        gi = gi.max(ti.min(rem));
    }
    if heard(go, gi) < 1.0 && lo > 0.02 && (plan.hold_out || li < IN_SILENT_LEVEL) {
        let rem = (1.0 - (gi * li) * (gi * li)).max(0.0).sqrt() / lo;
        let hold = to.min(rem) * (1.0 - smoothstep(OUT_LET_GO, 1.0, p));
        go = go.max(hold);
    }
    (go.clamp(0.0, 1.0), gi.clamp(0.0, 1.0))
}

fn outgoing_level(plan: &MixPlan, c: &LevelCurve, out_ms: i64) -> f32 {
    let start = c.peak(
        plan.mix_at_ms - FILL_LOOK_AHEAD_MS / 2,
        plan.mix_at_ms + FILL_LOOK_AHEAD_MS / 2,
    );
    let raw = c.peak(out_ms, out_ms + FILL_LOOK_AHEAD_MS);
    let level = if start <= 0.02 { raw } else { raw / start };
    (level / FILL_FROM).min(1.0)
}

pub fn guard_gains(
    out: f32,
    into: f32,
    q: f32,
    out_silent_ms: i64,
    in_silent_ms: i64,
    out_ended: bool,
    near_end: bool,
) -> (f32, f32) {
    let mut o = out;
    let mut i = into;
    let out_share = if out_ended {
        1.0
    } else {
        guard_share(out_silent_ms, near_end)
    };
    if out_share > 0.0 {
        i = into + (1.0 - into) * out_share;
    } else if q < OUT_LET_GO {
        let in_share = guard_share(in_silent_ms, false);
        o = out + (1.0 - out) * in_share;
    }
    (o.clamp(0.0, 1.0), i.clamp(0.0, 1.0))
}

fn guard_share(silent_ms: i64, near_end: bool) -> f32 {
    if near_end {
        smoothstep(GUARD_END_SILENT_MS as f32, GUARD_END_FULL_MS as f32, silent_ms as f32)
    } else {
        smoothstep(GUARD_SILENT_MS as f32, GUARD_FULL_MS as f32, silent_ms as f32)
    }
}

pub fn bass_gains(plan: &MixPlan, q: f32) -> (f32, f32) {
    if !plan.bass_swap {
        return (1.0, 1.0);
    }
    let from = plan.swap_at - plan.swap_width / 2.0;
    let w = ((q - from) / plan.swap_width.max(1e-3)).clamp(0.0, 1.0) as f64;
    (
        (w * std::f64::consts::FRAC_PI_2).cos() as f32,
        (w * std::f64::consts::FRAC_PI_2).sin() as f32,
    )
}

pub fn level_trims(level_db: f32, p: f32) -> (f32, f32) {
    let q = p.clamp(0.0, 1.0);
    let gain = |db_val: f32| 10.0_f64.powf(db_val as f64 / 20.0) as f32;
    if level_db > 0.0 {
        (1.0, gain(-level_db * (1.0 - q)))
    } else {
        (gain(level_db * q), 1.0)
    }
}

#[inline]
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let denom = (b - a).max(1e-6);
    let t = ((x - a) / denom).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::Key;

    struct Lcg(u64);
    impl Lcg {
        fn next_u64(&mut self) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
            self.0
        }
        fn range_i64(&mut self, lo: i64, hi: i64) -> i64 {
            lo + (self.next_u64() % (hi - lo).max(1) as u64) as i64
        }
        fn next_f64(&mut self) -> f64 {
            (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
        }
        fn next_bool(&mut self) -> bool {
            self.next_u64() & 1 == 1
        }
    }

    fn random_beat(rng: &mut Lcg) -> Option<Beat> {
        if rng.next_u64() % 4 == 0 {
            return None;
        }
        let bpm = 70.0 + rng.next_f64() * 110.0;
        let period = 60_000.0 / bpm;
        let groups = [1usize, 2, 4][(rng.next_u64() % 3) as usize];
        Some(Beat {
            period_ms: period,
            anchor_ms: rng.next_f64() * period,
            confidence: 0.5 + (rng.next_f64() as f32) * 3.5,
            downbeat_ms: if groups > 1 {
                Some(rng.next_f64() * period * groups as f64)
            } else {
                None
            },
            group_beats: groups,
        })
    }

    #[test]
    fn automix_plan_invariants_hold_over_500_randomized_pairs() {
        let mut rng = Lcg(20261214);
        let opts = AutomixOptions::default();
        for _ in 0..500 {
            let duration = rng.range_i64(45_000, 600_000);
            let end = duration - rng.range_i64(0, 8_000);
            let outro = (end - if rng.next_bool() { rng.range_i64(0, 15_000) } else { 0 }).max(0);
            let ending = if rng.next_u64() % 6 == 0 {
                None
            } else {
                Some(Ending {
                    end_ms: end,
                    outro_ms: outro,
                    beat: random_beat(&mut rng),
                    wave: None,
                    key: if rng.next_bool() {
                        Some(Key {
                            tonic: (rng.next_u64() % 12) as u8,
                            minor: rng.next_bool(),
                            confidence: rng.next_f64() as f32,
                        })
                    } else {
                        None
                    },
                    level_db: if rng.next_bool() {
                        Some(-40.0 + (rng.next_f64() as f32) * 37.0)
                    } else {
                        None
                    },
                    vocals_end_ms: if rng.next_bool() {
                        Some(rng.range_i64(duration / 2, end + 1))
                    } else {
                        None
                    },
                    levels: None,
                    tail_to_ms: None,
                })
            };
            let start = rng.range_i64(0, 3_000);
            let opening = if rng.next_u64() % 6 == 0 {
                None
            } else {
                Some(Opening {
                    start_ms: start,
                    quiet_intro: rng.next_bool(),
                    beat: random_beat(&mut rng),
                    wave: None,
                    key: if rng.next_bool() {
                        Some(Key {
                            tonic: (rng.next_u64() % 12) as u8,
                            minor: rng.next_bool(),
                            confidence: rng.next_f64() as f32,
                        })
                    } else {
                        None
                    },
                    level_db: if rng.next_bool() {
                        Some(-40.0 + (rng.next_f64() as f32) * 37.0)
                    } else {
                        None
                    },
                    body_at_ms: if rng.next_bool() {
                        Some(start + rng.range_i64(0, 20_000))
                    } else {
                        None
                    },
                    levels: None,
                    beat_of_intro: false,
                })
            };

            let p = automix_plan(duration, ending.as_ref(), opening.as_ref(), &opts);
            let stop = ending.as_ref().map(|e| e.end_ms.min(duration)).unwrap_or(duration);
            assert_eq!(p.out_end_ms, stop);
            assert!(p.mix_at_ms >= 0 && p.mix_at_ms < stop);
            assert!(p.blend_ms >= MIN_BLEND_MS);
            assert!(p.mix_at_ms + p.blend_ms <= stop);
            assert!(p.in_from_ms >= 0);
            assert!(p.level_db.abs() <= MAX_LEVEL_DB);
            assert!([1usize, 2, 4].contains(&p.align_beats));
            assert!((0.9..=1.1).contains(&p.out_speed));
            assert!((0.0..=1.0).contains(&p.swap_at));
            assert!((0.0..=1.0).contains(&p.swap_width));
            assert!(p.swap_at - p.swap_width / 2.0 >= -0.01);
            assert!(p.swap_at + p.swap_width / 2.0 <= 1.01);
            for k in 0..=10 {
                let q = k as f32 / 10.0;
                let t = blend_targets(
                    &p,
                    q,
                    p.mix_at_ms + (p.blend_ms as f32 * q) as i64,
                    p.in_from_ms + (p.blend_ms as f32 * q) as i64,
                    true,
                    false,
                    if k == 7 { 500 } else { 0 },
                    if k == 3 { 500 } else { 0 },
                    false,
                );
                let (ob, or) = t.out_bands();
                let (ib, ir) = t.in_bands();
                for v in [t.out_volume(), t.in_volume(), ob, or, ib, ir] {
                    assert!((0.0..=1.0).contains(&v), "out of range value: {v}");
                }
            }
        }
    }
}
