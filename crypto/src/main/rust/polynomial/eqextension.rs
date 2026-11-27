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

use crate::algebra::{Double, ExtensionField, RingOps, UnitalAlgebra, UnitalRing};
use crate::gf2::GF2;
use crate::matrix::DenseVector;
use crate::polynomial::{MultivariatePolynomial, Point, Polynomial};
use crate::symmetric::sponge::{Absorb, Sponge, Squeeze, SqueezeWithSize};
use alloc::{vec, vec::Vec};
use core::iter::zip;
use core::ops::{Mul, MulAssign, Neg};
use serde::{Deserialize, Serialize};

/// Multilinear Lagrange basis polynomial.
#[derive(Clone, Deserialize, Serialize)]
pub struct EqExtension<R: UnitalRing> {
    coefficients: Vec<R>,
    z: R,
}

impl<R: UnitalRing> EqExtension<R> {
    /// Construct a new polynomial with the coefficients and a scale factor.
    pub const fn new(coefficients: Vec<R>, z: R) -> Self {
        Self { coefficients, z }
    }
}

impl<F: ExtensionField<GF2> + Clone> EqExtension<F>
where
    for<'a> &'a F: RingOps<F>,
{
    /// Evaluate over the unit hypercube.
    pub fn basis(coefficients: &[F]) -> Vec<F> {
        Self::evaluate(coefficients, F::ONE)
    }

    /// Evaluate over a hypercube.
    pub fn hypercube(&self) -> DenseVector<F> {
        Self::evaluate(&self.coefficients, self.z.clone()).into()
    }

    pub fn hypercube_with_var<const VAL: i8>(&self) -> DenseVector<F> {
        let z = self.z_with_var::<VAL>();
        Self::evaluate(&self.coefficients[1..], z).into()
    }

    fn z_with_var<const VAL: i8>(&self) -> F {
        match VAL {
            // 2ab - a - b + 1
            0 => &self.z * (&self.coefficients[0] + F::ONE),
            1 => &self.z * &self.coefficients[0],
            2 => &self.z * (&self.coefficients[0] + F::GEN + F::ONE),
            3 => &self.z * (&self.coefficients[0] + F::GEN),
            _ => unimplemented!("z_with_var for val = {VAL}"),
        }
    }

    fn evaluate(coefficients: &[F], z: F) -> Vec<F> {
        let mut r = vec![F::ZERO; 1 << coefficients.len()];
        r[0] = z;
        let mut j = 1;
        for i in (0..coefficients.len()).rev() {
            for (k, l) in (0..j).zip(j..) {
                let t = &coefficients[i] * &r[k];
                r[k] -= &t;
                r[l] = t;
            }
            j <<= 1;
        }
        r
    }
}

impl<R: UnitalRing, const N: usize> From<[R; N]> for EqExtension<R> {
    fn from(coefficients: [R; N]) -> Self {
        Self {
            coefficients: coefficients.into(),
            z: R::ONE,
        }
    }
}

impl<R: UnitalRing> From<Vec<R>> for EqExtension<R> {
    fn from(coefficients: Vec<R>) -> Self {
        Self {
            coefficients,
            z: R::ONE,
        }
    }
}

impl<A: UnitalAlgebra<GF2>> Polynomial for EqExtension<A>
where
    for<'a> &'a A: RingOps<A>,
{
    type Coefficient = A;
    type Point = Point<A>;

    fn point(&self, point: &Point<A>) -> A {
        debug_assert_eq!(self.coefficients.len(), point.dimension() as usize);
        &self.z
            * zip(&self.coefficients, point)
                .map(|(c, p)| c + p + A::ONE)
                .product::<A>()
    }
}

impl<F: ExtensionField<GF2> + Clone> MultivariatePolynomial for EqExtension<F>
where
    for<'a> &'a F: RingOps<F>,
{
    fn bind(&mut self, value: &F) {
        let c0 = self.coefficients.remove(0);
        self.z *= c0 + value + F::ONE;
    }

    fn sum_with_var<const VAL: i8>(&self) -> F {
        self.z_with_var::<VAL>()
    }

    fn degree(&self) -> u32 {
        1
    }

    fn variables(&self) -> u32 {
        self.coefficients.len() as u32
    }
}

impl<A: UnitalAlgebra<GF2>> Double for EqExtension<A> {
    type Output = Self;

    fn double(self) -> Self::Output {
        Self {
            coefficients: self.coefficients,
            z: A::ZERO,
        }
    }
}

impl<A: UnitalAlgebra<GF2> + Clone> Double for &EqExtension<A> {
    type Output = EqExtension<A>;

    fn double(self) -> Self::Output {
        Self::Output {
            coefficients: vec![A::ZERO; self.coefficients.len()],
            z: A::ZERO,
        }
    }
}

impl<A: UnitalAlgebra<GF2>> Neg for EqExtension<A> {
    type Output = Self;

    fn neg(self) -> Self::Output {
        self
    }
}

impl<A: UnitalAlgebra<GF2> + Clone> Neg for &EqExtension<A> {
    type Output = EqExtension<A>;

    fn neg(self) -> Self::Output {
        self.clone()
    }
}

impl<R: UnitalRing> Mul<R> for EqExtension<R> {
    type Output = Self;

    fn mul(self, rps: R) -> Self::Output {
        Self {
            coefficients: self.coefficients,
            z: self.z * rps,
        }
    }
}

impl<R: UnitalRing> Mul<&R> for EqExtension<R> {
    type Output = Self;

    fn mul(self, rps: &R) -> Self::Output {
        Self {
            coefficients: self.coefficients,
            z: self.z * rps,
        }
    }
}

impl<R: UnitalRing + Clone> Mul<R> for &EqExtension<R>
where
    for<'a> &'a R: RingOps<R>,
{
    type Output = EqExtension<R>;

    fn mul(self, rps: R) -> Self::Output {
        Self::Output {
            coefficients: self.coefficients.clone(),
            z: &self.z * rps,
        }
    }
}

impl<R: UnitalRing + Clone> Mul<&R> for &EqExtension<R>
where
    for<'a> &'a R: RingOps<R>,
{
    type Output = EqExtension<R>;

    fn mul(self, rps: &R) -> Self::Output {
        Self::Output {
            coefficients: self.coefficients.clone(),
            z: &self.z * rps,
        }
    }
}

impl<R: UnitalRing> MulAssign<R> for EqExtension<R> {
    fn mul_assign(&mut self, rps: R) {
        self.z *= rps
    }
}

impl<R: UnitalRing> MulAssign<&R> for EqExtension<R> {
    fn mul_assign(&mut self, rps: &R) {
        self.z *= rps
    }
}

impl<Msg, R: UnitalRing + Absorb<Msg>> Absorb<Msg> for EqExtension<R> {
    fn absorb_into<S: Sponge<Msg = Msg>>(self, sponge: &mut S) {
        sponge.absorb_iter(self.coefficients);
        sponge.absorb(self.z);
    }
}

impl<Msg, R: UnitalRing + Squeeze<Msg>> SqueezeWithSize<Msg> for EqExtension<R> {
    fn squeeze_from<S: Sponge<Msg = Msg>>(sponge: &mut S, size: usize) -> Self {
        Self {
            coefficients: (0..size).map(|_| sponge.squeeze::<R>()).collect(),
            z: R::ONE,
        }
    }
}
