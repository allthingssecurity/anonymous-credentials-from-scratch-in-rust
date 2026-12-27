//! Showing single facts at a door: BBS proofs, with a name for each door.

use crate::board::Outcome;
use crate::card::{Card, Kind, Seal, steps};
use crate::pairs::{G1Affine, G2Affine, Number, Place, pairing};
use crate::pairs::{bytes, hash, hash_to_place, number};
use crate::pairs::{place, random, write_number, write_place};
use crate::proof::{Claim, Proof, check, prove};

/// The disguised card: the seal, the seal after the office's steps, and
/// the pack.
#[derive(Clone)]
pub struct Disguise {
    pub seal: Place,
    pub opened: Place,
    pub pack: Place,
}

/// What the gate receives. Each shown fact has its position on the card.
#[derive(Clone)]
pub struct Pass {
    pub shown: Vec<(usize, String)>,
    pub name: Place,
    disguise: Disguise,
    proof: Proof,
}

impl Disguise {
    /// Disguise a card with two random numbers. Hands back the secrets
    /// for the proof, too: the first three in the list.
    fn new(
        pack: Place,
        card: &Seal,
        r1: Number,
        r2: Number,
    ) -> (Self, Vec<Number>) {
        let pack = pack * r2;
        let seal = card.place * (r1 * r2);
        let opened = pack * r1 - seal * card.own_number;
        let back = r2.invert().expect("not zero");
        (
            Disguise { seal, opened, pack },
            vec![-card.own_number, r1, back],
        )
    }

    /// Do the office's steps lead from the one to the other?
    fn is_sealed(&self, kind: &Kind) -> bool {
        let seal = G1Affine::from(self.seal);
        let opened = G1Affine::from(self.opened);
        !bool::from(seal.is_identity())
            && pairing(&seal, &kind.office)
                == pairing(&opened, &G2Affine::generator())
    }

    /// The two claims of a pass: "I know the card below the disguise",
    /// and "I know the hidden facts in the pack".
    fn claims(&self, kind: &Kind, shown: &[(usize, Number)]) -> [Claim; 2] {
        let card = vec![(0, self.seal), (1, self.pack)];
        let mut known = kind.pack(&[]);
        let mut parts = vec![(2, self.pack)];
        for (position, start) in kind.starts[1..].iter().enumerate() {
            match shown.iter().find(|(p, _)| *p == position) {
                Some((_, fact)) => known += start * fact,
                None => parts.push((parts.len() + 2, *start)),
            }
        }
        [
            Claim { end: self.opened, parts: card },
            Claim { end: known, parts },
        ]
    }
}

/// The question depends on all claims, on the places, and on what the
/// door has written.
fn ask(claims: &[Claim], places: &[Place], door: &str) -> Number {
    let mut all = Vec::new();
    for claim in claims {
        all.push(claim.parts.len() as u8);
        all.extend(bytes(&claim.end));
        for (position, start) in &claim.parts {
            all.push(*position as u8);
            all.extend(bytes(start));
        }
    }
    all.extend(places.iter().flat_map(bytes));
    all.extend(door.as_bytes());
    hash(&all, b"mukhota visit")
}

/// Your own secret. The office never sees it.
pub struct Own(pub Number);

/// What you hand to the office for a card: the start of the first fact,
/// your secret steps further on, and a proof that you know the steps.
pub struct Request {
    pub place: Place,
    proof: Proof,
}

impl Request {
    fn claim(kind: &Kind, place: Place) -> [Claim; 1] {
        [Claim { end: place, parts: vec![(0, kind.starts[1])] }]
    }

    pub fn new(kind: &Kind, own: &Own) -> Request {
        let place = kind.starts[1] * own.0;
        let claim = Request::claim(kind, place);
        let proof =
            prove(&claim, &[own.0], |places| ask(&claim, places, "request"));
        Request { place, proof }
    }

    pub fn is_good(&self, kind: &Kind) -> bool {
        let claim = Request::claim(kind, self.place);
        check(&claim, 1, &self.proof, |places| {
            ask(&claim, places, "request")
        })
    }

    pub fn write(&self) -> String {
        write_place(&self.place) + "\n" + &self.proof.write()
    }

    pub fn read(text: &str) -> Outcome<Request> {
        let mut lines = text.lines();
        let place = place(lines.next().unwrap_or(""))?;
        Ok(Request { place, proof: Proof::read(lines)? })
    }
}

/// Each door has a start of its own, from a hash of its name.
fn door_start(door: &str) -> Place {
    hash_to_place(door.as_bytes(), b"mukhota door")
}

/// The name of a door: the first word of what it has written.
fn door_of(text: &str) -> &str {
    text.split(' ').next().unwrap_or("")
}

/// All claims of a visit. The third says: "The name for this door is made
/// with your own secret on the card."
fn claims(
    kind: &Kind,
    disguise: &Disguise,
    shown: &[(usize, Number)],
    name: Place,
    door: &str,
) -> Vec<Claim> {
    let mut claims = Vec::from(disguise.claims(kind, shown));
    let start = door_start(door_of(door));
    claims.push(Claim { end: -name, parts: vec![(3, start)] });
    claims
}

/// The shown facts as numbers of steps.
fn numbers(shown: &[(usize, String)]) -> Vec<(usize, Number)> {
    shown
        .iter()
        .map(|(p, fact)| (*p, steps(fact.as_bytes())))
        .collect()
}

/// Show the facts whose names are in `wanted`, and hide the others. The
/// own secret, at position 0, always stays hidden.
pub fn show(
    kind: &Kind,
    card: &Card,
    own: &Own,
    wanted: &[&str],
    door: &str,
) -> Outcome<Pass> {
    let facts = [vec![own.0], card.numbers()].concat();
    if !kind.check(&facts, &card.seal) {
        return Err("this card is not good".into());
    }
    let mut shown = Vec::new();
    let mut hidden = vec![-own.0];
    for (i, fact) in card.facts.iter().enumerate() {
        let position = i + 1;
        if wanted.contains(&fact.split(':').next().unwrap_or("")) {
            shown.push((position, fact.clone()));
        } else {
            hidden.push(-facts[position]);
        }
    }

    let name = door_start(door_of(door)) * own.0;
    let pack = kind.pack(&facts);
    let (disguise, mut secrets) =
        Disguise::new(pack, &card.seal, random(), random());
    secrets.extend(hidden);
    let claims = claims(kind, &disguise, &numbers(&shown), name, door);
    let proof = prove(&claims, &secrets, |places| ask(&claims, places, door));
    Ok(Pass { shown, name, disguise, proof })
}

/// The door checks a pass, with the office's public key.
pub fn is_good(kind: &Kind, pass: &Pass, door: &str) -> bool {
    let facts = kind.starts.len() - 1;
    let in_order = pass.shown.windows(2).all(|two| two[0].0 < two[1].0);
    let known = |p: &usize| (1..facts).contains(p);
    if !in_order || !pass.shown.iter().all(|(p, _)| known(p)) {
        return false;
    }
    let shown = numbers(&pass.shown);
    let claims = claims(kind, &pass.disguise, &shown, pass.name, door);
    pass.disguise.is_sealed(kind)
        && check(&claims, 3 + facts - shown.len(), &pass.proof, |places| {
            ask(&claims, places, door)
        })
}

impl Own {
    pub fn read(text: &str) -> Outcome<Own> {
        Ok(Own(number(text)?))
    }

    pub fn write(&self) -> String {
        write_number(&self.0)
    }
}

impl Pass {
    /// The pass as text: the shown facts, four places, and the proof.
    pub fn write(&self) -> String {
        let mut text = String::new();
        for (position, fact) in &self.shown {
            text += &format!("{position} {fact}\n");
        }
        text += "--\n";
        let d = &self.disguise;
        for place in [&self.name, &d.seal, &d.opened, &d.pack] {
            text += &(write_place(place) + "\n");
        }
        text + &self.proof.write()
    }

    pub fn read(text: &str) -> Outcome<Pass> {
        let (facts, rest) =
            text.split_once("--\n").ok_or("this is not a pass")?;
        let mut shown = Vec::new();
        for line in facts.lines() {
            let (p, fact) = line.split_once(' ').ok_or("not a fact")?;
            let position = p.parse().map_err(|_| "not a position")?;
            shown.push((position, fact.to_string()));
        }
        let mut lines = rest.lines();
        let mut next = || place(lines.next().unwrap_or(""));
        let name = next()?;
        let disguise =
            Disguise { seal: next()?, opened: next()?, pack: next()? };
        Ok(Pass { shown, name, disguise, proof: Proof::read(lines)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::tests::{draft_facts, draft_office};
    use crate::pairs::{expand, label, number_bytes, wide};
    use crate::proof::prove_with;

    /// Your card, made with a request, and your own secret.
    fn yours() -> (Kind, Card, Own) {
        let (secret, kind) = draft_office(4);
        let own = Own(random());
        let request = Request::new(&kind, &own);
        assert!(request.is_good(&kind));
        let facts = ["name: you", "flat: 12", "over 18: yes"].map(String::from);
        let numbers: Vec<Number> =
            facts.iter().map(|f| steps(f.as_bytes())).collect();
        let seal = kind.give(Some(&request.place), &numbers, secret);
        (kind, Card { facts: facts.to_vec(), seal }, own)
    }

    /// The question, as the draft makes it (3.7.5).
    fn draft_ask(
        kind: &Kind,
        shown: &[(usize, Number)],
        disguise: &Disguise,
        places: &[Place],
        gate: &[u8],
    ) -> Number {
        let mut all = (shown.len() as u64).to_be_bytes().to_vec();
        for (position, fact) in shown {
            all.extend((*position as u64).to_be_bytes());
            all.extend(number_bytes(fact));
        }
        for place in [&disguise.seal, &disguise.opened, &disguise.pack] {
            all.extend(bytes(place));
        }
        all.extend(places.iter().flat_map(bytes));
        all.extend(number_bytes(&kind.about));
        all.extend((gate.len() as u64).to_be_bytes());
        all.extend(gate);
        hash(&all, &label("H2S_"))
    }

    /// The draft's proofs, 8.3.5: with its random numbers, our program
    /// has to write the same bytes.
    #[test]
    fn the_proofs_of_the_draft() {
        let one = "94916292a7a6bade28456c601d3af33fcf39278d6594b467e128a3f83686a104ef2b2fcf72df0215eeaf69262ffe8194a19fab31a82ddbe06908985abc4c9825788b8a1610942d12b7f5debbea8985296361206dbace7af0cc834c80f33e0aadaeea5597befbb651827b5eed5a66f1a959bb46cfd5ca1a817a14475960f69b32c54db7587b5ee3ab665fbd37b506830a49f21d592f5e634f47cee05a025a2f8f94e73a6c15f02301d1178a92873b6e8634bafe4983c3e15a663d64080678dbf29417519b78af042be2b3e1c4d08b8d520ffab008cbaaca5671a15b22c239b38e940cfeaa5e72104576a9ec4a6fad78c532381aeaa6fb56409cef56ee5c140d455feeb04426193c57086c9b6d397d9418";
        let some = "a2ed608e8e12ed21abc2bf154e462d744a367c7f1f969bdbf784a2a134c7db2d340394223a5397a3011b1c340ebc415199462ba6f31106d8a6da8b513b37a47afe93c9b3474d0d7a354b2edc1b88818b063332df774c141f7a07c48fe50d452f897739228c88afc797916dca01e8f03bd9c5375c7a7c59996e514bb952a436afd24457658acbaba5ddac2e693ac481356918cd38025d86b28650e909defe9604a7259f44386b861608be742af7775a2e71a6070e5836f5f54dc43c60096834a5b6da295bf8f081f72b7cdf7f3b4347fb3ff19edaa9e74055c8ba46dbcb7594fb2b06633bb5324192eb9be91be0d33e453b4d3127459de59a5e2193c900816f049a02cb9127dac894418105fa1641d5a206ec9c42177af9316f433417441478276ca0303da8f941bf2e0222a43251cf5c2bf6eac1961890aa740534e519c1767e1223392a3a286b0f4d91f7f25217a7862b8fcc1810cdcfddde2a01c80fcc90b632585fec12dc4ae8fea1918e9ddeb9414623a457e88f53f545841f9d5dcb1f8e160d1560770aa79d65e2eca8edeaecb73fb7e995608b820c4a64de6313a370ba05dc25ed7c1d185192084963652f2870341bdaa4b1a37f8c06348f38a4f80c5a2650a21d59f09e8305dcd3fc3ac30e2a";
        for (count, shown, expected) in
            [(1, vec![0], one), (10, vec![0, 2, 4, 6], some)]
        {
            let (secret, kind) = draft_office(count);
            let facts = &draft_facts()[..count];
            let seal = kind.give(None, facts, secret);
            let open: Vec<(usize, Number)> =
                shown.iter().map(|p| (*p, facts[*p])).collect();
            let hidden = (0..count).filter(|p| !shown.contains(p));
            let gate: [u8; 32] = crate::board::unhex(
                "bed231d880675ed101ead304512e043ade9958dd0241ea70b4b3957fba941501",
            )
            .unwrap();

            // 8.1: the "random" numbers of the draft.
            let amount = 5 + count - shown.len();
            let random: Vec<Number> = expand(
                b"3.141592653589793238462643383279",
                &label("MOCK_RANDOM_SCALARS_DST_"),
                48 * amount,
            )
            .chunks(48)
            .map(wide)
            .collect();

            let (d, mut secrets) =
                Disguise::new(kind.pack(facts), &seal, random[0], random[1]);
            secrets.extend(hidden.map(|p| -facts[p]));
            let claims = d.claims(&kind, &open);
            let asks =
                |places: &[Place]| draft_ask(&kind, &open, &d, places, &gate);
            let proof = prove_with(&claims, &secrets, &random[2..], asks);

            let mut text: String =
                [&d.seal, &d.opened, &d.pack].map(write_place).concat();
            for answer in &proof.answers {
                text += &write_number(answer);
            }
            text += &write_number(&proof.question);
            assert_eq!(text, expected);
            assert!(d.is_sealed(&kind));
            assert!(check(&claims, secrets.len(), &proof, asks));
        }
    }

    #[test]
    fn a_pass_shows_one_fact_and_no_other() {
        let (kind, card, own) = yours();
        for wanted in [vec![], vec!["over 18"], vec!["flat", "over 18"]] {
            let pass = show(&kind, &card, &own, &wanted, "gym 1").unwrap();
            assert_eq!(pass.shown.len(), wanted.len());
            assert!(is_good(&kind, &pass, "gym 1"));
            let again = Pass::read(&pass.write()).unwrap();
            assert!(is_good(&kind, &again, "gym 1"));
            assert!(!is_good(&kind, &pass, "gym 2"));
            assert!(!pass.write().contains("you"));
        }
    }

    #[test]
    fn the_same_name_at_the_same_door_and_another_at_the_next() {
        let (kind, card, own) = yours();
        let visit = |door| show(&kind, &card, &own, &[], door).unwrap();
        let (a, b, c) = (visit("gym 1"), visit("gym 2"), visit("library 3"));
        assert!(a.name == b.name && a.name != c.name);
        assert!(!is_good(&kind, &a, "library 1"));
    }

    #[test]
    fn a_card_without_its_secret_is_no_use() {
        let (kind, card, _) = yours();
        let other = Own(random());
        assert!(show(&kind, &card, &other, &[], "gym 1").is_err());
        let mut request = Request::new(&kind, &other);
        request.place += Place::generator();
        assert!(!request.is_good(&kind));
    }

    #[test]
    fn a_change_anywhere_is_noticed() {
        let (kind, card, own) = yours();
        let good = show(&kind, &card, &own, &["over 18"], "gym 1").unwrap();
        let bad = |change: &dyn Fn(&mut Pass)| {
            let mut pass = good.clone();
            change(&mut pass);
            !is_good(&kind, &pass, "gym 1")
        };
        assert!(!bad(&|_| ()));
        assert!(bad(&|p| p.shown[0].1 = "over 18: no".into()));
        assert!(bad(&|p| p.shown[0].0 = 1));
        assert!(bad(&|p| p.shown[0].0 = 0));
        assert!(bad(&|p| p.shown[0].0 = 4));
        assert!(bad(&|p| p.shown.clear()));
        assert!(bad(&|p| p.name += Place::generator()));
        assert!(bad(&|p| p.disguise.seal += Place::generator()));
        assert!(bad(&|p| p.disguise.opened += Place::generator()));
        assert!(bad(&|p| p.disguise.pack += Place::generator()));
        assert!(bad(&|p| p.disguise.seal = Place::identity()));
        assert!(bad(&|p| p.proof.question += Number::one()));
        for i in 0..good.proof.answers.len() {
            assert!(bad(&|p| p.proof.answers[i] += Number::one()));
        }
    }
}
