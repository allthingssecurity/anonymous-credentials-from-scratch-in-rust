//! mukhota, chapter 2: a signature from a secret walk.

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
    let person = |name| PEOPLE.iter().find(|p| p.name == name);
    let number = |word: &str| word.parse::<u64>().ok().filter(|n| *n < 23);

    match words[..] {
        ["walk"] => {
            for steps in 0..=small::ROUND {
                print!("{} ", small::walk(small::START, steps));
            }
            println!();
        }
        ["sign", name, start] => match (person(name), number(start)) {
            (Some(p), Some(start)) => {
                let (q, a) = small::sign(NOTE, p.secret_key, start);
                println!("question {q}, answer {a}");
            }
            _ => help(),
        },
        ["check", name, q, a] => match (person(name), number(q), number(a)) {
            (Some(p), Some(q), Some(a)) => {
                let key = small::walk(small::START, p.secret_key);
                let place = small::place(key, q, a);
                println!("question {q} and answer {a} lead to place {place}");
                println!("place {place} asks {}", small::question(NOTE, place));
                let good = small::check(NOTE, key, (q, a));
                println!("{}", if good { "good" } else { "not good" });
            }
            _ => help(),
        },
        _ => help(),
    }
}

fn help() {
    println!("mukhota, a signature from a secret walk. Try:");
    println!("  walk\n  sign you 4\n  check you 7 8");
}
