//! Property tests: every plan emitted on perturbed inputs satisfies the invariants of docs/08 §7.

use super::playbooks::{all, check_invariants};
use super::*;
use crate::Proposal;
use proptest::prelude::*;

/// Scales every present intraday price-like and indicator field of a fixture by a random factor.
fn perturb(f: &mut Fixture, k: &[f64]) {
    let i = &mut f.features.intraday;
    let fields: [&mut Option<f64>; 20] = [
        &mut i.last,
        &mut i.vwap,
        &mut i.atr_5m,
        &mut i.or_high,
        &mut i.or_low,
        &mut i.rvol_tod,
        &mut i.ret_open,
        &mut i.gap_pct,
        &mut i.day_high,
        &mut i.day_low,
        &mut i.last_pivot_low,
        &mut i.high_30m,
        &mut i.low_30m,
        &mut i.range_pos,
        &mut i.range_30m_atr,
        &mut i.pullback_depth,
        &mut i.vwap_dist_atr,
        &mut i.session_open,
        &mut i.efficiency_30m,
        &mut i.above_vwap_frac,
    ];
    for (x, m) in fields.into_iter().zip(k) {
        if let Some(v) = x.as_mut() {
            *v *= m;
        }
    }
}

/// The property below is not vacuous: perturbed inputs still produce plans for every playbook.
#[test]
fn perturbed_inputs_still_propose() {
    let mut s: u64 = 7;
    for (id, base) in all() {
        let mut plans = 0;
        for _ in 0..200 {
            let k: Vec<f64> = (0..20)
                .map(|_| {
                    s = s
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    0.97 + 0.06 * ((s >> 11) as f64 / (1u64 << 53) as f64)
                })
                .collect();
            let mut f = base.clone();
            perturb(&mut f, &k);
            if let Proposal::Plan(d) = strategy(id).propose(&f.ctx()) {
                check_invariants(&d, &f);
                plans += 1;
            }
        }
        assert!(plans >= 20, "{id}: only {plans} plans out of 200");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// Every plan any playbook emits, on inputs scattered around its proposing case, satisfies the
    /// invariants of docs/08 §7 (prices ordered and on the tick, R > 0, fractions sum to 1, times ordered).
    #[test]
    fn every_emitted_plan_is_well_formed(
        which in 0usize..6,
        k in proptest::collection::vec(0.9f64..1.1, 20),
        minute_shift in -5i32..5,
    ) {
        let (id, mut f) = all()[which].clone();
        perturb(&mut f, &k);
        f.minute = (i32::from(f.minute) + minute_shift) as u16;
        if let Proposal::Plan(d) = strategy(id).propose(&f.ctx()) {
            check_invariants(&d, &f);
        }
    }
}
