//! The catalogue of docs/plan/wp-46-case-library.md §4: every member that must have a case, as a
//! `covers` tag. The member lists come from the `artha-core` enums (an exhaustive `match` beside
//! each list breaks the build when a member is added), the playbook registry and the playbook
//! conditions of docs/08 §4.

use super::file::CaseFile;
use crate::cases::rows::wire;
use artha_core::inference::{PatternKind, RegimeState};
use artha_core::ledger::LedgerKind;
use artha_core::order::{OrderRole, OrderStatus};
use artha_core::plan::{AbstainCode, PlanStatus};
use artha_core::risk::{RiskCode, SizingBound};
use artha_core::trade::ExitReason;
use std::collections::BTreeSet;

/// Every `AbstainCode`.
pub const ABSTAIN: [AbstainCode; 10] = [
    AbstainCode::NotWarm,
    AbstainCode::StaleData,
    AbstainCode::LowConfidence,
    AbstainCode::Halted,
    AbstainCode::NoSetup,
    AbstainCode::NegativeEdge,
    AbstainCode::OutsideBucket,
    AbstainCode::RegimeBlocked,
    AbstainCode::CostsExceedEdge,
    AbstainCode::BurnIn,
];

/// Every `SizingBound`.
pub const SIZING: [SizingBound; 9] = [
    SizingBound::Risk,
    SizingBound::Kelly,
    SizingBound::Cash,
    SizingBound::PositionCap,
    SizingBound::Liquidity,
    SizingBound::Bucket,
    SizingBound::Slots,
    SizingBound::MinNotional,
    SizingBound::Zero,
];

/// Every `ExitReason`.
pub const EXITS: [ExitReason; 8] = [
    ExitReason::Target,
    ExitReason::Stop,
    ExitReason::TimeStop,
    ExitReason::BucketEnd,
    ExitReason::SessionEnd,
    ExitReason::Invalidated,
    ExitReason::Manual,
    ExitReason::Kill,
];

/// Every `LedgerKind`.
pub const LEDGER: [LedgerKind; 7] = [
    LedgerKind::Deposit,
    LedgerKind::Buy,
    LedgerKind::Sell,
    LedgerKind::Fee,
    LedgerKind::Reserve,
    LedgerKind::Release,
    LedgerKind::Settle,
];

/// Every `OrderRole`.
pub const ROLES: [OrderRole; 4] = [
    OrderRole::Entry,
    OrderRole::StopLoss,
    OrderRole::TakeProfit,
    OrderRole::Exit,
];

/// Every `OrderStatus`.
pub const ORDER_STATUS: [OrderStatus; 7] = [
    OrderStatus::Held,
    OrderStatus::New,
    OrderStatus::PartiallyFilled,
    OrderStatus::Filled,
    OrderStatus::Cancelled,
    OrderStatus::Rejected,
    OrderStatus::Expired,
];

/// Every `PlanStatus`.
pub const PLAN_STATUS: [PlanStatus; 11] = [
    PlanStatus::Proposed,
    PlanStatus::Sized,
    PlanStatus::Approved,
    PlanStatus::Rejected,
    PlanStatus::Working,
    PlanStatus::Open,
    PlanStatus::Closed,
    PlanStatus::Expired,
    PlanStatus::Cancelled,
    PlanStatus::Shadow,
    PlanStatus::Superseded,
];

/// The order kinds (`OrderKind` carries prices, so its tags are listed by name).
pub const ORDER_KINDS: [&str; 4] = ["market", "limit", "stop", "stop_limit"];

/// The Phase 1 playbooks of docs/08 §4 (range_revert_long ships disabled; its cases enable it).
pub const PLAYBOOKS: [&str; 6] = [
    "orb_long",
    "vwap_pullback_long",
    "plunge_reclaim_long",
    "range_revert_long",
    "range_break_long",
    "power_hour_long",
];

/// What each playbook's cases must show besides its conditions.
pub const PLAYBOOK_OUTCOMES: [&str; 5] = ["target", "stop", "time_stop", "expired", "invalidated"];

/// The setup conditions of docs/08 §4 by playbook, as the evidence keys the playbooks record.
pub const CONDITIONS: [(&str, &[&str]); 6] = [
    (
        "orb_long",
        &[
            "intraday.rvol_tod",
            "intraday.last_minus_vwap",
            "day_type.p_trend_up",
            "day_type.p_spike_fade",
            "intraday.gap_sigma",
        ],
    ),
    (
        "vwap_pullback_long",
        &[
            "intraday.ret_open_sigma",
            "intraday.above_vwap_frac",
            "intraday.higher_lows",
            "day_type.p_trend_up",
            "intraday.vwap_dist_atr",
            "intraday.pullback_depth",
            "intraday.ret_5m",
        ],
    ),
    (
        "plunge_reclaim_long",
        &[
            "day_type.p_plunge_recover",
            "intraday.lod_age_min",
            "intraday.higher_lows",
            "intraday.vwap_dist_atr",
            "intraday.vwap_cross_count",
        ],
    ),
    (
        "range_revert_long",
        &[
            "day_type.p_range",
            "intraday.adx_5m",
            "intraday.range_pos",
            "plan.vwap_room_cost_multiple",
        ],
    ),
    (
        "range_break_long",
        &[
            "intraday.ret_open_sigma",
            "intraday.last_minus_vwap",
            "intraday.range_30m_atr",
            "day_type.p_trend_up",
            "intraday.last_vs_high_30m_atr",
        ],
    ),
    (
        "power_hour_long",
        &[
            "intraday.ret_open_sigma",
            "intraday.efficiency_30m",
            "intraday.range_pos",
            "day_type.p_trend_up",
            "intraday.rvol_tod",
        ],
    ),
];

/// The catalogue rows of the specification that are not enum members, by group (`topic:<group>:<name>`).
pub const TOPICS: [(&str, &[&str]); 12] = [
    (
        "rules",
        &[
            "cooldown_after_stop",
            "stop_too_small",
            "stop_too_large",
            "reward_to_risk",
            "edge_below_minimum",
            "cap_per_scan",
        ],
    ),
    (
        "shadow",
        &[
            "made_and_resolved",
            "superseded",
            "entered_then_real",
            "cooldown",
            "max_live_shadow",
            "burn_in_summary",
            "first_session_n",
        ],
    ),
    (
        "calibration",
        &["life_cycle", "interval_narrowing", "playbook_offset"],
    ),
    ("sizing", &["kelly_on_off"]),
    (
        "allocation",
        &[
            "two_plans_one_bucket",
            "cash_consumed",
            "hysteresis",
            "max_open_positions",
            "max_open_risk",
        ],
    ),
    (
        "fill",
        &[
            "market",
            "limit_through",
            "limit_touched",
            "stop",
            "stop_gap",
            "stop_limit_filled",
            "stop_limit_skipped",
            "same_bar",
            "partial",
            "creating_bar",
            "halt",
            "tick_rounding_buy",
            "tick_rounding_sell",
            "impact",
        ],
    ),
    (
        "order",
        &[
            "bracket",
            "expiry",
            "cancel",
            "time_stop",
            "flat_by",
            "rejected_at_submit",
        ],
    ),
    (
        "ledger",
        &[
            "round_trip",
            "t1_settlement",
            "unsettled_refused",
            "reserve_released",
            "equity_reconciliation",
        ],
    ),
    (
        "limits",
        &["daily_loss", "drawdown_halt", "kill_switch", "stress_gap"],
    ),
    (
        "market",
        &[
            "catalyst",
            "halt_reopen",
            "pump",
            "early_close",
            "fault_dropped",
            "fault_duplicated",
            "fault_reordered",
            "fault_invalid",
            "stale_symbol",
        ],
    ),
    (
        "evaluation",
        &[
            "expectancy_interval",
            "n_too_small",
            "deflated_sharpe_sweep",
            "truth_report",
            "null_market",
        ],
    ),
    (
        "time",
        &[
            "bucket_boundaries",
            "outside_bucket",
            "last_minutes",
            "early_close_bucket",
        ],
    ),
];

/// Compile-time guard: adding a member to one of these enums breaks this match, which is the
/// reminder to add it to the lists above.
#[allow(dead_code, clippy::many_single_char_names, clippy::items_after_statements)]
fn exhaustive(
    a: AbstainCode,
    s: SizingBound,
    x: ExitReason,
    l: LedgerKind,
    r: OrderRole,
    o: OrderStatus,
    p: PlanStatus,
) {
    use AbstainCode as A;
    match a {
        A::NotWarm
        | A::StaleData
        | A::LowConfidence
        | A::Halted
        | A::NoSetup
        | A::NegativeEdge
        | A::OutsideBucket
        | A::RegimeBlocked
        | A::CostsExceedEdge
        | A::BurnIn => {}
    }
    use SizingBound as S;
    match s {
        S::Risk
        | S::Kelly
        | S::Cash
        | S::PositionCap
        | S::Liquidity
        | S::Bucket
        | S::Slots
        | S::MinNotional
        | S::Zero => {}
    }
    use ExitReason as X;
    match x {
        X::Target
        | X::Stop
        | X::TimeStop
        | X::BucketEnd
        | X::SessionEnd
        | X::Invalidated
        | X::Manual
        | X::Kill => {}
    }
    use LedgerKind as L;
    match l {
        L::Deposit | L::Buy | L::Sell | L::Fee | L::Reserve | L::Release | L::Settle => {}
    }
    match r {
        OrderRole::Entry | OrderRole::StopLoss | OrderRole::TakeProfit | OrderRole::Exit => {}
    }
    use OrderStatus as O;
    match o {
        O::Held | O::New | O::PartiallyFilled | O::Filled | O::Cancelled | O::Rejected | O::Expired => {}
    }
    use PlanStatus as P;
    match p {
        P::Proposed
        | P::Sized
        | P::Approved
        | P::Rejected
        | P::Working
        | P::Open
        | P::Closed
        | P::Expired
        | P::Cancelled
        | P::Shadow
        | P::Superseded => {}
    }
}

/// A catalogue member: its tag and the group its case belongs in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Member {
    /// `covers` tag (`risk:daily_loss_limit`).
    pub tag: String,
    /// Group of the case (`risk`).
    pub group: &'static str,
}

/// Every member the catalogue requires.
pub fn members() -> Vec<Member> {
    let mut out = Vec::new();
    let mut add = |group: &'static str, tag: String| out.push(Member { tag, group });
    for c in ABSTAIN {
        add("abstain", format!("abstain:{}", wire(&c)));
    }
    for c in RiskCode::ALL {
        add("risk", format!("risk:{}", wire(&c)));
    }
    for b in SIZING {
        add("sizing", format!("sizing:{}", wire(&b)));
    }
    for x in EXITS {
        add("order", format!("exit:{}", wire(&x)));
    }
    for l in LEDGER {
        add("ledger", format!("ledger:{}", wire(&l)));
    }
    for r in ROLES {
        add("order", format!("order_role:{}", wire(&r)));
    }
    for s in ORDER_STATUS {
        add("order", format!("order_status:{}", wire(&s)));
    }
    for s in PLAN_STATUS {
        add("playbook", format!("plan_status:{}", wire(&s)));
    }
    for k in ORDER_KINDS {
        add("fill", format!("order_kind:{k}"));
    }
    for t in PatternKind::INTRADAY {
        add("market", format!("day_type:{}", wire(&t)));
    }
    for r in RegimeState::ALL {
        add("market", format!("regime:{}", wire(&r)));
    }
    for p in PLAYBOOKS {
        for o in PLAYBOOK_OUTCOMES {
            add("playbook", format!("playbook:{p}:{o}"));
        }
    }
    for (p, conds) in CONDITIONS {
        for c in conds {
            add("playbook", format!("condition:{p}:{c}"));
        }
    }
    for (g, names) in TOPICS {
        for n in names {
            add(g, format!("topic:{g}:{n}"));
        }
    }
    out.sort();
    out
}

/// The member prefixes that come from frozen enums: these must always have a case and cannot be
/// excused in `uncovered.toml`.
pub const ENUM_PREFIXES: [&str; 11] = [
    "abstain:",
    "risk:",
    "sizing:",
    "exit:",
    "ledger:",
    "order_role:",
    "order_status:",
    "plan_status:",
    "order_kind:",
    "day_type:",
    "regime:",
];

/// True when `tag` is a member drawn from a frozen enum.
pub fn is_enum_member(tag: &str) -> bool {
    ENUM_PREFIXES.iter().any(|p| tag.starts_with(p))
}

/// A non-enum member that no case covers, with the reason (`<library>/uncovered.toml`).
#[derive(Debug, Clone, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Excuse {
    /// The member tag (`playbook:vwap_pullback_long:target`).
    pub member: String,
    /// Why no case could be constructed.
    pub reason: String,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ExcuseFile {
    #[serde(default)]
    uncovered: Vec<Excuse>,
}

/// Reads `<dir>/uncovered.toml` (`[[uncovered]] member = …, reason = …`); none when the file is absent.
pub fn load_excuses(dir: &std::path::Path) -> Result<Vec<Excuse>, String> {
    let path = dir.join("uncovered.toml");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    let f: ExcuseFile = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(f.uncovered)
}

/// What the completeness check found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Completeness {
    /// Required members no case covers and no excuse names.
    pub uncovered: Vec<String>,
    /// `covers` tags that are not members (typos), with the case naming them.
    pub unknown: Vec<(String, String)>,
    /// Non-enum members no case covers, with the recorded reason.
    pub excused: Vec<Excuse>,
    /// Excuses that are not allowed: an enum member, a member a case covers, or not a member.
    pub bad_excuses: Vec<(String, &'static str)>,
}

impl Completeness {
    /// True when nothing is missing, unknown or wrongly excused (excused members are allowed).
    pub fn ok(&self) -> bool {
        self.uncovered.is_empty() && self.unknown.is_empty() && self.bad_excuses.is_empty()
    }
}

/// Checks that every member is covered by at least one case and every tag is a member.
pub fn check<'a>(cases: impl IntoIterator<Item = &'a CaseFile>) -> Completeness {
    check_with(cases, &[])
}

/// [`check`], with non-enum members that no case covers excused by a recorded reason.
pub fn check_with<'a>(cases: impl IntoIterator<Item = &'a CaseFile>, excuses: &[Excuse]) -> Completeness {
    let all: BTreeSet<String> = members().into_iter().map(|m| m.tag).collect();
    let mut covered = BTreeSet::new();
    let mut unknown = Vec::new();
    for c in cases {
        for t in &c.covers {
            if all.contains(t) {
                covered.insert(t.clone());
            } else {
                unknown.push((c.id.clone(), t.clone()));
            }
        }
    }
    let mut excused = Vec::new();
    let mut bad_excuses = Vec::new();
    let mut excused_tags = BTreeSet::new();
    for e in excuses {
        let why = if !all.contains(&e.member) {
            Some("not a catalogue member")
        } else if is_enum_member(&e.member) {
            Some("an enum member needs a case")
        } else if covered.contains(&e.member) {
            Some("a case covers it")
        } else if e.reason.trim().is_empty() {
            Some("no reason given")
        } else {
            None
        };
        if let Some(w) = why {
            bad_excuses.push((e.member.clone(), w));
        } else {
            excused_tags.insert(e.member.clone());
            excused.push(e.clone());
        }
    }
    Completeness {
        uncovered: all
            .difference(&covered)
            .filter(|t| !excused_tags.contains(*t))
            .cloned()
            .collect(),
        unknown,
        excused,
        bad_excuses,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(covers: &[&str]) -> CaseFile {
        let mut c: CaseFile = toml::from_str(
            "id = \"g.x\"\ntitle = \"t\"\nshows = \"docs/x.md\"\nlevel = \"unit\"\nwhy_unit = \"w\"\nunit = \"u\"\n",
        )
        .unwrap();
        c.covers = covers.iter().map(ToString::to_string).collect();
        c
    }

    fn excuse(m: &str, r: &str) -> Excuse {
        Excuse {
            member: m.into(),
            reason: r.into(),
        }
    }

    #[test]
    fn excuses_cover_only_non_enum_members_with_a_reason() {
        let all: Vec<String> = members().into_iter().map(|m| m.tag).collect();
        let covered: Vec<&str> = all
            .iter()
            .map(String::as_str)
            .filter(|t| *t != "playbook:vwap_pullback_long:target" && *t != "abstain:halted")
            .collect();
        let c = case(&covered);
        let plain = check([&c]);
        assert_eq!(
            plain.uncovered,
            vec!["abstain:halted", "playbook:vwap_pullback_long:target"]
        );
        let ex = [
            excuse("playbook:vwap_pullback_long:target", "not reached"),
            excuse("abstain:halted", "enum"),
            excuse("topic:fill:market", "covered"),
            excuse("topic:nope:x", "typo"),
        ];
        let r = check_with([&c], &ex);
        assert_eq!(
            r.uncovered,
            vec!["abstain:halted"],
            "an enum member is never excused"
        );
        assert_eq!(r.excused.len(), 1);
        assert_eq!(
            r.bad_excuses,
            vec![
                ("abstain:halted".to_string(), "an enum member needs a case"),
                ("topic:fill:market".to_string(), "a case covers it"),
                ("topic:nope:x".to_string(), "not a catalogue member"),
            ]
        );
        assert!(!r.ok());
        let r = check_with([&c], &[excuse("playbook:vwap_pullback_long:target", " ")]);
        assert_eq!(
            r.bad_excuses,
            vec![(
                "playbook:vwap_pullback_long:target".to_string(),
                "no reason given"
            )]
        );
        assert!(is_enum_member("order_kind:market") && !is_enum_member("topic:fill:market"));
    }
}
