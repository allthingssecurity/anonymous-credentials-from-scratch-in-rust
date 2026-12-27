//! A card from the office: facts, packed into one place and sealed.

use crate::board::{Outcome, hex};
use crate::keys::{Number, Place, START, bytes, hash};
use crate::keys::{number, place, random};

/// A card. Its owner keeps all of it.
#[derive(Clone)]
pub struct Card {
    pub facts: Vec<String>,
    own_number: Number,
    seal: Place,
}

/// Each fact has a start of its own. It comes from a hash, so nobody
/// knows how many steps lead from one start to another.
fn fact_start(position: usize) -> Place {
    let position = (position as u64).to_le_bytes();
    Place::from_uniform_bytes(&hash(&[b"mukhota fact", &position]))
}

/// A fact as a number of steps.
fn steps(fact: &str) -> Number {
    let hash = hash(&[b"mukhota steps", fact.as_bytes()]);
    Number::from_bytes_mod_order_wide(&hash)
}

/// All facts in one place.
fn pack(facts: &[String]) -> Place {
    let mut place = START;
    for (position, fact) in facts.iter().enumerate() {
        place += fact_start(position) * steps(fact);
    }
    place
}

/// The office seals a card. Only the secret key can do this.
pub fn give(facts: Vec<String>, office: Number) -> Card {
    let own_number = random();
    let undo = (office + own_number).invert();
    let seal = pack(&facts) * undo;
    Card { facts, own_number, seal }
}

/// The office checks a card. This needs the secret key, too.
pub fn check(card: &Card, office: Number) -> bool {
    card.seal * (office + card.own_number) == pack(&card.facts)
}

/// The card as text: the facts, then its own number and the seal.
pub fn write(card: &Card) -> String {
    let number = hex(&card.own_number.to_bytes());
    let seal = hex(&bytes(&card.seal));
    card.facts.join("\n") + &format!("\nown number: {number}\nseal: {seal}\n")
}

pub fn read(text: &str) -> Outcome<Card> {
    let mut facts: Vec<String> = text.lines().map(String::from).collect();
    let mut last = |what: &str| {
        let line = facts.pop().unwrap_or_default();
        let value = line.strip_prefix(what).map(String::from);
        value.ok_or(format!("the card has no line \"{what}\""))
    };
    let seal = place(&last("seal: ")?)?;
    let own_number = number(&last("own number: ")?)?;
    Ok(Card { facts, own_number, seal })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(flat: &str, over_18: &str) -> Vec<String> {
        vec!["name: you".into(), flat.into(), over_18.into()]
    }

    #[test]
    fn a_card_passes_and_a_changed_one_does_not() {
        let office = random();
        let good = give(facts("flat: 12", "over 18: no"), office);
        assert!(check(&good, office));
        assert!(check(&read(&write(&good)).unwrap(), office));
        assert!(!check(&good, random()));

        let mut card = good.clone();
        card.facts[2] = "over 18: yes".into();
        assert!(!check(&card, office));
        let mut card = good.clone();
        card.own_number += Number::ONE;
        assert!(!check(&card, office));
        let mut card = good.clone();
        card.seal += START;
        assert!(!check(&card, office));
        let mut card = good.clone();
        card.facts.swap(0, 1);
        assert!(!check(&card, office));
    }

    #[test]
    fn without_its_own_number_two_cards_make_a_third() {
        // Here a fact is a plain number of steps: the flat.
        let pack = |flat: u64| START + fact_start(0) * Number::from(flat);
        let office = random();
        let seal = |flat| pack(flat) * office.invert();
        let half = Number::from(2u64).invert();
        let mixed = (seal(12) + seal(14)) * half;
        assert_eq!(mixed, seal(13));
    }
}
