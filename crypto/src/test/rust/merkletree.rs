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

use blacknet_crypto::symmetric::CompressionFunction;

type F = blacknet_crypto::symmetric::Blake2b256;
type Hash = [u8; 32];
type MerkleTree = blacknet_crypto::symmetric::MerkleTree<F>;
type MerkleBranch = blacknet_crypto::symmetric::MerkleBranch<F>;

#[test]
fn empty() {
    let null: Hash = [0; 32];

    let tree1 = MerkleTree::default();
    let leaves = Vec::<Hash>::new();
    let tree2 = MerkleTree::new(&leaves);

    assert_eq!(tree1.root(), &null);
    assert_eq!(tree2, tree1);
}

#[test]
fn even() {
    let h1: Hash = [1; 32];
    let h2: Hash = [2; 32];
    let leaves = vec![h1, h2];
    let tree = MerkleTree::new(&leaves);
    let b1 = MerkleBranch::new(vec![h2], 0);
    let b2 = MerkleBranch::new(vec![h1], 1);
    let b3 = MerkleBranch::new(vec![h1], 0);

    assert_eq!(tree.root(), &F::compress(&h1, &h2));
    assert_eq!(tree.branch(1), b2);

    assert!(b1.verify(h1, tree.root()));
    assert!(!b1.verify(h2, tree.root()));
    assert!(!b2.verify(h1, tree.root()));
    assert!(b2.verify(h2, tree.root()));
    assert!(!b3.verify(h1, tree.root()));
    assert!(!b3.verify(h2, tree.root()));
}

#[test]
fn odd() {
    let leaves = [[1; 32], [2; 32], [3; 32], [4; 32], [5; 32]];
    let tree = MerkleTree::new(&leaves);

    for (i, leaf) in leaves.into_iter().enumerate() {
        let branch = tree.branch(i as u32);
        assert!(branch.verify(leaf, tree.root()));
    }
}
