//! Samples of inference posteriors, resolutions, evaluation, truth and configuration types.
#![allow(clippy::wildcard_imports)]

use super::*;

/// A day-type posterior.
pub fn day_type_posterior() -> DayTypePosterior {
    let fit = TemplateFit {
        kind: PatternKind::TrendUp,
        amplitude: 1.2,
        peak_tau: None,
        width: Some(0.2),
        retrace: None,
        llr: 3.5,
    };
    DayTypePosterior {
        as_of: ts(),
        probs: [prob(); 5],
        best: vec![fit],
        drift_path: vec![0.01, 0.02],
        type_drift_paths: Vec::new(),
        temperature: 1.5,
    }
}

/// A shadow resolution.
pub fn resolution() -> PlanResolution {
    PlanResolution {
        plan: PlanId(1),
        resolved: ts().plus_minutes(40),
        outcome: ShadowOutcome::Target,
        r: 2.0,
        mae_r: 0.3,
        mfe_r: 2.1,
        entered: Some(ts().plus_minutes(2)),
    }
}

/// Group statistics with a few values.
pub fn group_stats() -> GroupStats {
    GroupStats {
        trades: 3,
        wins: 2,
        net: Money::from_dollars(12.5),
        win_rate: Some(2.0 / 3.0),
        expectancy_ci: Some(Interval { lo: -0.2, hi: 0.8 }),
        ..GroupStats::empty("all")
    }
}

/// An evaluation summary with counts.
pub fn eval_summary() -> EvalSummary {
    EvalSummary {
        overall: group_stats(),
        abstentions: vec![AbstainCount {
            code: AbstainCode::NoSetup,
            count: 4,
        }],
        rejections: vec![RiskCodeCount {
            code: RiskCode::SpreadWide,
            count: 1,
        }],
        ..EvalSummary::empty(ts(), Money::from_dollars(100_000.0))
    }
}

/// A calibration report.
pub fn calibration_report() -> CalibrationReport {
    CalibrationReport {
        n: 40,
        base_rate: 0.4,
        brier: 0.22,
        brier_baseline: 0.24,
        brier_skill: 0.083,
        log_loss: 0.64,
        log_loss_baseline: 0.67,
        ece: 0.03,
        bins: vec![ReliabilityBin {
            lo: 0.4,
            hi: 0.5,
            n: 10,
            mean_stated: 0.45,
            observed: 0.5,
            ci: Interval { lo: 0.24, hi: 0.76 },
        }],
        by_strategy: vec![StrategyBrier {
            id: "orb_long".into(),
            n: 40,
            brier: 0.22,
            brier_baseline: 0.24,
            offset_delta: 0.02,
            offset_weight: 40.0 / 90.0,
        }],
        status_counts: vec![StatusCount {
            status: CalibrationStatus::Shrunk,
            count: 40,
        }],
        from_shadow: 0,
        from_burn_in: 0,
    }
}

/// A truth report.
pub fn truth_report() -> TruthReport {
    TruthReport {
        sessions: 5,
        regime_accuracy: 0.8,
        regime_log_loss: 0.5,
        regime_log_loss_uniform: 1.386,
        regime_log_loss_climatology: 1.13,
        regime_accuracy_climatology: 0.6,
        regime_brier: 0.3,
        regime_brier_uniform: 0.75,
        regime_brier_climatology: 0.56,
        regime_persistence_accuracy: 0.75,
        regime_mean_delay: None,
        labeller: Confusion {
            labels: PatternKind::INTRADAY.to_vec(),
            counts: vec![vec![1, 0], vec![0, 1]],
        },
        labeller_accuracy: 1.0,
        day_type: vec![TimedScore {
            at: "10:00".into(),
            n: 5,
            log_loss: 1.2,
            log_loss_uniform: 1.609,
            log_loss_freq: 1.5,
            top1: 0.4,
            top1_climatology: 0.4,
        }],
        episode_top1: 0.5,
        episode_log_loss: 1.4,
        episode_log_loss_freq: 1.6,
        vol_corr: 0.6,
        vol_ratio: 1.05,
        vol_mape: 0.2,
        plans_by_true_day_type: vec![PlansByDayType {
            strategy: "orb_long".into(),
            true_type: PatternKind::TrendUp,
            plans: 3,
            entered: 2,
            target_rate: Some(0.5),
            mean_r: None,
        }],
        day_type_first_confident: FirstConfident {
            by_checkpoint: vec![FirstConfidentAt {
                at: "10:00".into(),
                count: 2,
            }],
            never: 1,
        },
    }
}

/// A completed one-seed backtest report.
pub fn backtest_report() -> BacktestReport {
    let spread = Spread {
        median: 0.01,
        p05: -0.02,
        p95: 0.03,
    };
    BacktestReport {
        report_id: "bt_1".into(),
        label: None,
        config_hash: run_config().config_hash,
        synthetic: true,
        market_model_version: crate::config::MARKET_MODEL_VERSION,
        status: "completed".into(),
        seeds: vec![SeedResult {
            seed: 7,
            run_id: RunId::from_u64(1),
            summary: eval_summary(),
            output_hash: "ab".into(),
        }],
        net_return: spread,
        expectancy_r: Some(spread),
        sharpe: Some(spread),
        max_drawdown: spread,
        positive_share: 1.0,
        pooled: eval_summary(),
        groups: vec![GroupSet {
            by: "strategy".into(),
            stats: vec![group_stats()],
        }],
        calibration: calibration_report(),
        truth: truth_report(),
        trials: 1,
        dsr: None,
        notice: SYNTHETIC_NOTICE.into(),
        equity_band: vec![EquityBandPoint {
            day_index: 0,
            p05: 0.998,
            p50: 1.001,
            p95: 1.004,
        }],
    }
}

/// Truth of one session.
pub fn truth_session() -> TruthSession {
    TruthSession {
        day: day(),
        regime: RegimeState::Bull,
        factor_day_type: PatternKind::Range,
        symbols: vec![TruthSymbolDay {
            symbol: SymbolId(1),
            day: day(),
            episode: PatternKind::Rally,
            episode_day: 1,
            episode_len: 4,
            day_type: PatternKind::TrendUp,
            knots: vec![(0.0, 0.0), (1.0, 1.2)],
            sigma_day: 0.02,
            gap: 0.004,
            catalyst: Some(9),
            hod_min: 380,
            lod_min: 3,
            halts: 0,
            scripted: false,
        }],
    }
}

/// Every market script variant and a future splice.
pub fn market_scripts() -> (Vec<Script>, FutureSplice) {
    let scripts = vec![
        Script::RegimeTour,
        Script::DayTypeGallery,
        Script::Force {
            symbol: SymbolId(2),
            day_offset: 1,
            episode: None,
            day_type: Some(PatternKind::Range),
        },
        Script::PumpClassic { symbol: SymbolId(3) },
        Script::DataFaults { rate: 0.01 },
        Script::StressGap { day_offset: 2 },
    ];
    (
        scripts,
        FutureSplice {
            day: day(),
            minute: 120,
            seed: 99,
        },
    )
}

/// The default server configuration.
pub fn artha_config() -> ArthaConfig {
    ArthaConfig::default()
}
