//! Platform-neutral Automix acoustic analysis, transition planning, and blend continuity.

pub mod continuity;
pub mod features;
pub mod planner;
pub mod traits;

pub use continuity::{
    blend_can_advance, buffering_gains, BlendClock, BlendLevels, GuardHold, BLEND_ELAPSED_CAP_MS,
    BLEND_RAMP_WINDOW_MS, GUARD_RELEASE_MS,
};
pub use features::{
    analyze_ending, analyze_opening, beat_grid, chroma, estimate_key, onsets_per_second,
    reading_covers, traits_of, with_downbeat, Beat, Ending, FeatureMeter, Features, Key,
    LevelCurve, Opening, VoiceBand, Wave, BEAT_SURE_CONFIDENCE, ENDING_SPAN_MS, KEY_SURE_CONFIDENCE,
    LONG_ENDING_SPAN_MS, LONG_OPENING_SPAN_MS, OPENING_SPAN_MS, TRAITS_SPAN_MS,
};
pub use planner::{
    automix_plan, bass_gains, blend_gains, blend_targets, crossfade_plan, guard_gains,
    level_trims, mix_gains, same_pulse, step_correction, AutomixOptions, BlendTargets, MixPlan,
    GUARD_FULL_MS, GUARD_GONE_MS, GUARD_SILENT_MS,
};
pub use traits::{
    folded_bpm, key_steps, roughness, tempo_gap, KeptTrait, SongTraitStore, SongTraits, SoundTaste,
    TRAIT_KEEP_MS, TRAIT_MAX_READS, TRAIT_MAX_SONGS,
};
