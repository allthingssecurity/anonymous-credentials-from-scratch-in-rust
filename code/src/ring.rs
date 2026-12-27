//! Ring signatures: one of us has signed.

use crate::board::{Outcome, hex};
use crate::keys::{Number, Place, START, bytes, hash, number, random};

/// The question for the first person, and one answer for each person.
#[derive(Clone)]
pub struct Signature {
    pub first: Number,
    pub answers: Vec<Number>,
}

/// What the signature is about: the whole ring and the note, as one hash.
fn subject(ring: &[Place], note: &str) -> [u8; 64] {
    let ring: Vec<u8> = ring.iter().flat_map(bytes).collect();
    hash(&[b"mukhota ring", &ring, note.as_bytes()])
}

/// The question depends on the subject and on the last place.
fn question(subject: &[u8; 64], place: &Place) -> Number {
    let hash = hash(&[subject, &bytes(place)]);
    Number::from_bytes_mod_order_wide(&hash)
}

/// The place that a question and an answer lead to.
fn place(key: &Place, question: Number, answer: Number) -> Place {
    START * answer + key * question
}

/// Sign as one of the ring. Only the owner of a secret key can do it.
pub fn sign(
    note: &str,
    ring: &[Place],
    secret_key: Number,
) -> Outcome<Signature> {
    let public_key = START * secret_key;
    let me = ring
        .iter()
        .position(|key| *key == public_key)
        .ok_or("this key is not in the ring")?;
    let mut answers: Vec<Number> = ring.iter().map(|_| random()).collect();
    let mut questions = vec![Number::ZERO; ring.len()];

    let subject = subject(ring, note);
    let start = random();
    let mut here = START * start;
    for step in 1..=ring.len() {
        let next = (me + step) % ring.len();
        questions[next] = question(&subject, &here);
        if next != me {
            here = place(&ring[next], questions[next], answers[next]);
        }
    }

    answers[me] = start - questions[me] * secret_key;
    Ok(Signature { first: questions[0], answers })
}

/// Go round once and see if the chain closes.
pub fn check(note: &str, ring: &[Place], signature: &Signature) -> bool {
    if ring.is_empty() || ring.len() != signature.answers.len() {
        return false;
    }
    let subject = subject(ring, note);
    let mut asked = signature.first;
    for (key, answer) in ring.iter().zip(&signature.answers) {
        asked = question(&subject, &place(key, asked, *answer));
    }
    asked == signature.first
}

/// The signature as text: one number to a line, the question first.
pub fn write(signature: &Signature) -> String {
    let first = std::iter::once(&signature.first);
    first
        .chain(&signature.answers)
        .map(|n| hex(&n.to_bytes()) + "\n")
        .collect()
}

pub fn read(text: &str) -> Outcome<Signature> {
    let mut numbers = text.lines().map(number);
    let first = numbers.next().ok_or("the signature is empty")??;
    Ok(Signature { first, answers: numbers.collect::<Outcome<_>>()? })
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
    fn everybody_in_the_ring_can_sign() {
        let (secrets, ring) = people(5);
        for secret in secrets {
            let s = sign("Faked", &ring, secret).unwrap();
            assert!(check("Faked", &ring, &s));
            assert!(check("Faked", &ring, &read(&write(&s)).unwrap()));
        }
        assert!(sign("Faked", &ring, random()).is_err());
    }

    #[test]
    fn a_change_anywhere_is_noticed() {
        let (secrets, ring) = people(4);
        let good = sign("Faked", &ring, secrets[1]).unwrap();
        for i in 0..4 {
            let mut s = good.clone();
            s.answers[i] += Number::ONE;
            assert!(!check("Faked", &ring, &s));
        }
        let mut s = good.clone();
        s.first += Number::ONE;
        assert!(!check("Faked", &ring, &s));
        assert!(!check("Faked!", &ring, &good));
        let mut other = ring.clone();
        other.swap(0, 3);
        assert!(!check("Faked", &other, &good));
        assert!(!check("Faked", &ring[..3], &good));
    }

    #[test]
    fn whoever_signs_the_result_could_be_from_anybody() {
        // For each person there is one start that gives this signature.
        let (secrets, ring) = people(3);
        let s = sign("Faked", &ring, secrets[2]).unwrap();
        let mut asked = s.first;
        for i in 0..3 {
            let start = s.answers[i] + asked * secrets[i];
            let here = place(&ring[i], asked, s.answers[i]);
            assert_eq!(START * start, here);
            asked = question(&subject(&ring, "Faked"), &here);
        }
    }
}
