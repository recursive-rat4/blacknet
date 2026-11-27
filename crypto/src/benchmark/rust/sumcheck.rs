/*
 * Copyright (c) 2025-2026 Pavel Vasin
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

use blacknet_crypto::algebra::{ExtensionField, One, Zero};
use blacknet_crypto::gf2::{GF2, GHashField};
use blacknet_crypto::polynomial::{
    BinarityPolynomial, EqExtension, MaskingPolynomial, MultilinearExtension,
    interpolation::Interpolator,
};
use blacknet_crypto::sumcheck::SumCheck;
use blacknet_crypto::symmetric::{
    Blake2bSponge,
    sponge::{Sponge, UniformDistribution},
};
use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use std::hint::black_box;

const VARS: u32 = 14;
type Z = GF2;
type R = GHashField;
type S = Blake2bSponge;
type E = UniformDistribution;

fn make_bin() -> (BinarityPolynomial<R>, R) {
    let mut coefficients = Vec::<R>::with_capacity(1 << VARS as usize);
    (0..1 << VARS).for_each(|i| {
        coefficients.push(if i & 1 == 1 { R::ONE } else { R::ZERO });
    });
    (coefficients.into(), R::ZERO)
}

fn make_eq() -> (EqExtension<R>, R) {
    let mut e = R::ZERO;
    let mut coefficients = Vec::<R>::with_capacity(VARS as usize);
    (0..VARS).for_each(|i| {
        coefficients.push(e);
        if i & 1 == 1 {
            e = e.mul_by_gen()
        } else {
            e += R::ONE
        }
    });
    (coefficients.into(), R::ONE)
}

fn make_mask() -> (MaskingPolynomial<R>, R) {
    let degree = 2u32;
    let len = 1 + degree as usize * VARS as usize;
    let mut e = R::ZERO;
    let mut coefficients = Vec::<R>::with_capacity(len);
    (0..len).for_each(|i| {
        coefficients.push(e);
        if i & 1 == 1 {
            e = e.mul_by_gen()
        } else {
            e += R::ONE
        }
    });
    let poly = MaskingPolynomial::new(coefficients, degree, VARS);
    let sum = poly.sum();
    (poly, sum)
}

fn make_mle() -> (MultilinearExtension<R>, R) {
    let mut e = R::ZERO;
    let mut sum = R::ZERO;
    let mut coefficients = Vec::<R>::with_capacity(1 << VARS as usize);
    (0..1 << VARS).for_each(|i| {
        coefficients.push(e);
        sum += e;
        if i & 1 == 1 {
            e = e.mul_by_gen()
        } else {
            e += R::ONE
        }
    });
    (coefficients.into(), sum)
}

fn criterion_benchmark(crit: &mut Criterion) {
    let mut grp = crit.benchmark_group("SumCheck");
    grp.throughput(Throughput::Elements(1 << VARS));

    let interpolator1 = Interpolator::<R>::degree_1().unwrap();
    let interpolator2 = Interpolator::<R>::degree_2().unwrap();
    let mut sponge = S::new();
    let mut exceptional_set = E::new();

    let (bin, sum) = black_box(make_bin());
    grp.bench_function("prove Bin", |bench| {
        type SC = SumCheck<Z, R, BinarityPolynomial<R>, S, E>;
        bench.iter(|| {
            let proof = SC::prove(
                bin.clone(),
                sum,
                &mut sponge,
                &mut exceptional_set,
                &interpolator2,
            );
            sponge.reset();
            exceptional_set.reset();
            proof
        })
    });
    grp.bench_function("verify Bin", |bench| {
        type SC = SumCheck<Z, R, BinarityPolynomial<R>, S, E>;
        let proof = SC::prove(
            bin.clone(),
            sum,
            &mut sponge,
            &mut exceptional_set,
            &interpolator2,
        );
        sponge.reset();
        exceptional_set.reset();
        bench.iter(|| {
            let result = SC::verify(&bin, sum, &proof, &mut sponge, &mut exceptional_set);
            sponge.reset();
            exceptional_set.reset();
            result.unwrap()
        })
    });

    let (eq, sum) = black_box(make_eq());
    grp.bench_function("prove Eq", |bench| {
        type SC = SumCheck<Z, R, EqExtension<R>, S, E>;
        bench.iter(|| {
            let proof = SC::prove(
                eq.clone(),
                sum,
                &mut sponge,
                &mut exceptional_set,
                &interpolator1,
            );
            sponge.reset();
            exceptional_set.reset();
            proof
        })
    });
    grp.bench_function("verify Eq", |bench| {
        type SC = SumCheck<Z, R, EqExtension<R>, S, E>;
        let proof = SC::prove(
            eq.clone(),
            sum,
            &mut sponge,
            &mut exceptional_set,
            &interpolator1,
        );
        sponge.reset();
        exceptional_set.reset();
        bench.iter(|| {
            let result = SC::verify(&eq, sum, &proof, &mut sponge, &mut exceptional_set);
            sponge.reset();
            exceptional_set.reset();
            result.unwrap()
        })
    });

    let (mask, sum) = black_box(make_mask());
    grp.bench_function("prove Mask", |bench| {
        type SC = SumCheck<Z, R, MaskingPolynomial<R>, S, E>;
        bench.iter(|| {
            let proof = SC::prove(
                mask.clone(),
                sum,
                &mut sponge,
                &mut exceptional_set,
                &interpolator2,
            );
            sponge.reset();
            exceptional_set.reset();
            proof
        })
    });
    grp.bench_function("verify Mask", |bench| {
        type SC = SumCheck<Z, R, MaskingPolynomial<R>, S, E>;
        let proof = SC::prove(
            mask.clone(),
            sum,
            &mut sponge,
            &mut exceptional_set,
            &interpolator2,
        );
        sponge.reset();
        exceptional_set.reset();
        bench.iter(|| {
            let result = SC::verify(&mask, sum, &proof, &mut sponge, &mut exceptional_set);
            sponge.reset();
            exceptional_set.reset();
            result.unwrap()
        })
    });

    let (mle, sum) = black_box(make_mle());
    grp.bench_function("prove Mle", |bench| {
        type SC = SumCheck<Z, R, MultilinearExtension<R>, S, E>;
        bench.iter(|| {
            let proof = SC::prove(
                mle.clone(),
                sum,
                &mut sponge,
                &mut exceptional_set,
                &interpolator1,
            );
            sponge.reset();
            exceptional_set.reset();
            proof
        })
    });
    grp.bench_function("verify Mle", |bench| {
        type SC = SumCheck<Z, R, MultilinearExtension<R>, S, E>;
        let proof = SC::prove(
            mle.clone(),
            sum,
            &mut sponge,
            &mut exceptional_set,
            &interpolator1,
        );
        sponge.reset();
        exceptional_set.reset();
        bench.iter(|| {
            let result = SC::verify(&mle, sum, &proof, &mut sponge, &mut exceptional_set);
            sponge.reset();
            exceptional_set.reset();
            result.unwrap()
        })
    });

    grp.finish();
}

criterion_group!(benches, criterion_benchmark);
criterion_main!(benches);
