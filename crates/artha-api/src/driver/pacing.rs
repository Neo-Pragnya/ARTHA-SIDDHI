//! Virtual-clock pacing: at speed `s` the next event at virtual time `t` is due `(t − t₀)/s` wall
//! seconds after the anchor `(w₀, t₀)`. Gaps longer than [`GAP_SKIP_MS`] (overnight, weekends) are
//! skipped: the anchor jumps to the next event.

use artha_core::time::Ts;
use std::time::{Duration, Instant};

/// Virtual gaps longer than this are not waited for (30 virtual minutes), milliseconds.
pub const GAP_SKIP_MS: i64 = 30 * 60 * 1000;

/// Wall-clock anchor of the virtual clock.
#[derive(Debug, Default, Clone)]
pub struct Pacer {
    anchor: Option<(Instant, Ts)>,
}

impl Pacer {
    /// Forgets the anchor (after a pause, a step or a speed change).
    pub fn reset(&mut self) {
        self.anchor = None;
    }

    /// How long to wait at wall time `now` before stepping the event at virtual time `next`,
    /// with the clock at `clock` and `speed` virtual seconds per wall second (0 = unpaced).
    pub fn wait(&mut self, now: Instant, clock: Option<Ts>, next: Ts, speed: u32) -> Duration {
        if speed == 0 {
            return Duration::ZERO;
        }
        let gap = clock.map_or(0, |c| next.ms_since(c));
        let (w0, v0) = match self.anchor {
            Some(a) if gap <= GAP_SKIP_MS => a,
            Some(_) => (now, next),
            None => (now, clock.unwrap_or(next)),
        };
        self.anchor = Some((w0, v0));
        let virt_ms = next.ms_since(v0).max(0) as f64;
        let due = w0 + Duration::from_secs_f64(virt_ms / 1000.0 / f64::from(speed));
        due.saturating_duration_since(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use artha_core::time::MINUTE_MS;

    #[test]
    fn paces_minutes_at_sixty_times() {
        let mut p = Pacer::default();
        let w = Instant::now();
        let t = Ts(1_000_000_000_000);
        // First call anchors at the clock: the next minute is due one wall second later.
        let d = p.wait(w, Some(t), t.plus_ms(MINUTE_MS), 60);
        assert!((d.as_secs_f64() - 1.0).abs() < 1e-6);
        // Half a second later, half a second remains.
        let d = p.wait(w + Duration::from_millis(500), Some(t), t.plus_ms(MINUTE_MS), 60);
        assert!((d.as_secs_f64() - 0.5).abs() < 1e-6);
        // At 600x the same minute takes 0.1 s.
        p.reset();
        let d = p.wait(w, Some(t), t.plus_ms(MINUTE_MS), 600);
        assert!((d.as_secs_f64() - 0.1).abs() < 1e-6);
    }

    #[test]
    fn unpaced_and_gaps_are_immediate() {
        let mut p = Pacer::default();
        let w = Instant::now();
        let t = Ts(1_000_000_000_000);
        assert_eq!(p.wait(w, Some(t), t.plus_ms(MINUTE_MS), 0), Duration::ZERO);
        let _ = p.wait(w, Some(t), t.plus_ms(MINUTE_MS), 60);
        // Overnight: 17 hours later is due at once.
        assert_eq!(
            p.wait(w, Some(t), t.plus_ms(17 * 60 * MINUTE_MS), 60),
            Duration::ZERO
        );
    }
}
