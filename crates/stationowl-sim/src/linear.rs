// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A small dense linear solver. The matrices of [`crate::network`] are diagonally dominant by
//! column, so elimination needs no pivoting.

/// A factored square matrix, in place: `L` below the diagonal, `U` on and above it.
#[derive(Clone, Debug, Default)]
pub struct Factored {
    size: usize,
    cells: Vec<f64>,
}

impl Factored {
    /// Factors a row-major matrix of `size` × `size`.
    pub fn new(size: usize, mut cells: Vec<f64>) -> Factored {
        for pivot in 0..size {
            for row in pivot + 1..size {
                let factor = cells[row * size + pivot] / cells[pivot * size + pivot];
                if factor == 0.0 {
                    continue;
                }
                cells[row * size + pivot] = factor;
                for col in pivot + 1..size {
                    cells[row * size + col] -= factor * cells[pivot * size + col];
                }
            }
        }
        Factored { size, cells }
    }

    /// Replaces the right-hand side by the solution.
    pub fn solve(&self, x: &mut [f64]) {
        let n = self.size;
        for row in 1..n {
            let known: f64 = (0..row).map(|c| self.cells[row * n + c] * x[c]).sum();
            x[row] -= known;
        }
        for row in (0..n).rev() {
            let known: f64 = (row + 1..n).map(|c| self.cells[row * n + c] * x[c]).sum();
            x[row] = (x[row] - known) / self.cells[row * n + row];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solves_a_small_system() {
        let factored = Factored::new(3, vec![4., -1., 0., -1., 4., -1., 0., -1., 4.]);
        let mut x = [2., 4., 10.];
        factored.solve(&mut x);
        for (x, expected) in x.iter().zip([1., 2., 3.]) {
            assert!((x - expected).abs() < 1e-12);
        }
    }
}
