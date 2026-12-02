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

use blacknet_crypto::algebra::Zero;
use blacknet_crypto::matrix::{DenseVector, SparseBinaryMatrix};
use blacknet_crypto::polynomial::{Hypercube, MultivariatePolynomial};
use blacknet_crypto::r1cs::BinaryR1CS;
use blacknet_crypto::spartan::OuterPolynomial;

type R = blacknet_crypto::gf2::RijndaelField;

#[test]
fn outer() {
    let a = unsafe { SparseBinaryMatrix::new(4, vec![0, 1, 2], vec![3, 2]) };
    let b = unsafe { SparseBinaryMatrix::new(4, vec![0, 1, 2], vec![3, 3]) };
    let c = unsafe { SparseBinaryMatrix::new(4, vec![0, 1, 2], vec![2, 1]) };
    let r1cs = BinaryR1CS::new(a, b, c);
    let z1 = DenseVector::from([1, 0x39, 0x97, 0x6C].map(R::new));
    let z2 = DenseVector::from([1, 0x94, 0x97, 0x6C].map(R::new));
    let tau: Vec<R> = [0xCC].map(R::new).into();
    let outer1 = OuterPolynomial::<R>::with_binary(&r1cs, &z1, tau.clone());
    let outer2 = OuterPolynomial::<R>::with_binary(&r1cs, &z2, tau);
    assert_eq!(outer1.degree(), 3);
    assert_eq!(outer1.variables(), 1);
    assert_eq!(Hypercube::sum(&outer1), R::ZERO);
    assert_ne!(Hypercube::sum(&outer2), R::ZERO);
}
