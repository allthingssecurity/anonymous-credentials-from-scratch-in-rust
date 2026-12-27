//! Chapter 2's signature again, for several secrets at once.

use crate::board::Outcome;
use crate::pairs::{Number, Place, number, random, write_number};

/// A claim: "I know numbers of steps that lead to `end`." Each part is
/// the position of a secret in a list, and the start for its steps.
pub struct Claim {
    pub end: Place,
    pub parts: Vec<(usize, Place)>,
}

impl Claim {
    /// Take the given number of steps from each start.
    fn walk(&self, steps: &[Number]) -> Place {
        self.parts.iter().map(|(i, start)| start * steps[*i]).sum()
    }
}

/// One question, and one answer for each secret.
#[derive(Clone, Debug, PartialEq)]
pub struct Proof {
    pub question: Number,
    pub answers: Vec<Number>,
}

/// Prove all claims with the same secrets. `ask` makes the question from
/// the places that we reach first.
pub fn prove(
    claims: &[Claim],
    secrets: &[Number],
    ask: impl Fn(&[Place]) -> Number,
) -> Proof {
    let random: Vec<Number> = secrets.iter().map(|_| random()).collect();
    prove_with(claims, secrets, &random, ask)
}

/// The same with given random numbers. Only tests call this directly.
pub fn prove_with(
    claims: &[Claim],
    secrets: &[Number],
    random: &[Number],
    ask: impl Fn(&[Place]) -> Number,
) -> Proof {
    let places: Vec<Place> = claims.iter().map(|c| c.walk(random)).collect();
    let question = ask(&places);
    let answers = random
        .iter()
        .zip(secrets)
        .map(|(random, secret)| random - question * secret)
        .collect();
    Proof { question, answers }
}

/// Check all claims. Do the places ask the same question?
pub fn check(
    claims: &[Claim],
    secrets: usize,
    proof: &Proof,
    ask: impl Fn(&[Place]) -> Number,
) -> bool {
    if proof.answers.len() != secrets {
        return false;
    }
    let places: Vec<Place> = claims
        .iter()
        .map(|c| c.walk(&proof.answers) + c.end * proof.question)
        .collect();
    ask(&places) == proof.question
}

impl Proof {
    /// The proof as text: one number to a line, the question first.
    pub fn write(&self) -> String {
        std::iter::once(&self.question)
            .chain(&self.answers)
            .map(|n| write_number(n) + "\n")
            .collect()
    }

    pub fn read<'a>(lines: impl Iterator<Item = &'a str>) -> Outcome<Proof> {
        let mut numbers = lines.map(number);
        let question = numbers.next().ok_or("the proof is empty")??;
        Ok(Proof { question, answers: numbers.collect::<Outcome<_>>()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pairs::{bytes, hash, starts};

    fn ask(places: &[Place]) -> Number {
        let all: Vec<u8> = places.iter().flat_map(bytes).collect();
        hash(&all, b"test")
    }

    #[test]
    fn one_secret_in_two_claims_must_be_the_same() {
        let (s, x, y) = (starts(1), random(), random());
        let claims = |one: Place, two: Place| {
            [
                Claim { end: one, parts: vec![(0, s[0]), (1, s[1])] },
                Claim { end: two, parts: vec![(0, s[1])] },
            ]
        };
        let good = claims(s[0] * x + s[1] * y, s[1] * x);
        let proof = prove(&good, &[x, y], ask);
        assert!(check(&good, 2, &proof, ask));
        let bad = claims(s[0] * x + s[1] * y, s[1] * y);
        assert!(!check(&bad, 2, &proof, ask));
        assert!(!check(&bad, 2, &prove(&bad, &[x, y], ask), ask));
        for i in 0..2 {
            let mut p = proof.clone();
            p.answers[i] += Number::one();
            assert!(!check(&good, 2, &p, ask));
        }
    }
}
