//! Session open and close, halts, bucket changes, cleaning of minute batches and the day-type
//! checkpoints. Model refits happen only here, at the open (docs/07 §1 rule 4).

use crate::kernel::Kernel;
use artha_core::calendar::et_instant;
use artha_core::events::{OutputBody, OutputEvent};
use artha_core::ids::SymbolId;
use artha_core::inference::{DayTypePosterior, PatternKind};
use artha_core::market::{Bar, Halt};
use artha_core::time::{MINUTE_MS, Timeframe, TradingDay, Ts};
use artha_eval::{Checkpoint, DayTypeSnapshot, SessionInference, SymbolInference, episode_probs};
use siddhi_models::fit_day_temperature;
use siddhi_patterns::{DayTypeFilter, day_type_prior, episode_scores, label_day};

/// Log loss floor of the temperature fit.
const LOSS_CLIP: f64 = 1e-6;

impl Kernel {
    /// `SessionOpen`: settlement, model refits, daily resets, the day's volatility context.
    pub(crate) fn on_session_open(&mut self, day: TradingDay, ts: Ts, out: &mut Vec<OutputEvent>) {
        let policy = self.inputs.cfg.policy.clone();
        self.clock.open(day, &policy);
        let since = self.clock.prev_open.unwrap_or(ts);
        self.market
            .start_day(since, usize::from(self.clock.session_len()));
        // 2. Ledger: T+1 settlement and the day's envelopes.
        self.book.portfolio.start_session(day, ts, &policy);
        if !self.in_burn_in() {
            // In burn-in the ledger stays untouched: the opening deposit lands in the reported stream.
            self.emit_ledger(ts, out);
        }
        self.pf_dirty = true;
        self.refit_models();
        self.open_symbols(day);
        self.scan.invalidation_due = false;
        let _ = self.on_bucket_tick(ts, out);
    }

    /// Scheduled refits at the open, fitted only on sessions closed before it.
    fn refit_models(&mut self) {
        let cfg = &self.inputs.cfg.siddhi;
        let m = &mut self.models;
        if self.clock.sessions_done > 0 {
            // The warm-up already ran the open of the first session.
            m.vol.on_session_open(m.vol_days);
        }
        m.regime.on_session_open(m.regime_days);
        let mut cal = siddhi_models::Calibrator::fit(cfg, &self.eval.cal_cases);
        let cases: Vec<&(DayTypeFilter, usize, [f64; 5])> = m.temp_cases.iter().flatten().collect();
        let n = cases.len() as u32;
        let loss = |t: f64| {
            let mut sum = 0.0;
            for (f, label, prior) in &cases {
                let p = f.class_probs(prior, t)[*label].max(LOSS_CLIP);
                sum -= p.ln();
            }
            sum / cases.len().max(1) as f64
        };
        cal.set_temperature(fit_day_temperature(n, cfg.day_temperature, loss));
        m.calibrator = cal;
        let mut counts = [0u32; 5];
        for c in &m.label_ring {
            for k in 0..5 {
                counts[k] += c[k];
            }
        }
        m.prior = day_type_prior(&counts);
    }

    /// Per symbol: feature reset, σ_day at the open, `rv_pace` context, impact inputs.
    fn open_symbols(&mut self, day: TradingDay) {
        let m = &mut self.models;
        m.cum_share = (0..390u16).map(|t| m.vol.cum_share(t)).collect();
        for s in 0..self.inputs.n() {
            let sid = SymbolId(s as u32);
            m.features[s].on_session_open(day);
            let sigma = m.vol.forecast_open(sid).filter(|x| x.is_finite() && *x > 0.0);
            m.sigma_open[s] = sigma;
            if let Some(sig) = sigma {
                m.features[s].set_vol_context(sig, &m.cum_share);
                if let Some(adv) = m.features[s].features().daily.adv20.filter(|a| *a > 0.0) {
                    self.book.liq.set(sid, sig, adv);
                }
            }
            m.features[s].set_halted(self.market.halted[s]);
            m.filters[s] = DayTypeFilter::from_config(&self.inputs.cfg.siddhi);
            m.snapshots[s].clear();
            m.pending_11[s] = None;
            self.book.last_stop_out[s] = None;
        }
    }

    /// `HaltChange`: the broker queues, the shadow tracker pauses, features mark the symbol.
    pub(crate) fn on_halt(&mut self, halt: &Halt, out: &mut Vec<OutputEvent>) {
        let s = halt.symbol.index();
        if s >= self.inputs.n() {
            let ts = halt.end.unwrap_or(halt.start);
            self.fault(
                out,
                ts,
                Some(halt.symbol),
                "unknown_symbol",
                "halt for an unknown symbol".into(),
            );
            return;
        }
        self.book.broker_on_halt(halt);
        let halted = halt.end.is_none();
        self.market.halted[s] = halted;
        self.models.features[s].set_halted(halted);
    }

    /// Emits `BucketChanged` when the bucket at `ts` differs from the current one; true when a bucket started.
    pub(crate) fn on_bucket_tick(&mut self, ts: Ts, out: &mut Vec<OutputEvent>) -> bool {
        let Some((from, to)) = self.clock.update_bucket(ts, &self.inputs.cfg.policy) else {
            return false;
        };
        self.emit.push(out, ts, OutputBody::BucketChanged { from, to });
        to.is_some()
    }

    /// The bars of a minute batch that are usable: known symbol, this minute, valid, one per
    /// symbol, sorted. Every other bar becomes a `DataFault` and is skipped (docs/02 §11).
    pub(crate) fn clean_bars(
        &mut self,
        ts: Ts,
        bars: &[(SymbolId, Bar)],
        out: &mut Vec<OutputEvent>,
    ) -> Vec<(SymbolId, Bar)> {
        let n = self.inputs.n();
        let mut kept: Vec<(SymbolId, Bar)> = Vec::with_capacity(bars.len());
        let mut faults: Vec<(SymbolId, &'static str, String)> = Vec::new();
        let bar_ts = ts.plus_ms(-MINUTE_MS);
        for (s, b) in bars {
            if s.index() >= n {
                faults.push((*s, "unknown_symbol", format!("bar for symbol {}", s.0)));
            } else if b.ts != bar_ts {
                faults.push((
                    *s,
                    "out_of_order_bar",
                    format!("bar of {} in the batch of {ts}", b.ts),
                ));
            } else if let Err(f) = b.validate() {
                faults.push((*s, f.code(), format!("invalid bar at {}", b.ts)));
            } else {
                kept.push((*s, *b));
            }
        }
        kept.sort_by_key(|(s, _)| *s);
        let mut unique: Vec<(SymbolId, Bar)> = Vec::with_capacity(kept.len());
        for (s, b) in kept {
            if unique.last().is_some_and(|(p, _)| *p == s) {
                faults.push((s, "duplicate_bar", format!("second bar at {}", b.ts)));
            } else {
                unique.push((s, b));
            }
        }
        faults.sort_by_key(|f| f.0);
        for (s, code, detail) in faults {
            self.fault(out, ts, Some(s), code, detail);
        }
        unique
    }

    /// Day-type snapshots at 10:00, 11:00, 13:00 and 15:00 ET for the inference record, and the
    /// 11:00 filter states for the temperature fit.
    pub(crate) fn stage_checkpoints(&mut self, ts: Ts) {
        let Some(day) = self.clock.day else { return };
        let Some(cp) = Checkpoint::ALL.into_iter().find(|c| {
            let (h, m) = c.hour_minute();
            et_instant(day, h, m) == ts
        }) else {
            return;
        };
        if self.clock.minute(ts).is_none() {
            return;
        }
        let prior = self.models.prior;
        for s in 0..self.inputs.n() {
            if self.inputs.universe.symbols[s].is_benchmark || !self.models.filters[s].is_ready() {
                continue;
            }
            let post = self.posterior(s, ts);
            self.models.snapshots[s].push(DayTypeSnapshot::from_posterior(cp, &post));
            if cp == Checkpoint::T1100 {
                self.models.pending_11[s] = Some((self.models.filters[s].clone(), prior));
            }
        }
    }

    /// The day-type posterior of symbol `s` at `ts`, with the temperature's status and case count.
    pub(crate) fn posterior(&self, s: usize, ts: Ts) -> DayTypePosterior {
        let m = &self.models;
        let t = m.calibrator.temperature();
        let mut post = m.filters[s].posterior(&m.prior, t.t, ts);
        for p in &mut post.probs {
            p.status = t.status;
            p.n = t.n;
        }
        post
    }

    /// `SessionClose`: broker expiries, shadow close, daily features, daily inference, labels,
    /// the daily ranking and the session summary.
    pub(crate) fn on_session_close(&mut self, day: TradingDay, ts: Ts, out: &mut Vec<OutputEvent>) {
        if !self.clock.in_session || self.clock.day != Some(day) {
            self.fault(
                out,
                ts,
                None,
                "unexpected_session_close",
                format!("close of {day}"),
            );
            return;
        }
        // 1–2. Day orders expire; shadow plans resolve.
        self.stage_broker_close(ts, out);
        // 4. Daily features: the benchmark first.
        let b = self.inputs.universe.benchmark.index();
        self.models.features[b].on_session_close(day, None);
        let bench_ret = self.models.features[b].features().daily.ret_1d;
        for s in 0..self.inputs.n() {
            if s != b {
                self.models.features[s].on_session_close(day, bench_ret);
            }
        }
        // 5. Daily ranking.
        self.run_scan(ts, self.clock.session_len(), out, false);
        // 6. Daily inference: volatility, regime, retrospective labels, the record.
        self.close_models(day, ts, out);
        // 11. Evaluation.
        self.clock.close();
        self.close_evaluation(day, ts, out);
        if self.in_burn_in() {
            self.close_burn_in_session(ts);
        }
        let _ = self.on_bucket_tick(ts, out);
    }

    fn close_models(&mut self, day: TradingDay, ts: Ts, out: &mut Vec<OutputEvent>) {
        let n = self.inputs.n();
        let b = self.inputs.universe.benchmark.index();
        let cfg_prior = self.inputs.cfg.siddhi.day_prior_sessions.max(1) as usize;
        let len = usize::from(self.clock.session_len());
        let open = self.clock.bounds.map_or(ts, |x| x.open);
        let mut counts = [0u32; 5];
        let mut cases = Vec::new();
        let mut symbols = Vec::with_capacity(n);
        for s in 0..n {
            let sid = SymbolId(s as u32);
            let (prev, last) = (self.market.prev_reg_close[s], self.market.reg_last[s]);
            let ret = match (prev, last) {
                (Some(p), Some(c)) if p > 0.0 => (c / p).ln(),
                _ => f64::NAN,
            };
            let rv = if self.market.minutes_today[s] > 0 {
                self.market.rv_today[s]
            } else {
                f64::NAN
            };
            let full = len == 390 && self.market.minutes_today[s] as usize == len;
            let sq: &[f64] = if full { &self.market.sq_returns[s] } else { &[] };
            self.models.vol.on_session_close(sid, ret, rv, sq);
            if s == b {
                let r = self.models.regime.on_session_close(ret, rv.ln(), ts);
                self.models.regime_close = r.clone();
                self.emit.push(out, ts, OutputBody::RegimeUpdated(r));
            }
            if last.is_some() {
                self.market.prev_reg_close[s] = last;
            }
            if self.inputs.universe.symbols[s].is_benchmark {
                continue;
            }
            let sigma = self.models.sigma_open[s];
            let bars5: Vec<_> = self.models.features[s]
                .bars(Timeframe::M5)
                .iter()
                .filter(|x| x.ts >= open && x.ts < ts && x.session == artha_core::time::Session::Regular)
                .copied()
                .collect();
            let label = match sigma {
                Some(sg) if !bars5.is_empty() => Some(label_day(&bars5, sg)),
                _ => None,
            };
            let idx = label.and_then(|l| PatternKind::INTRADAY.iter().position(|k| *k == l));
            if let Some(k) = idx {
                counts[k] += 1;
                if let Some((f, prior)) = self.models.pending_11[s].take() {
                    cases.push((f, k, prior));
                }
            }
            let fs = self.models.features[s].features();
            let post = self.scan.posterior[s].as_ref().filter(|p| p.as_of >= open);
            let ep = episode_scores(&fs.daily, &fs.intraday, post, sigma.unwrap_or(0.0));
            symbols.push(SymbolInference {
                symbol: sid,
                day_type: std::mem::take(&mut self.models.snapshots[s]),
                episode: Some(episode_probs(&ep)),
                sigma_day: sigma,
                label,
            });
        }
        self.models.vol_days += 1;
        self.models.regime_days += 1;
        let m = &mut self.models;
        m.label_ring.push_back(counts);
        while m.label_ring.len() > cfg_prior {
            m.label_ring.pop_front();
        }
        m.temp_cases.push_back(cases);
        while m.temp_cases.len() > cfg_prior {
            m.temp_cases.pop_front();
        }
        let regime = m.regime_close.warm.then_some(m.regime_close.probs);
        self.eval
            .record
            .sessions
            .push(SessionInference { day, regime, symbols });
    }
}
