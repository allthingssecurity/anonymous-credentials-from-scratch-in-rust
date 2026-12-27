//! Showing a card at the gate in disguise. All facts are still shown.

use crate::board::Outcome;
use crate::card::{Card, Kind, steps};
use crate::pairs::{G1Affine, G2Affine, Number, Place, pairing};
use crate::pairs::{bytes, hash, place, random, write_place};
use crate::proof::{Claim, Proof, check, prove};

/// The disguised card: the seal, and the seal after the office's steps.
#[derive(Clone)]
pub struct Disguise {
    pub seal: Place,
    pub opened: Place,
}

/// What the gate receives.
#[derive(Clone)]
pub struct Pass {
    pub facts: Vec<String>,
    disguise: Disguise,
    proof: Proof,
}

impl Disguise {
    /// Do the office's steps lead from the one to the other?
    fn is_sealed(&self, kind: &Kind) -> bool {
        let seal = G1Affine::from(self.seal);
        let opened = G1Affine::from(self.opened);
        !bool::from(seal.is_identity())
            && pairing(&seal, &kind.office)
                == pairing(&opened, &G2Affine::generator())
    }

    /// "I know the two numbers that lead from the seal and the pack to
    /// `opened`": less the card's own number, and the disguise.
    fn claim(&self, pack: Place) -> Claim {
        Claim { end: self.opened, parts: vec![(0, self.seal), (1, pack)] }
    }
}

/// The question depends on the gate's number, the card and the places.
fn ask(
    gate: &str,
    pack: &Place,
    disguise: &Disguise,
    places: &[Place],
) -> Number {
    let mut all = gate.as_bytes().to_vec();
    for place in [pack, &disguise.seal, &disguise.opened] {
        all.extend(bytes(place));
    }
    all.extend(places.iter().flat_map(bytes));
    hash(&all, b"mukhota pass")
}

/// Disguise a card for one visit, and prove that a good card is below.
pub fn show(kind: &Kind, card: &Card, gate: &str) -> Pass {
    let pack = kind.pack(&card.numbers());
    let (hide, own_number) = (random(), card.seal.own_number);
    let seal = card.seal.place * hide;
    let opened = pack * hide - seal * own_number;
    let disguise = Disguise { seal, opened };
    let proof =
        prove(&[disguise.claim(pack)], &[-own_number, hide], |places| {
            ask(gate, &pack, &disguise, places)
        });
    Pass { facts: card.facts.clone(), disguise, proof }
}

/// The gate checks a pass, with the office's public key.
pub fn is_good(kind: &Kind, pass: &Pass, gate: &str) -> bool {
    let facts: Vec<Number> =
        pass.facts.iter().map(|f| steps(f.as_bytes())).collect();
    let pack = kind.pack(&facts);
    facts.len() + 1 == kind.starts.len()
        && pass.disguise.is_sealed(kind)
        && check(&[pass.disguise.claim(pack)], 2, &pass.proof, |places| {
            ask(gate, &pack, &pass.disguise, places)
        })
}

impl Pass {
    /// The pass as text: facts, two places, and the proof.
    pub fn write(&self) -> String {
        let places = [&self.disguise.seal, &self.disguise.opened];
        let mut text = self.facts.join("\n") + "\n--\n";
        for place in places {
            text += &(write_place(place) + "\n");
        }
        text + &self.proof.write()
    }

    pub fn read(text: &str) -> Outcome<Pass> {
        let (facts, rest) =
            text.split_once("\n--\n").ok_or("this is not a pass")?;
        let mut lines = rest.lines();
        let mut next = || place(lines.next().unwrap_or(""));
        let disguise = Disguise { seal: next()?, opened: next()? };
        let facts = facts.lines().map(String::from).collect();
        Ok(Pass { facts, disguise, proof: Proof::read(lines)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::tests::draft_office;

    fn yours() -> (Kind, Card) {
        let (secret, kind) = draft_office(3);
        let facts = ["name: you", "flat: 12", "over 18: no"].map(String::from);
        let numbers: Vec<Number> =
            facts.iter().map(|f| steps(f.as_bytes())).collect();
        let seal = kind.give(&numbers, secret);
        (kind, Card { facts: facts.to_vec(), seal })
    }

    #[test]
    fn two_visits_look_different_and_both_pass() {
        let (kind, card) = yours();
        let one = show(&kind, &card, "1");
        let two = show(&kind, &card, "2");
        assert!(is_good(&kind, &one, "1") && is_good(&kind, &two, "2"));
        assert!(is_good(&kind, &Pass::read(&one.write()).unwrap(), "1"));
        assert!(!is_good(&kind, &one, "2"));
        assert!(one.disguise.seal != two.disguise.seal);
        assert!(one.disguise.opened != two.disguise.opened);
    }

    #[test]
    fn a_change_anywhere_is_noticed() {
        let (kind, card) = yours();
        let good = show(&kind, &card, "1");
        let bad = |change: fn(&mut Pass)| {
            let mut pass = good.clone();
            change(&mut pass);
            !is_good(&kind, &pass, "1")
        };
        assert!(bad(|p| p.facts[2] = "over 18: yes".into()));
        assert!(bad(|p| p.disguise.seal += Place::generator()));
        assert!(bad(|p| p.disguise.opened += Place::generator()));
        assert!(bad(|p| p.disguise.seal = Place::identity()));
        assert!(bad(|p| p.proof.question += Number::one()));
        assert!(bad(|p| p.proof.answers[0] += Number::one()));
        assert!(bad(|p| p.proof.answers[1] += Number::one()));
        let mut lie = card.clone();
        lie.facts[2] = "over 18: yes".into();
        assert!(!is_good(&kind, &show(&kind, &lie, "1"), "1"));
    }
}
