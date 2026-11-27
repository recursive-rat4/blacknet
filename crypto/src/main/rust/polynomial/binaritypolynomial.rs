/*
 * Copyright (c) 2024-2026 Pavel Vasin
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Lesser General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
 * GNU Lesser General Public License for more details.
 *
 * You should have received a copy of the GNU Lesser General Public License
 * along with this program. If not, see <https://www.gnu.org/licenses/>.
 */

use crate::algebra::{ExtensionField, RingOps, Square, UnitalRing};
use crate::gf2::GF2;
use crate::matrix::DenseVector;
use crate::polynomial::{MultilinearExtension, MultivariatePolynomial, Point, Polynomial};
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

/// A multivariate polynomial that evaluates to `0` over the unit hypercube,
/// if all coefficients are from subset `{0, 1}`.
#[derive(Clone, Deserialize, Serialize)]
pub struct BinarityPolynomial<R: UnitalRing> {
    coefficients: MultilinearExtension<R>,
}

impl<R: UnitalRing> BinarityPolynomial<R> {
    /// Construct a new polynomial.
    pub const fn new(coefficients: MultilinearExtension<R>) -> Self {
        Self { coefficients }
    }
}

impl<F: ExtensionField<GF2> + Clone> BinarityPolynomial<F> {
    pub fn hypercube_with_var<const VAL: i8>(&self) -> DenseVector<F>
    where
        for<'a> &'a F: RingOps<F>,
    {
        let t = self.coefficients.hypercube_with_var::<VAL>();
        (&t).square() - t
    }
}

impl<R: UnitalRing, const N: usize> From<[R; N]> for BinarityPolynomial<R> {
    fn from(coefficients: [R; N]) -> Self {
        Self {
            coefficients: coefficients.into(),
        }
    }
}

impl<R: UnitalRing> From<Vec<R>> for BinarityPolynomial<R> {
    fn from(coefficients: Vec<R>) -> Self {
        Self {
            coefficients: coefficients.into(),
        }
    }
}

impl<R: UnitalRing> From<DenseVector<R>> for BinarityPolynomial<R> {
    fn from(coefficients: DenseVector<R>) -> Self {
        Self {
            coefficients: coefficients.into(),
        }
    }
}

impl<R: UnitalRing + Clone> Polynomial for BinarityPolynomial<R>
where
    for<'a> &'a R: RingOps<R>,
{
    type Coefficient = R;
    type Point = Point<R>;

    fn point(&self, point: &Point<R>) -> R {
        let t = self.coefficients.point(point);
        (&t).square() - t
    }
}

impl<F: ExtensionField<GF2> + Clone> MultivariatePolynomial for BinarityPolynomial<F>
where
    for<'a> &'a F: RingOps<F>,
{
    fn bind(&mut self, value: &F) {
        self.coefficients.bind(value);
    }

    fn sum_with_var<const VAL: i8>(&self) -> F {
        let t = self.hypercube_with_var::<VAL>();
        t.into_iter().sum()
    }

    fn degree(&self) -> u32 {
        2
    }

    fn variables(&self) -> u32 {
        self.coefficients.variables()
    }
}
