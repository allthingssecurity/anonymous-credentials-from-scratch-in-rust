//! mukhota, chapter 11: somebody moves out.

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
use card::{Card, Kind, Seal};
use show::{Office, Own, Pass, Request, Visit};
use std::env;

/// How many facts a card has: own secret, card, name, flat, over 18.
const FACTS: usize = 5;

/// How many facts a slip has: card and week.
const SLIP_FACTS: usize = 2;

fn main() {
    let words: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if let Err(reason) = run(&words) {
        println!("{reason}");
        std::process::exit(1);
    }
}

/// What the office gives out. Its public key hangs on the board.
fn office() -> Outcome<Office> {
    let key = pairs::public_key(load("office.public")?.trim())?;
    let card = Kind::new(key, FACTS, b"card");
    let slip = Kind::new(key, SLIP_FACTS, b"slip");
    Ok(Office { card, slip })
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
            let kind = office()?.card;
            if !request.is_good(&kind) {
                return Err("this request is not good".into());
            }
            let number = &pairs::write_number(&pairs::random())[..16];
            let facts = vec![
                format!("card: {number}"),
                format!("name: {name}"),
                format!("flat: {flat}"),
                format!("over 18: {over_18}"),
            ];
            let numbers: Vec<_> =
                facts.iter().map(|f| card::steps(f.as_bytes())).collect();
            let seal = kind.give(Some(&request.place), &numbers, secret);
            save(&format!("{name}.card"), &Card { facts, seal }.write())?;
            let register = load("register.txt").unwrap_or_default();
            let line = format!("card: {number}, {name}, flat {flat}\n");
            save("register.txt", &(register + &line))?;
            println!("a card for {name}, flat {flat}");
        }
        ["office", "week", week] => {
            let secret = pairs::number(&load("office.secret")?)?;
            let kind = office()?.slip;
            let mut list = format!("week {week}\n");
            let register = load("register.txt")?;
            for line in register.lines().filter(|l| !l.ends_with(", left")) {
                let card = line.split(',').next().unwrap_or("");
                let facts = [card, list.lines().next().unwrap_or("")];
                let facts = facts.map(|f| card::steps(f.as_bytes()));
                let seal = kind.give(None, &facts, secret);
                list += &format!("{card}, {}\n", seal.write());
            }
            save("list.txt", &list)?;
            let slips = list.lines().count() - 1;
            println!("slips on the list of week {week}: {slips}");
        }
        ["office", "leaves", name] => {
            let mut register = String::new();
            for line in load("register.txt")?.lines() {
                let leaves = line.split(", ").nth(1) == Some(*name);
                register += line;
                register += if leaves { ", left\n" } else { "\n" };
            }
            save("register.txt", &register)?;
            println!("{name} has left");
        }
        ["own", name] => {
            let own = Own(pairs::random());
            let request = Request::new(&office()?.card, &own);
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
            let (door, list) = (load("door.txt")?, load("list.txt")?);
            let week = list.lines().next().unwrap_or("");
            let slip = list
                .lines()
                .find_map(|line| line.strip_prefix(&card.facts[0]))
                .ok_or(format!("this card is not on the list of {week}"))?;
            let slip = Seal::read(slip.trim_start_matches(", "))?;
            let office = &office()?;
            let visit = Visit { office, week, door: &door };
            let pass = show::show(&visit, &card, &slip, &own, wanted)?;
            save("pass.txt", &pass.write())?;
            println!("a pass is in the file pass.txt");
        }
        ["enter"] => enter()?,
        _ => println!(
            "mukhota, somebody moves out. Try:
  office key
  own you
  \
             office card you 12 yes
  office week 1
  ask gym
  \
             show you \"over 18\"
  enter
  office leaves you"
        ),
    }
    Ok(())
}

/// The door checks the pass, and looks whether it knows the name.
fn enter() -> Outcome<()> {
    let (pass, text) = (Pass::read(&load("pass.txt")?)?, take("door.txt")?);
    let list = load("list.txt")?;
    let week = list.lines().next().unwrap_or("");
    for (_, fact) in &pass.shown {
        println!("{fact}");
    }
    let visit = Visit { office: &office()?, week, door: &text };
    if !show::is_good(&visit, &pass) {
        println!("not good");
        return Ok(());
    }
    let door = text.split(' ').next().unwrap_or("");
    let name = pairs::write_place(&pass.parts.name);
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
