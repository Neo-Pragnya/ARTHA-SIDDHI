//! Screener configuration (docs/06 §6). The types live in `artha_core::config` so they are part of
//! `RunConfig` and its hash; they are re-exported here.

pub use artha_core::config::{ScoreWeights, ScreenerConfig};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_toml_keeps_defaults_and_unknown_keys_fail() {
        let cfg: ScreenerConfig =
            serde_json::from_str(r#"{"max_candidates": 5, "weights": {"gap": 0.2}}"#).unwrap();
        assert_eq!(cfg.max_candidates, 5);
        assert_eq!(cfg.weights.gap, 0.2);
        assert_eq!(cfg.weights.activity, 0.25);
        assert_eq!(cfg.min_price, 5.0);
        assert!(serde_json::from_str::<ScreenerConfig>(r#"{"max_candidatez": 5}"#).is_err());
    }
}
