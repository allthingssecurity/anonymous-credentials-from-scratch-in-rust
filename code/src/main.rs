//! mukhota, chapter 3: the chain.

mod small;

use std::env;

/// One person. In life, each secret key stays with its owner. Here you
/// play all three, so the program knows all three.
struct Person {
    name: &'static str,
    secret_key: u64,
}

const PEOPLE: [Person; 3] = [
    Person { name: "Ana", secret_key: 8 },
    Person { name: "Ben", secret_key: 3 },
    Person { name: "you", secret_key: 6 },
];

/// The note on the board.
const NOTE: &str = "Faked";

/// Read the words after `cargo run -q --` and do what they say.
fn main() {
    let words: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let number = |word: &str| word.parse::<u64>().ok().filter(|n| *n < 23);

    let ring: Vec<u64> = PEOPLE
        .iter()
        .map(|p| small::walk(small::START, p.secret_key))
        .collect();
    let numbers: Vec<u64> =
        words.iter().filter_map(|word| number(word)).collect();

    match (&words[..], &numbers[..]) {
        (["sign", name, _, _, _], &[start, a, b]) => {
            let Some(me) = PEOPLE.iter().position(|p| p.name == *name) else {
                return help();
            };
            let mut picked = [a, b, 0];
            picked[me..].rotate_right(1);
            let secret_key = PEOPLE[me].secret_key;
            let s = small::sign(NOTE, &ring, me, secret_key, start, &picked);
            println!("first question {}, answers {:?}", s.first, s.answers);
        }
        (["check", ..], &[first, a, b, c]) => {
            let s = small::Signature { first, answers: vec![a, b, c] };
            let good = small::check(NOTE, &ring, &s);
            println!("{}", if good { "good" } else { "not good" });
        }
        _ => help(),
    }
}

fn help() {
    println!("mukhota, a ring as a chain. Try:");
    println!("  sign you 4 9 2\n  check 7 9 2 11");
}
