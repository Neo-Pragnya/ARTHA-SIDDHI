//! Fixed-capacity buffers allocated once: `Ring`, `MonoDeque` and `Window` (rolling mean and variance).

/// Ring buffer of fixed capacity; pushing into a full ring evicts the oldest value.
#[derive(Debug, Clone)]
pub struct Ring<T> {
    buf: Vec<T>,
    head: usize,
    len: usize,
}

impl<T: Copy + Default> Ring<T> {
    /// A ring holding at most `cap` values (`cap ≥ 1`).
    pub fn new(cap: usize) -> Self {
        Self {
            buf: vec![T::default(); cap.max(1)],
            head: 0,
            len: 0,
        }
    }

    /// Capacity.
    pub fn cap(&self) -> usize {
        self.buf.len()
    }

    /// Number of values held.
    pub fn len(&self) -> usize {
        self.len
    }

    /// True when empty.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// True when `len == cap`.
    pub fn is_full(&self) -> bool {
        self.len == self.buf.len()
    }

    /// Removes every value (keeps the allocation).
    pub fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }

    fn slot(&self, i: usize) -> usize {
        let j = self.head + i;
        if j >= self.buf.len() {
            j - self.buf.len()
        } else {
            j
        }
    }

    /// Appends `x`; returns the evicted oldest value when the ring was full.
    pub fn push(&mut self, x: T) -> Option<T> {
        let cap = self.buf.len();
        if self.len == cap {
            let old = self.buf[self.head];
            self.buf[self.head] = x;
            self.head = if self.head + 1 == cap { 0 } else { self.head + 1 };
            Some(old)
        } else {
            let s = self.slot(self.len);
            self.buf[s] = x;
            self.len += 1;
            None
        }
    }

    /// The `i`-th value, oldest first.
    pub fn get(&self, i: usize) -> Option<T> {
        (i < self.len).then(|| self.buf[self.slot(i)])
    }

    /// The `k`-th value back from the newest (`0` = newest).
    pub fn back(&self, k: usize) -> Option<T> {
        (k < self.len).then(|| self.buf[self.slot(self.len - 1 - k)])
    }

    /// Oldest value.
    pub fn front(&self) -> Option<T> {
        self.get(0)
    }

    /// Removes and returns the oldest value.
    pub fn pop_front(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        let x = self.buf[self.head];
        self.head = self.slot(1);
        self.len -= 1;
        Some(x)
    }

    /// Removes and returns the newest value.
    pub fn pop_back(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        let x = self.buf[self.slot(self.len - 1)];
        self.len -= 1;
        Some(x)
    }

    /// Values oldest first.
    pub fn iter(&self) -> impl Iterator<Item = T> + '_ {
        (0..self.len).map(move |i| self.buf[self.slot(i)])
    }
}

/// Monotonic deque giving the rolling maximum (or minimum) of the last `n` values in O(1) amortised.
#[derive(Debug, Clone)]
pub struct MonoDeque {
    q: Ring<(u64, f64)>,
    n: u64,
    idx: u64,
    max: bool,
}

impl MonoDeque {
    /// Rolling maximum over `n` values.
    pub fn max(n: usize) -> Self {
        Self::new(n, true)
    }

    /// Rolling minimum over `n` values.
    pub fn min(n: usize) -> Self {
        Self::new(n, false)
    }

    fn new(n: usize, max: bool) -> Self {
        Self {
            q: Ring::new(n.max(1)),
            n: n.max(1) as u64,
            idx: 0,
            max,
        }
    }

    /// Adds `x` and returns the extreme of the last `n` values (including `x`).
    pub fn push(&mut self, x: f64) -> f64 {
        while let Some((_, b)) = self.q.back(0) {
            let dominated = if self.max { b <= x } else { b >= x };
            if dominated {
                self.q.pop_back();
            } else {
                break;
            }
        }
        while let Some((i, _)) = self.q.front() {
            if i + self.n <= self.idx {
                self.q.pop_front();
            } else {
                break;
            }
        }
        self.q.push((self.idx, x));
        self.idx += 1;
        self.q.front().map_or(x, |(_, v)| v)
    }

    /// Number of values pushed since the last reset.
    pub fn count(&self) -> u64 {
        self.idx
    }

    /// Clears the deque.
    pub fn reset(&mut self) {
        self.q.clear();
        self.idx = 0;
    }
}

/// Rolling window of the last `n` values with O(1) mean and variance (Welford add/replace,
/// recomputed exactly from the buffer every `n` replacements to stop drift).
#[derive(Debug, Clone)]
pub struct Window {
    r: Ring<f64>,
    mean: f64,
    m2: f64,
    since_exact: usize,
}

impl Window {
    /// A window of `n` values (`n ≥ 1`).
    pub fn new(n: usize) -> Self {
        Self {
            r: Ring::new(n),
            mean: 0.0,
            m2: 0.0,
            since_exact: 0,
        }
    }

    /// Window length.
    pub fn n(&self) -> usize {
        self.r.cap()
    }

    /// Values held.
    pub fn len(&self) -> usize {
        self.r.len()
    }

    /// True when empty.
    pub fn is_empty(&self) -> bool {
        self.r.is_empty()
    }

    /// True when the window holds `n` values.
    pub fn is_full(&self) -> bool {
        self.r.is_full()
    }

    /// Adds `x`, evicting the oldest value when full.
    pub fn push(&mut self, x: f64) {
        match self.r.push(x) {
            None => {
                let k = self.r.len() as f64;
                let d = x - self.mean;
                self.mean += d / k;
                self.m2 += d * (x - self.mean);
            }
            Some(old) => {
                self.since_exact += 1;
                if self.since_exact >= self.r.cap() {
                    self.recompute();
                } else {
                    let k = self.r.len() as f64;
                    let (old_mean, old_m2) = (self.mean, self.m2);
                    self.mean += (x - old) / k;
                    self.m2 += (x - old) * (x - self.mean + old - old_mean);
                    // A large drop in M2 means cancellation: the residue would dominate, so recompute.
                    if self.m2 < 0.0 || (old_m2 > 0.0 && self.m2 <= 1e-6 * old_m2) {
                        self.recompute();
                    }
                }
            }
        }
    }

    fn recompute(&mut self) {
        self.since_exact = 0;
        let k = self.r.len() as f64;
        let mean = self.r.iter().sum::<f64>() / k;
        self.mean = mean;
        self.m2 = self.r.iter().map(|v| (v - mean) * (v - mean)).sum();
    }

    /// Mean of the values held.
    pub fn mean(&self) -> f64 {
        self.mean
    }

    /// Sum of the values held.
    pub fn sum(&self) -> f64 {
        self.mean * self.r.len() as f64
    }

    /// Sample variance (divisor `len − 1`); `0` with fewer than two values.
    pub fn var_sample(&self) -> f64 {
        if self.r.len() < 2 {
            0.0
        } else {
            self.m2.max(0.0) / (self.r.len() - 1) as f64
        }
    }

    /// Population variance (divisor `len`).
    pub fn var_pop(&self) -> f64 {
        if self.r.is_empty() {
            0.0
        } else {
            self.m2.max(0.0) / self.r.len() as f64
        }
    }

    /// The underlying ring, oldest first.
    pub fn ring(&self) -> &Ring<f64> {
        &self.r
    }

    /// Clears the window.
    pub fn reset(&mut self) {
        self.r.clear();
        self.mean = 0.0;
        self.m2 = 0.0;
        self.since_exact = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_evicts_oldest() {
        let mut r = Ring::new(3);
        assert_eq!(r.push(1), None);
        r.push(2);
        r.push(3);
        assert_eq!(r.push(4), Some(1));
        assert_eq!(r.iter().collect::<Vec<_>>(), vec![2, 3, 4]);
        assert_eq!(r.back(0), Some(4));
        assert_eq!(r.back(2), Some(2));
        assert_eq!(r.pop_front(), Some(2));
        assert_eq!(r.pop_back(), Some(4));
        assert_eq!(r.iter().collect::<Vec<_>>(), vec![3]);
    }

    #[test]
    fn mono_deque_matches_naive() {
        let xs = [5.0, 1.0, 4.0, 4.0, 2.0, 8.0, 3.0, 3.0, 0.5, 7.0];
        let mut mx = MonoDeque::max(3);
        let mut mn = MonoDeque::min(3);
        for (i, &x) in xs.iter().enumerate() {
            let lo = i.saturating_sub(2);
            let w = &xs[lo..=i];
            assert_eq!(mx.push(x), w.iter().copied().fold(f64::MIN, f64::max));
            assert_eq!(mn.push(x), w.iter().copied().fold(f64::MAX, f64::min));
        }
    }

    #[test]
    fn window_matches_two_pass() {
        let mut w = Window::new(4);
        let xs: Vec<f64> = (0..50).map(|i| f64::from(i * 37 % 11) + 100.0).collect();
        for (i, &x) in xs.iter().enumerate() {
            w.push(x);
            let lo = i.saturating_sub(3);
            let s = &xs[lo..=i];
            let m = s.iter().sum::<f64>() / s.len() as f64;
            assert!((w.mean() - m).abs() < 1e-10);
            if s.len() > 1 {
                let v = s.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (s.len() - 1) as f64;
                assert!((w.var_sample() - v).abs() < 1e-9);
            }
        }
    }
}
