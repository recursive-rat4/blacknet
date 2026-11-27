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

use blacknet_crypto::matrix::DenseVector;
use blacknet_crypto::polynomial::{
    Hypercube, InBasis, MaskingPolynomial, MultivariatePolynomial, Point, Polynomial,
};

type R = blacknet_crypto::gf2::RijndaelField;

#[test]
fn meta() {
    let mask = MaskingPolynomial::new([1, 2, 3, 4, 5].map(R::new).into(), 2, 2);
    assert_eq!(mask.degree(), 2);
    assert_eq!(mask.variables(), 2);
}

#[test]
fn sum() {
    let a = MaskingPolynomial::new([1, 2, 3, 4, 5, 6, 7].map(R::new).into(), 2, 3);
    let b = MaskingPolynomial::new([1, 2, 4].map(R::new).into(), 2, 1);
    let c = MaskingPolynomial::new([1].map(R::new).into(), 2, 0);
    let d = R::new(0);
    let e = R::new(6);
    let f = R::new(1);
    assert_eq!(a.sum(), d);
    assert_eq!(b.sum(), e);
    assert_eq!(c.sum(), f);
}

#[test]
fn bind() {
    let a = MaskingPolynomial::new([1, 2, 3, 4, 5].map(R::new).into(), 2, 2);
    let b = MaskingPolynomial::new([1, 2, 3].map(R::new).into(), 2, 1);
    let c = MaskingPolynomial::new([0].map(R::new).into(), 2, 0);

    let mut mask = a.clone();
    mask.bind(&R::new(0));
    assert_eq!(mask, b);
    mask.bind(&R::new(1));
    assert_eq!(mask, c);

    mask = a.clone();
    mask.bind(&R::new(0));
    assert_eq!(a.sum_with_var::<0>(), Hypercube::sum(&mask));
    mask = a.clone();
    mask.bind(&R::new(1));
    assert_eq!(a.sum_with_var::<1>(), Hypercube::sum(&mask));
    mask = a.clone();
    mask.bind(&R::new(2));
    assert_eq!(a.sum_with_var::<2>(), Hypercube::sum(&mask));
    mask = a.clone();
    mask.bind(&R::new(3));
    assert_eq!(a.sum_with_var::<3>(), Hypercube::sum(&mask));
}

#[test]
fn point() {
    let point = Point::<R>::from([7, 11].map(R::new));
    let mask = MaskingPolynomial::new([1, 2, 3, 4, 5].map(R::new).into(), 2, 2);
    let eval = R::new(133);
    assert_eq!(mask.point(&point), eval);
}

#[test]
fn basis() {
    let point = Point::<R>::from([7, 11].map(R::new));
    let mask = MaskingPolynomial::new([1, 2, 3, 4, 5].map(R::new).into(), 2, 2);
    let basis = DenseVector::from([1, 11, 69, 7, 21].map(R::new));
    assert_eq!(mask.basis(&point), basis);

    let point = Point::<R>::from([7].map(R::new));
    let mask = MaskingPolynomial::new([1, 2, 3].map(R::new).into(), 2, 1);
    let basis = DenseVector::from([1, 7, 21].map(R::new));
    assert_eq!(mask.basis(&point), basis);

    let point = Point::<R>::default();
    let mask = MaskingPolynomial::new([1].map(R::new).into(), 2, 0);
    let basis = DenseVector::from([1].map(R::new));
    assert_eq!(mask.basis(&point), basis);
}
