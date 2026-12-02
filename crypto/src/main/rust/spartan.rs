/*
 * Copyright (c) 2026 Pavel Vasin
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

use crate::algebra::{ExtensionField, RingOps, UnitalRing};
use crate::constraintsystem::ConstraintSystem;
use crate::gf2::GF2;
use crate::matrix::DenseVector;
use crate::polynomial::{
    EqExtension, MultilinearExtension, MultivariatePolynomial, Point, Polynomial,
};
use crate::r1cs::BinaryR1CS;
use alloc::vec::Vec;

/// A polynomial that evaluates to zero over the unit hypercube if R1CS is satisfied.
#[derive(Clone, Debug)]
pub struct OuterPolynomial<R: UnitalRing> {
    az: MultilinearExtension<R>,
    bz: MultilinearExtension<R>,
    cz: MultilinearExtension<R>,
    eq: EqExtension<R>,
}

impl<R: UnitalRing> OuterPolynomial<R> {
    pub const fn new(
        az: MultilinearExtension<R>,
        bz: MultilinearExtension<R>,
        cz: MultilinearExtension<R>,
        eq: EqExtension<R>,
    ) -> Self {
        Self { az, bz, cz, eq }
    }
}

impl<R: UnitalRing + Eq + Send + Sync> OuterPolynomial<R>
where
    for<'a> &'a R: RingOps<R>,
{
    pub fn with_binary(r1cs: &BinaryR1CS, z: &DenseVector<R>, tau: Vec<R>) -> Self {
        debug_assert!(ConstraintSystem::<DenseVector<R>>::constraints(r1cs) == 1 << tau.len());
        let (az, bz, cz) = r1cs.linearize::<R>(z);
        let (az, bz, cz) = (az.into(), bz.into(), cz.into());
        let eq = tau.into();
        Self { az, bz, cz, eq }
    }
}

impl<F: ExtensionField<GF2> + Clone> OuterPolynomial<F> {
    pub fn hypercube_with_var<const VAL: i8>(&self) -> DenseVector<F>
    where
        for<'a> &'a F: RingOps<F>,
    {
        let az = self.az.hypercube_with_var::<VAL>();
        let bz = self.bz.hypercube_with_var::<VAL>();
        let cz = self.cz.hypercube_with_var::<VAL>();
        let eq = self.eq.hypercube_with_var::<VAL>();
        (az * bz - cz) * eq
    }
}

impl<F: ExtensionField<GF2> + Clone> Polynomial for OuterPolynomial<F>
where
    for<'a> &'a F: RingOps<F>,
{
    type Coefficient = F;
    type Point = Point<F>;

    fn point(&self, point: &Point<F>) -> F {
        debug_assert_eq!(self.eq.variables(), point.dimension());
        let az = self.az.point(point);
        let bz = self.bz.point(point);
        let cz = self.cz.point(point);
        let eq = self.eq.point(point);
        (az * bz - cz) * eq
    }
}

impl<F: ExtensionField<GF2> + Clone> MultivariatePolynomial for OuterPolynomial<F>
where
    for<'a> &'a F: RingOps<F>,
{
    fn bind(&mut self, e: &F) {
        self.az.bind(e);
        self.bz.bind(e);
        self.cz.bind(e);
        self.eq.bind(e);
    }

    fn sum_with_var<const VAL: i8>(&self) -> F {
        let t = self.hypercube_with_var::<VAL>();
        t.into_iter().sum()
    }

    fn degree(&self) -> u32 {
        3
    }

    fn variables(&self) -> u32 {
        self.eq.variables()
    }
}
