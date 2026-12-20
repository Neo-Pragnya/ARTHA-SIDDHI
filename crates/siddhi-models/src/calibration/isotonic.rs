//! Isotonic regression by pool-adjacent-violators (Barlow et al. 1972) and the Wilson interval.

/// One constant block of an isotonic map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IsotonicBlock {
    /// Smallest raw value in the block.
    pub x_lo: f64,
    /// Largest raw value in the block.
    pub x_hi: f64,
    /// Cases in the block.
    pub n: u32,
    /// Sum of outcomes in the block.
    pub sum_y: f64,
}

impl IsotonicBlock {
    /// Mean outcome of the block (the map's value on it).
    pub fn value(&self) -> f64 {
        if self.n == 0 {
            0.0
        } else {
            self.sum_y / f64::from(self.n)
        }
    }

    fn merge(&mut self, o: &IsotonicBlock) {
        self.x_hi = o.x_hi;
        self.n += o.n;
        self.sum_y += o.sum_y;
    }
}

/// A non-decreasing step function fitted by isotonic regression; blocks in ascending `x`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct IsotonicMap {
    /// The blocks, ascending in `x` and non-decreasing in value.
    pub blocks: Vec<IsotonicBlock>,
}

impl IsotonicMap {
    /// Index of the block that applies to `x`: the last block starting at or below `x` (the first if none).
    pub fn block_index(&self, x: f64) -> Option<usize> {
        if self.blocks.is_empty() {
            return None;
        }
        let i = self.blocks.partition_point(|b| b.x_lo <= x);
        Some(i.saturating_sub(1))
    }

    /// The map's value at `x` (step function; flat beyond the ends). `x` itself if the map is empty.
    pub fn eval(&self, x: f64) -> f64 {
        self.block_index(x).map_or(x, |i| self.blocks[i].value())
    }

    /// Cases behind the map.
    pub fn n(&self) -> u32 {
        self.blocks.iter().map(|b| b.n).sum()
    }

    /// Adjacent blocks merged left to right until each holds at least `min_cases` (a short remainder joins the
    /// block before it). Merging adjacent blocks of a monotone map keeps it monotone.
    #[must_use]
    pub fn merged(&self, min_cases: u32) -> IsotonicMap {
        let mut out: Vec<IsotonicBlock> = Vec::new();
        let mut cur: Option<IsotonicBlock> = None;
        for b in &self.blocks {
            match &mut cur {
                None => cur = Some(*b),
                Some(c) => c.merge(b),
            }
            if let Some(c) = cur
                && c.n >= min_cases
            {
                out.push(c);
                cur = None;
            }
        }
        if let Some(c) = cur {
            match out.last_mut() {
                Some(last) => last.merge(&c),
                None => out.push(c),
            }
        }
        IsotonicMap { blocks: out }
    }
}

/// Fits a non-decreasing map of `y` on `x` by pool-adjacent-violators. Sorts `pairs` by `x` in place.
///
/// Points with equal `x` are pooled first, so the map is a function of `x`. Non-finite pairs are ignored.
pub fn isotonic_fit(pairs: &mut [(f64, f64)]) -> IsotonicMap {
    pairs.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)));
    let mut stack: Vec<IsotonicBlock> = Vec::with_capacity(pairs.len());
    for &(x, y) in pairs.iter() {
        if !(x.is_finite() && y.is_finite()) {
            continue;
        }
        let pt = IsotonicBlock {
            x_lo: x,
            x_hi: x,
            n: 1,
            sum_y: y,
        };
        match stack.last_mut() {
            // exact tie: equal raw values must share a block
            Some(last) if last.x_hi.total_cmp(&x).is_eq() => last.merge(&pt),
            _ => stack.push(pt),
        }
        // pool while the last two violate monotonicity
        while stack.len() >= 2 {
            let k = stack.len();
            let (a, b) = (stack[k - 2], stack[k - 1]);
            if a.value() > b.value() {
                stack.pop();
                stack[k - 2].merge(&b);
            } else {
                break;
            }
        }
    }
    IsotonicMap { blocks: stack }
}

/// Wilson score interval `(lo, hi)` for `x` successes in `m` trials at normal quantile `z` (docs/07 §7.2).
/// `(0, 1)` when `m = 0`.
pub fn wilson(x: u32, m: u32, z: f64) -> (f64, f64) {
    if m == 0 {
        return (0.0, 1.0);
    }
    let (x, m) = (f64::from(x.min(m)), f64::from(m));
    let z2 = z * z;
    let centre = (x + z2 / 2.0) / (m + z2);
    let half = z * (x * (m - x) / m + z2 / 4.0).sqrt() / (m + z2);
    ((centre - half).max(0.0), (centre + half).min(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hand example: y = [1, 3, 2, 4, 3, 5] at x = 1..6 → PAV gives [1, 2.5, 2.5, 3.5, 3.5, 5].
    #[test]
    fn pav_matches_hand_example() {
        let mut pairs = vec![
            (1.0, 1.0),
            (2.0, 3.0),
            (3.0, 2.0),
            (4.0, 4.0),
            (5.0, 3.0),
            (6.0, 5.0),
        ];
        let m = isotonic_fit(&mut pairs);
        let got: Vec<f64> = (1..=6).map(|x| m.eval(f64::from(x))).collect();
        assert_eq!(got, vec![1.0, 2.5, 2.5, 3.5, 3.5, 5.0]);
        assert_eq!(m.blocks.len(), 4);
        assert_eq!(m.n(), 6);
        // between and beyond points: step function
        assert_eq!(m.eval(0.0), 1.0);
        assert_eq!(m.eval(3.5), 2.5);
        assert_eq!(m.eval(9.0), 5.0);
    }

    #[test]
    fn binary_hand_example_and_ties() {
        // x: .1 .2 .3 .4 .5 ; y: 0 1 0 0 1 → [0, 1/3, 1/3, 1/3, 1]
        let mut pairs = vec![(0.3, 0.0), (0.1, 0.0), (0.5, 1.0), (0.2, 1.0), (0.4, 0.0)];
        let m = isotonic_fit(&mut pairs);
        assert_eq!(m.eval(0.1), 0.0);
        assert!((m.eval(0.3) - 1.0 / 3.0).abs() < 1e-15);
        assert_eq!(m.eval(0.5), 1.0);
        // ties pooled
        let mut pairs = vec![(0.5, 1.0), (0.5, 0.0), (0.5, 1.0)];
        let m = isotonic_fit(&mut pairs);
        assert_eq!(m.blocks.len(), 1);
        assert!((m.eval(0.5) - 2.0 / 3.0).abs() < 1e-15);
    }

    #[test]
    fn merged_blocks_hold_minimum() {
        let mut pairs: Vec<(f64, f64)> = (0..95)
            .map(|i| (f64::from(i) / 95.0, f64::from(u8::from(i % 3 == 0 || i > 60))))
            .collect();
        let m = isotonic_fit(&mut pairs);
        let g = m.merged(20);
        assert!(g.blocks.iter().all(|b| b.n >= 20));
        assert_eq!(g.n(), 95);
        assert!(g.blocks.windows(2).all(|w| w[0].value() <= w[1].value()));
    }

    /// Known values: Wilson 90% (z = 1.645) for 8 of 20 is [0.2424, 0.5815] (centre 0.4119, half 0.1696).
    #[test]
    fn wilson_known_values() {
        let (lo, hi) = wilson(8, 20, 1.645);
        assert!((lo - 0.2424).abs() < 5e-4, "{lo}");
        assert!((hi - 0.5815).abs() < 5e-4, "{hi}");
        // 95% (z = 1.96) for 0 of 10: [0, 0.2775]
        let (lo, hi) = wilson(0, 10, 1.96);
        assert_eq!(lo, 0.0);
        assert!((hi - 0.2775).abs() < 5e-4, "{hi}");
        // 95% for 50 of 100: [0.4038, 0.5962]
        let (lo, hi) = wilson(50, 100, 1.96);
        assert!((lo - 0.4038).abs() < 5e-4 && (hi - 0.5962).abs() < 5e-4);
        assert_eq!(wilson(0, 0, 1.645), (0.0, 1.0));
    }
}
