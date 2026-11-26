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

use crate::{
    branchless::{BlAssign, BlEq, BlOrd, BlSelect, BlSwap},
    integer::bits_u64,
};
use alloc::{string::String, vec::Vec};
use bytemuck::{NoUninit, Zeroable};
use core::{
    array,
    cmp::{Ordering, min},
    fmt,
    iter::zip,
    mem::transmute_copy,
    ops::{
        Add, AddAssign, BitAnd, BitAndAssign, BitOr, BitOrAssign, Div, DivAssign, Mul, Neg, Rem,
        RemAssign, Shl, ShlAssign, Shr, ShrAssign, Sub, SubAssign,
    },
};
use serde::{Deserialize, Serialize};

pub type UInt128 = BigInt<2>;
pub type UInt256 = BigInt<4>;
pub type UInt320 = BigInt<5>;
pub type UInt512 = BigInt<8>;

#[derive(Clone, Copy, Deserialize, Eq, NoUninit, PartialEq, Serialize, Zeroable)]
#[serde(bound(
    deserialize = "[u64; N]: Deserialize<'de>",
    serialize = "[u64; N]: Serialize"
))]
#[repr(transparent)]
pub struct BigInt<const N: usize> {
    limbs: [u64; N],
}

impl<const N: usize> BigInt<N> {
    #[track_caller]
    pub const fn from_hex(mut hex: &str) -> Self {
        debug_assert!(hex.len() == N * 16);
        let mut limbs = [0; N];
        let mut i = 0;
        while i < N {
            let chunk: &str;
            (hex, chunk) = hex.split_at(hex.len() - 16);
            match u64::from_str_radix(chunk, 16) {
                Ok(v) => limbs[i] = v,
                Err(_) => panic!("Can't parse a chunk of hex"),
            }
            i += 1;
        }
        Self { limbs }
    }

    pub const fn widening_mul<const M: usize, const NM: usize>(self, rps: BigInt<M>) -> BigInt<NM> {
        const {
            assert!(N + M == NM);
        };
        let mut c: u128 = 0;
        let mut n = BigInt::<NM>::ZERO;
        let mut i = 0;
        while i < N {
            let mut j = 0;
            while j < M {
                c += self.limbs[i] as u128 * rps.limbs[j] as u128 + n.limbs[i + j] as u128;
                n.limbs[i + j] = c as u64;
                c >>= u64::BITS;
                j += 1;
            }
            n.limbs[i + M] = c as u64;
            c = 0;
            i += 1;
        }
        n
    }

    pub fn widening_mul_limb<const NM: usize>(self, rps: u64) -> BigInt<NM> {
        const {
            assert!(N + 1 == NM);
        };
        let mut c: u64 = 0;
        let mut n = BigInt::<NM>::ZERO;
        for i in 0..N {
            (n.limbs[i], c) = self.limbs[i].carrying_mul(rps, c);
        }
        n.limbs[N] = c;
        n
    }

    #[inline]
    pub fn widening_square<const NN: usize>(self) -> BigInt<NN> {
        const SQUARE_THRESHOLD: usize = 4;

        if N <= SQUARE_THRESHOLD {
            self.widening_mul(self)
        } else {
            self.square_impl()
        }
    }

    fn square_impl<const NN: usize>(self) -> BigInt<NN> {
        const {
            assert!(N + N == NN);
        };
        let mut c: u64 = 0;
        let mut n = BigInt::<NN>::ZERO;
        let mut j = NN;
        for i in (0..N).rev() {
            let p = self.limbs[i] as u128 * self.limbs[i] as u128;
            j -= 1;
            n.limbs[j] = ((c as u128) << (u64::BITS - 1) | p >> (u64::BITS + 1)) as u64;
            j -= 1;
            n.limbs[j] = (p >> 1) as u64;
            c = p as u64;
        }

        j = 2;
        let mut b: u128 = 0;
        for i in 1..N {
            let mut d: u128 = 0;
            for k in 0..i {
                d += self.limbs[i] as u128 * self.limbs[k] as u128 + n.limbs[i + k] as u128;
                n.limbs[i + k] = d as u64;
                d >>= u64::BITS;
            }
            b += d;
            b += n.limbs[j] as u128;
            n.limbs[j] = b as u64;
            j += 1;
            b >>= u64::BITS;
            b += n.limbs[j] as u128;
            n.limbs[j] = b as u64;
            j += 1;
            b >>= u64::BITS;
        }

        c = self.limbs[0] << (u64::BITS - 1);
        #[allow(clippy::needless_range_loop)]
        for i in 0..NN {
            let d = n.limbs[i];
            n.limbs[i] = d << 1 | c >> (u64::BITS - 1);
            c = d;
        }

        n
    }

    pub fn bits<const M: usize>(self) -> [bool; M] {
        const {
            assert!(N != 0 && M <= N * u64::BITS as usize);
        }
        let mut bits = [false; M];
        let mut i = 0;
        let mut limbs = self.limbs.into_iter();
        while i < M {
            let limb = unsafe { limbs.next().unwrap_unchecked() };
            let limb_bits = bits_u64::<64>(limb);
            let j = min(M - i, u64::BITS as usize);
            bits[i..i + j].copy_from_slice(&limb_bits[..j]);
            i += j;
        }
        bits
    }

    pub const fn is_even(self) -> bool {
        self.limbs[0] & 1 == 0
    }

    pub const fn is_odd(self) -> bool {
        self.limbs[0] & 1 == 1
    }

    pub const fn as_limbs(&self) -> &[u64; N] {
        &self.limbs
    }

    pub const fn to_limbs(self) -> [u64; N] {
        self.limbs
    }

    pub const fn bit_width(self) -> u32 {
        Self::BITS - self.leading_zeros()
    }

    pub const fn count_ones(self) -> u32 {
        let mut ones = 0;
        let mut i = 0;
        while i < N {
            ones += self.limbs[i].count_ones();
            i += 1;
        }
        ones
    }

    pub const fn leading_zeros(self) -> u32 {
        let mut zeros = 0;
        let mut i = N;
        while i > 0 {
            let n = self.limbs[i - 1].leading_zeros();
            zeros += n;
            if n == u64::BITS {
                i -= 1;
            } else {
                break;
            }
        }
        zeros
    }

    pub const BITS: u32 = N as u32 * u64::BITS;
    pub const MAX: Self = Self {
        limbs: [u64::MAX; N],
    };
    pub const MIN: Self = Self { limbs: [0; N] };

    pub const ZERO: Self = Self { limbs: [0; N] };
    pub const ONE: Self = {
        let mut limbs = [0; N];
        limbs[0] = 1;
        Self { limbs }
    };

    pub fn from_be_bytes<const M: usize>(bytes: [u8; M]) -> Self {
        const {
            assert!(M == N * size_of::<u64>());
        };
        let chunks: [[u8; size_of::<u64>()]; N] = unsafe { transmute_copy(&bytes) };
        let mut limbs = chunks.map(u64::from_be_bytes);
        for i in 0..N / 2 {
            limbs.swap(i, N - 1 - i)
        }
        Self { limbs }
    }
    pub fn from_le_bytes<const M: usize>(bytes: [u8; M]) -> Self {
        const {
            assert!(M == N * size_of::<u64>());
        };
        let chunks: [[u8; size_of::<u64>()]; N] = unsafe { transmute_copy(&bytes) };
        let limbs = chunks.map(u64::from_le_bytes);
        Self { limbs }
    }
    pub fn to_le_bytes<const M: usize>(self) -> [u8; M] {
        const {
            assert!(M == N * size_of::<u64>());
        };
        let chunks = self.limbs.map(u64::to_le_bytes);
        unsafe { transmute_copy(&chunks) }
    }

    #[doc(hidden)]
    pub unsafe fn from_java(bytes: &[u8]) -> Self {
        let mut num = Self::ZERO;
        for &byte in bytes.iter().take(bytes.len() - 1) {
            let digit = byte;
            num |= digit as u64;
            num <<= u8::BITS;
        }
        if let Some(&digit) = bytes.last() {
            num |= digit as u64;
        }
        num
    }
    #[doc(hidden)]
    pub unsafe fn to_java<const M: usize>(mut self) -> [u8; M] {
        const {
            assert!(Self::BITS == M as u32 * u8::BITS);
        };
        let mut bytes = [0_u8; M];
        for i in (0..M).rev() {
            bytes[i] = (self & u8::MAX as u64) as u8;
            self >>= u8::BITS;
        }
        bytes
    }

    pub const fn const_cmp(&self, rps: &Self) -> Ordering {
        let mut i = N;
        while i > 0 {
            if self.limbs[i - 1] < rps.limbs[i - 1] {
                return Ordering::Less;
            } else if self.limbs[i - 1] > rps.limbs[i - 1] {
                return Ordering::Greater;
            }
            i -= 1;
        }
        Ordering::Equal
    }

    pub const fn const_add(self, rps: Self) -> Self {
        let (n, _) = self.overflowing_add(rps);
        n
    }

    pub const fn overflowing_add(self, rps: Self) -> (Self, bool) {
        let mut c: bool = false;
        let mut limbs = [0_u64; N];
        let mut i = 0;
        while i < N {
            let (l, o) = self.limbs[i].overflowing_add(rps.limbs[i]);
            (limbs[i], c) = l.overflowing_add(c as u64);
            c |= o;
            i += 1;
        }
        (Self { limbs }, c)
    }

    pub const fn const_sub(self, rps: Self) -> Self {
        let (n, _) = self.overflowing_sub(rps);
        n
    }

    pub const fn overflowing_sub(self, rps: Self) -> (Self, bool) {
        let mut c: bool = false;
        let mut limbs = [0_u64; N];
        let mut i = 0;
        while i < N {
            let (l, o) = self.limbs[i].overflowing_sub(rps.limbs[i]);
            (limbs[i], c) = l.overflowing_sub(c as u64);
            c |= o;
            i += 1;
        }
        (Self { limbs }, c)
    }

    pub fn quo_rem(self, rps: Self) -> (Self, Self) {
        assert!(rps != Self::ZERO, "Division by zero");
        let mut d = rps;
        let mut q = Self::ZERO;
        let mut r = self;
        let (nw, dw) = (r.bit_width(), d.bit_width());
        if dw > nw {
            return (q, r);
        }
        let mut s = nw - dw;
        d <<= s;
        while s != u32::MAX {
            if r >= d {
                r -= d;
                q.limbs[(s / u64::BITS) as usize] |= 1 << (s & (u64::BITS - 1));
            }
            d >>= 1;
            s = s.wrapping_sub(1);
        }
        (q, r)
    }

    pub const fn quo_rem_limb(self, rps: u64) -> (Self, u64) {
        let mut n = self;
        let mut c: u64 = 0;
        let mut i = N;
        while i > 0 {
            let ll = ((c as u128) << u64::BITS) | n.limbs[i - 1] as u128;
            n.limbs[i - 1] = (ll / rps as u128) as u64;
            c = (ll % rps as u128) as u64;
            i -= 1;
        }
        (n, c)
    }

    pub fn to_decimal(self) -> String {
        const ALPHABET: [char; 10] = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];
        let mut decimal = Vec::<char>::with_capacity(Self::BITS as usize >> 1);
        let mut n = self;
        let mut digit;
        loop {
            (n, digit) = n.quo_rem_limb(10);
            decimal.push(ALPHABET[digit as usize]);
            if n == Self::ZERO {
                return decimal.into_iter().rev().collect();
            }
        }
    }

    pub fn extend<const M: usize>(self) -> BigInt<M> {
        const {
            assert!(N < M);
        };
        let mut limbs = [0; M];
        for (l, r) in zip(&mut limbs, self.limbs) {
            *l = r
        }
        BigInt::<M> { limbs }
    }
    pub fn truncate<const M: usize>(self) -> BigInt<M> {
        const {
            assert!(N > M);
        };
        let mut limbs = [0; M];
        for (l, r) in zip(&mut limbs, self.limbs) {
            *l = r
        }
        BigInt::<M> { limbs }
    }
}

impl<const N: usize> fmt::Debug for BigInt<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for limb in self.limbs.iter().rev() {
            write!(f, "{limb:016X}")?;
        }
        Ok(())
    }
}

impl<const N: usize> Default for BigInt<N> {
    #[inline]
    fn default() -> Self {
        Self::ZERO
    }
}

impl<const N: usize> From<u64> for BigInt<N> {
    fn from(n: u64) -> Self {
        let mut limbs = [0; N];
        limbs[0] = n;
        Self { limbs }
    }
}

impl<const N: usize> From<[u64; N]> for BigInt<N> {
    #[inline]
    fn from(limbs: [u64; N]) -> Self {
        Self { limbs }
    }
}

impl<const N: usize> Ord for BigInt<N> {
    fn cmp(&self, rps: &Self) -> Ordering {
        for i in (0..N).rev() {
            if self.limbs[i] < rps.limbs[i] {
                return Ordering::Less;
            } else if self.limbs[i] > rps.limbs[i] {
                return Ordering::Greater;
            }
        }
        Ordering::Equal
    }
}

impl<const N: usize> PartialOrd for BigInt<N> {
    #[inline]
    fn partial_cmp(&self, rps: &Self) -> Option<Ordering> {
        Some(self.cmp(rps))
    }
}

impl<const N: usize> AsRef<[u64; N]> for BigInt<N> {
    #[inline]
    fn as_ref(&self) -> &[u64; N] {
        &self.limbs
    }
}

impl<const N: usize> BitAnd for BigInt<N> {
    type Output = Self;

    fn bitand(self, rps: Self) -> Self::Output {
        Self {
            limbs: array::from_fn(|i| self.limbs[i] & rps.limbs[i]),
        }
    }
}

impl<const N: usize> BitAndAssign for BigInt<N> {
    #[inline]
    fn bitand_assign(&mut self, rps: Self) {
        *self = *self & rps
    }
}

impl<const N: usize> BitAnd<u64> for BigInt<N> {
    type Output = u64;

    fn bitand(self, rps: u64) -> Self::Output {
        self.limbs[0] & rps
    }
}

impl<const N: usize> BitOr for BigInt<N> {
    type Output = Self;

    fn bitor(self, rps: Self) -> Self::Output {
        Self {
            limbs: array::from_fn(|i| self.limbs[i] | rps.limbs[i]),
        }
    }
}

impl<const N: usize> BitOrAssign for BigInt<N> {
    #[inline]
    fn bitor_assign(&mut self, rps: Self) {
        *self = *self | rps
    }
}

impl<const N: usize> BitOrAssign<u64> for BigInt<N> {
    #[inline]
    fn bitor_assign(&mut self, rps: u64) {
        self.limbs[0] |= rps
    }
}

impl<const N: usize> Add for BigInt<N> {
    type Output = Self;

    fn add(self, rps: Self) -> Self::Output {
        let mut c: bool = false;
        let mut l: u64 = 0;
        Self {
            limbs: array::from_fn(|i| {
                (l, c) = self.limbs[i].carrying_add(rps.limbs[i], c);
                l
            }),
        }
    }
}

impl<const N: usize> AddAssign for BigInt<N> {
    #[inline]
    fn add_assign(&mut self, rps: Self) {
        *self = *self + rps
    }
}

impl<const N: usize> Div for BigInt<N> {
    type Output = Self;

    fn div(self, rps: Self) -> Self::Output {
        let (n, _) = self.quo_rem(rps);
        n
    }
}

impl<const N: usize> DivAssign for BigInt<N> {
    #[inline]
    fn div_assign(&mut self, rps: Self) {
        *self = *self / rps
    }
}

impl<const N: usize> Rem for BigInt<N> {
    type Output = Self;

    fn rem(self, rps: Self) -> Self::Output {
        let (_, n) = self.quo_rem(rps);
        n
    }
}

impl<const N: usize> RemAssign for BigInt<N> {
    #[inline]
    fn rem_assign(&mut self, rps: Self) {
        *self = *self % rps
    }
}

impl<const N: usize> Div<u64> for BigInt<N> {
    type Output = Self;

    fn div(self, rps: u64) -> Self::Output {
        let (n, _) = self.quo_rem_limb(rps);
        n
    }
}

impl<const N: usize> DivAssign<u64> for BigInt<N> {
    #[inline]
    fn div_assign(&mut self, rps: u64) {
        *self = *self / rps
    }
}

impl<const N: usize> Rem<u64> for BigInt<N> {
    type Output = u64;

    fn rem(self, rps: u64) -> Self::Output {
        let mut c: u64 = 0;
        for i in (0..N).rev() {
            let ll = ((c as u128) << u64::BITS) | self.limbs[i] as u128;
            c = (ll % rps as u128) as u64;
        }
        c
    }
}

impl<const N: usize> Shl<i32> for BigInt<N> {
    type Output = Self;

    #[inline]
    fn shl(self, rps: i32) -> Self::Output {
        debug_assert!(rps >= 0);
        self << rps as u64
    }
}

impl<const N: usize> Shl<u32> for BigInt<N> {
    type Output = Self;

    #[inline]
    fn shl(self, rps: u32) -> Self::Output {
        self << rps as u64
    }
}

impl<const N: usize> Shl<u64> for BigInt<N> {
    type Output = Self;

    fn shl(self, rps: u64) -> Self::Output {
        let (j, k) = (rps / u64::BITS as u64, rps % u64::BITS as u64);
        let mut limbs = [0; N];
        let mut c = 0;
        #[allow(clippy::needless_range_loop)]
        for i in 0..N {
            let ij = i + j as usize;
            if ij < N {
                limbs[ij] = (self.limbs[i] << k) | c;
                c = self.limbs[i].unbounded_shr(u64::BITS - k as u32);
            }
        }
        Self { limbs }
    }
}

impl<const N: usize> ShlAssign<u32> for BigInt<N> {
    #[inline]
    fn shl_assign(&mut self, rps: u32) {
        *self = *self << rps as u64
    }
}

impl<const N: usize> ShlAssign<u64> for BigInt<N> {
    #[inline]
    fn shl_assign(&mut self, rps: u64) {
        *self = *self << rps
    }
}

impl<const N: usize> Shr<u64> for BigInt<N> {
    type Output = Self;

    fn shr(self, rps: u64) -> Self::Output {
        let (j, k) = (rps / u64::BITS as u64, rps % u64::BITS as u64);
        let mut limbs = [0; N];
        let mut c: u64 = 0;
        for i in (0..N).rev() {
            let j = j as usize;
            if i >= j {
                limbs[i - j] = (self.limbs[i] >> k) | c.unbounded_shl(u64::BITS - k as u32);
                c = self.limbs[i] & ((1 << k) - 1);
            }
        }
        Self { limbs }
    }
}

impl<const N: usize> ShrAssign<i32> for BigInt<N> {
    #[inline]
    fn shr_assign(&mut self, rps: i32) {
        debug_assert!(rps >= 0);
        *self = *self >> rps as u64
    }
}

impl<const N: usize> ShrAssign<u32> for BigInt<N> {
    #[inline]
    fn shr_assign(&mut self, rps: u32) {
        *self = *self >> rps as u64
    }
}

impl<const N: usize> ShrAssign<u64> for BigInt<N> {
    #[inline]
    fn shr_assign(&mut self, rps: u64) {
        *self = *self >> rps
    }
}

impl<const N: usize> Neg for BigInt<N> {
    type Output = Self;

    fn neg(self) -> Self::Output {
        let mut c: bool = false;
        let mut n: u64 = 0;
        Self {
            limbs: array::from_fn(|i| {
                (n, c) = 0u64.borrowing_sub(self.limbs[i], c);
                n
            }),
        }
    }
}

impl<const N: usize> Sub for BigInt<N> {
    type Output = Self;

    fn sub(self, rps: Self) -> Self::Output {
        let mut c: bool = false;
        let mut l: u64 = 0;
        Self {
            limbs: array::from_fn(|i| {
                (l, c) = self.limbs[i].borrowing_sub(rps.limbs[i], c);
                l
            }),
        }
    }
}

impl<const N: usize> SubAssign for BigInt<N> {
    #[inline]
    fn sub_assign(&mut self, rps: Self) {
        *self = *self - rps
    }
}

impl<const N: usize> Mul<u64> for BigInt<N> {
    type Output = Self;

    fn mul(self, rps: u64) -> Self::Output {
        let mut c: u64 = 0;
        let mut l: u64 = 0;
        Self {
            limbs: array::from_fn(|i| {
                (l, c) = self.limbs[i].carrying_mul(rps, c);
                l
            }),
        }
    }
}

impl<const N: usize> BlAssign for BigInt<N> {
    fn bl_assign(&mut self, rps: Self, condition: bool) {
        self.limbs.bl_assign(rps.limbs, condition)
    }
}

impl<const N: usize> BlAssign<&Self> for BigInt<N> {
    fn bl_assign(&mut self, rps: &Self, condition: bool) {
        self.limbs.bl_assign(&rps.limbs, condition)
    }
}

impl<const N: usize> BlSelect for BigInt<N> {
    type Output = Self;

    fn bl_select(self, rps: Self, condition: bool) -> Self {
        let limbs = self.limbs.bl_select(rps.limbs, condition);
        Self { limbs }
    }
}

impl<const N: usize> BlSelect<&Self> for BigInt<N> {
    type Output = Self;

    fn bl_select(self, rps: &Self, condition: bool) -> Self {
        let limbs = self.limbs.bl_select(&rps.limbs, condition);
        Self { limbs }
    }
}

impl<const N: usize> BlSelect<BigInt<N>> for &BigInt<N> {
    type Output = BigInt<N>;

    fn bl_select(self, rps: BigInt<N>, condition: bool) -> Self::Output {
        let limbs = (&self.limbs).bl_select(rps.limbs, condition);
        Self::Output { limbs }
    }
}

impl<const N: usize> BlSelect for &BigInt<N> {
    type Output = BigInt<N>;

    fn bl_select(self, rps: Self, condition: bool) -> Self::Output {
        let limbs = (&self.limbs).bl_select(&rps.limbs, condition);
        Self::Output { limbs }
    }
}

impl<const N: usize> BlSwap for BigInt<N> {
    fn bl_swap(&mut self, rps: &mut Self, condition: bool) {
        self.limbs.bl_swap(&mut rps.limbs, condition)
    }
}

impl<const N: usize> BlEq for BigInt<N> {
    fn bl_eq(&self, rps: &Self) -> bool {
        self.limbs.bl_eq(&rps.limbs)
    }

    fn bl_ne(&self, rps: &Self) -> bool {
        self.limbs.bl_ne(&rps.limbs)
    }
}

impl<const N: usize> BlOrd for BigInt<N> {
    fn bl_gt(&self, rps: &Self) -> bool {
        let (_, o) = rps.overflowing_sub(*self);
        o
    }

    fn bl_lt(&self, rps: &Self) -> bool {
        let (_, o) = self.overflowing_sub(*rps);
        o
    }
}
