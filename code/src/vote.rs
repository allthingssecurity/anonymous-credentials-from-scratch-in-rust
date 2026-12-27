//! One vote per flat: a ring signature with a tag.

use crate::board::{Outcome, hex};
use crate::keys::{Number, Place, START, bytes, hash};
use crate::keys::{number, place, random};

/// One vote. Nothing in it says whose it is.
#[derive(Clone)]
pub struct Vote {
    pub choice: String,
    pub tag: Place,
    first: Number,
    answers: Vec<Number>,
}

/// The second start. It comes from a hash, so nobody knows how many
/// steps lead to it.
pub fn second_start(poll: &str) -> Place {
    Place::from_uniform_bytes(&hash(&[b"mukhota poll", poll.as_bytes()]))
}

/// The tag: the steps of the secret key, from the second start.
pub fn tag(poll: &str, secret_key: Number) -> Place {
    second_start(poll) * secret_key
}

/// What the vote is about: ring, poll, choice and tag, as one hash.
fn subject(ring: &[Place], poll: &str, choice: &str, tag: &Place) -> [u8; 64] {
    let ring: Vec<u8> = ring.iter().flat_map(bytes).collect();
    let (poll, choice) = (poll.as_bytes(), choice.as_bytes());
    hash(&[b"mukhota vote", &ring, poll, choice, &bytes(tag)])
}

/// The question depends on both places.
fn question(subject: &[u8; 64], two: [Place; 2]) -> Number {
    let hash = hash(&[subject, &bytes(&two[0]), &bytes(&two[1])]);
    Number::from_bytes_mod_order_wide(&hash)
}

/// One question and one answer lead to two places: one on the walk of
/// the keys, and one on the walk of the tag.
fn places(
    second: &Place,
    key: &Place,
    tag: &Place,
    question: Number,
    answer: Number,
) -> [Place; 2] {
    [
        START * answer + key * question,
        second * answer + tag * question,
    ]
}

/// Vote as one of the ring.
pub fn vote(
    poll: &str,
    choice: &str,
    ring: &[Place],
    secret_key: Number,
) -> Outcome<Vote> {
    let public_key = START * secret_key;
    let me = ring
        .iter()
        .position(|key| *key == public_key)
        .ok_or("this key is not in the ring")?;
    let second = second_start(poll);
    let tag = tag(poll, secret_key);
    let subject = subject(ring, poll, choice, &tag);
    let mut answers: Vec<Number> = ring.iter().map(|_| random()).collect();
    let mut questions = vec![Number::ZERO; ring.len()];

    let start = random();
    let mut here = [START * start, second * start];
    for step in 1..=ring.len() {
        let next = (me + step) % ring.len();
        let q = question(&subject, here);
        questions[next] = q;
        if next != me {
            here = places(&second, &ring[next], &tag, q, answers[next]);
        }
    }

    answers[me] = start - questions[me] * secret_key;
    let (choice, first) = (choice.to_string(), questions[0]);
    Ok(Vote { choice, tag, first, answers })
}

/// Go round once and see if the chain closes.
pub fn check(poll: &str, ring: &[Place], vote: &Vote) -> bool {
    if ring.is_empty() || ring.len() != vote.answers.len() {
        return false;
    }
    let second = second_start(poll);
    let subject = subject(ring, poll, &vote.choice, &vote.tag);
    let mut asked = vote.first;
    for (key, answer) in ring.iter().zip(&vote.answers) {
        let two = places(&second, key, &vote.tag, asked, *answer);
        asked = question(&subject, two);
    }
    asked == vote.first
}

/// A vote as one line of text.
pub fn write(vote: &Vote) -> String {
    let mut line = format!("{} {}", vote.choice, hex(&bytes(&vote.tag)));
    for n in std::iter::once(&vote.first).chain(&vote.answers) {
        line += &format!(" {}", hex(&n.to_bytes()));
    }
    line + "\n"
}

pub fn read(line: &str) -> Outcome<Vote> {
    let mut words = line.split(' ');
    let mut next = || words.next().ok_or("the vote is too short");
    let (choice, tag, first) = (next()?, next()?, next()?);
    Ok(Vote {
        choice: choice.to_string(),
        tag: place(tag)?,
        first: number(first)?,
        answers: words.map(number).collect::<Outcome<_>>()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn people(n: usize) -> (Vec<Number>, Vec<Place>) {
        let secrets: Vec<Number> = (0..n).map(|_| random()).collect();
        let ring = secrets.iter().map(|s| START * s).collect();
        (secrets, ring)
    }

    #[test]
    fn everybody_can_vote_and_the_tag_repeats() {
        let (secrets, ring) = people(4);
        let mut tags = Vec::new();
        for secret in &secrets {
            let a = vote("green?", "yes", &ring, *secret).unwrap();
            let b = vote("green?", "no", &ring, *secret).unwrap();
            let c = vote("a tree?", "yes", &ring, *secret).unwrap();
            let again = read(write(&a).trim_end()).unwrap();
            assert!(check("green?", &ring, &again));
            assert!(check("green?", &ring, &b) && check("a tree?", &ring, &c));
            assert!(a.tag == b.tag && a.tag != c.tag);
            assert!(!tags.contains(&a.tag));
            tags.push(a.tag);
        }
    }

    #[test]
    fn a_change_anywhere_is_noticed() {
        let (secrets, ring) = people(3);
        let good = vote("green?", "yes", &ring, secrets[0]).unwrap();
        assert!(!check("a tree?", &ring, &good));
        let mut v = good.clone();
        v.choice = "no".into();
        assert!(!check("green?", &ring, &v));
        for i in 0..3 {
            let mut v = good.clone();
            v.answers[i] += Number::ONE;
            assert!(!check("green?", &ring, &v));
        }
        let mut v = good.clone();
        v.first += Number::ONE;
        assert!(!check("green?", &ring, &v));
        for other in [good.tag + START, tag("green?", secrets[1])] {
            let mut v = good.clone();
            v.tag = other;
            assert!(!check("green?", &ring, &v));
        }
    }

    #[test]
    fn if_somebody_knew_the_steps_the_tag_would_give_the_voter_away() {
        let (secrets, ring) = people(3);
        let steps = random();
        let bad_start = START * steps;
        let tag = bad_start * secrets[2];
        let voter = ring.iter().position(|key| key * steps == tag);
        assert_eq!(voter, Some(2));
    }
}
