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

use crate::symmetric::CompressionFunction;
use alloc::fmt::{Debug, Formatter, Result};
use alloc::{vec, vec::Vec};

pub struct MerkleTree<F: CompressionFunction> {
    nodes: Vec<F::Hash>,
    size: u32,
}

impl<F: CompressionFunction<Hash: Clone + Default>> MerkleTree<F> {
    pub fn new(leaves: &[F::Hash]) -> Self {
        let size = leaves.len();
        if size != 0 {
            let mut nodes = Vec::<F::Hash>::with_capacity((size << 1) + 1);
            nodes.extend_from_slice(leaves);
            let mut j = 0;
            let mut l = size;
            while l > 1 {
                for i in (0..l).step_by(2) {
                    if i + 1 < l {
                        nodes.push(F::compress(&nodes[i + j], &nodes[i + j + 1]));
                    } else {
                        nodes.push(F::compress(&nodes[i + j], &F::Hash::default()));
                    }
                }
                j += l;
                l = (l + 1) >> 1;
            }
            Self {
                nodes,
                size: size as u32,
            }
        } else {
            Self::default()
        }
    }

    pub fn branch(&self, index: u32) -> MerkleBranch<F> {
        let mut branch = Vec::<F::Hash>::with_capacity(self.size.bit_width() as usize);
        let mut i = index;
        let mut j = 0;
        let mut l = self.size;
        while l > 1 {
            if (i ^ 1) < l {
                branch.push(self.nodes[((i ^ 1) + j) as usize].clone());
            } else {
                branch.push(F::Hash::default());
            }
            i >>= 1;
            j += l;
            l = (l + 1) >> 1;
        }
        MerkleBranch { branch, index }
    }
}

impl<F: CompressionFunction> MerkleTree<F> {
    pub fn root(&self) -> &F::Hash {
        self.nodes.last().unwrap()
    }
}

impl<F: CompressionFunction<Hash: Clone>> Clone for MerkleTree<F> {
    fn clone(&self) -> Self {
        Self {
            nodes: self.nodes.clone(),
            size: self.size,
        }
    }
}

impl<F: CompressionFunction<Hash: Default>> Default for MerkleTree<F> {
    fn default() -> Self {
        Self {
            nodes: vec![F::Hash::default()],
            size: 0,
        }
    }
}

impl<F: CompressionFunction<Hash: Debug>> Debug for MerkleTree<F> {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "({:?}, {:?})", self.size, self.root())
    }
}

impl<F: CompressionFunction<Hash: PartialEq>> PartialEq for MerkleTree<F> {
    fn eq(&self, rps: &Self) -> bool {
        self.root() == rps.root()
    }
}

impl<F: CompressionFunction<Hash: Eq>> Eq for MerkleTree<F> {}

pub struct MerkleBranch<F: CompressionFunction> {
    branch: Vec<F::Hash>,
    index: u32,
}

impl<F: CompressionFunction> MerkleBranch<F> {
    pub const fn new(branch: Vec<F::Hash>, index: u32) -> Self {
        Self { branch, index }
    }
}

impl<F: CompressionFunction<Hash: Eq>> MerkleBranch<F> {
    pub fn verify(&self, leaf: F::Hash, root: &F::Hash) -> bool {
        let mut hash = leaf;
        let mut i = self.index;
        for node in &self.branch {
            if (i & 1) == 1 {
                hash = F::compress(node, &hash);
            } else {
                hash = F::compress(&hash, node);
            }
            i >>= 1;
        }
        hash == *root
    }
}

impl<F: CompressionFunction<Hash: Debug>> Debug for MerkleBranch<F> {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "({:?}, {:?})", self.index, self.branch)
    }
}

impl<F: CompressionFunction<Hash: PartialEq>> PartialEq for MerkleBranch<F> {
    fn eq(&self, rps: &Self) -> bool {
        self.index == rps.index && self.branch == rps.branch
    }
}

impl<F: CompressionFunction<Hash: Eq>> Eq for MerkleBranch<F> {}
