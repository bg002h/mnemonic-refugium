//! Random chains of cards whose seats are replaced or added: a run that is
//! given the right key of each new seat makes the card, and one that is given
//! a key of a seed another letter of the chain names makes none. Public test
//! seeds, testnet only.
//!
//! `MR_CHAIN_CASES` sets the number of chains, and `MR_CHAIN_SEED` the
//! generator's seed.

use crate::fj1_common::*;

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n as u64) as usize
    }
}

fn number(name: &str, default: u64) -> u64 {
    std::env::var(name).map_or(default, |v| v.parse().expect(name))
}

/// One seat of the live card: its letter (seed `seed(letter, seat)`) and its
/// key's round.
#[derive(Clone, Copy)]
struct Seat {
    letter: char,
    round: u32,
}

fn role_args(seats: &[Seat]) -> Vec<String> {
    let rs: Vec<String> = seats
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let kind = if i == 0 { "creator" } else { "cosigner" };
            format!("p{i}={kind}:{}", x.letter)
        })
        .collect();
    roles(&rs.iter().map(String::as_str).collect::<Vec<_>>())
}

/// The successor of the last of `cards` with `seats`, `replace` replaced;
/// `keys` holds a key other than the seat's own.
fn successor(
    cards: &[Made],
    seats: &[Seat],
    replace: &[usize],
    other: Option<(usize, String)>,
) -> Vec<String> {
    let live = cards.last().expect("a card");
    let mut v = s(&["--supersedes", &live.value(), "--no-other-addenda"]);
    for c in &cards[..cards.len() - 1] {
        v.extend(s(&["--card", &c.value()]));
    }
    if cards.len() > 1 {
        v.push("--no-other-retired-cards".to_owned());
    }
    for &i in replace {
        v.extend(s(&["--replace", &format!("@{i}")]));
        v.extend(s(&[
            "--word1",
            &format!("@{i}={}", word1(seats[i].letter, i)),
        ]));
    }
    v.push("--keys".to_owned());
    for (i, x) in seats.iter().enumerate() {
        v.push(match &other {
            Some((at, k)) if *at == i => k.clone(),
            _ => key(x.letter, i as u8, x.round),
        });
    }
    v.extend(role_args(seats));
    v
}

#[test]
fn fj1_succ_random_old_seed_makes_no_card() {
    let cases = number("MR_CHAIN_CASES", 12);
    let mut r = Rng(number("MR_CHAIN_SEED", 1225));
    let (mut right, mut wrong, mut bad) = (0, 0, Vec::new());
    for case in 0..cases {
        let m = 2 + r.below(3);
        // Letters no seed of the chain has yet.
        let mut free: Vec<char> = ('B'..='P').collect();
        let mut seats: Vec<Seat> = (0..m)
            .map(|_| Seat {
                letter: free.remove(r.below(free.len())),
                round: 0,
            })
            .collect();
        // Every (letter, seat) seed a card of the chain names.
        let mut named: Vec<(char, usize)> = seats
            .iter()
            .enumerate()
            .map(|(i, x)| (x.letter, i))
            .collect();
        let all: Vec<String> = (0..m).map(|i| format!("@{i}")).collect();
        let mut v = s(&[
            "--shapes",
            &shapes(&[&format!(
                "wsh(multi({},{}))",
                2 + r.below(m - 1),
                all.join(",")
            )]),
            "--seat-map",
            &seats
                .iter()
                .map(|x| x.letter.to_string())
                .collect::<Vec<_>>()
                .join(","),
            "--keys",
        ]);
        v.extend(
            seats
                .iter()
                .enumerate()
                .map(|(i, x)| key(x.letter, i as u8, 0)),
        );
        v.extend(role_args(&seats));
        let mut cards = vec![create(&v)];
        for link in 0..1 + r.below(3) {
            let replace: Vec<usize> = (0..m).filter(|_| r.below(2) == 0).collect();
            let replace = if replace.is_empty() {
                vec![r.below(m)]
            } else {
                replace
            };
            if free.len() < replace.len() {
                break;
            }
            let mut next = seats.clone();
            // Seats that take a new seed; the others keep theirs at a new
            // round (a replacement for privacy).
            let mut new_seed = Vec::new();
            for &i in &replace {
                next[i].round += 1;
                if r.below(5) != 0 {
                    next[i].letter = free.remove(r.below(free.len()));
                    new_seed.push(i);
                }
            }
            if let Some(&i) = new_seed.first() {
                // The seat's own old seed, then any other seed a card names.
                let olds = [(seats[i].letter, i), named[r.below(named.len())]];
                for (l, at) in olds {
                    let k = format!("@{i}={}", record_at(&seed(l, at), i as u8, next[i].round));
                    let o = create_output(&successor(&cards, &next, &replace, Some((i, k))));
                    wrong += 1;
                    if o.status.code() != Some(2) || out(&o).contains("card digest") {
                        bad.push(format!(
                            "chain {case}, link {link}: seed {l} of seat @{at} at seat @{i}, letter {}: exit {:?}",
                            next[i].letter,
                            o.status.code()
                        ));
                    }
                }
            }
            let args = successor(&cards, &next, &replace, None);
            let o = create_output(&args);
            right += 1;
            if o.status.code() != Some(0) {
                bad.push(format!(
                    "chain {case}, link {link}: the right keys: exit {:?}: {}",
                    o.status.code(),
                    err(&o)
                ));
                break;
            }
            cards.push(made_from(&args, &o));
            seats = next;
            named.extend(new_seed.iter().map(|&i| (seats[i].letter, i)));
        }
    }
    eprintln!("{cases} chains: {right} runs with the right keys, {wrong} with a named seed's");
    assert!(right > 0 && wrong > 0);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The addendum of the last of `cards` with one shape over seat @0 and the
/// new seats, whose letters `--word1` gives, or `--seat-map` where `typed`.
fn addendum(
    cards: &[Made],
    seats: &[Seat],
    m: usize,
    typed: bool,
    other: Option<(usize, String)>,
) -> Vec<String> {
    let live = cards.last().expect("a card");
    let mut v = s(&["--addendum-to", &live.value(), "--no-other-addenda"]);
    for c in &cards[..cards.len() - 1] {
        v.extend(s(&["--card", &c.value()]));
    }
    if cards.len() > 1 {
        v.push("--no-other-retired-cards".to_owned());
    }
    let new: Vec<String> = (m..seats.len()).map(|i| format!("@{i}")).collect();
    v.extend(s(&[
        "--shapes",
        &shapes(&[&format!("wsh(multi(2,@0,{}))", new.join(","))]),
    ]));
    if typed {
        let map: Vec<String> = seats.iter().map(|x| x.letter.to_string()).collect();
        v.extend(s(&["--seat-map", &map.join(",")]));
    }
    for (i, x) in seats.iter().enumerate().skip(m) {
        if typed {
            v.extend(s(&["--accept-typed-letter", &format!("@{i}")]));
        } else {
            v.extend(s(&["--word1", &format!("@{i}={}", word1(x.letter, i))]));
        }
    }
    v.push("--keys".to_owned());
    for (i, x) in seats.iter().enumerate().filter(|(i, _)| *i == 0 || *i >= m) {
        v.push(match &other {
            Some((at, k)) if *at == i => k.clone(),
            _ => key(x.letter, i as u8, x.round),
        });
    }
    v.extend(role_args(seats));
    v
}

#[test]
fn fj1_add_random_old_seed_makes_no_card() {
    let cases = number("MR_CHAIN_CASES", 12);
    let mut r = Rng(number("MR_CHAIN_SEED", 1225));
    let (mut right, mut wrong, mut bad) = (0, 0, Vec::new());
    for case in 0..cases {
        let m = 2 + r.below(2);
        let mut free: Vec<char> = ('B'..='P').collect();
        let mut seats: Vec<Seat> = (0..m)
            .map(|_| Seat {
                letter: free.remove(r.below(free.len())),
                round: 0,
            })
            .collect();
        let mut named: Vec<(char, usize)> = seats
            .iter()
            .enumerate()
            .map(|(i, x)| (x.letter, i))
            .collect();
        let all: Vec<String> = (0..m).map(|i| format!("@{i}")).collect();
        let map: Vec<String> = seats.iter().map(|x| x.letter.to_string()).collect();
        let mut v = s(&[
            "--shapes",
            &shapes(&[&format!("wsh(multi(2,{}))", all.join(","))]),
            "--room",
            "8",
            "--seat-map",
            &map.join(","),
            "--keys",
        ]);
        v.extend((0..m).map(|i| key(seats[i].letter, i as u8, 0)));
        v.extend(role_args(&seats));
        let mut cards = vec![create(&v)];
        // Successors that each retire one seed, so that an addendum's cards
        // name seeds that no seat has any more.
        for _ in 0..1 + r.below(2) {
            let i = r.below(m);
            seats[i] = Seat {
                letter: free.remove(r.below(free.len())),
                round: seats[i].round + 1,
            };
            named.push((seats[i].letter, i));
            let args = successor(&cards, &seats, &[i], None);
            cards.push(made_from(&args, &create_output(&args)));
        }
        for _ in 0..1 + r.below(2) {
            seats.push(Seat {
                letter: free.remove(r.below(free.len())),
                round: 0,
            });
        }
        for typed in [false, true] {
            for &(l, at) in &named {
                let i = m + r.below(seats.len() - m);
                let k = format!("@{i}={}", record_at(&seed(l, at), i as u8, 0));
                let o = create_output(&addendum(&cards, &seats, m, typed, Some((i, k))));
                wrong += 1;
                if o.status.code() != Some(2) || out(&o).contains("card digest") {
                    bad.push(format!(
                        "chain {case}: seed {l} of seat @{at} at the new seat @{i}, letter {} ({}): exit {:?}",
                        seats[i].letter,
                        if typed { "--seat-map" } else { "--word1" },
                        o.status.code()
                    ));
                }
            }
            let o = create_output(&addendum(&cards, &seats, m, typed, None));
            right += 1;
            if o.status.code() != Some(0) {
                bad.push(format!(
                    "chain {case}: the right keys: exit {:?}: {}",
                    o.status.code(),
                    err(&o)
                ));
            }
        }
    }
    eprintln!("{cases} chains: {right} addenda with the right keys, {wrong} with a named seed's");
    assert!(right > 0 && wrong > 0);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
