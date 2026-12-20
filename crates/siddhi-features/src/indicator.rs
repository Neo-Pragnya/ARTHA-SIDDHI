//! The `Indicator` trait and `batch` (docs/06 §1).

/// A streaming indicator: a small state machine updated once per completed input.
pub trait Indicator {
    /// One input (a price, a bar, or a tuple).
    type Input;
    /// The value produced once warm.
    type Output;
    /// Feeds one completed input; `None` until the indicator has its full window.
    fn update(&mut self, x: &Self::Input) -> Option<Self::Output>;
    /// Inputs needed before the first `Some`.
    fn warmup(&self) -> usize;
    /// Returns to the freshly constructed state.
    fn reset(&mut self);
}

/// Batch evaluation, defined as folding the stream (there is no second formula).
pub fn batch<I: Indicator>(mut ind: I, xs: &[I::Input]) -> Vec<Option<I::Output>> {
    xs.iter().map(|x| ind.update(x)).collect()
}
