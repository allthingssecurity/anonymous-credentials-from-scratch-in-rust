//! Showing single facts at a door: BBS proofs, with a name for each door,
//! with a proof that the card is on this week's list, and with a lock
//! that the committee can open.

use crate::board::Outcome;
use crate::card::{Card, Kind, Seal, steps};
use crate::committee::Lock;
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

/// What the door receives. Each shown fact has its position on the card.
#[derive(Clone)]
pub struct Pass {
    pub shown: Vec<(usize, String)>,
    pub parts: Parts,
    proof: Proof,
}

/// The places of a pass: two disguises, the name for this door, and for
/// a complaint the locked card number.
#[derive(Clone)]
pub struct Parts {
    card: Disguise,
    slip: Disguise,
    pub name: Place,
    pub lock: Option<Lock>,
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

    /// The two claims of a card: "I know the card below the disguise",
    /// and "I know the hidden facts in the pack". `slots` says where the
    /// secrets stand in the list: three of the disguise, then the facts.
    fn claims(
        &self,
        kind: &Kind,
        shown: &[(usize, Number)],
        slots: &[usize],
    ) -> [Claim; 2] {
        let card = vec![(slots[0], self.seal), (slots[1], self.pack)];
        let mut known = kind.pack(&[]);
        let mut parts = vec![(slots[2], self.pack)];
        for (position, start) in kind.starts[1..].iter().enumerate() {
            match shown.iter().find(|(p, _)| *p == position) {
                Some((_, fact)) => known += start * fact,
                None => parts.push((slots[parts.len() + 2], *start)),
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

/// The two kinds of cards that the office seals.
pub struct Office {
    pub card: Kind,
    pub slip: Kind,
}

/// What a door knows before you come: the office's keys, this week, and
/// what the door itself has written. A complaint also has the key of the
/// committee.
pub struct Visit<'a> {
    pub office: &'a Office,
    pub week: &'a str,
    pub door: &'a str,
    pub committee: Option<Place>,
}

impl Visit<'_> {
    /// All claims of a visit. Three secrets belong to the disguise of the
    /// card, then come the hidden facts, then three for the slip, and
    /// last the turns of the lock.
    fn claims(&self, pass: &Parts, shown: &[(usize, Number)]) -> Vec<Claim> {
        let hidden = self.office.card.starts.len() - 1 - shown.len();
        let slots: Vec<usize> = (0..3 + hidden).collect();
        let next = slots.len();
        let slip = [next, next + 1, next + 2, CARD_NUMBER];
        let week = [(1, steps(self.week.as_bytes()))];
        let door = door_start(door_of(self.door));

        let mut claims = Vec::new();
        claims.extend(pass.card.claims(&self.office.card, shown, &slots));
        claims.push(Claim { end: -pass.name, parts: vec![(OWN, door)] });
        claims.extend(pass.slip.claims(&self.office.slip, &week, &slip));
        if let (Some(key), Some(lock)) = (&self.committee, &pass.lock) {
            claims.extend(lock.claims(key, next + 3, CARD_NUMBER));
        }
        claims
    }
}

/// The places in the list of secrets that two claims share.
const OWN: usize = 3;
const CARD_NUMBER: usize = 4;

/// The shown facts as numbers of steps.
fn numbers(shown: &[(usize, String)]) -> Vec<(usize, Number)> {
    shown
        .iter()
        .map(|(p, fact)| (*p, steps(fact.as_bytes())))
        .collect()
}

/// Show the facts whose names are in `wanted`, and hide the others. The
/// own secret and the card's number always stay hidden.
pub fn show(
    visit: &Visit,
    card: &Card,
    slip: &Seal,
    own: &Own,
    wanted: &[&str],
) -> Outcome<Pass> {
    let facts = [vec![own.0], card.numbers()].concat();
    let week = [facts[1], steps(visit.week.as_bytes())];
    if !visit.office.card.check(&facts, &card.seal)
        || !visit.office.slip.check(&week, slip)
    {
        return Err("this card or this slip is not good".into());
    }
    let mut shown = Vec::new();
    let mut hidden = vec![-own.0];
    for (i, fact) in card.facts.iter().enumerate() {
        let position = i + 1;
        let name = fact.split(':').next().unwrap_or("");
        if position > 1 && wanted.contains(&name) {
            shown.push((position, fact.clone()));
        } else {
            hidden.push(-facts[position]);
        }
    }

    let name = door_start(door_of(visit.door)) * own.0;
    let pack = visit.office.card.pack(&facts);
    let (one, mut secrets) =
        Disguise::new(pack, &card.seal, random(), random());
    secrets.extend(hidden);
    let pack = visit.office.slip.pack(&week);
    let (two, more) = Disguise::new(pack, slip, random(), random());
    secrets.extend(more);

    let lock = visit.committee.map(|key| {
        let turns = random();
        secrets.push(turns);
        Lock::new(&key, facts[1], turns)
    });
    let parts = Parts { card: one, slip: two, name, lock };
    let claims = visit.claims(&parts, &numbers(&shown));
    let ask = |places: &[Place]| ask(&claims, places, visit.door);
    let proof = prove(&claims, &secrets, ask);
    Ok(Pass { shown, parts, proof })
}

/// The door checks a pass, with the office's public key.
pub fn is_good(visit: &Visit, pass: &Pass) -> bool {
    let facts = visit.office.card.starts.len() - 1;
    let in_order = pass.shown.windows(2).all(|two| two[0].0 < two[1].0);
    let known = |p: &usize| (2..facts).contains(p);
    if !in_order || !pass.shown.iter().all(|(p, _)| known(p)) {
        return false;
    }
    let shown = numbers(&pass.shown);
    let claims = visit.claims(&pass.parts, &shown);
    let locks = visit.committee.iter().count();
    let secrets = 3 + facts - shown.len() + 3 + locks;
    let ask = |places: &[Place]| ask(&claims, places, visit.door);
    pass.parts.lock.iter().count() == locks
        && pass.parts.card.is_sealed(&visit.office.card)
        && pass.parts.slip.is_sealed(&visit.office.slip)
        && check(&claims, secrets, &pass.proof, ask)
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
    /// The size without the text around it: 48 bytes for each place, 32
    /// for each number, and the shown facts.
    pub fn bytes(&self) -> usize {
        let places = 7 + 2 * self.parts.lock.iter().count();
        let facts: usize = self.shown.iter().map(|(_, f)| f.len()).sum();
        48 * places + 32 * (1 + self.proof.answers.len()) + facts
    }

    /// The pass as text: the shown facts, the places, and the proof.
    pub fn write(&self) -> String {
        let mut text = String::new();
        for (position, fact) in &self.shown {
            text += &format!("{position} {fact}\n");
        }
        text += "--\n";
        text += &(write_place(&self.parts.name) + "\n");
        for d in [&self.parts.card, &self.parts.slip] {
            for place in [&d.seal, &d.opened, &d.pack] {
                text += &(write_place(place) + "\n");
            }
        }
        if let Some(lock) = &self.parts.lock {
            let (a, b) = (write_place(&lock.steps), write_place(&lock.hidden));
            text += &format!("lock {a} {b}\n");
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
        let mut lines = rest.lines().peekable();
        let mut next = || place(lines.next().unwrap_or(""));
        let name = next()?;
        let mut disguise = || {
            let (seal, opened, pack) = (next()?, next()?, next()?);
            Ok::<_, String>(Disguise { seal, opened, pack })
        };
        let (card, slip) = (disguise()?, disguise()?);
        let line = lines.next_if(|line| line.starts_with("lock "));
        let lock = match line.and_then(|line| line[5..].split_once(' ')) {
            Some((a, b)) => Some(Lock { steps: place(a)?, hidden: place(b)? }),
            None => None,
        };
        let parts = Parts { card, slip, name, lock };
        Ok(Pass { shown, parts, proof: Proof::read(lines)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::tests::{draft_facts, draft_office};
    use crate::pairs::{expand, label, number_bytes, wide};
    use crate::proof::prove_with;

    /// Your card with your own secret, and a slip for each of two weeks.
    struct Yours {
        office: Office,
        card: Card,
        own: Own,
        slips: [Seal; 2],
    }

    fn yours() -> Yours {
        let (secret, _) = draft_office(1);
        let key = crate::card::public_key(secret);
        let office = Office {
            card: Kind::new(key, 5, b"card"),
            slip: Kind::new(key, 2, b"slip"),
        };
        let own = Own(random());
        let request = Request::new(&office.card, &own);
        assert!(request.is_good(&office.card));
        let facts = ["card: 77", "name: you", "flat: 12", "over 18: yes"];
        let facts = facts.map(String::from).to_vec();
        let numbers: Vec<Number> =
            facts.iter().map(|f| steps(f.as_bytes())).collect();
        let seal = office.card.give(Some(&request.place), &numbers, secret);
        let slips = ["week 1", "week 2"].map(|week| {
            let facts = [numbers[0], steps(week.as_bytes())];
            office.slip.give(None, &facts, secret)
        });
        Yours { office, card: Card { facts, seal }, own, slips }
    }

    impl Yours {
        fn visit<'a>(&'a self, week: &'a str, door: &'a str) -> Visit<'a> {
            Visit { office: &self.office, week, door, committee: None }
        }

        fn show(&self, door: &str, wanted: &[&str]) -> Pass {
            let visit = self.visit("week 1", door);
            show(&visit, &self.card, &self.slips[0], &self.own, wanted).unwrap()
        }

        fn lets_in(&self, door: &str, pass: &Pass) -> bool {
            is_good(&self.visit("week 1", door), pass)
        }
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
            let slots: Vec<usize> = (0..secrets.len()).collect();
            let claims = d.claims(&kind, &open, &slots);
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
        let you = yours();
        for wanted in [vec![], vec!["over 18"], vec!["flat", "over 18"]] {
            let pass = you.show("gym 1", &wanted);
            assert_eq!(pass.shown.len(), wanted.len());
            assert!(you.lets_in("gym 1", &pass));
            assert!(you.lets_in("gym 1", &Pass::read(&pass.write()).unwrap()));
            assert!(!you.lets_in("gym 2", &pass));
            assert!(!pass.write().contains("you"));
        }
        assert!(you.show("gym 1", &["card"]).shown.is_empty());
    }

    #[test]
    fn the_same_name_at_the_same_door_and_another_at_the_next() {
        let you = yours();
        let visit = |door| you.show(door, &[]);
        let (a, b, c) = (visit("gym 1"), visit("gym 2"), visit("library 3"));
        assert!(a.parts.name == b.parts.name && a.parts.name != c.parts.name);
        assert!(!you.lets_in("library 1", &a));
    }

    #[test]
    fn a_pass_needs_the_slip_of_this_week_and_of_this_card() {
        let you = yours();
        let next = you.visit("week 2", "gym 1");
        assert!(!is_good(&next, &you.show("gym 1", &[])));
        let try_with = |visit: &Visit, slip: &Seal| {
            show(visit, &you.card, slip, &you.own, &[])
        };
        assert!(try_with(&next, &you.slips[0]).is_err());
        let pass = try_with(&next, &you.slips[1]).unwrap();
        assert!(is_good(&next, &pass));

        // The slip of another card, put into a pass of yours.
        let (secret, _) = draft_office(1);
        let facts = [steps(b"card: 78"), steps(b"week 1")];
        let other = you.office.slip.give(None, &facts, secret);
        let visit = you.visit("week 1", "gym 1");
        assert!(try_with(&visit, &other).is_err());
        let mut pass = you.show("gym 1", &[]);
        let pack = you.office.slip.pack(&facts);
        pass.parts.slip = Disguise::new(pack, &other, random(), random()).0;
        assert!(!you.lets_in("gym 1", &pass));
    }

    #[test]
    fn a_complaint_holds_the_card_number_of_its_writer() {
        use crate::committee::{card_place, half, open};
        let you = yours();
        let ((a, ana), (b, ben)) = (half(), half());
        let key = ana.place + ben.place;
        let committee = Some(key);
        let door = "17 The lift is dirty";
        let visit = Visit { committee, ..you.visit("week 1", door) };
        let pass = show(&visit, &you.card, &you.slips[0], &you.own, &[]);
        let pass = Pass::read(&pass.unwrap().write()).unwrap();
        assert!(is_good(&visit, &pass));
        let changed = Visit { door: "17 The lift is clean", ..visit };
        assert!(!is_good(&changed, &pass));

        let lock = pass.parts.lock.clone().unwrap();
        let found = lock.hidden - open(a, &lock).place - open(b, &lock).place;
        assert!(found == card_place(steps(b"card: 77")));

        // Without the lock, or with the lock of somebody else's card.
        let mut bad = pass.clone();
        bad.parts.lock = None;
        assert!(!is_good(&visit, &bad));
        let other = steps(b"card: 78");
        bad.parts.lock = Some(Lock::new(&key, other, random()));
        assert!(!is_good(&visit, &bad));
        assert!(!is_good(&you.visit("week 1", door), &pass));
    }

    #[test]
    fn a_card_without_its_secret_is_no_use() {
        let you = yours();
        let visit = you.visit("week 1", "gym 1");
        let other = Own(random());
        assert!(show(&visit, &you.card, &you.slips[0], &other, &[]).is_err());
        let mut request = Request::new(&you.office.card, &other);
        request.place += Place::generator();
        assert!(!request.is_good(&you.office.card));
    }

    #[test]
    fn a_change_anywhere_is_noticed() {
        let you = yours();
        let good = you.show("gym 1", &["over 18"]);
        let bad = |change: &dyn Fn(&mut Pass)| {
            let mut pass = good.clone();
            change(&mut pass);
            !you.lets_in("gym 1", &pass)
        };
        assert!(!bad(&|_| ()));
        assert!(bad(&|p| p.shown[0].1 = "over 18: no".into()));
        for position in [0, 1, 2, 3, 5] {
            assert!(bad(&|p| p.shown[0].0 = position));
        }
        assert!(bad(&|p| p.shown.clear()));
        let more = Place::generator();
        assert!(bad(&|p| p.parts.name += more));
        for which in [0, 1] {
            let change = |change: &dyn Fn(&mut Disguise)| {
                bad(&|p| {
                    let parts = [&mut p.parts.card, &mut p.parts.slip];
                    change(parts.into_iter().nth(which).unwrap())
                })
            };
            assert!(change(&|d| d.seal += more));
            assert!(change(&|d| d.opened += more));
            assert!(change(&|d| d.pack += more));
            assert!(change(&|d| d.seal = Place::identity()));
        }
        assert!(bad(&|p| p.proof.question += Number::one()));
        for i in 0..good.proof.answers.len() {
            assert!(bad(&|p| p.proof.answers[i] += Number::one()));
        }
    }
}
