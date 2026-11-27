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

use blacknet_crypto::algebra::{ExtensionField, One};
use blacknet_crypto::assigner::assigment::Assigment;
use blacknet_crypto::assigner::sumcheck::{Proof as ProofAssigner, SumCheck as SumCheckAssigner};
use blacknet_crypto::circuit::builder::{
    CircuitBuilder, Constant, LinearCombination, VariableKind,
};
use blacknet_crypto::circuit::sumcheck::{Proof as ProofCircuit, SumCheck as SumCheckCircuit};
use blacknet_crypto::constraintsystem::ConstraintSystem;
use blacknet_crypto::gf2::{GF2, RijndaelField};
use blacknet_crypto::polynomial::{
    EqExtension, MaskingPolynomial, MultilinearExtension, MultivariatePolynomial,
    interpolation::Interpolator,
};
use blacknet_crypto::sumcheck::{Error, Proof as ProofPlain, SumCheck as SumCheckPlain};
use blacknet_crypto::symmetric::{
    Blake2bSponge,
    sponge::{Sponge, UniformDistribution},
};
use core::assert_matches;

type Z = GF2;
type R = RijndaelField;
type S = Blake2bSponge;
type E = UniformDistribution;

#[test]
fn mle() {
    let interpolator = Interpolator::<R>::degree_1().unwrap();
    type SC = SumCheckPlain<Z, R, MultilinearExtension<R>, S, E>;
    let mut sponge = S::default();
    let mut exceptional_set = E::default();

    let p1 = MultilinearExtension::from([7, 7, 7, 0].map(R::new));
    let p2 = MultilinearExtension::from([7, 7, 7, 7].map(R::new));
    let s1 = R::new(7);
    let s2 = R::new(0);

    let proof = SC::prove(
        p1.clone(),
        s1,
        &mut sponge,
        &mut exceptional_set,
        &interpolator,
    );
    sponge.reset();
    exceptional_set.reset();

    assert_matches!(
        SC::verify(&p1, s1, &proof, &mut sponge, &mut exceptional_set),
        Ok(())
    );
    sponge.reset();
    exceptional_set.reset();

    assert_matches!(
        SC::verify(&p1, s2, &proof, &mut sponge, &mut exceptional_set),
        Err(Error::PolynomialIdentity)
    );
    sponge.reset();
    exceptional_set.reset();

    assert_matches!(
        SC::verify(&p2, s1, &proof, &mut sponge, &mut exceptional_set),
        Err(Error::PolynomialIdentity)
    );
    sponge.reset();
    exceptional_set.reset();

    let proof3 = ProofPlain::default();

    assert_matches!(
        SC::verify(&p1, s1, &proof3, &mut sponge, &mut exceptional_set),
        Err(Error::Length(0, 2))
    );
    sponge.reset();
    exceptional_set.reset();
}

#[test]
fn eq() {
    let interpolator = Interpolator::<R>::degree_1().unwrap();
    type SC = SumCheckPlain<Z, R, EqExtension<R>, S, E>;
    let mut sponge = S::default();
    let mut exceptional_set = E::default();

    let p1 = EqExtension::from([45, 46, 47, 48].map(R::new));
    let s1 = R::new(1);
    let s2 = R::new(2);

    let proof = SC::prove(
        p1.clone(),
        s1,
        &mut sponge,
        &mut exceptional_set,
        &interpolator,
    );
    sponge.reset();
    exceptional_set.reset();

    assert_matches!(
        SC::verify(&p1, s1, &proof, &mut sponge, &mut exceptional_set),
        Ok(())
    );
    sponge.reset();
    exceptional_set.reset();

    assert_matches!(
        SC::verify(&p1, s2, &proof, &mut sponge, &mut exceptional_set),
        Err(Error::PolynomialIdentity)
    );
    sponge.reset();
    exceptional_set.reset();
}

#[test]
fn mask() {
    let interpolator = Interpolator::<R>::degree_3().unwrap();
    type SC = SumCheckPlain<Z, R, MaskingPolynomial<R>, S, E>;
    let mut sponge = S::default();
    let mut exceptional_set = E::default();

    let p1 = MaskingPolynomial::new([1, 2, 3, 4, 5, 6, 7].map(R::new).into(), 3, 2);
    let s1 = R::new(0);
    let s2 = R::new(1);

    let proof = SC::prove(
        p1.clone(),
        s1,
        &mut sponge,
        &mut exceptional_set,
        &interpolator,
    );
    sponge.reset();
    exceptional_set.reset();

    assert_matches!(
        SC::verify(&p1, s1, &proof, &mut sponge, &mut exceptional_set),
        Ok(())
    );
    sponge.reset();
    exceptional_set.reset();

    assert_matches!(
        SC::verify(&p1, s2, &proof, &mut sponge, &mut exceptional_set),
        Err(Error::PolynomialIdentity)
    );
    sponge.reset();
    exceptional_set.reset();
}

#[test]
fn circuit() {
    type SpongePlain = TestSpongePlain;
    type SCPlain = SumCheckPlain<Z, R, MultilinearExtension<R>, SpongePlain, E>;
    let interpolator = Interpolator::<R>::degree_1().unwrap();
    let mut sponge_plain = SpongePlain::new();
    let mut exceptional_set_plain = E::default();

    let poly_plain = MultilinearExtension::from([7, 7, 7, 0].map(R::new));
    let sum_plain = R::new(7);
    let proof_plain = SCPlain::prove(
        poly_plain.clone(),
        sum_plain,
        &mut sponge_plain,
        &mut exceptional_set_plain,
        &interpolator,
    );
    sponge_plain.reset();
    exceptional_set_plain.reset();
    let (point_plain, state_plain) = SCPlain::verify_early_stopping(
        &poly_plain,
        sum_plain,
        &proof_plain,
        &mut sponge_plain,
        &mut exceptional_set_plain,
    )
    .unwrap();

    let circuit = CircuitBuilder::<R>::r1cs();
    let scope = circuit.scope("test");
    let sum_circuit = scope.public();
    let proof_circuit = ProofCircuit::allocate(
        &circuit,
        VariableKind::Public,
        poly_plain.variables(),
        poly_plain.degree(),
    );
    type SpongeCircuit<'a> = TestSpongeCircuit;
    let mut sponge_circuit = SpongeCircuit::new(&circuit);
    type UniformDistributionCircuit<'a> = UniformDistribution;
    let mut exceptional_set_circuit = UniformDistributionCircuit::default();
    type SCCircuit<'a> = SumCheckCircuit<
        'a,
        R,
        MultilinearExtension<R>,
        SpongeCircuit<'a>,
        UniformDistributionCircuit<'a>,
    >;
    let sumcheck_circuit = SCCircuit::new(&circuit);
    circuit.lay_out();
    sumcheck_circuit.verify_early_stopping(
        &poly_plain,
        sum_circuit.into(),
        &proof_circuit,
        &mut sponge_circuit,
        &mut exceptional_set_circuit,
    );
    drop(scope);

    let r1cs = circuit.to_r1cs();
    let z = r1cs.assigment();
    z.push(sum_plain);
    z.extend((&proof_plain).into_iter().copied());

    let proof_assigner =
        ProofAssigner::new((&proof_plain).into_iter().copied().collect::<Vec<_>>(), &z);
    type SpongeAssigner<'a> = TestSpongeAssigner;
    let mut sponge_assigner = SpongeAssigner::new(&z);
    type UniformDistributionAssigner<'a> = UniformDistribution;
    let mut exceptional_set_assigner = UniformDistributionAssigner::default();
    type SCAssigner<'a> = SumCheckAssigner<
        'a,
        R,
        MultilinearExtension<R>,
        SpongeAssigner<'a>,
        UniformDistributionAssigner<'a>,
    >;
    let sumcheck_assigner = SCAssigner::new(&z);

    let (point_assigned, state_assigned) = sumcheck_assigner.verify_early_stopping(
        &poly_plain,
        sum_plain,
        &proof_assigner,
        &mut sponge_assigner,
        &mut exceptional_set_assigner,
    );
    assert_eq!(point_assigned, point_plain);
    assert_eq!(state_assigned, state_plain);
    assert_matches!(r1cs.is_satisfied(&z.finish()), Ok(()));
}

struct TestSpongePlain {
    x: R,
}

impl TestSpongePlain {
    const fn new() -> Self {
        Self { x: R::ONE }
    }
}

impl Sponge for TestSpongePlain {
    type Msg = R;

    fn reset(&mut self) {
        self.x = R::ONE
    }

    fn absorb_msg(&mut self, e: Self::Msg) {
        self.x = self.x.mul_by_gen() + e
    }

    fn squeeze_msg(&mut self) -> Self::Msg {
        self.x = self.x.mul_by_gen();
        self.x
    }
}

struct TestSpongeCircuit {
    x: LinearCombination<R>,
}

impl<'a> TestSpongeCircuit {
    fn new(_: &'a CircuitBuilder<R>) -> Self {
        Self {
            x: Self::ONE.into(),
        }
    }

    const GEN: Constant<R> = Constant::<R>::new(R::GEN);
    const ONE: Constant<R> = Constant::<R>::ONE;
}

impl Sponge for TestSpongeCircuit {
    type Msg = LinearCombination<R>;

    fn reset(&mut self) {
        self.x = Self::ONE.into()
    }

    fn absorb_msg(&mut self, e: Self::Msg) {
        self.x = &self.x * Self::GEN + e
    }

    fn squeeze_msg(&mut self) -> Self::Msg {
        self.x = &self.x * Self::GEN;
        self.x.clone()
    }
}

struct TestSpongeAssigner {
    x: R,
}

impl<'a> TestSpongeAssigner {
    const fn new(_: &'a Assigment<R>) -> Self {
        Self { x: R::ONE }
    }
}

impl Sponge for TestSpongeAssigner {
    type Msg = R;

    fn reset(&mut self) {
        self.x = R::ONE
    }

    fn absorb_msg(&mut self, e: Self::Msg) {
        self.x = self.x.mul_by_gen() + e
    }

    fn squeeze_msg(&mut self) -> Self::Msg {
        self.x = self.x.mul_by_gen();
        self.x
    }
}
