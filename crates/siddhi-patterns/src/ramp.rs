//! The clamped linear ramp and the weighted-score helper shared by the episode scores and the pump flag.

use artha_core::screener::Evidence;

/// Clamped linear map of `x` from `lo → 0` to `hi → 1`; works in either direction (`lo > hi` ramps
/// down, e.g. `ramp(price, 10, 1)`). Unitless; `None` when `x` is missing or not finite, or `lo == hi`.
pub fn ramp(x: Option<f64>, lo: f64, hi: f64) -> Option<f64> {
    let x = x.filter(|v| v.is_finite())?;
    let span = hi - lo;
    if span == 0.0 {
        return None;
    }
    Some(((x - lo) / span).clamp(0.0, 1.0))
}

/// One scored component: evidence key, raw value, normalised value and nominal weight.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Component {
    pub key: &'static str,
    pub value: Option<f64>,
    pub norm: Option<f64>,
    pub weight: f64,
}

impl Component {
    /// A component; `norm` is dropped when `value` is missing or either is not finite.
    pub fn new(key: &'static str, value: Option<f64>, norm: Option<f64>, weight: f64) -> Self {
        let value = value.filter(|v| v.is_finite());
        let norm = if value.is_some() {
            norm.filter(|v| v.is_finite())
        } else {
            None
        };
        Self {
            key,
            value,
            norm,
            weight,
        }
    }
}

/// `Σ w·norm / Σ w` over present components (missing ones drop out and the weights are renormalised),
/// with evidence carrying the renormalised weights; `None` when every component is missing.
pub(crate) fn weighted(components: &[Component]) -> (Option<f64>, Vec<Evidence>) {
    let total: f64 = components
        .iter()
        .filter(|c| c.norm.is_some())
        .map(|c| c.weight)
        .sum();
    let score = (total > 0.0).then(|| {
        components
            .iter()
            .filter_map(|c| c.norm.map(|n| n * c.weight))
            .sum::<f64>()
            / total
    });
    let evidence = components
        .iter()
        .map(|c| {
            let w = match c.norm {
                Some(_) if total > 0.0 => c.weight / total,
                _ => 0.0,
            };
            let mut e = Evidence::new(c.key, c.value, c.norm, w);
            if c.norm.is_none() {
                e.missing = true;
                e = e.with_note("missing; weight renormalised over the other components");
            }
            e
        })
        .collect();
    (score, evidence)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramp_both_directions() {
        assert_eq!(ramp(Some(5.0), 0.0, 10.0), Some(0.5));
        assert_eq!(ramp(Some(-1.0), 0.0, 10.0), Some(0.0));
        assert_eq!(ramp(Some(1.0), 10.0, 1.0), Some(1.0));
        assert_eq!(ramp(Some(10.0), 10.0, 1.0), Some(0.0));
        assert_eq!(ramp(Some(5.5), 10.0, 1.0), Some(0.5));
        assert_eq!(ramp(None, 0.0, 1.0), None);
        assert_eq!(ramp(Some(f64::NAN), 0.0, 1.0), None);
    }

    #[test]
    fn missing_components_renormalise() {
        let cs = [
            Component::new("a", Some(1.0), Some(1.0), 0.25),
            Component::new("b", None, Some(0.0), 0.75),
        ];
        let (s, ev) = weighted(&cs);
        assert_eq!(s, Some(1.0));
        assert!(ev[1].missing);
        assert_eq!(ev[0].weight, 1.0);
        let (s, _) = weighted(&[Component::new("x", None, None, 1.0)]);
        assert_eq!(s, None);
    }
}
