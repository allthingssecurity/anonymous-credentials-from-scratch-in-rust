//! mukhota, chapter 10: a name for each door.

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
use show::{Own, Pass, Request};
use std::env;

/// How many facts a card has: own secret, name, flat, over 18.
const FACTS: usize = 4;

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
            let request = load(&format!("{name}.request"))?;
            let request = Request::read(&request)?;
            if !request.is_good(&kind()?) {
                return Err("this request is not good".into());
            }
            let facts = vec![
                format!("name: {name}"),
                format!("flat: {flat}"),
                format!("over 18: {over_18}"),
            ];
            let numbers: Vec<_> =
                facts.iter().map(|f| card::steps(f.as_bytes())).collect();
            let seal = kind()?.give(Some(&request.place), &numbers, secret);
            save(&format!("{name}.card"), &Card { facts, seal }.write())?;
            println!("a card for {name}, flat {flat}");
        }
        ["own", name] => {
            let own = Own(pairs::random());
            let request = Request::new(&kind()?, &own);
            save(&format!("{name}.own"), &own.write())?;
            save(&format!("{name}.request"), &request.write())?;
            println!("a secret for {name}, and a request for the office");
        }
        ["ask", door] if door.chars().all(char::is_alphanumeric) => {
            let number = pairs::write_number(&pairs::random());
            save("door.txt", &format!("{door} {number}"))?;
            println!("the {door} asks with the number {}", &number[..8]);
        }
        ["show", name, wanted @ ..] => {
            let card = Card::read(&load(&format!("{name}.card"))?)?;
            let own = Own::read(&load(&format!("{name}.own"))?)?;
            let door = load("door.txt")?;
            let pass = show::show(&kind()?, &card, &own, wanted, &door)?;
            save("pass.txt", &pass.write())?;
            println!("a pass is in the file pass.txt");
        }
        ["enter"] => enter()?,
        _ => println!(
            "mukhota, a name for each door. Try:
  office key
  own you
  \
             office card you 12 yes
  ask gym
  show you \"over 18\"
  \
             enter"
        ),
    }
    Ok(())
}

/// The door checks the pass, and looks whether it knows the name.
fn enter() -> Outcome<()> {
    let (pass, text) = (Pass::read(&load("pass.txt")?)?, take("door.txt")?);
    for (_, fact) in &pass.shown {
        println!("{fact}");
    }
    if !show::is_good(&kind()?, &pass, &text) {
        println!("not good");
        return Ok(());
    }
    let door = text.split(' ').next().unwrap_or("");
    let name = pairs::write_place(&pass.name);
    let file = format!("{door}.visitors");
    let mut visitors = load(&file).unwrap_or_default();
    let known = visitors.lines().any(|line| line == name);
    let word = if known { "welcome back" } else { "new here" };
    println!("good. {word}, visitor {}", &name[..8]);
    if !known {
        visitors += &(name + "\n");
        save(&file, &visitors)?;
    }
    Ok(())
}
