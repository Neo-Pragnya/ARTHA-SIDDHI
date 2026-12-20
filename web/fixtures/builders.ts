/**
 * Typed fixture builders. Everything here is typed against `lib/types.ts`, so a contract change breaks the fixtures
 * at compile time. Defaults follow the specification: bucket table docs/08 §2, policy docs/09 §5–6, configuration
 * docs/05 §12, 07 §9, 08 §6, 10 §7.
 */
import type {
  BucketId,
  BucketWindow,
  BurnInSummary,
  CalibrationStatus,
  ConfigDefaults,
  Evidence,
  ExecConfig,
  MarketConfig,
  Policy,
  Prob,
  RiskCheck,
  RiskCode,
  RunConfig,
  RunInfo,
  ScreenerConfig,
  SiddhiConfig,
  StrategiesConfig,
} from '../src/lib/types.ts';

export const BUCKETS: readonly BucketWindow[] = [
  {
    id: 'premarket',
    start: [7, 0],
    end: [9, 30],
    weight_num: 10,
    weight_den: 110,
    enabled: false,
    entries: true,
    entry_cutoff_min: 0,
  },
  {
    id: 'open',
    start: [9, 30],
    end: [10, 30],
    weight_num: 25,
    weight_den: 110,
    enabled: true,
    entries: true,
    entry_cutoff_min: 0,
  },
  {
    id: 'late_morning',
    start: [10, 30],
    end: [11, 30],
    weight_num: 15,
    weight_den: 110,
    enabled: true,
    entries: true,
    entry_cutoff_min: 0,
  },
  {
    id: 'midday',
    start: [11, 30],
    end: [13, 30],
    weight_num: 10,
    weight_den: 110,
    enabled: true,
    entries: true,
    entry_cutoff_min: 0,
  },
  {
    id: 'observation',
    start: [13, 30],
    end: [14, 0],
    weight_num: 0,
    weight_den: 110,
    enabled: true,
    entries: false,
    entry_cutoff_min: 0,
  },
  {
    id: 'afternoon',
    start: [14, 0],
    end: [15, 0],
    weight_num: 15,
    weight_den: 110,
    enabled: true,
    entries: true,
    entry_cutoff_min: 0,
  },
  {
    id: 'power_hour',
    start: [15, 0],
    end: [16, 0],
    weight_num: 10,
    weight_den: 110,
    enabled: true,
    entries: true,
    entry_cutoff_min: 20,
  },
  {
    id: 'overnight',
    start: [15, 50],
    end: [9, 30],
    weight_num: 25,
    weight_den: 110,
    enabled: false,
    entries: true,
    entry_cutoff_min: 0,
  },
];

/** Playbook ids by bucket (docs/08 §2, §4). */
export const PLAYBOOKS: Record<BucketId, readonly string[]> = {
  premarket: [],
  open: ['orb_long'],
  late_morning: ['vwap_pullback_long', 'plunge_reclaim_long'],
  midday: ['range_revert_long'],
  observation: [],
  afternoon: ['range_break_long', 'vwap_pullback_long'],
  power_hour: ['power_hour_long'],
  overnight: [],
};

/** The bucket in effect at a New York wall time (minutes from midnight), or null outside every window. */
export function bucketAtMinute(min: number): BucketId | null {
  for (const b of BUCKETS) {
    if (b.id === 'overnight') continue;
    const s = b.start[0] * 60 + b.start[1];
    const e = b.end[0] * 60 + b.end[1];
    if (min >= s && min < e) return b.id;
  }
  return null;
}

export const EXEC_DEFAULTS: ExecConfig = {
  version: 1,
  max_participation: 0.1,
  impact_coeff: 0.7,
  stop_slippage_bps: 5,
  commission_per_share: 0,
  sec_fee_per_million: 27.8,
  taf_per_share: 0.000166,
  taf_cap: 8.3,
  same_bar_stop: true,
};

export const POLICY_DEFAULTS: Policy = {
  version: 1,
  illustrative_buckets: true,
  buckets: [...BUCKETS],
  flat_by: [15, 50],
  allow_short: false,
  allow_overnight: false,
  allow_premarket: false,
  min_price: 5,
  risk_per_trade: 0.005,
  kelly_fraction: 0.25,
  kelly_enabled: true,
  max_position_frac: 0.1,
  max_symbol_frac: 0.1,
  max_sector_frac: 0.3,
  max_gross_frac: 0.7,
  max_open_positions: 8,
  max_open_risk: 0.02,
  max_daily_loss: 0.015,
  max_drawdown: 0.06,
  flatten_on_kill: true,
  max_adv_frac: 0.005,
  max_participation: 0.1,
  fill_minutes: 10,
  min_notional: 500,
  market_buffer: 0.005,
  max_spread_bps: 25,
  max_data_age_s: 120,
  min_stop_ticks: 3,
  max_orders_per_min: 30,
  pump_block: 60,
  restricted_catalysts: ['offering', 'promotion'],
  exec: EXEC_DEFAULTS,
};

export const MARKET_DEFAULTS: MarketConfig = {
  version: 1,
  universe_size: 40,
  warmup_days: 80,
  regime_history_days: 500,
  intraday_history_days: 22,
  premarket: true,
  regime_speed: 1,
  initial_regime: null,
  catalyst_rate: 0.015,
  halts: true,
  scripts: [],
  future_splice: null,
  drift_scale: 1,
};

export const SIDDHI_DEFAULTS: SiddhiConfig = {
  version: 2,
  ewma_lambda: 0.94,
  har_weight: 0.7,
  har_refit_every: 5,
  pace_tau0: 0.25,
  regime_refit_every: 5,
  regime_window: 750,
  regime_sticky_alpha: 20,
  regime_stress_vol: 0.3,
  regime_drift_band: 0.08,
  regime_label_vol_se: 0.1,
  regime_prob_floor: 0.04,
  day_noise: 0.85,
  day_temperature: 1.5,
  day_prior_sessions: 60,
  outcome_method: 'monte_carlo',
  outcome_entry_model: 'immediate',
  outcome_pairs: 2048,
  outcome_t_dof: 5,
  drift_shrink: 0.5,
  drift_cap: 0.75,
  cal_min_cases: 20,
  cal_full_cases: 100,
  cal_shrink_k: 50,
  cal_block_min: 20,
};

export const STRATEGY_IDS = [
  'orb_long',
  'vwap_pullback_long',
  'plunge_reclaim_long',
  'range_revert_long',
  'range_break_long',
  'power_hour_long',
] as const;

export const STRATEGIES_DEFAULTS: StrategiesConfig = {
  version: 1,
  min_rr: 1.2,
  min_edge_r: 0.05,
  max_plans_per_scan: 6,
  cooldown_after_stop_min: 30,
  stress_block: 0.5,
  shadow_enabled: true,
  shadow_cooldown_min: 30,
  max_shadow_per_scan: 12,
  max_live_shadow: 400,
  strategies: STRATEGY_IDS.map((id) => ({
    id,
    enabled: id !== 'range_revert_long',
    breakeven_at_r: id === 'orb_long' ? 1 : null,
    params: (id === 'orb_long'
      ? { min_p_trend_up: 0.35, max_p_spike_fade: 0.35, min_rvol: 1.5 }
      : { min_rvol: 1.2 }) as Record<string, number>,
  })),
};

/** The engine's screener defaults (config/screener.toml, as `GET /config/defaults` returned them on 2026-12-19). */
export const SCREENER_DEFAULTS: ScreenerConfig = {
  version: 1,
  min_price: 5,
  max_price: 1000,
  min_dollar_adv: 5_000_000,
  min_atr_pct: 0.012,
  max_atr_pct: 0.15,
  max_spread_bps: 25,
  pump_block: 60,
  pump_tag: 40,
  max_candidates: 20,
  max_rejected: 30,
  early_session_min: 15,
  gap_tag_sigma: 1.5,
  high_rvol: 2,
  trend_day_efficiency: 0.5,
  trend_day_sigma: 1,
  near_high_dist: -0.02,
  excluded: [],
  weights: { activity: 0.25, movement: 0.2, range: 0.15, liquidity: 0.15, gap: 0.1, structure: 0.1, catalyst: 0.05 },
};

export const CONFIG_DEFAULTS: ConfigDefaults = {
  market: MARKET_DEFAULTS,
  policy: POLICY_DEFAULTS,
  strategies: STRATEGIES_DEFAULTS,
  siddhi: SIDDHI_DEFAULTS,
  screener: SCREENER_DEFAULTS,
  burn_in_sessions: 5,
  preset: null,
  market_preset: null,
};

/** Every risk code in the gate's fixed order (docs/03 §6), with the default limit of docs/09 §5. */
export const RISK_ORDER: readonly [RiskCode, number][] = [
  ['environment_refused', 0],
  ['kill_switch', 0],
  ['daily_loss_limit', 0.015],
  ['drawdown_limit', 0.06],
  ['stale_data', 120],
  ['halted', 0],
  ['outside_session', 0],
  ['bucket_closed', 0],
  ['side_not_allowed', 0],
  ['price_below_min', 5],
  ['pump_risk', 60],
  ['event_restricted', 0],
  ['zero_quantity', 0],
  ['invalid_stop', 0],
  ['insufficient_cash', 0],
  ['bucket_envelope', 0],
  ['position_cap', 10_000],
  ['symbol_concentration', 10_000],
  ['sector_cap', 30_000],
  ['gross_exposure', 70_000],
  ['max_open_positions', 8],
  ['open_risk', 2_000],
  ['liquidity_cap', 0],
  ['spread_wide', 25],
  ['order_rate', 30],
  ['duplicate_intent', 0],
  ['overnight_not_allowed', 0],
];

/**
 * A full set of checks; `values` overrides a check's value, `fail` lists the codes that fail and `limits` overrides
 * the default limit of a check (for limits that depend on the account, such as available cash).
 */
export function riskChecks(
  values: Partial<Record<RiskCode, number>>,
  fail: readonly RiskCode[] = [],
  limits: Partial<Record<RiskCode, number>> = {},
): RiskCheck[] {
  return RISK_ORDER.map(([code, limit]) => ({
    code,
    passed: !fail.includes(code),
    value: values[code] ?? 0,
    limit: limits[code] ?? limit,
    binding: null,
  }));
}

export function evidence(
  key: string,
  value: number | null,
  norm: number | null,
  weight: number,
  note?: string,
): Evidence {
  return { key, value, norm, weight, missing: value === null, note: note ?? (value === null ? 'warming up' : null) };
}

export function prob(p: number, status: CalibrationStatus, n: number, width = 0.07): Prob {
  const c = Math.min(1, Math.max(0, p));
  return {
    p: c,
    raw: Math.min(1, Math.max(0, c + 0.02)),
    lo: Math.max(0, c - width),
    hi: Math.min(1, c + width),
    status,
    n,
  };
}

export function runConfig(
  id: string,
  seed: number,
  startDay: string,
  sessions: number,
  label: string | null,
): RunConfig {
  return {
    id,
    mode: 'paper',
    env: 'paper',
    seed,
    market: MARKET_DEFAULTS,
    policy: POLICY_DEFAULTS,
    strategies: STRATEGIES_DEFAULTS,
    siddhi: SIDDHI_DEFAULTS,
    screener: SCREENER_DEFAULTS,
    start_day: startDay,
    sessions,
    starting_cash: 100_000,
    config_hash: 'f3b1c0de9a7e44b2a1d05c6e8f9b2a7c4d3e1f0a9b8c7d6e5f4a3b2c1d0e9f8a',
    label,
    burn_in_sessions: 5,
  };
}

export function runInfo(
  config: RunConfig,
  status: RunInfo['status'],
  clock: string | null,
  done: number,
  seq: number,
): RunInfo {
  return {
    config,
    status,
    created_wall: '2025-01-14T12:00:00.000Z',
    clock,
    sessions_done: done,
    last_seq: seq,
    burn_in: BURN_IN_FIXTURE,
    truth_revealed: false,
  };
}

/** The burn-in summary of the fixture run (shape of `RunInfo.burn_in`; numbers like a 5-session burn-in at seed 7). */
export const BURN_IN_FIXTURE: BurnInSummary = {
  sessions: 5,
  plans: 19,
  entered: 8,
  resolved: 19,
  by_strategy: [
    { strategy: { id: 'orb_long', version: 1 }, entered: 3, target: 1, stop: 2, timeout: 0 },
    { strategy: { id: 'power_hour_long', version: 1 }, entered: 5, target: 0, stop: 3, timeout: 2 },
  ],
};
