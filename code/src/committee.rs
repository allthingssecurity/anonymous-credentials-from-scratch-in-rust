//! The committee can find the writer of a complaint, but only together.

use crate::board::Outcome;
use crate::pairs::{Number, Place, bytes, hash, hash_to_place};
use crate::pairs::{place, random, write_place};
use crate::proof::{Claim, Proof, check, prove};

/// The start for the committee's keys, and for the lock on a card number.
pub fn start() -> Place {
    Place::generator()
}

/// The place that stands for a card number. The office can work it out
/// for each card in its register.
pub fn card_place(card_number: Number) -> Place {
    hash_to_place(b"card number", b"mukhota committee") * card_number
}

/// A locked card number: the steps of the lock, and the card's place,
/// hidden behind the same steps from the committee's key.
#[derive(Clone)]
pub struct Lock {
    pub steps: Place,
    pub hidden: Place,
}

impl Lock {
    /// `turns` is a random number, new for each complaint.
    pub fn new(committee: &Place, card_number: Number, turns: Number) -> Lock {
        let hidden = committee * turns + card_place(card_number);
        Lock { steps: start() * turns, hidden }
    }

    /// Two claims: "I know the turns of this lock", and "the card number
    /// at `card` in the list of secrets is inside".
    pub fn claims(
        &self,
        committee: &Place,
        turns: usize,
        card: usize,
    ) -> [Claim; 2] {
        // The card number stands in the list with a minus sign.
        let one = card_place(-Number::one());
        [
            Claim { end: self.steps, parts: vec![(turns, start())] },
            Claim {
                end: self.hidden,
                parts: vec![(turns, *committee), (card, one)],
            },
        ]
    }
}

/// A place, and the proof that somebody knows the steps to it.
pub struct Signed {
    pub place: Place,
    proof: Proof,
}

fn ask(claims: &[Claim], places: &[Place]) -> Number {
    let ends = claims.iter().map(|claim| &claim.end);
    let starts = claims.iter().flat_map(|c| c.parts.iter().map(|p| &p.1));
    let all: Vec<u8> =
        ends.chain(starts).chain(places).flat_map(bytes).collect();
    hash(&all, b"mukhota committee")
}

impl Signed {
    fn new(claims: &[Claim], place: Place, secret: Number) -> Signed {
        let proof = prove(claims, &[secret], |places| ask(claims, places));
        Signed { place, proof }
    }

    fn is_good(&self, claims: &[Claim]) -> bool {
        check(claims, 1, &self.proof, |places| ask(claims, places))
    }

    pub fn write(&self) -> String {
        write_place(&self.place) + "\n" + &self.proof.write()
    }

    pub fn read(text: &str) -> Outcome<Signed> {
        let mut lines = text.lines();
        let place = place(lines.next().unwrap_or(""))?;
        Ok(Signed { place, proof: Proof::read(lines)? })
    }
}

/// "I know the steps to this half of the key."
fn half_claim(half: Place) -> Claim {
    Claim { end: half, parts: vec![(0, start())] }
}

/// "As many steps from the start to my half as from the lock's steps to
/// this place."
fn open_claims(half: Place, lock: &Lock, opened: Place) -> [Claim; 2] {
    let second = Claim { end: opened, parts: vec![(0, lock.steps)] };
    [half_claim(half), second]
}

/// Half a key: the secret, and what goes on the board.
pub fn half() -> (Number, Signed) {
    let secret = random();
    let half = start() * secret;
    (secret, Signed::new(&[half_claim(half)], half, secret))
}

pub fn half_is_good(half: &Signed) -> bool {
    half.is_good(&[half_claim(half.place)])
}

/// One member turns their half of the key in the lock.
pub fn open(secret: Number, lock: &Lock) -> Signed {
    let opened = lock.steps * secret;
    let claims = open_claims(start() * secret, lock, opened);
    Signed::new(&claims, opened, secret)
}

pub fn opened_is_good(half: Place, lock: &Lock, opened: &Signed) -> bool {
    opened.is_good(&open_claims(half, lock, opened.place))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_halves_open_a_lock_and_one_does_not() {
        let ((a, ana), (b, ben)) = (half(), half());
        assert!(half_is_good(&ana) && half_is_good(&ben));
        let committee = ana.place + ben.place;
        let (card, other) = (random(), random());
        let lock = Lock::new(&committee, card, random());

        let (one, two) = (open(a, &lock), open(b, &lock));
        assert!(opened_is_good(ana.place, &lock, &one));
        assert!(opened_is_good(ben.place, &lock, &two));
        assert!(lock.hidden - one.place - two.place == card_place(card));
        assert!(lock.hidden - one.place - two.place != card_place(other));
        assert!(lock.hidden - one.place != card_place(card));
        assert!(lock.hidden - two.place != card_place(card));
    }

    #[test]
    fn nobody_can_lie_about_their_half() {
        let ((a, ana), (_, ben)) = (half(), half());
        let lock = Lock::new(&(ana.place + ben.place), random(), random());
        let mut opened = open(a, &lock);
        assert!(!opened_is_good(ben.place, &lock, &opened));
        opened.place += Place::generator();
        assert!(!opened_is_good(ana.place, &lock, &opened));

        // Ben waits for Ana's half, and takes it away from his own.
        let wish = start() * random();
        let half = Signed { place: wish - ana.place, proof: ben.proof };
        assert!(!half_is_good(&half));
    }
}
