//! Two curves with a pairing between them, and the hashes that the BBS
//! draft asks for.

use crate::board::{Outcome, hex, unhex};
use bls12_381::hash_to_curve::{ExpandMsgXmd, HashToCurve};
pub use bls12_381::{G1Affine, G2Affine, pairing};
pub use bls12_381::{G1Projective as Place, Scalar as Number};
use sha2::{Digest, Sha256};

/// The name of the rules, as the draft writes it. It goes into each hash.
const RULES: &str = "BBS_BLS12381G1_XMD:SHA-256_SSWU_RO_H2G_HM2S_";

/// The label of a hash: the rules, and what the hash is for.
pub fn label(purpose: &str) -> Vec<u8> {
    [RULES, purpose].concat().into_bytes()
}

/// A hash of any length (RFC 9380, 5.3.1).
pub fn expand(message: &[u8], label: &[u8], length: usize) -> Vec<u8> {
    let label = [label, &[label.len() as u8]].concat();
    let long = (length as u16).to_be_bytes();
    let first = Sha256::new()
        .chain_update([0; 64])
        .chain_update(message)
        .chain_update(long)
        .chain_update([0])
        .chain_update(&label)
        .finalize();
    let (mut out, mut block) = (Vec::new(), [0u8; 32]);
    for i in 1..=length.div_ceil(32) as u8 {
        let mixed: Vec<u8> =
            block.iter().zip(&first).map(|(a, b)| a ^ b).collect();
        block = Sha256::new()
            .chain_update(mixed)
            .chain_update([i])
            .chain_update(&label)
            .finalize()
            .into();
        out.extend(block);
    }
    out.truncate(length);
    out
}

/// 48 bytes as a number of steps, the largest byte first.
pub fn wide(bytes: &[u8]) -> Number {
    let mut turned = [0; 64];
    for (to, from) in turned.iter_mut().zip(bytes.iter().rev()) {
        *to = *from;
    }
    Number::from_bytes_wide(&turned)
}

/// The hash of a message as a number of steps.
pub fn hash(message: &[u8], label: &[u8]) -> Number {
    wide(&expand(message, label, 48))
}

/// A place from a hash. Nobody knows how many steps lead to it.
pub fn hash_to_place(message: &[u8], label: &[u8]) -> Place {
    <Place as HashToCurve<ExpandMsgXmd<Sha256>>>::hash_to_curve(
        [message],
        label,
    )
}

/// The starts: one for the card itself, and one for each fact.
pub fn starts(facts: usize) -> Vec<Place> {
    let seed = label("SIG_GENERATOR_SEED_");
    let mut v = expand(&label("MESSAGE_GENERATOR_SEED"), &seed, 48);
    (1..=facts as u64 + 1)
        .map(|i| {
            v = expand(&[&v[..], &i.to_be_bytes()].concat(), &seed, 48);
            hash_to_place(&v, &label("SIG_GENERATOR_DST_"))
        })
        .collect()
}

/// A random number of steps.
pub fn random() -> Number {
    let mut bytes = [0; 64];
    getrandom::fill(&mut bytes).expect("the system has random bytes");
    Number::from_bytes_wide(&bytes)
}

/// A number as 32 bytes, the largest byte first.
pub fn number_bytes(number: &Number) -> [u8; 32] {
    let mut bytes = number.to_bytes();
    bytes.reverse();
    bytes
}

/// A place as 48 bytes.
pub fn bytes(place: &Place) -> [u8; 48] {
    G1Affine::from(place).to_compressed()
}

pub fn write_number(number: &Number) -> String {
    hex(&number_bytes(number))
}

pub fn write_place(place: &Place) -> String {
    hex(&bytes(place))
}

pub fn number(text: &str) -> Outcome<Number> {
    let mut bytes: [u8; 32] = unhex(text)?;
    bytes.reverse();
    Option::from(Number::from_bytes(&bytes))
        .ok_or(format!("not a number: {text}"))
}

/// A place from text. Bytes that are no place are refused.
pub fn place(text: &str) -> Outcome<Place> {
    let place: Option<G1Affine> =
        G1Affine::from_compressed(&unhex(text)?).into();
    place.map(Place::from).ok_or(format!("not a place: {text}"))
}

/// A public key of the office from text.
pub fn public_key(text: &str) -> Outcome<G2Affine> {
    let key: Option<G2Affine> = G2Affine::from_compressed(&unhex(text)?).into();
    key.filter(|key| !bool::from(key.is_identity()))
        .ok_or("not a public key".into())
}
