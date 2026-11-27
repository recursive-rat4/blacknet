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
use crate::matrix::{DenseMatrix, DenseVector};
use crate::polynomial::{
    EqExtension, InBasis, MultivariatePolynomial, Point, Polynomial, TensorBasis,
};
use crate::symmetric::sponge::{Absorb, Sponge, Squeeze, SqueezeWithSize};
use alloc::borrow::{Borrow, BorrowMut};
use alloc::{vec, vec::Vec};
use core::iter::zip;
use core::ops::{
    Add, AddAssign, Deref, DerefMut, Index, IndexMut, Mul, MulAssign, Neg, Sub, SubAssign,
};
#[cfg(feature = "rayon")]
use rayon::iter::{FromParallelIterator, IntoParallelIterator, ParallelIterator};
use serde::{Deserialize, Serialize};

/// A multilinear polynomial that evaluates to its coefficients over the unit hypercube.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MultilinearExtension<R: UnitalRing> {
    coefficients: Vec<R>,
}

impl<F: ExtensionField<GF2> + Clone> MultilinearExtension<F> {
    pub fn hypercube_with_var<const VAL: i8>(&self) -> DenseVector<F>
    where
        for<'a> &'a F: RingOps<F>,
    {
        let (left, right) = self.coefficients.split_at(self.coefficients.len() >> 1);
        match VAL {
            // l + (r - l) * e
            0 => left.into(),
            1 => right.into(),
            2 => zip(left, right)
                .map(|(l, r)| l + (l + r).mul_by_gen())
                .collect(),
            3 => zip(left, right)
                .map(|(l, r)| r + (l + r).mul_by_gen())
                .collect(),
            _ => unimplemented!("hypercube_with_var for val = {VAL}"),
        }
    }
}

impl<R: UnitalRing, const N: usize> From<[R; N]> for MultilinearExtension<R> {
    fn from(coefficients: [R; N]) -> Self {
        debug_assert!(N.is_power_of_two());
        Self {
            coefficients: coefficients.into(),
        }
    }
}

impl<R: UnitalRing> From<Vec<R>> for MultilinearExtension<R> {
    #[inline]
    fn from(coefficients: Vec<R>) -> Self {
        debug_assert!(coefficients.len().is_power_of_two());
        Self { coefficients }
    }
}

impl<R: UnitalRing> FromIterator<R> for MultilinearExtension<R> {
    fn from_iter<I: IntoIterator<Item = R>>(iter: I) -> Self {
        let result = Self {
            coefficients: iter.into_iter().collect(),
        };
        debug_assert!(result.coefficients.len().is_power_of_two());
        result
    }
}

#[cfg(feature = "rayon")]
impl<R: UnitalRing + Send> FromParallelIterator<R> for MultilinearExtension<R> {
    #[inline]
    fn from_par_iter<I: IntoParallelIterator<Item = R>>(par_iter: I) -> Self {
        let result = Self {
            coefficients: par_iter.into_par_iter().collect(),
        };
        debug_assert!(result.coefficients.len().is_power_of_two());
        result
    }
}

#[cfg(feature = "rayon")]
impl<'a, R: UnitalRing + Sync> IntoParallelIterator for &'a MultilinearExtension<R> {
    type Item = &'a R;
    type Iter = rayon::slice::Iter<'a, R>;

    #[inline]
    fn into_par_iter(self) -> Self::Iter {
        (&self.coefficients).into_par_iter()
    }
}

#[cfg(feature = "rayon")]
impl<'a, R: UnitalRing + Send> IntoParallelIterator for &'a mut MultilinearExtension<R> {
    type Item = &'a mut R;
    type Iter = rayon::slice::IterMut<'a, R>;

    #[inline]
    fn into_par_iter(self) -> Self::Iter {
        (&mut self.coefficients).into_par_iter()
    }
}

impl<R: UnitalRing> From<DenseMatrix<R>> for MultilinearExtension<R> {
    fn from(matrix: DenseMatrix<R>) -> Self {
        let (rows, columns, elements) = matrix.into();
        debug_assert!((rows * columns).is_power_of_two());
        Self {
            coefficients: elements,
        }
    }
}

impl<R: UnitalRing> From<DenseVector<R>> for MultilinearExtension<R> {
    fn from(vector: DenseVector<R>) -> Self {
        debug_assert!(vector.dimension().is_power_of_two());
        Self {
            coefficients: vector.into(),
        }
    }
}

impl<R: UnitalRing> From<Point<R>> for MultilinearExtension<R> {
    fn from(point: Point<R>) -> Self {
        debug_assert!(point.dimension().is_power_of_two());
        Self {
            coefficients: point.into(),
        }
    }
}

impl<R: UnitalRing> From<MultilinearExtension<R>> for Vec<R> {
    #[inline]
    fn from(polynomial: MultilinearExtension<R>) -> Self {
        polynomial.coefficients
    }
}

impl<R: UnitalRing> AsRef<[R]> for MultilinearExtension<R> {
    #[inline]
    fn as_ref(&self) -> &[R] {
        &self.coefficients
    }
}

impl<R: UnitalRing> AsMut<[R]> for MultilinearExtension<R> {
    #[inline]
    fn as_mut(&mut self) -> &mut [R] {
        self
    }
}

impl<R: UnitalRing> Borrow<[R]> for MultilinearExtension<R> {
    #[inline]
    fn borrow(&self) -> &[R] {
        &self.coefficients
    }
}

impl<R: UnitalRing> BorrowMut<[R]> for MultilinearExtension<R> {
    #[inline]
    fn borrow_mut(&mut self) -> &mut [R] {
        &mut self.coefficients
    }
}

impl<R: UnitalRing> Deref for MultilinearExtension<R> {
    type Target = [R];

    #[inline]
    fn deref(&self) -> &[R] {
        &self.coefficients
    }
}

impl<R: UnitalRing> DerefMut for MultilinearExtension<R> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.coefficients
    }
}

impl<R: UnitalRing> Index<u32> for MultilinearExtension<R> {
    type Output = R;

    #[inline]
    fn index(&self, index: u32) -> &Self::Output {
        &self.coefficients[index as usize]
    }
}

impl<R: UnitalRing> IndexMut<u32> for MultilinearExtension<R> {
    #[inline]
    fn index_mut(&mut self, index: u32) -> &mut Self::Output {
        &mut self.coefficients[index as usize]
    }
}

impl<R: UnitalRing> IntoIterator for MultilinearExtension<R> {
    type Item = R;
    type IntoIter = alloc::vec::IntoIter<R>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.coefficients.into_iter()
    }
}

impl<'a, R: UnitalRing> IntoIterator for &'a MultilinearExtension<R> {
    type Item = &'a R;
    type IntoIter = core::slice::Iter<'a, R>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.coefficients.iter()
    }
}

impl<'a, R: UnitalRing> IntoIterator for &'a mut MultilinearExtension<R> {
    type Item = &'a mut R;
    type IntoIter = core::slice::IterMut<'a, R>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.coefficients.iter_mut()
    }
}

#[cfg(feature = "rayon")]
impl<R: UnitalRing + Send> IntoParallelIterator for MultilinearExtension<R> {
    type Item = R;
    type Iter = rayon::vec::IntoIter<R>;

    #[inline]
    fn into_par_iter(self) -> Self::Iter {
        self.coefficients.into_par_iter()
    }
}

impl<R: UnitalRing + Clone> Polynomial for MultilinearExtension<R>
where
    for<'a> &'a R: RingOps<R>,
{
    type Coefficient = R;
    type Point = Point<R>;

    fn point(&self, point: &Point<R>) -> R {
        debug_assert_eq!(self.coefficients.len(), 1 << point.dimension());
        let n = point.dimension();
        let mut scratch = self.coefficients.clone();
        for i in (0..n).rev() {
            let j = 1 << i;
            for k in 0..j {
                let t = &scratch[j + k] - &scratch[k];
                scratch[k] += t * &point[n - i - 1];
            }
        }
        scratch.into_iter().next().unwrap_or(R::ZERO)
    }
}

impl<F: ExtensionField<GF2> + Clone> MultivariatePolynomial for MultilinearExtension<F>
where
    for<'a> &'a F: RingOps<F>,
{
    fn bind(&mut self, e: &F) {
        let new_len = self.coefficients.len() >> 1;
        let (left, right) = self.coefficients.split_at_mut(new_len);
        zip(left, right).for_each(|(l, r)| *l += (&*r - &*l) * e);
        self.coefficients.truncate(new_len);
    }

    fn sum_with_var<const VAL: i8>(&self) -> F {
        let (left, right) = self.coefficients.split_at(self.coefficients.len() >> 1);
        match VAL {
            0 => left.iter().sum::<F>(),
            1 => right.iter().sum::<F>(),
            2 => zip(left, right)
                .map(|(l, r)| l + (l + r).mul_by_gen())
                .sum::<F>(),
            3 => zip(left, right)
                .map(|(l, r)| r + (l + r).mul_by_gen())
                .sum::<F>(),
            _ => unimplemented!("sum_with_var for val = {VAL}"),
        }
    }

    fn degree(&self) -> u32 {
        1
    }

    fn variables(&self) -> u32 {
        self.coefficients.len().trailing_zeros()
    }
}

/// In Lagrange basis.
impl<F: ExtensionField<GF2> + Clone> InBasis for MultilinearExtension<F>
where
    for<'a> &'a F: RingOps<F>,
{
    fn basis(&self, point: &Point<F>) -> DenseVector<F> {
        debug_assert_eq!(self.coefficients.len(), 1 << point.dimension());
        EqExtension::<F>::basis(point).into()
    }
}

impl<F: ExtensionField<GF2> + Clone> TensorBasis for MultilinearExtension<F>
where
    for<'a> &'a F: RingOps<F>,
{
    fn tensor_basis(
        &self,
        point: &Point<F>,
        m: usize,
        n: usize,
    ) -> (DenseVector<F>, DenseVector<F>) {
        debug_assert!(self.coefficients.len() == 1 << point.dimension());
        debug_assert!(self.coefficients.len() == m * n);
        let (left, right) = point.split_at(m.trailing_zeros() as usize);
        (
            EqExtension::<F>::basis(left).into(),
            EqExtension::<F>::basis(right).into(),
        )
    }
}

impl<R: UnitalRing> Add for MultilinearExtension<R> {
    type Output = Self;

    fn add(self, rps: Self) -> Self::Output {
        debug_assert_eq!(self.coefficients.len(), rps.coefficients.len());
        Self {
            coefficients: zip(self, rps).map(|(l, r)| l + r).collect(),
        }
    }
}

impl<R: UnitalRing> AddAssign for MultilinearExtension<R> {
    fn add_assign(&mut self, rps: Self) {
        debug_assert_eq!(self.coefficients.len(), rps.coefficients.len());
        zip(self, rps).for_each(|(l, r)| *l += r);
    }
}

impl<A: UnitalAlgebra<GF2>> Double for MultilinearExtension<A> {
    type Output = Self;

    fn double(self) -> Self::Output {
        Self {
            coefficients: self.coefficients.into_iter().map(|_| A::ZERO).collect(),
        }
    }
}

impl<A: UnitalAlgebra<GF2> + Clone> Double for &MultilinearExtension<A> {
    type Output = MultilinearExtension<A>;

    fn double(self) -> Self::Output {
        Self::Output {
            coefficients: vec![A::ZERO; self.coefficients.len()],
        }
    }
}

impl<A: UnitalAlgebra<GF2>> Neg for MultilinearExtension<A> {
    type Output = Self;

    fn neg(self) -> Self::Output {
        self
    }
}

impl<A: UnitalAlgebra<GF2> + Clone> Neg for &MultilinearExtension<A> {
    type Output = MultilinearExtension<A>;

    fn neg(self) -> Self::Output {
        self.clone()
    }
}

impl<R: UnitalRing> Sub for MultilinearExtension<R> {
    type Output = Self;

    fn sub(self, rps: Self) -> Self::Output {
        debug_assert_eq!(self.coefficients.len(), rps.coefficients.len());
        Self {
            coefficients: zip(self, rps).map(|(l, r)| l - r).collect(),
        }
    }
}

impl<R: UnitalRing> SubAssign for MultilinearExtension<R> {
    fn sub_assign(&mut self, rps: Self) {
        debug_assert_eq!(self.coefficients.len(), rps.coefficients.len());
        zip(self, rps).for_each(|(l, r)| *l -= r);
    }
}

impl<R: UnitalRing> Add<R> for MultilinearExtension<R> {
    type Output = Self;

    fn add(self, rps: R) -> Self::Output {
        Self {
            coefficients: self.coefficients.into_iter().map(|l| l + &rps).collect(),
        }
    }
}

impl<R: UnitalRing> AddAssign<R> for MultilinearExtension<R> {
    fn add_assign(&mut self, rps: R) {
        self.coefficients.iter_mut().for_each(|l| *l += &rps);
    }
}

impl<R: UnitalRing> Sub<R> for MultilinearExtension<R> {
    type Output = Self;

    fn sub(self, rps: R) -> Self::Output {
        Self {
            coefficients: self.coefficients.into_iter().map(|l| l - &rps).collect(),
        }
    }
}

impl<R: UnitalRing> SubAssign<R> for MultilinearExtension<R> {
    fn sub_assign(&mut self, rps: R) {
        self.coefficients.iter_mut().for_each(|l| *l -= &rps);
    }
}

impl<R: UnitalRing> Mul<R> for MultilinearExtension<R> {
    type Output = Self;

    fn mul(self, rps: R) -> Self::Output {
        self * &rps
    }
}

impl<R: UnitalRing> Mul<&R> for MultilinearExtension<R> {
    type Output = Self;

    fn mul(self, rps: &R) -> Self::Output {
        Self {
            coefficients: self.coefficients.into_iter().map(|l| l * rps).collect(),
        }
    }
}

impl<R: UnitalRing> Mul<R> for &MultilinearExtension<R>
where
    for<'a> &'a R: RingOps<R>,
{
    type Output = MultilinearExtension<R>;

    fn mul(self, rps: R) -> Self::Output {
        self * &rps
    }
}

impl<R: UnitalRing> Mul<&R> for &MultilinearExtension<R>
where
    for<'a> &'a R: RingOps<R>,
{
    type Output = MultilinearExtension<R>;

    fn mul(self, rps: &R) -> Self::Output {
        Self::Output {
            coefficients: self.coefficients.iter().map(|l| l * rps).collect(),
        }
    }
}

impl<R: UnitalRing> MulAssign<R> for MultilinearExtension<R> {
    fn mul_assign(&mut self, rps: R) {
        self.coefficients.iter_mut().for_each(|l| *l *= &rps);
    }
}

impl<R: UnitalRing> MulAssign<&R> for MultilinearExtension<R> {
    fn mul_assign(&mut self, rps: &R) {
        self.coefficients.iter_mut().for_each(|l| *l *= rps);
    }
}

impl<Msg, R: UnitalRing + Absorb<Msg>> Absorb<Msg> for MultilinearExtension<R> {
    fn absorb_into<S: Sponge<Msg = Msg>>(self, sponge: &mut S) {
        sponge.absorb_iter(self.coefficients)
    }
}

impl<Msg, R: UnitalRing + Squeeze<Msg>> SqueezeWithSize<Msg> for MultilinearExtension<R> {
    fn squeeze_from<S: Sponge<Msg = Msg>>(sponge: &mut S, size: usize) -> Self {
        Self {
            coefficients: (0..size).map(|_| sponge.squeeze::<R>()).collect(),
        }
    }
}
