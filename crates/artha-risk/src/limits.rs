//! Kill switch and loss limits (docs/09 §5, "Kill switch and loss limits").

use crate::state::GateState;
use artha_core::config::Policy;
use artha_core::time::{TradingDay, Ts};
use artha_portfolio::PortfolioView;

/// Something the engine must do because a limit tripped. Returned once, on the transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LimitAction {
    /// The daily loss limit was reached: no new entries for the rest of `day`; stops stay.
    EntriesBlocked {
        /// Session blocked.
        day: TradingDay,
    },
    /// The kill switch engaged (emit `KillSwitchChanged`); no entries until disarmed.
    KillEngaged {
        /// Why.
        reason: String,
    },
    /// Cancel every working entry order (protective stops and targets stay).
    CancelWorkingEntries,
    /// Exit every position at market (`flatten_on_kill`); exits pass the gate.
    FlattenAll,
}

/// Engages the kill switch and returns what follows: cancel working entries and, when
/// `flatten_on_kill`, flatten. Empty if it was already engaged. Used for the drawdown trigger and
/// for a console engage command.
pub fn engage_kill(state: &mut GateState, reason: &str, at: Ts, policy: &Policy) -> Vec<LimitAction> {
    if !state.engage(reason, at) {
        return Vec::new();
    }
    let mut out = vec![
        LimitAction::KillEngaged {
            reason: reason.to_owned(),
        },
        LimitAction::CancelWorkingEntries,
    ];
    if policy.flatten_on_kill {
        out.push(LimitAction::FlattenAll);
    }
    out
}

/// Checks the loss limits after the portfolio changed (call after every ledger update or mark).
///
/// - `day_pnl ≤ −max_daily_loss × equity_at_open` (first time on `day`): `EntriesBlocked`, then
///   `CancelWorkingEntries`.
/// - `drawdown ≥ max_drawdown` (on crossing; the latch resets once the drawdown is back under the
///   limit): [`engage_kill`]. After a disarm the kill switch is not re-engaged by the same breach;
///   the gate's `DrawdownLimit` check keeps refusing entries while it lasts.
pub fn check_limits(
    pf: &PortfolioView<'_>,
    policy: &Policy,
    day: TradingDay,
    now: Ts,
    state: &mut GateState,
) -> Vec<LimitAction> {
    let mut out = Vec::new();
    let daily_hit = -pf.day_pnl() >= pf.frac_of_open_equity(policy.max_daily_loss);
    if daily_hit && state.block_entries(day) {
        out.push(LimitAction::EntriesBlocked { day });
        out.push(LimitAction::CancelWorkingEntries);
    }
    let dd_hit = pf.peak_equity - pf.equity >= pf.frac_of_peak(policy.max_drawdown);
    if dd_hit && !state.drawdown_latched() {
        state.set_drawdown_latched(true);
        let reason = format!(
            "drawdown {:.2}% reached the {:.2}% limit",
            pf.drawdown() * 100.0,
            policy.max_drawdown * 100.0
        );
        for a in engage_kill(state, &reason, now, policy) {
            if !out.contains(&a) {
                out.push(a);
            }
        }
    } else if !dd_hit {
        state.set_drawdown_latched(false);
    }
    out
}

/// A ledger invariant failed: the kill switch engages and working entries are cancelled. The
/// engine also sets the run status to `Halted`.
pub fn invariant_failed(state: &mut GateState, detail: &str, at: Ts) -> Vec<LimitAction> {
    let reason = format!("ledger invariant failed: {detail}");
    if state.engage(&reason, at) {
        vec![
            LimitAction::KillEngaged { reason },
            LimitAction::CancelWorkingEntries,
        ]
    } else {
        Vec::new()
    }
}
