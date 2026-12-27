//! mukhota, chapter 1: a note signed by one of three people.
//! The clocks are tiny, so this protects nobody. It is for learning.

use std::env;

/// One person in the ring. In life, each secret key stays with its
/// owner. Here you play all three, so the program knows all three.
struct Person {
    name: &'static str,
    clock: u64,
    secret_key: u64,
}

/// The three people, always in this order.
const RING: [Person; 3] = [
    Person { name: "Ana", clock: 51, secret_key: 11 },
    Person { name: "Ben", clock: 55, secret_key: 27 },
    Person { name: "you", clock: 33, secret_key: 7 },
];

/// The public key is this power, on the clock of its owner.
const PUBLIC_KEY: u64 = 3;

/// The note on the board.
const NOTE: &str = "The lift inspection last week was faked";

/// Multiply 1 by `number`, `times` times over, on a clock.
fn power(number: u64, times: u64, clock: u64) -> u64 {
    let mut hand = 1;
    for _ in 0..times {
        hand = hand * number % clock;
    }
    hand
}

/// The number of a note: how many letters and gaps it has.
fn number_of(note: &str) -> u64 {
    note.chars().count() as u64
}

/// Sign as one of the three. `picked` has a number for each of the
/// other two. The signer's own place in it is still 0.
fn sign(signer: usize, picked: [u64; 3]) -> Option<[u64; 3]> {
    let mut signature = picked;
    let mut sum = 0;
    for i in 0..3 {
        if i != signer {
            sum += power(picked[i], PUBLIC_KEY, RING[i].clock);
        }
    }

    let missing = number_of(NOTE).checked_sub(sum)?;
    let me = &RING[signer];
    if missing >= me.clock {
        return None;
    }
    signature[signer] = power(missing, me.secret_key, me.clock);
    Some(signature)
}

/// Check a signature. This needs the three public keys and no secret.
fn check(signature: [u64; 3]) -> bool {
    let mut sum = 0;
    for i in 0..3 {
        let out = power(signature[i], PUBLIC_KEY, RING[i].clock);
        println!(
            "{}: {} goes in, {out} comes out",
            RING[i].name, signature[i]
        );
        sum += out;
    }
    println!("the sum is {sum}, the note is {}", number_of(NOTE));
    sum == number_of(NOTE)
}

/// Read the words after `cargo run -q --` and do what they say.
fn main() {
    let words: Vec<String> = env::args().skip(1).collect();
    let numbers: Vec<u64> =
        words.iter().filter_map(|w| w.parse().ok()).collect();
    let signer = words
        .get(1)
        .and_then(|name| RING.iter().position(|p| p.name == name.as_str()));

    match (
        words.first().map(String::as_str),
        signer,
        numbers.as_slice(),
    ) {
        (Some("sign"), Some(signer), &[a, b]) if a.max(b) < 1000 => {
            let mut picked = [a, b, 0];
            picked[signer..].rotate_right(1);
            match sign(signer, picked) {
                Some([a, b, c]) => println!("signature: {a} {b} {c}"),
                None => println!("the missing number doesn't fit, pick again"),
            }
        }
        (Some("check"), None, &[a, b, c]) if a.max(b).max(c) < 1000 => {
            let good = check([a, b, c]);
            println!("{}", if good { "good" } else { "not good" });
        }
        _ => println!(
            "mukhota, one of us three. Try:\n  sign you 2 5\n  check 2 5 25"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_secret_key_undoes_the_public_key() {
        for p in &RING {
            for n in 0..p.clock {
                let hidden = power(n, p.secret_key, p.clock);
                assert_eq!(power(hidden, PUBLIC_KEY, p.clock), n);
            }
        }
    }

    #[test]
    fn all_three_can_make_the_same_signature() {
        assert_eq!(sign(2, [2, 5, 0]), Some([2, 5, 25]));
        assert_eq!(sign(0, [0, 5, 25]), Some([2, 5, 25]));
        assert_eq!(sign(1, [2, 0, 25]), Some([2, 5, 25]));
    }

    #[test]
    fn every_signature_can_come_from_each_of_the_three() {
        let mut good = 0;
        for a in 0..51 {
            for b in 0..55 {
                let Some(s) = sign(2, [a, b, 0]) else {
                    continue;
                };
                good += 1;
                assert!(check(s));
                assert_eq!(sign(0, [0, s[1], s[2]]), Some(s));
                assert_eq!(sign(1, [s[0], 0, s[2]]), Some(s));
            }
        }
        assert_eq!(good, 792);
    }

    #[test]
    fn one_changed_number_is_noticed() {
        for (place, person) in RING.iter().enumerate() {
            for n in 0..person.clock {
                let mut s = [2, 5, 25];
                s[place] = n;
                assert_eq!(check(s), s == [2, 5, 25]);
            }
        }
    }
}
