//! mukhota, chapter 13: what it costs, and what is left.

mod board;
mod card;
mod committee;
mod group;
mod keys;
mod pairs;
mod proof;
mod ring;
mod show;
mod vote;

use board::{Outcome, hex, load, save, take};
use card::{Card, Kind, Seal};
use committee::{Lock, Signed};
use pairs::Place;
use show::{Office, Own, Pass, Request, Visit};
use std::env;
use std::time::Instant;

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
        ["measure", "pass"] => measure()?,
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
            let pass = pass(name, wanted, &load("door.txt")?, None)?;
            save("pass.txt", &pass.write())?;
            println!("a pass is in the file pass.txt");
        }
        ["enter"] => enter()?,
        ["complain", name, note] => {
            // A door that nobody has visited before, for this note only.
            let number = pairs::write_number(&pairs::random());
            let door = format!("{number} {note}");
            let pass = pass(name, &[], &door, Some(committee_key()?))?;
            save("complaint.txt", &(door + "\n" + &pass.write()))?;
            println!("a complaint is on the board");
        }
        ["read"] => {
            let (note, _) = complaint()?;
            println!("one of the residents writes: {note}");
        }
        ["committee", "key", member] => {
            let (secret, half) = committee::half();
            save(&format!("{member}.secret"), &pairs::write_number(&secret))?;
            save(&format!("{member}.half"), &half.write())?;
            println!("{member}'s half of the key is on the board");
        }
        ["committee", "open", member @ ("Ana" | "Ben")] => {
            let secret = load(&format!("{member}.secret"))?;
            let (note, lock) = complaint()?;
            let opened = committee::open(pairs::number(&secret)?, &lock);
            save(&format!("{member}.opened"), &opened.write())?;
            println!("{member} turns a key for: {note}");
        }
        ["committee", "name"] => name()?,
        _ => println!(
            "mukhota, a complaint. Try:
  committee key Ana
  \
             committee key Ben
  complain you \"The lift is dirty\"
  \
             read
  committee open Ana
  committee open Ben
  \
             committee name"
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
    let visit =
        Visit { office: &office()?, week, door: &text, committee: None };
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

/// Make a pass, with the slip for the card from this week's list.
fn pass(
    name: &str,
    wanted: &[&str],
    door: &str,
    committee: Option<Place>,
) -> Outcome<Pass> {
    let card = Card::read(&load(&format!("{name}.card"))?)?;
    let own = Own::read(&load(&format!("{name}.own"))?)?;
    let list = load("list.txt")?;
    let week = list.lines().next().unwrap_or("");
    let slip = list
        .lines()
        .find_map(|line| line.strip_prefix(&card.facts[0]))
        .ok_or(format!("this card is not on the list of {week}"))?;
    let slip = Seal::read(slip.trim_start_matches(", "))?;
    let visit = Visit { office: &office()?, week, door, committee };
    show::show(&visit, &card, &slip, &own, wanted)
}

/// The two members of the committee.
const MEMBERS: [&str; 2] = ["Ana", "Ben"];

/// A member's half of the key, from the board.
fn half(member: &str) -> Outcome<Place> {
    let half = Signed::read(&load(&format!("{member}.half"))?)?;
    if !committee::half_is_good(&half) {
        return Err(format!("{member}'s half is not good"));
    }
    Ok(half.place)
}

/// The key of the committee: both halves, one after the other.
fn committee_key() -> Outcome<Place> {
    Ok(half(MEMBERS[0])? + half(MEMBERS[1])?)
}

/// The complaint on the board, checked: its note, and its lock.
fn complaint() -> Outcome<(String, Lock)> {
    let (text, list) = (load("complaint.txt")?, load("list.txt")?);
    let (door, pass) = text.split_once('\n').ok_or("not a complaint")?;
    let pass = Pass::read(pass)?;
    let week = list.lines().next().unwrap_or("");
    let committee = Some(committee_key()?);
    let visit = Visit { office: &office()?, week, door, committee };
    let note = door.split_once(' ').ok_or("not a complaint")?.1;
    match pass.parts.lock.clone() {
        Some(lock) if show::is_good(&visit, &pass) => {
            Ok((note.to_string(), lock))
        }
        _ => Err("this complaint is not good".into()),
    }
}

/// Both members have turned their keys. Whose card is it?
fn name() -> Outcome<()> {
    let (note, lock) = complaint()?;
    let mut place = lock.hidden;
    for member in MEMBERS {
        let opened = Signed::read(&load(&format!("{member}.opened"))?)?;
        if !committee::opened_is_good(half(member)?, &lock, &opened) {
            return Err(format!("{member} has not opened this lock"));
        }
        place -= opened.place;
    }
    let register = load("register.txt")?;
    let line = register.lines().find(|line| {
        let card = line.split(',').next().unwrap_or("");
        committee::card_place(card::steps(card.as_bytes())) == place
    });
    println!("{note}");
    println!(
        "written with {}",
        line.unwrap_or("a card that nobody knows")
    );
    Ok(())
}

/// The size of a pass, and the time to make and to check one.
fn measure() -> Outcome<()> {
    let door = "gym 1";
    let list = load("list.txt")?;
    let week = list.lines().next().unwrap_or("");
    let office = &office()?;
    let visit = Visit { office, week, door, committee: None };
    let start = Instant::now();
    let mut one = pass("you", &["over 18"], door, None)?;
    for _ in 1..100 {
        one = pass("you", &["over 18"], door, None)?;
    }
    let made = start.elapsed().as_secs_f64() * 10.0;
    let start = Instant::now();
    if !(0..100).all(|_| show::is_good(&visit, &one)) {
        return Err("the pass is not good".into());
    }
    let checked = start.elapsed().as_secs_f64() * 10.0;
    println!("a pass: {} bytes", one.bytes());
    println!("made in {made:.1} ms, checked in {checked:.1} ms");
    Ok(())
}
