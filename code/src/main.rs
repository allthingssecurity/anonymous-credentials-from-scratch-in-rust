//! mukhota, chapter 7: anybody can check it.

mod board;
mod card;
mod group;
mod keys;
mod pairs;
mod ring;
mod vote;

use board::{Outcome, hex, load, save};
use card::{Card, Kind};
use std::env;

/// How many facts a card has: name, flat, over 18.
const FACTS: usize = 3;

fn main() {
    let words: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if let Err(reason) = run(&words) {
        println!("{reason}");
        std::process::exit(1);
    }
}

/// The kind of card that the office gives out. The public key hangs on
/// the board.
fn kind() -> Outcome<Kind> {
    let office = pairs::public_key(load("office.public")?.trim())?;
    Ok(Kind::new(office, FACTS, b"card"))
}

/// Do what the words after `cargo run -q --` say.
fn run(words: &[&str]) -> Outcome<()> {
    match words {
        ["key" | "sign" | "check" | "measure", ..]
        | ["poll" | "vote" | "count", ..] => group::run(words)?,
        ["office", "key"] => {
            let secret = pairs::random();
            let public = card::public_key(secret).to_compressed();
            save("office.secret", &pairs::write_number(&secret))?;
            save("office.public", &hex(&public))?;
            println!("on the board: the office's key {}", hex(&public[..4]));
        }
        ["office", "card", name, flat, over_18 @ ("yes" | "no")] => {
            let secret = pairs::number(&load("office.secret")?)?;
            let facts = vec![
                format!("name: {name}"),
                format!("flat: {flat}"),
                format!("over 18: {over_18}"),
            ];
            let numbers: Vec<_> =
                facts.iter().map(|f| card::steps(f.as_bytes())).collect();
            let seal = kind()?.give(&numbers, secret);
            save(&format!("{name}.card"), &Card { facts, seal }.write())?;
            println!("a card for {name}, flat {flat}");
        }
        ["gate", "check", name] => {
            let card = Card::read(&load(&format!("{name}.card"))?)?;
            println!("{}", card.facts.join(", "));
            let good = kind()?.check(&card.numbers(), &card.seal);
            println!("{}", if good { "good" } else { "not good" });
        }
        _ => println!(
            "mukhota, a card that anybody can check. Try:\n  office key\n  \
             office card you 12 yes\n  gate check you"
        ),
    }
    Ok(())
}
