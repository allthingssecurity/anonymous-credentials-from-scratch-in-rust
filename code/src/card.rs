//! Cards that anybody can check: BBS signatures, as in version 16 of the
//! draft draft-irtf-cfrg-bbs-signatures.

use crate::board::Outcome;
use crate::pairs::{G1Affine, G2Affine, Number, Place, pairing};
use crate::pairs::{bytes, hash, label, number, number_bytes, place};
use crate::pairs::{starts, write_number, write_place};

/// The place where every pack begins. The draft fixes it.
const FIRST: &str = "a8ce256102840821a3e94ea9025e4662b205762f9776b3a7\
                     66c872b948f1fd225e7c59698588e70d11406d161b4e28c9";

/// What everybody may know about one kind of card.
pub struct Kind {
    pub office: G2Affine,
    pub starts: Vec<Place>,
    pub about: Number,
}

/// The seal of the office, and the card's own number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seal {
    pub place: Place,
    pub own_number: Number,
}

/// The office's public key: the steps of its secret, on the second curve.
pub fn public_key(secret: Number) -> G2Affine {
    G2Affine::from(G2Affine::generator() * secret)
}

/// A fact as a number of steps.
pub fn steps(fact: &[u8]) -> Number {
    hash(fact, &label("MAP_MSG_TO_SCALAR_AS_HASH_"))
}

impl Seal {
    /// The seal as text: the place, and the card's own number.
    pub fn write(&self) -> String {
        write_place(&self.place) + " " + &write_number(&self.own_number)
    }

    pub fn read(text: &str) -> Outcome<Seal> {
        let (a, b) = text.split_once(' ').ok_or("not a seal")?;
        Ok(Seal { place: place(a)?, own_number: number(b)? })
    }
}

impl Kind {
    /// `facts` is how many facts such a card has. `name` tells kinds of
    /// cards apart.
    pub fn new(office: G2Affine, facts: usize, name: &[u8]) -> Kind {
        let starts = starts(facts);
        let mut all = office.to_compressed().to_vec();
        all.extend((facts as u64).to_be_bytes());
        all.extend(starts.iter().flat_map(bytes));
        all.extend(label(""));
        all.extend((name.len() as u64).to_be_bytes());
        all.extend(name);
        let about = hash(&all, &label("H2S_"));
        Kind { office, starts, about }
    }

    /// All facts in one place.
    pub fn pack(&self, facts: &[Number]) -> Place {
        let first = place(FIRST).expect("the draft's own place");
        let mut pack = first + self.starts[0] * self.about;
        for (start, fact) in self.starts[1..].iter().zip(facts) {
            pack += start * fact;
        }
        pack
    }

    /// The office seals a card. Only the secret key can do this. With a
    /// `request`, the first fact stays hidden from the office: it gets
    /// that fact's part of the pack, and not the fact.
    pub fn give(
        &self,
        request: Option<&Place>,
        facts: &[Number],
        secret: Number,
    ) -> Seal {
        let mut all = number_bytes(&secret).to_vec();
        all.extend(request.iter().flat_map(|place| bytes(place)));
        all.extend(facts.iter().flat_map(number_bytes));
        all.extend(number_bytes(&self.about));
        let own_number = hash(&all, &label("H2S_"));

        let pack = match request {
            Some(place) => {
                self.pack(&[&[Number::zero()], facts].concat()) + place
            }
            None => self.pack(facts),
        };
        let undo = (secret + own_number).invert().expect("not zero");
        Seal { place: pack * undo, own_number }
    }

    /// Anybody checks a card, with the public key.
    pub fn check(&self, facts: &[Number], seal: &Seal) -> bool {
        let pack = G1Affine::from(self.pack(facts));
        let place = G1Affine::from(seal.place);
        let start = G2Affine::generator();
        let key = G2Affine::from(start * seal.own_number + self.office);
        facts.len() + 1 == self.starts.len()
            && !bool::from(place.is_identity())
            && pairing(&place, &key) == pairing(&pack, &start)
    }
}

/// A card. Its owner keeps all of it.
#[derive(Clone)]
pub struct Card {
    pub facts: Vec<String>,
    pub seal: Seal,
}

impl Card {
    /// The facts as numbers of steps.
    pub fn numbers(&self) -> Vec<Number> {
        self.facts
            .iter()
            .map(|fact| steps(fact.as_bytes()))
            .collect()
    }

    pub fn write(&self) -> String {
        let number = write_number(&self.seal.own_number);
        let place = write_place(&self.seal.place);
        self.facts.join("\n")
            + &format!("\nown number: {number}\nseal: {place}\n")
    }

    pub fn read(text: &str) -> Outcome<Card> {
        let mut facts: Vec<String> = text.lines().map(String::from).collect();
        let mut last = |what: &str| {
            let line = facts.pop().unwrap_or_default();
            let value = line.strip_prefix(what).map(String::from);
            value.ok_or(format!("the card has no line \"{what}\""))
        };
        let place = place(&last("seal: ")?)?;
        let own_number = number(&last("own number: ")?)?;
        Ok(Card { facts, seal: Seal { place, own_number } })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::board::unhex;

    /// The messages of the draft, 8.2.
    pub fn draft_facts() -> Vec<Number> {
        [
            "9872ad089e452c7b6e283dfac2a80d58e8d0ff71cc4d5e310a1debdda4a45f02",
            "c344136d9ab02da4dd5908bbba913ae6f58c2cc844b802a6f811f5fb075f9b80",
            "7372e9daa5ed31e6cd5c825eac1b855e84476a1d94932aa348e07b73",
            "77fe97eb97a1ebe2e81e4e3597a3ee740a66e9ef2412472c",
            "496694774c5604ab1b2544eababcf0f53278ff50",
            "515ae153e22aae04ad16f759e07237b4",
            "d183ddc6e2665aa4e2f088af",
            "ac55fb33a75909ed",
            "96012096",
            "",
        ]
        .iter()
        .map(|text| {
            let pairs = text.as_bytes().chunks(2);
            let bytes: Vec<u8> = pairs
                .map(|p| {
                    unhex::<1>(std::str::from_utf8(p).unwrap()).unwrap()[0]
                })
                .collect();
            steps(&bytes)
        })
        .collect()
    }

    /// The secret key of the draft, 8.3.1, and its header.
    pub fn draft_office(facts: usize) -> (Number, Kind) {
        let secret = number(
            "60e55110f76883a13d030b2f6bd11883422d5abde717569fc0731f51237169fc",
        )
        .unwrap();
        let header: [u8; 16] =
            unhex("11223344556677889900aabbccddeeff").unwrap();
        (secret, Kind::new(public_key(secret), facts, &header))
    }

    #[test]
    fn the_seals_of_the_draft() {
        // Version 16, 8.3.1: the public key.
        let (secret, kind) = draft_office(10);
        let key: [u8; 96] = unhex(
            "a820f230f6ae38503b86c70dc50b61c58a77e45c39ab25c0652bbaa8fa136f28\
             51bd4781c9dcde39fc9d1d52c9e60268061e7d7632171d91aa8d460acee0e96f\
             1e7c4cfb12d3ff9ab5d5dc91c277db75c845d649ef3c4f63aebc364cd55ded0c",
        )
        .unwrap();
        assert_eq!(kind.office.to_compressed(), key);

        // 8.3.4.2: ten messages. 8.3.5.1: one message.
        let all = draft_facts();
        for (count, expected) in [
            (
                10,
                "8339b285a4acd89dec7777c09543a43e3cc60684b0a6f8ab335da4825c96e146\
                 3e28f8c5f4fd0641d19cec5920d3a8ff4bedb6c9691454597bbd298288abed36\
                 32078557b2ace7d44caed846e1a0a1e8",
            ),
            (
                1,
                "84773160b824e194073a57493dac1a20b667af70cd2352d8af241c77658da525\
                 3aa8458317cca0eae615690d55b1f27164657dcafee1d5c1973947aa70e2cfbb\
                 4c892340be5969920d0916067b4565a0",
            ),
        ] {
            let (_, kind) = draft_office(count);
            let seal = kind.give(None, &all[..count], secret);
            let text =
                write_place(&seal.place) + &write_number(&seal.own_number);
            assert_eq!(text, expected);
            assert!(kind.check(&all[..count], &seal));
        }
    }

    #[test]
    fn a_change_anywhere_is_noticed() {
        let (secret, kind) = draft_office(3);
        let facts = &draft_facts()[..3];
        let good = kind.give(None, facts, secret);
        for i in 0..3 {
            let mut facts = facts.to_vec();
            facts[i] += Number::one();
            assert!(!kind.check(&facts, &good));
        }
        let number = good.own_number + Number::one();
        assert!(!kind.check(facts, &Seal { own_number: number, ..good }));
        let place = good.place + Place::generator();
        assert!(!kind.check(facts, &Seal { place, ..good }));
        assert!(!kind.check(&facts[..2], &good));
        let place = Place::identity();
        assert!(!kind.check(facts, &Seal { place, ..good }));
        let other = Kind::new(public_key(secret + secret), 3, b"");
        assert!(!other.check(facts, &good));
    }

    #[test]
    fn a_request_gives_a_card_with_a_fact_that_the_office_never_saw() {
        let (secret, kind) = draft_office(3);
        let facts = draft_facts();
        let request = kind.starts[1] * facts[0];
        let seal = kind.give(Some(&request), &facts[1..3], secret);
        assert!(kind.check(&facts[..3], &seal));
        assert!(!kind.check(&[&[facts[4]], &facts[1..3]].concat(), &seal));
    }

    #[test]
    fn numbers_move_from_one_slot_to_the_other() {
        let (a, b) = (Number::from(3u64), Number::from(4u64));
        let (p, q) = (Place::generator(), G2Affine::generator());
        let left = pairing(&(p * a).into(), &(q * b).into());
        let right = pairing(&(p * (a * b)).into(), &q);
        assert!(left == right);
        assert!(left == pairing(&p.into(), &(q * (a * b)).into()));
    }
}
