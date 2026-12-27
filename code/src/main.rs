//! mukhota, chapter 5: two notes from one hand.

mod board;
mod keys;
mod ring;
mod vote;

use board::{Outcome, hex, load, save};
use std::env;
use std::time::Instant;

fn main() {
    let words: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if let Err(reason) = run(&words) {
        println!("{reason}");
        std::process::exit(1);
    }
}

/// Do what the words after `cargo run -q --` say.
fn run(words: &[&str]) -> Outcome<()> {
    match words {
        ["key", name] => {
            let public = keys::new(name)?;
            println!("{name}: {}", hex(&keys::bytes(&public)));
        }
        ["sign", name, note] => {
            let s = ring::sign(note, &keys::ring()?, keys::secret(name)?)?;
            save("note.txt", note)?;
            save("note.signature", &ring::write(&s))?;
            println!("signed by one of {}", s.answers.len());
        }
        ["check"] => {
            let (note, ring) = (load("note.txt")?, keys::ring()?);
            let s = ring::read(&load("note.signature")?)?;
            println!("{note}");
            let good = ring::check(&note, &ring, &s);
            let n = ring.len();
            println!("{}: one of {n}", if good { "good" } else { "not good" });
        }
        ["measure"] => measure()?,
        ["poll", poll] => {
            save("poll.txt", poll)?;
            save("votes.txt", "")?;
            println!("on the board: {poll}");
        }
        ["vote", name, choice @ ("yes" | "no")] => {
            let (poll, votes) = (load("poll.txt")?, load("votes.txt")?);
            let secret_key = keys::secret(name)?;
            let v = vote::vote(&poll, choice, &keys::ring()?, secret_key)?;
            save("votes.txt", &(votes + &vote::write(&v)))?;
            println!("a vote is in the box, with the tag {}", short(&v.tag));
        }
        ["count"] => count()?,
        _ => println!(
            "mukhota, one of us. Try:\n  key you\n  sign you \"Faked\"\n  \
             check\n  measure\n  poll \"A green gate?\"\n  \
             vote Ana yes\n  count"
        ),
    }
    Ok(())
}

/// The first letters of a place. Enough to tell two apart on the screen.
fn short(place: &keys::Place) -> String {
    hex(&keys::bytes(place)[..4])
}

/// Count the votes. A vote counts if its chain closes and its tag is new.
fn count() -> Outcome<()> {
    let (poll, ring) = (load("poll.txt")?, keys::ring()?);
    let mut seen = Vec::new();
    let (mut yes, mut no) = (0, 0);
    println!("{poll}");
    for line in load("votes.txt")?.lines() {
        let v = vote::read(line)?;
        let result = if !vote::check(&poll, &ring, &v) {
            "not good"
        } else if seen.contains(&v.tag) {
            "the same hand again, not counted"
        } else {
            seen.push(v.tag);
            if v.choice == "yes" {
                yes += 1
            } else {
                no += 1
            }
            "counted"
        };
        println!("  {} {}: {result}", short(&v.tag), v.choice);
    }
    println!("yes {yes}, no {no}");
    Ok(())
}

/// How large and how slow a signature is, in rings of four sizes.
fn measure() -> Outcome<()> {
    for people in [3, 10, 100, 1000] {
        let secrets: Vec<_> = (0..people).map(|_| keys::random()).collect();
        let ring: Vec<_> = secrets.iter().map(|s| keys::START * s).collect();
        let s = ring::sign("Faked", &ring, secrets[1])?;
        let bytes = 32 * (1 + s.answers.len());
        let mut times: Vec<f64> = (0..5)
            .map(|_| {
                let begin = Instant::now();
                assert!(ring::check("Faked", &ring, &s));
                begin.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!("{people} people: {bytes} bytes, {:.1} ms", times[2]);
    }
    Ok(())
}
