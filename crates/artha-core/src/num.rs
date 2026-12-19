//! Helpers that keep `NaN` and infinities off the wire (docs/03 §1: missing is `null`, never `NaN`).

use serde::{Deserialize, Deserializer, Serializer};

/// `Some(x)` when `x` is finite, otherwise `None`. Use it whenever a computed `f64` fills an `Option<f64>`.
pub fn finite(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}

/// `x` when finite, otherwise `fallback`.
pub fn finite_or(x: f64, fallback: f64) -> f64 {
    if x.is_finite() { x } else { fallback }
}

/// Maps a non-finite value inside an option to `None`.
pub fn finite_opt(x: Option<f64>) -> Option<f64> {
    x.and_then(finite)
}

/// True when every value is finite.
pub fn all_finite(xs: &[f64]) -> bool {
    xs.iter().all(|x| x.is_finite())
}

/// Serde helper for plain `f64` fields that must be finite: refuses to serialise `NaN`/infinity.
///
/// Use with `#[serde(with = "artha_core::num::strict_f64")]`.
pub mod strict_f64 {
    use super::{Deserialize, Deserializer, Serializer};

    /// Serialises a finite `f64`; errors on `NaN` or infinity.
    pub fn serialize<S: Serializer>(x: &f64, s: S) -> Result<S::Ok, S::Error> {
        if x.is_finite() {
            s.serialize_f64(*x)
        } else {
            Err(serde::ser::Error::custom(format!(
                "non-finite value {x} must not be serialised"
            )))
        }
    }

    /// Deserialises an `f64`.
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
        f64::deserialize(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize, Debug, PartialEq)]
    struct Holder {
        x: Option<f64>,
        #[serde(with = "strict_f64")]
        y: f64,
    }

    #[test]
    fn nan_becomes_null_and_reads_back_as_none() {
        let h = Holder {
            x: Some(f64::NAN),
            y: 1.0,
        };
        let json = serde_json::to_string(&h).unwrap();
        assert_eq!(json, r#"{"x":null,"y":1.0}"#);
        let back: Holder = serde_json::from_str(&json).unwrap();
        assert_eq!(back.x, None);
        assert!(!json.contains("NaN"));
    }

    #[test]
    fn strict_refuses_nan() {
        let h = Holder { x: None, y: f64::NAN };
        assert!(serde_json::to_string(&h).is_err());
        assert_eq!(finite(f64::INFINITY), None);
        assert_eq!(finite_opt(Some(2.0)), Some(2.0));
        assert_eq!(finite_or(f64::NAN, 0.5), 0.5);
        assert!(!all_finite(&[1.0, f64::NAN]));
    }
}
