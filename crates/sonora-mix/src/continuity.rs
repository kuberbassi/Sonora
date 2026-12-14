//! Live Automix playback continuity: buffering holds, bounded volume ramp smoothing,
//! gradual silent-guard release, and monotonic beat-seek-resilient blend clocks.

pub const BLEND_RAMP_WINDOW_MS: f32 = 180.0;
pub const BLEND_ELAPSED_CAP_MS: i64 = 100;
pub const GUARD_RELEASE_MS: f32 = 800.0;

/// Only advances the audible blend when the incoming side is playing and outgoing is playing or finished.
pub fn blend_can_advance(out_playing: bool, in_playing: bool, outgoing_ended: bool) -> bool {
    in_playing && (out_playing || outgoing_ended)
}

/// Holds whichever stream is still playing while the other buffers; returns `None` when both match state.
pub fn buffering_gains(out_playing: bool, in_playing: bool) -> Option<(f32, f32)> {
    if out_playing && !in_playing {
        Some((1.0, 0.0))
    } else if in_playing && !out_playing {
        Some((0.0, 1.0))
    } else {
        None
    }
}

/// Limits gain slew during recovery from buffering without altering the underlying plan curve.
#[derive(Debug, Clone, PartialEq)]
pub struct BlendLevels {
    pub outgoing: f32,
    pub incoming: f32,
}

impl Default for BlendLevels {
    fn default() -> Self {
        Self::new(1.0, 0.0)
    }
}

impl BlendLevels {
    pub fn new(outgoing: f32, incoming: f32) -> Self {
        Self {
            outgoing: outgoing.clamp(0.0, 1.0),
            incoming: incoming.clamp(0.0, 1.0),
        }
    }

    pub fn towards(&mut self, out: f32, into: f32, elapsed_ms: i64) -> (f32, f32) {
        let step = elapsed_ms.clamp(0, BLEND_ELAPSED_CAP_MS) as f32 / BLEND_RAMP_WINDOW_MS;
        let target_out = out.clamp(0.0, 1.0);
        let target_in = into.clamp(0.0, 1.0);
        self.outgoing += (target_out - self.outgoing).clamp(-step, step);
        self.incoming += (target_in - self.incoming).clamp(-step, step);
        (self.outgoing, self.incoming)
    }
}

/// Gradually releases guard lifts over `release_ms` once silence resolves, keeping `gone` latched.
#[derive(Debug, Clone, PartialEq)]
pub struct GuardHold {
    release_ms: f32,
    out_lift: f32,
    in_lift: f32,
    pub gone: bool,
}

impl Default for GuardHold {
    fn default() -> Self {
        Self::new(GUARD_RELEASE_MS)
    }
}

impl GuardHold {
    pub fn new(release_ms: f32) -> Self {
        Self {
            release_ms: release_ms.max(1.0),
            out_lift: 0.0,
            in_lift: 0.0,
            gone: false,
        }
    }

    pub fn reset(&mut self) {
        self.out_lift = 0.0;
        self.in_lift = 0.0;
        self.gone = false;
    }

    pub fn volumes(
        &mut self,
        planned: (f32, f32),
        guarded: (f32, f32),
        elapsed_ms: i64,
        out_gone: bool,
    ) -> (f32, f32) {
        if out_gone {
            self.gone = true;
        }
        let fall = elapsed_ms.clamp(0, BLEND_ELAPSED_CAP_MS) as f32 / self.release_ms;
        self.out_lift = (guarded.0 - planned.0).max(self.out_lift - fall).max(0.0);
        self.in_lift = (guarded.1 - planned.1).max(self.in_lift - fall).max(0.0);
        let o = (planned.0 + self.out_lift).clamp(0.0, 1.0);
        let i = if self.gone {
            1.0
        } else {
            (planned.1 + self.in_lift).clamp(0.0, 1.0)
        };
        (o, i)
    }
}

/// Monotonic timeline display clock through a blend on the outgoing song's timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct BlendClock {
    out_ms: i64,
    in_ms: i64,
    out_speed: f32,
    shown: i64,
    lift: i64,
}

impl BlendClock {
    pub fn new(out_ms: i64, in_ms: i64, out_speed: f32) -> Self {
        Self {
            out_ms,
            in_ms,
            out_speed,
            shown: out_ms,
            lift: 0,
        }
    }

    pub fn at(&mut self, in_now_ms: i64) -> i64 {
        let t = self.out_ms
            + (((in_now_ms - self.in_ms) as f64 * self.out_speed as f64) as i64)
            + self.lift;
        if t < self.shown {
            self.lift += self.shown - t;
            return self.shown;
        }
        self.shown = t;
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramp_limits_abrupt_volume_jumps() {
        let mut ramp = BlendLevels::new(1.0, 0.0);
        let (o, i) = ramp.towards(0.0, 1.0, 18);
        assert!((o - 0.9).abs() < 1e-4);
        assert!((i - 0.1).abs() < 1e-4);
        assert!(blend_can_advance(false, true, true));
        assert!(!blend_can_advance(false, true, false));
        assert_eq!(buffering_gains(true, false), Some((1.0, 0.0)));
        assert_eq!(buffering_gains(true, true), None);
    }

    #[test]
    fn guard_hold_decays_gradually_and_latches_gone() {
        let mut g = GuardHold::default();
        let (o1, i1) = g.volumes((0.5, 0.2), (0.5, 0.9), 50, false);
        assert!((o1 - 0.5).abs() < 1e-4);
        assert!((i1 - 0.9).abs() < 1e-4);
        let (_o2, i2) = g.volumes((0.5, 0.2), (0.5, 0.2), 80, false);
        // Lift was 0.7; fell by 80/800 = 0.1 -> 0.2 + 0.6 = 0.8
        assert!((i2 - 0.8).abs() < 1e-4);
        let (_o3, i3) = g.volumes((0.5, 0.2), (0.5, 0.2), 20, true);
        assert!(g.gone);
        assert_eq!(i3, 1.0);
    }

    #[test]
    fn blend_clock_stays_monotonic_across_backward_beat_corrections() {
        let mut c = BlendClock::new(100_000, 1_000, 1.0);
        assert_eq!(c.at(1_500), 100_500);
        assert_eq!(c.at(1_200), 100_500);
        assert_eq!(c.at(1_700), 101_000);
    }
}
