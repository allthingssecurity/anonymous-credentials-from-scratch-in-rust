# Anonymous Credentials from Scratch in Rust: the code

This is the code for the book **Anonymous Credentials from Scratch in Rust: Prove you're over 18, or one of the residents, without saying who you are**, by Shashank Mohan Jain.

A signature normally says who signed. The signatures in this book say less: "one of us three wrote this", or "the office gave me a card, and it says that I'm over 18". The program is called **mukhota**, the Hindi word for a mask.

**This code is for learning.** Nobody from outside has examined it, it keeps secrets in plain files, and it doesn't hide a network address, a phone or a way of writing. Don't rely on it if somebody could be in danger.

## Try it

You need git and Rust from [rustup](https://rustup.rs). The program was tested on macOS on an Apple M-series Mac. It was not tested on Linux.

```
git clone https://github.com/allthingssecurity/anonymous-credentials-from-scratch-in-rust.git
cd anonymous-credentials-from-scratch-in-rust/code
cargo run -q -- office key
cargo run -q -- own you
cargo run -q -- office card you 12 yes
cargo run -q -- office week 1
cargo run -q -- ask gym
cargo run -q -- show you "over 18"
cargo run -q -- enter
```

The gym sees "over 18: yes" and a name that is good for this door only. It doesn't see the name or the flat on the card.

## One tag for each chapter

`git checkout ch05` gives the code as it stands at the end of chapter 5. Delete the folder `code/board` when you move to another chapter.

| Tag | Chapter | What is new |
|---|---|---|
| `ch01` | One of us three | a ring signature with small numbers |
| `ch02` | A signature from a secret walk | a place, a question, an answer |
| `ch03` | The chain | each place asks the next question |
| `ch04` | Proper keys | the same on the curve Ristretto |
| `ch05` | Two notes from one hand | a vote with a tag; a second checker in Python |
| `ch06` | A card with three facts | a seal that only the office can check |
| `ch07` | Anybody can check it | BBS signatures, with a pairing |
| `ch08` | The card in disguise | another seal at each visit |
| `ch09` | Show one fact | BBS proofs |
| `ch10` | A name for each door | a secret of your own, and a name per door |
| `ch11` | Somebody moves out | a weekly list |
| `ch12` | The complaint box | a name that two people can open together |
| `ch13` | Outside the gate | what a pass costs |

Chapters 7 and 9 give the test values of version 16 of the draft [draft-irtf-cfrg-bbs-signatures](https://datatracker.ietf.org/doc/draft-irtf-cfrg-bbs-signatures/). The signatures of chapters 3 to 5 and the additions of chapters 10 to 12 have no published values to compare with.

## Libraries

`curve25519-dalek` and `bls12_381` for the curves, `sha2` for the hash, `getrandom` for random bytes. All the rest is in `code/src`.

## Licence

The code has the MIT licence, see `LICENSE`.
