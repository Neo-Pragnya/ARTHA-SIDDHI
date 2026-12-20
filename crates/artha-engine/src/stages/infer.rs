//! Stage 6 — inference (docs/07): at each scan, the regime nowcast and, for the eligible candidates
//! and the held symbols, the day-type posterior, episode hypotheses and volatility forecast.

use crate::kernel::Kernel;
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::inference::{InferenceResult, VolForecast, VolMethod};
use artha_core::plan::AbstainCode;
use artha_core::time::Ts;
use siddhi_patterns::{day_type_hypotheses, episode_scores};

/// The forecast used when a symbol has none yet (inference then abstains with `NotWarm`).
const NO_FORECAST: VolForecast = VolForecast {
    sigma_day: 0.0,
    sigma_rem: 0.0,
    sigma_min: 0.0,
    ewma: None,
    har: None,
    method: VolMethod::Ewma,
};

impl Kernel {
    /// Stage 6 at a scan minute.
    pub(crate) fn stage_infer(&mut self, ts: Ts, out: &mut Vec<OutputEvent>) {
        let m = self.clock.minute(ts).unwrap_or(0);
        let len = f64::from(self.clock.session_len().max(1));
        let b = self.inputs.universe.benchmark.index();
        let ret_sofar = match (self.market.reg_open[b], self.market.reg_last[b]) {
            (Some(o), Some(c)) if o > 0.0 => (c / o).ln(),
            _ => 0.0,
        };
        let regime = self.models.regime.nowcast(
            ret_sofar,
            self.market.rv_today[b],
            f64::from(m) / len,
            self.models.vol.cum_share(m),
            ts,
        );
        self.emit.push(out, ts, OutputBody::RegimeUpdated(regime.clone()));
        self.scan.regime = Some(regime.clone());
        let held = self.held_flags();
        let targets: Vec<usize> = self
            .scan
            .candidates
            .iter()
            .map(|c| c.symbol.index())
            .filter(|&s| held[s] || self.scan.by_symbol[s].as_ref().is_some_and(|c| c.eligible))
            .collect();
        let version = self.inputs.cfg.siddhi.version;
        for s in targets {
            let post = self.posterior(s, ts);
            let fs = self.models.features[s].features();
            let sigma = self.models.sigma_open[s];
            let sg = sigma.unwrap_or(0.0);
            let vf = self.scan.vol[s];
            let abstain = if self.market.halted[s] {
                Some(AbstainCode::Halted)
            } else if !fs.quality.warm || vf.is_none() || sigma.is_none() {
                Some(AbstainCode::NotWarm)
            } else if fs.quality.stale {
                Some(AbstainCode::StaleData)
            } else {
                None
            };
            let inf = InferenceResult {
                symbol: fs.symbol,
                as_of: ts,
                regime: regime.clone(),
                intraday: day_type_hypotheses(&post, &fs.intraday, sg),
                multiday: episode_scores(&fs.daily, &fs.intraday, Some(&post), sg),
                vol: vf.unwrap_or(NO_FORECAST),
                abstain,
                model_version: version,
            };
            self.emit.push(out, ts, OutputBody::InferenceUpdated(inf.clone()));
            self.scan.inference[s] = Some(inf);
            self.scan.posterior[s] = Some(post);
        }
    }
}
