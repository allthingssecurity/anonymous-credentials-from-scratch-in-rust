//! mukhota, chapter 9: show one fact.

mod board;
mod card;
mod group;
mod keys;
mod pairs;
mod proof;
mod ring;
mod show;
mod vote;

use board::{Outcome, hex, load, save, take};
use card::{Card, Kind};
use show::Pass;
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
            // Whoever gets a card checks it before they leave the office.
            if !kind()?.check(&numbers, &seal) {
                return Err(
                    "the office's two keys don't belong together".into()
                );
            }
            save(&format!("{name}.card"), &Card { facts, seal }.write())?;
            println!("a card for {name}, flat {flat}");
        }
        ["gate", "ask"] => {
            let number = pairs::write_number(&pairs::random());
            save("gate.txt", &number)?;
            println!("the gate's number: {}", &number[..8]);
        }
        ["show", name, wanted @ ..] => {
            let card = Card::read(&load(&format!("{name}.card"))?)?;
            let pass = show::show(&kind()?, &card, wanted, &load("gate.txt")?);
            save("pass.txt", &pass.write())?;
            for (_, fact) in &pass.shown {
                println!("a pass that shows: {fact}");
            }
        }
        ["gate", "check"] => {
            let text = load("pass.txt")?;
            let pass = Pass::read(&text)?;
            for (_, fact) in &pass.shown {
                println!("{fact}");
            }
            println!("the seal looks like {}", &seal_of(&text)[..8]);
            let good = show::is_good(&kind()?, &pass, &take("gate.txt")?);
            println!("{}", if good { "good" } else { "not good" });
        }
        _ => println!(
            "mukhota, show one fact. Try:\n  office key\n  \
             office card you 12 yes\n  gate ask\n  show you \"over 18\"\n  gate check"
        ),
    }
    Ok(())
}

/// The first line below the facts of a pass: the disguised seal.
fn seal_of(pass: &str) -> &str {
    pass.lines()
        .skip_while(|line| *line != "--")
        .nth(1)
        .unwrap_or("")
}
