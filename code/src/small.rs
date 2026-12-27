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

/// Sign: go to a random place, let the note ask, and answer.
pub fn sign(note: &str, secret_key: u64, start: u64) -> (u64, u64) {
    let question = question(note, walk(START, start));
    (question, answer(secret_key, question, start))
}

/// The answer is the start, less the secret key times the question.
pub fn answer(secret_key: u64, question: u64, start: u64) -> u64 {
    let back = secret_key * question % ROUND;
    (start + ROUND - back) % ROUND
}

/// Check a signature: does the place ask the same question?
pub fn check(note: &str, key: u64, signature: (u64, u64)) -> bool {
    let (asked, answer) = signature;
    question(note, place(key, asked, answer)) == asked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_walk_visits_23_places_and_comes_back() {
        let mut places: Vec<u64> =
            (0..ROUND).map(|steps| walk(START, steps)).collect();
        assert_eq!(walk(START, ROUND), 1);
        places.sort();
        places.dedup();
        assert_eq!(places.len(), 23);
    }

    #[test]
    fn the_numbers_of_the_chapter() {
        assert_eq!(walk(START, 6), 17);
        assert_eq!(sign("Faked", 6, 4), (7, 8));
        assert!(check("Faked", 17, (7, 8)));
        assert_eq!(place(21, 7, 9), 3);
        assert!(!check("Faked", 21, (7, 9)));
    }

    #[test]
    fn every_signature_passes() {
        for secret in 1..ROUND {
            let key = walk(START, secret);
            for start in 0..ROUND {
                assert!(check("Faked", key, sign("Faked", secret, start)));
            }
        }
    }

    #[test]
    fn for_the_question_7_only_the_answer_8_passes() {
        for answer in 0..ROUND {
            assert_eq!(check("Faked", 17, (7, answer)), answer == 8);
        }
    }

    #[test]
    fn the_same_start_twice_gives_the_secret_away() {
        let (q1, a1) = sign("Faked", 6, 4);
        let (q2, a2) = sign("Faked!", 6, 4);
        assert_eq!((q1, a1, q2, a2), (7, 8, 8, 2));
        assert_eq!((a1 - a2) / (q2 - q1), 6);
    }
}
