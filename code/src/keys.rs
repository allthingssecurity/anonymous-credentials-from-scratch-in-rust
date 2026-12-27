//! Keys of full size, on the curve that is called Ristretto.

use crate::board::{Outcome, hex, load, save, unhex};
pub use curve25519_dalek::constants::RISTRETTO_BASEPOINT_POINT as START;
use curve25519_dalek::ristretto::CompressedRistretto;
pub use curve25519_dalek::ristretto::RistrettoPoint as Place;
pub use curve25519_dalek::scalar::Scalar as Number;
use sha2::{Digest, Sha512};

/// A random number of steps.
pub fn random() -> Number {
    let mut bytes = [0; 64];
    getrandom::fill(&mut bytes).expect("the system has random bytes");
    Number::from_bytes_mod_order_wide(&bytes)
}

/// The hash of several parts. The length goes in front of each part, so
/// that "ab" and "c" don't look like "a" and "bc".
pub fn hash(parts: &[&[u8]]) -> [u8; 64] {
    let mut hash = Sha512::new();
    for part in parts {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    }
    hash.finalize().into()
}

/// A place as 32 bytes.
pub fn bytes(place: &Place) -> [u8; 32] {
    place.compress().to_bytes()
}

/// A place from text. Bytes that are no place are refused.
pub fn place(text: &str) -> Outcome<Place> {
    CompressedRistretto(unhex(text)?)
        .decompress()
        .ok_or(format!("not a place: {text}"))
}

/// A number from text. Each number may be written in one way only.
pub fn number(text: &str) -> Outcome<Number> {
    Option::from(Number::from_canonical_bytes(unhex(text)?))
        .ok_or(format!("not a number: {text}"))
}

/// Make a pair of keys, and hang the public key on the board.
pub fn new(name: &str) -> Outcome<Place> {
    if !name.chars().all(char::is_alphanumeric) || name.is_empty() {
        return Err("a name has letters and digits only".into());
    }
    let mut list = load("keys.txt").unwrap_or_default();
    if list.lines().any(|l| l.split(' ').next() == Some(name)) {
        return Err(format!("{name} already has a key"));
    }
    let secret = random();
    let public = START * secret;
    list += &format!("{name} {}\n", hex(&bytes(&public)));
    save("keys.txt", &list)?;
    save(&format!("{name}.secret"), &hex(&secret.to_bytes()))?;
    Ok(public)
}

/// The secret key of a person.
pub fn secret(name: &str) -> Outcome<Number> {
    number(&load(&format!("{name}.secret"))?)
}

/// All public keys on the board, in the order in which they hang there.
pub fn ring() -> Outcome<Vec<Place>> {
    load("keys.txt")?
        .lines()
        .map(|line| place(line.split(' ').next_back().unwrap_or("")))
        .collect()
}
