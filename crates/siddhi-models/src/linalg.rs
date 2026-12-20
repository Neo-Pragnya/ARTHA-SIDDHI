//! Small dense linear algebra: the 3×3 ridge normal equations of the HAR fit.

/// Solves `m·x = v` for a symmetric positive-definite 3×3 `m` by Cholesky; `None` if `m` is not positive definite.
pub fn solve_spd3(m: &[[f64; 3]; 3], v: &[f64; 3]) -> Option<[f64; 3]> {
    let mut l = [[0.0f64; 3]; 3];
    for i in 0..3 {
        for j in 0..=i {
            let mut s = m[i][j];
            for k in 0..j {
                s -= l[i][k] * l[j][k];
            }
            if i == j {
                if s <= 0.0 || !s.is_finite() {
                    return None;
                }
                l[i][i] = s.sqrt();
            } else {
                l[i][j] = s / l[j][j];
            }
        }
    }
    // forward: l·y = v
    let mut y = [0.0f64; 3];
    for i in 0..3 {
        let mut s = v[i];
        for k in 0..i {
            s -= l[i][k] * y[k];
        }
        y[i] = s / l[i][i];
    }
    // backward: lᵀ·x = y
    let mut x = [0.0f64; 3];
    for i in (0..3).rev() {
        let mut s = y[i];
        for k in i + 1..3 {
            s -= l[k][i] * x[k];
        }
        x[i] = s / l[i][i];
    }
    Some(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solves_known_system() {
        let m = [[4.0, 2.0, 0.6], [2.0, 5.0, 1.0], [0.6, 1.0, 3.0]];
        let x_true = [1.0, -2.0, 0.5];
        let mut v = [0.0; 3];
        for i in 0..3 {
            for j in 0..3 {
                v[i] += m[i][j] * x_true[j];
            }
        }
        let x = solve_spd3(&m, &v).unwrap();
        for i in 0..3 {
            assert!((x[i] - x_true[i]).abs() < 1e-12);
        }
    }

    #[test]
    fn rejects_indefinite() {
        let m = [[1.0, 2.0, 0.0], [2.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        assert!(solve_spd3(&m, &[1.0, 1.0, 1.0]).is_none());
    }
}
