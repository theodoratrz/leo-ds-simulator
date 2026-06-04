use crate::dag::Hash;
use rs_merkle::algorithms::Sha256;
use rs_merkle::MerkleTree as MerkleTreeInner;

pub struct MerkleTree {
    inner: MerkleTreeInner<Sha256>,
    leaves: Vec<Hash>,
}

impl MerkleTree {
    pub fn build(leaves: Vec<Hash>) -> Self {
        let inner = MerkleTreeInner::from_leaves(&leaves);
        Self { inner, leaves }
    }

    pub fn get_root(&self) -> Option<Hash> {
        return self.inner.root();
    }
}

#[test]
fn test_merkle_tree() {
    let leaves = vec![
        [1u8; 32],
        [2u8; 32],
        [3u8; 32],
        [4u8; 32],
    ];
    let tree = MerkleTree::build(leaves);
    let root = tree.get_root();
    assert!(root.is_some());
}