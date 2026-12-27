//! Signatures on a small clock. The numbers are tiny, so this protects
//! nobody. It is for learning.

/// The clock has 47 hours.
pub const CLOCK: u64 = 47;

/// Each step of the walk multiplies by 2.
pub const START: u64 = 2;

/// After 23 steps, the walk is back where it began.
pub const ROUND: u64 = 23;

/// The place you reach when you multiply 1 by `by`, `steps` times over.
pub fn walk(by: u64, steps: u64) -> u64 {
    let mut place = 1;
    for _ in 0..steps {
        place = place * by % CLOCK;
    }
    place
}

/// The number of a note: how many letters and gaps it has.
pub fn number_of(note: &str) -> u64 {
    note.chars().count() as u64
}

/// The question that belongs to a note and a place.
pub fn question(note: &str, place: u64) -> u64 {
    (number_of(note) + 3 * place) % ROUND
}

/// The place that a question and an answer lead to. This needs only the
/// public key.
pub fn place(public_key: u64, question: u64, answer: u64) -> u64 {
    walk(START, answer) * walk(public_key, question) % CLOCK
}

/// The answer is the start, less the secret key times the question.
pub fn answer(secret_key: u64, question: u64, start: u64) -> u64 {
    let back = secret_key * question % ROUND;
    (start + ROUND - back) % ROUND
}

/// A ring signature: the question for the first person, and one answer
/// for each person.
#[derive(Clone, Debug, PartialEq)]
pub struct Signature {
    pub first: u64,
    pub answers: Vec<u64>,
}

/// Sign as the person at place `me` in the ring. `picked` has an answer
/// for everybody. The one at place `me` is not used.
pub fn sign(
    note: &str,
    ring: &[u64],
    me: usize,
    secret_key: u64,
    start: u64,
    picked: &[u64],
) -> Signature {
    let mut answers = picked.to_vec();
    let mut questions = vec![0; ring.len()];

    let mut here = walk(START, start);
    for step in 1..=ring.len() {
        let next = (me + step) % ring.len();
        questions[next] = question(note, here);
        if next != me {
            here = place(ring[next], questions[next], answers[next]);
        }
    }

    answers[me] = answer(secret_key, questions[me], start);
    Signature { first: questions[0], answers }
}

/// Check a ring signature: go round once and see if the chain closes.
pub fn check(note: &str, ring: &[u64], signature: &Signature) -> bool {
    let mut asked = signature.first;
    for (key, answer) in ring.iter().zip(&signature.answers) {
        let place = place(*key, asked, *answer);
        println!("question {asked}, answer {answer}: place {place}");
        asked = question(note, place);
    }
    println!("the last place asks {asked}");
    asked == signature.first
}

#[cfg(test)]
mod tests {
    use super::*;

    const RING: [u64; 3] = [21, 8, 17];

    fn ours() -> Signature {
        Signature { first: 7, answers: vec![9, 2, 11] }
    }

    #[test]
    fn all_three_can_make_the_same_signature() {
        assert_eq!(sign("Faked", &RING, 2, 6, 4, &[9, 2, 0]), ours());
        assert_eq!(sign("Faked", &RING, 0, 8, 19, &[0, 2, 11]), ours());
        assert_eq!(sign("Faked", &RING, 1, 3, 21, &[9, 0, 11]), ours());
    }

    #[test]
    fn only_one_answer_of_yours_closes_the_chain() {
        for answer in 0..ROUND {
            let mut s = ours();
            s.answers[2] = answer;
            assert_eq!(check("Faked", &RING, &s), answer == 11);
        }
    }

    #[test]
    fn every_signature_of_yours_passes() {
        for start in 0..ROUND {
            for a in 0..ROUND {
                for b in 0..ROUND {
                    let s = sign("Faked", &RING, 2, 6, start, &[a, b, 0]);
                    assert!(check("Faked", &RING, &s));
                }
            }
        }
    }

    #[test]
    fn another_note_does_not_fit() {
        assert!(!check("Joke", &RING, &ours()));
    }
}
