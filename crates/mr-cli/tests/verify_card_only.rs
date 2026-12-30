//! `mr verify` of a card that was compared with nothing: the run still exits
//! 0, and its last line says that only the card was read, never the bare
//! "verify: passed". Nor does one that compared no plate, record or seed at
//! some seat: its last line names those seats.

use crate::fj1_common::{
    Cmd, DEVICE, Made, N_ROLES, NET, NO_SEAT, a, a_args, account_key, child, create, fp, hand,
    has_line, key, lacks, made_from, ms1, n, np, path, plate_of, rec, record_at, record_of, roles,
    s, seed, shapes, sheet_value, swap, ties_of, tip, uk, word1, words, x, xpub_of,
};
use crate::m11_common::{Fx, all, args, code, err, mr, out, scratch};
use crate::m12_common::MULTI;
use mr_codec::header::CardLink;

use std::process::Output;

const ONE_NOTHING: &str = "verify: passed, but only the card itself was read: nothing you gave was compared with it. The lines above say why";

const SEVERAL_NOTHING: &str = "verify: passed, but only the cards themselves were read: nothing you gave was compared with them. The lines above say why";

const FIRST_NOTHING: &str = "verify: passed, but the first card itself was compared with nothing: add --digest with its card digest from your kit notes or the kit sheet it came with";

/// The report line of a seat no shape of the first card uses, without its
/// advice, and the advice.
const UNUSED: &str = "in no shape of this card, which needs no key there";
const ADVICE: &str = "; check this seat's seed or plate with a card that uses it";

const NOT_EVERYTHING: &str =
    "verify: passed, but not everything you gave was compared: the lines above name what was not";

const ONE_CARD: &str = "verify: passed, but only the card itself was read: nothing was given to compare it with. To check that it is the right card, add --digest with the card digest from your kit notes";

const SEVERAL_CARDS: &str = "verify: passed, but only the cards themselves were read: nothing was given to compare them with. To check that the first is the right card, add --digest with its card digest from your kit notes";

/// `mr verify` of `fx` on testnet, with `rest`.
fn verify(fx: &Fx, rest: &[&str]) -> Output {
    let mut v = vec!["--network", "testnet"];
    v.extend_from_slice(rest);
    mr(&args("verify", &fx.strings(), &v))
}

/// The run exits 0 and its last stdout line is `want`.
#[track_caller]
fn ends(o: &Output, want: &str) {
    code(o, 0);
    assert_eq!(out(o).lines().last(), Some(want), "{}", all(o));
}

#[test]
fn verify_card_only_one_card_says_only_the_card_was_read() {
    let o = verify(&Fx::new(MULTI), &[]);
    ends(&o, ONE_CARD);
}

#[test]
fn verify_card_only_digest_or_set_id_given_passes() {
    let fx = Fx::new(MULTI);
    let card = fx.card();
    let digest = card.digest().to_hex();
    let o = verify(&fx, &["--digest", &digest]);
    ends(&o, &uncompared(&["@0", "@1", "@2"]));
    assert!(out(&o).lines().any(|l| l == "card digest: matches"));
    let o = verify(&fx, &["--set-id", &card.set_id().to_hex()]);
    ends(&o, &uncompared(&["@0", "@1", "@2"]));
}

/// The ending of a run that compared no plate, record or seed at `seats`.
fn uncompared(seats: &[&str]) -> String {
    let own: Vec<&str> = seats
        .iter()
        .copied()
        .filter(|s| !s.contains(" of card "))
        .collect();
    let mut cards: Vec<&str> = seats
        .iter()
        .filter_map(|s| s.split(" of card ").nth(1))
        .collect();
    cards.dedup();
    let mut advice = match own.as_slice() {
        [] => vec![],
        [one] => vec![format!(
            "To check {}, add its mk1 plate or device record with --keys, or its seed with --seeds",
            if cards.is_empty() {
                "that seat too".to_owned()
            } else {
                format!("seat {one}")
            }
        )],
        all => vec![format!(
            "To check {}, add their mk1 plates or device records with --keys, or their seeds with --seeds",
            if cards.is_empty() {
                "those seats too".to_owned()
            } else {
                format!("seats {}", all.join(", "))
            }
        )],
    };
    for c in cards {
        advice.push(format!("To check the seats of card {c}, run `mr verify` again with card {c} first and the others with --card, and give the seeds, or the mk1 plates or device records, of card {c}'s seats, and its `--seat-check` values where its kit notes give them; each run checks the seats of its first card"));
    }
    format!(
        "verify: passed, but no plate, record or seed was compared at seat{} {}: a wrong or missing key plate there would not show here. {}",
        if seats.len() == 1 { "" } else { "s" },
        seats.join(", "),
        advice.join(". ")
    )
}

/// The line above another ending that names the same seats.
fn uncompared_line(seats: &str) -> String {
    format!("no plate, record or seed was compared at {seats}")
}

/// A seat no given plate, record or seed was compared at is named in the
/// last line; "verify: passed" alone means that every seat was compared.
#[test]
fn verify_names_the_seats_nothing_was_compared_at() {
    let fx = Fx::new(MULTI).fully_keyed();
    let digest = fx.card().digest().to_hex();
    let all_seats = uncompared(&["@0", "@1", "@2"]);
    // The digest, the set id, an md1 card or a seat check compares no plate.
    ends(&verify(&fx, &["--digest", &digest]), &all_seats);
    let value = format!("@0={}", fx.sc(0));
    ends(&verify(&fx, &["--seat-check", &value]), &all_seats);
    let md1 = fx.card().md1_00().expect("md1").strings.join(" ");
    ends(&verify(&fx, &["--against", &md1]), &all_seats);
    // Some seats: the others are named.
    let (r0, p1, p2) = (fx.record(0), fx.plate(1), fx.plate(2));
    let some = uncompared(&["@1", "@2"]);
    ends(&verify(&fx, &["--keys", &r0]), &some);
    ends(&verify(&fx, &["--digest", &digest, "--keys", &r0]), &some);
    let ms1 = fx.ms1(2);
    ends(
        &verify(&fx, &["--seeds", &ms1, "--keys", &r0]),
        &uncompared(&["@1"]),
    );
    // Every seat: the bare ending.
    ends(&verify(&fx, &["--keys", &r0, &p1, &p2]), "verify: passed");
    ends(
        &verify(&fx, &["--seeds", &ms1, "--keys", &r0, &p1]),
        "verify: passed",
    );
}

/// The advice for another card's seat, followed word for word: its card first,
/// the seeds of its seats. A plate or record with the first card first is not
/// compared there where that card carries no key.
#[test]
fn verify_chain_advice_for_another_cards_seat_works_as_printed() {
    let n = n();
    let a = a(&n);
    let mine = [words('B', 0), words('C', 1), words('F', 2)];
    let o = chain(&[&n, &a]).seeds(&mine).go();
    ends(&o, &uncompared(&["@3 of card 2"]));
    let mut four = mine.to_vec();
    four.push(words('G', 3));
    code(&chain(&[&a, &n]).seeds(&four).go(), 0);
    four[3] = words('G', 9);
    let o = chain(&[&a, &n]).seeds(&four).go();
    code(&o, 1);
    lacks(&out(&o), "verify: passed");
}

/// Seats that declare nothing (`--no-fingerprints`) are not taken for one: an
/// addendum made with another key at the parent's @1 is named, and its own
/// check, given as the advice says, shows the other key.
#[test]
fn verify_chain_seats_that_declare_nothing_are_not_one_seat() {
    let np = np();
    let make = |c: String| {
        let mut v = s(&["--addendum-to", &np.value(), "--no-other-addenda"]);
        v.push("--no-fingerprints".to_owned());
        for at in ["@0", "@1", "@2"] {
            v.extend(s(&["--accept-typed-letter", at]));
        }
        v.extend(s(&[
            "--shapes",
            &shapes(&["wsh(multi(3,@0,@1,@2))"]),
            "--keys",
        ]));
        v.extend([key('B', 0, 0), format!("@1={c}"), key('F', 2, 0)]);
        v.extend(roles(&N_ROLES));
        create(&v)
    };
    let mine = [words('B', 0), words('C', 1), words('F', 2)];
    let first = sheet_value(&np, 0);
    let cards = ["@0 of card 2", "@1 of card 2", "@2 of card 2"];
    for (c, right) in [
        (rec('C', 1, 0), true),
        (record_at(&seed('C', 9), 1, 0), false),
    ] {
        let an = make(c);
        let o = chain(&[&np, &an])
            .seeds(&mine)
            .with(&["--seat-check", &first])
            .go();
        ends(&o, &uncompared(&cards));
        // As told: card 2 first, with its own value.
        let own = sheet_value(&an, 1);
        let o = chain(&[&an, &np])
            .seeds(&mine)
            .with(&["--seat-check", &own])
            .go();
        code(&o, if right { 0 } else { 1 });
        if !right {
            lacks(&out(&o), "verify: passed");
        }
        // Both cards' values in one run: every seat is compared.
        let o = chain(&[&np, &an])
            .seeds(&mine)
            .with(&["--seat-check", &first, "--seat-check", &own])
            .go();
        if right {
            ends(&o, "verify: passed");
        } else {
            code(&o, 1);
        }
    }
}

/// With another ending the seats are named on a line of their own above it.
#[test]
fn verify_names_the_uncompared_seats_above_another_ending() {
    let uk = uk();
    let o = chain(&[&uk]).keys(&[rec('B', 0, 0), rec('G', 7, 0)]).go();
    ends(&o, NOT_EVERYTHING);
    has_line(&out(&o), &uncompared_line("seats @1, @2"));
}

/// The seats of another live card that the first card does not use, and none
/// of a card another one replaced.
#[test]
fn verify_chain_names_the_uncompared_seats_of_another_card() {
    let uk = uk();
    let ak = create(&a_args(&uk, &[]));
    let mine = [rec('B', 0, 0), rec('C', 1, 0), rec('F', 2, 0)];
    let o = chain(&[&uk, &ak]).keys(&mine).go();
    ends(&o, &uncompared(&["@3 of card 2"]));
    let o = chain(&[&uk, &ak]).keys(&[rec('B', 0, 0)]).go();
    ends(&o, &uncompared(&["@1", "@2", "@3 of card 2"]));
}

/// UK's hand-built successor over the same letters, @2 at `round`: its xpubs
/// (`keyed`) are those of `owners`, its fingerprints those of `fps`.
fn next_of_uk(
    uk: &Made,
    round: u32,
    owners: &[mr_codec::seeds::Seed; 3],
    keyed: bool,
    fps: Option<&[mr_codec::seeds::Seed; 3]>,
) -> Made {
    use mr_codec::corpus_m6 as c6;
    let template = "wsh(multi(2,@0,@1,@2))";
    let rounds = (round > 0).then(|| vec![mr_codec::header::SeatRound { seat: 2, round }]);
    let decl = mr_codec::card::convention_path_decl(3, rounds.as_deref(), NET).expect("paths");
    let mut d = c6::with_decl(&c6::raw_keyless(template), decl);
    let at = || (0u8..).zip(owners);
    d.tlv.fingerprints = fps.map(|f| {
        (0u8..)
            .zip(f)
            .map(|(i, s)| (i, s.master_fingerprint().to_bytes()))
            .collect()
    });
    d.tlv.pubkeys = keyed.then(|| {
        at().map(|(i, s)| {
            let r = if i == 2 { round } else { 0 };
            (i, account_key(&record_of(s, &path(i, r), NET)))
        })
        .collect()
    });
    let mut h = Fx::new(template).header(&d, &crate::fj1_common::letter_values(&['B', 'C', 'F']));
    h.path_convention = true;
    h.rounds = rounds;
    h.room = 4;
    let p = uk.card();
    h.link = Some(CardLink::Successor {
        pred_digest: *p.digest().as_bytes(),
        pred_set_id: *p.set_id().as_bytes(),
    });
    let strings = mr_codec::chunked::encode_card_shapes(&h, &[d], NET).expect("writes");
    made(&mr_codec::chunked::decode_strings(&strings, NET).expect("decodes"))
}

/// A seed of the first card that has the letter of a later card's seat, but
/// not its key, was not compared there: the seat is named.
#[test]
fn verify_chain_seed_that_fits_a_later_seat_by_letter_only_is_not_compared() {
    let uk = uk();
    let right = || [seed('B', 0), seed('C', 1), seed('F', 2)];
    let other_f = [seed('B', 0), seed('C', 1), seed('F', 10)];
    let given = [words('B', 0), words('C', 1), words('F', 2)];
    let run = |c: &Made| chain(&[&uk, c]).seeds(&given).go();
    let there = uncompared(&["@2 of card 2"]);
    // Keyed with another F's xpub: no fingerprints, the given F's, its own.
    for fps in [None, Some(&right()), Some(&other_f)] {
        ends(&run(&next_of_uk(&uk, 1, &other_f, true, fps)), &there);
    }
    // Keyed with the given F's xpub at the new round, with and without
    // fingerprints: compared.
    for fps in [None, Some(&right())] {
        let c = next_of_uk(&uk, 1, &right(), true, fps);
        ends(&run(&c), "verify: passed");
    }
    // No xpub: compared by the fingerprint, where it is the seed's.
    let c = next_of_uk(&uk, 1, &right(), false, Some(&right()));
    ends(&run(&c), "verify: passed");
    let c = next_of_uk(&uk, 1, &right(), false, Some(&other_f));
    ends(&run(&c), &there);
    // Neither xpub nor fingerprint: nothing there to compare with.
    let c = next_of_uk(&uk, 1, &right(), false, None);
    let none = uncompared(&["@0 of card 2", "@1 of card 2", "@2 of card 2"]);
    ends(&run(&c), &none);
}

/// A later card's seat of the first card's letter and path is the same seat
/// only where both cards declare the same key there.
#[test]
fn verify_chain_later_card_with_another_key_at_the_same_seat_is_named() {
    let uk = uk();
    let owners = [seed('B', 0), seed('C', 9), seed('F', 2)];
    let c = next_of_uk(&uk, 0, &owners, true, None);
    let want = uncompared(&["@1 of card 2"]);
    let seeds = [words('B', 0), words('C', 1), words('F', 2)];
    ends(&chain(&[&uk, &c]).seeds(&seeds).go(), &want);
    let keys = [rec('B', 0, 0), rec('C', 1, 0), rec('F', 2, 0)];
    ends(&chain(&[&uk, &c]).keys(&keys).go(), &want);
}

/// A hot parent's letter alone compares no later card's hot seat.
#[test]
fn verify_chain_later_hot_seat_is_compared_by_its_child() {
    let given = [words('B', 0), words('D', 1), words('E', NO_SEAT)];
    let (hs, _) = hot_chain(true);
    let args = crate::fj1_common::hn1_args(&hs, &HOT_ROLES, &[]);
    let args = swap(args, "B:24", "E:24");
    let right = create(&swap(args, &words('B', 0), &words('E', NO_SEAT)));
    let run = |c: &Made| chain(&[&hs, c]).seeds(&given).go();
    ends(&run(&right), "verify: passed");
    // The later card with other fingerprints.
    type Fps = Option<Vec<(u8, [u8; 4])>>;
    let with = |change: &dyn Fn(&mut Fps)| {
        let card = right.card();
        let ds: Vec<_> = (0..card.shape_count())
            .map(|k| {
                let mut d = card.shape(k).expect("shape").descriptor().clone();
                change(&mut d.tlv.fingerprints);
                d
            })
            .collect();
        let strings =
            mr_codec::chunked::encode_card_shapes(&card.header, &ds, NET).expect("writes");
        made(&mr_codec::chunked::decode_strings(&strings, NET).expect("decodes"))
    };
    // The hot seat's is that of another E's child.
    let child_of = |seat| {
        let y = child(&seed('E', seat), 1);
        y.master_fingerprint().to_bytes()
    };
    let (its, other) = (child_of(NO_SEAT), child_of(9));
    let c = with(&|f| {
        for (_, x) in f.iter_mut().flatten().filter(|(_, x)| *x == its) {
            *x = other;
        }
    });
    assert_ne!(c.digest, right.digest);
    ends(&run(&c), &uncompared(&["@2 of card 2"]));
    // None: nothing there to compare with.
    let c = with(&|f| *f = None);
    let none = uncompared(&["@0 of card 2", "@1 of card 2", "@2 of card 2"]);
    ends(&run(&c), &none);
}

#[test]
fn verify_card_only_differing_digest_fails() {
    let fx = Fx::new(MULTI);
    let digest = fx.card().digest().to_hex();
    let other = if digest.starts_with('0') { "1" } else { "0" };
    let wrong = format!("{other}{}", &digest[1..]);
    let o = verify(&fx, &["--digest", &wrong]);
    code(&o, 1);
    assert!(!out(&o).contains("verify: passed"), "{}", all(&o));
}

#[test]
fn verify_card_only_against_an_md1_card_passes() {
    let fx = Fx::new(MULTI);
    let md1 = fx.card().md1_00().expect("md1").strings.join(" ");
    let o = verify(&fx, &["--against", &md1]);
    ends(&o, &uncompared(&["@0", "@1", "@2"]));
}

#[test]
fn verify_card_only_seat_check_at_an_unfilled_seat_compares_nothing() {
    let fx = Fx::new(MULTI);
    let value = format!("@0={}", fx.sc(0));
    let o = verify(&fx, &["--seat-check", &value]);
    ends(&o, ONE_NOTHING);
    assert!(
        err(&o).contains("seat @0: nothing fills it, so `--seat-check` value 1 checks nothing"),
        "{}",
        all(&o)
    );
}

#[test]
fn verify_card_only_seat_check_on_a_partly_keyed_card_compares_nothing() {
    let mut fx = Fx::new(MULTI);
    fx.keyed = vec![0];
    let value = format!("@0={}", fx.sc(0));
    let o = verify(&fx, &["--seat-check", &value]);
    ends(&o, ONE_NOTHING);
    assert!(err(&o).contains("checks nothing"), "{}", all(&o));
}

#[test]
fn verify_card_only_seat_check_on_a_keyed_seat_passes() {
    let fx = Fx::new(MULTI).fully_keyed();
    let value = format!("@0={}", fx.sc(0));
    let o = verify(&fx, &["--seat-check", &value]);
    ends(&o, &uncompared(&["@0", "@1", "@2"]));
}

/// UK, an addendum AK of it, and `<idUK>:@1=sc:<c>`: the seat check of a
/// seat only UK keys, as a one-card `verify` of UK prints it.
fn keyed_chain() -> (Made, Made, String) {
    let uk = uk();
    let ak = create(&a_args(&uk, &[]));
    let o = Cmd::new("verify").card(&uk).net().go();
    let c = out(&o)
        .lines()
        .find_map(|l| l.strip_prefix("seat @1 (keyed by the card): "))
        .expect("seat @1 (keyed by the card)")
        .to_owned();
    let value = format!("{}:@1={c}", uk.set_id);
    (uk, ak, value)
}

/// `value` with its last hex digit changed.
fn changed(value: &str) -> String {
    let last = if value.ends_with('0') { '1' } else { '0' };
    format!("{}{last}", &value[..value.len() - 1])
}

#[test]
fn verify_card_only_seat_check_at_another_cards_keyed_seat_passes() {
    let (uk, ak, value) = keyed_chain();
    let run = || {
        Cmd::new("verify")
            .card(&ak)
            .net()
            .flag_card(&uk)
            .with(&["--seat-check", &value])
    };
    ends(&run().go(), FIRST_NOTHING);
    // The advised flag, with the first card's digest.
    ends(
        &run().with(&["--digest", &ak.digest]).go(),
        &uncompared(&["@0", "@3", "@1 of card 2", "@2 of card 2"]),
    );
}

#[test]
fn verify_card_only_differing_seat_check_at_another_card_fails() {
    let (uk, ak, value) = keyed_chain();
    let o = Cmd::new("verify")
        .card(&ak)
        .net()
        .flag_card(&uk)
        .with(&["--seat-check", &changed(&value)])
        .go();
    code(&o, 1);
    assert!(!out(&o).contains("verify: passed"), "{}", all(&o));
}

#[test]
fn verify_card_only_seat_check_at_another_cards_unfilled_seat_compares_nothing() {
    let n = n();
    let a = a(&n);
    let value = sheet_value(&n, 1);
    let o = Cmd::new("verify")
        .card(&a)
        .net()
        .flag_card(&n)
        .with(&["--seat-check", &value])
        .go();
    ends(&o, SEVERAL_NOTHING);
    assert!(
        err(&o).contains("seat @1: nothing fills it, so `--seat-check` value 1 checks nothing"),
        "{}",
        all(&o)
    );
}

#[test]
fn verify_card_only_one_compared_and_one_warned_seat_check_passes() {
    let (uk, ak, value) = keyed_chain();
    let digits = value.split_once('=').expect("a value").1;
    // AK uses no seat @1; the second names a set not given.
    let unused = format!("{}:@1={digits}", ak.set_id);
    let foreign = format!("0000000000000000:@1={digits}");
    for warned in [unused, foreign] {
        let o = Cmd::new("verify")
            .card(&ak)
            .net()
            .flag_card(&uk)
            .with(&["--seat-check", &warned, "--seat-check", &value])
            .go();
        ends(&o, NOT_EVERYTHING);
        assert!(err(&o).contains("checks nothing"), "{}", all(&o));
    }
}

#[test]
fn verify_card_only_addendum_chain_says_only_the_cards_were_read() {
    let n = n();
    let a = a(&n);
    let run = || Cmd::new("verify").card(&a).net().flag_card(&n);
    ends(&run().go(), SEVERAL_CARDS);
    // The advised flag, with the first card's digest.
    ends(
        &run().with(&["--digest", &a.digest]).go(),
        &uncompared(&["@0", "@3", "@1 of card 2", "@2 of card 2"]),
    );
}

/// `mr verify` of `cards` on testnet, the first positional.
fn chain(cards: &[&Made]) -> Cmd {
    let first = Cmd::new("verify").card(cards[0]).net();
    cards[1..].iter().fold(first, |c, o| c.flag_card(o))
}

/// Seed `l`'s record at `seat`, round `round`, with seed K's key there.
fn wrong(l: char, seat: u8, round: u32) -> String {
    let good = rec(l, seat, round);
    let head = good.split_once(']').expect("a record").0;
    format!("{head}]{}", xpub_of(&rec('K', seat, round)))
}

/// What a plate of `card`'s first shape names, as `mk encode` flags: nothing
/// where the card's own text knows no tie.
fn names(card: &Made) -> String {
    let t = card
        .stdout
        .lines()
        .find_map(|l| l.strip_prefix("wallet tie: "))
        .and_then(|l| l.split([' ', ',']).next())
        .filter(|t| t.len() == 8);
    t.map_or("--untied".to_owned(), |t| format!("--tie {t}"))
}

/// The plate of `card`'s set that carries `record`'s key for seed `l`'s seat.
fn plate(card: &Made, l: char, seat: u8, record: &str) -> String {
    plate_of(&format!(
        "mk encode --xpub {} --origin-fingerprint {} --origin-path \"{}\" {}",
        xpub_of(record),
        fp(&seed(l, usize::from(seat))),
        path(seat, 0),
        names(card),
    ))
}

/// The one refusal of `o`, without its "mr: ".
#[track_caller]
fn refusal(o: &Output) -> String {
    code(o, 1);
    assert!(!out(o).contains("verify: passed"), "{}", all(o));
    err(o)
        .lines()
        .find_map(|l| l.strip_prefix("mr: "))
        .unwrap_or_else(|| panic!("no refusal in:\n{}", all(o)))
        .to_owned()
}

/// `chained` is refused with the refusal of `alone`, a run of the chain's
/// card `n` alone, which it names.
#[track_caller]
fn refused_as_alone(chained: &Cmd, n: usize, alone: &Cmd) {
    let want = format!("card {n}: {}", refusal(&alone.go()));
    assert_eq!(refusal(&chained.go()), want);
}

/// Seed `l` of another seat: the letter of `l`, another seed.
fn other_words(l: char, seat: usize) -> String {
    words(l, seat + 8)
}

/// UK, its addendum AK over @0 and the new seat @3, and AK2 over @1 and @3;
/// each keys the seats its shape uses.
fn three() -> (Made, Made, Made) {
    let uk = uk();
    let ak = create(&a_args(&uk, &[]));
    let mut v = s(&[
        "--addendum-to",
        &uk.value(),
        "--card",
        &ak.value(),
        "--shapes",
        &shapes(&["wsh(multi(2,@1,@3))"]),
        "--keys",
    ]);
    v.extend([key('C', 1, 0), key('G', 3, 0)]);
    v.extend(roles(&crate::fj1_common::A2_ROLES));
    let ak2 = create(&v);
    (uk, ak, ak2)
}

/// A hand-built addendum of `parent` over the new seats @3 (G) and @4 (J),
/// with no xpub; `fps`: it declares both seats' fingerprints.
fn keyless_addendum(parent: &Made, fps: bool) -> Made {
    let p = parent.card();
    let card = hand::Hand {
        link: Some(CardLink::Addendum {
            parent_set_id: *p.set_id().as_bytes(),
            sigma_base: 1,
            n_new: 2,
        }),
        letters: crate::fj1_common::letter_values(&['B', 'C', 'F', 'G', 'J']),
        s_total: p.header.s_total(),
        shapes: vec![("wsh(multi(2,@0,@1))", vec![3, 4])],
        rounds: None,
        axis: mr_codec::eval::EpochAxis::none(),
        horizon: None,
        bundle: None,
    }
    .card(&|i| {
        let l = if i == 3 { 'G' } else { 'J' };
        fps.then(|| seed(l, usize::from(i)).master_fingerprint().to_bytes())
    });
    let d = card.shape(0).expect("shape 0").descriptor().clone();
    Made {
        args: Vec::new(),
        stdout: String::new(),
        stderr: String::new(),
        strings: mr_codec::chunked::encode_card_shapes(&card.header, &[d], NET).expect("writes"),
        digest: card.digest().to_hex(),
        set_id: card.set_id().to_hex(),
    }
}

/// A card made by `mr upgrade` of `template` over three seats, every seat
/// keyed with its record's xpub, `extra` appended.
fn upgraded(template: &str, seats: [(&str, [u8; 4]); 3], fps: bool, extra: &[&str]) -> Made {
    use mr_codec::corpus_m6 as c6;
    let decl = mr_codec::card::convention_path_decl(3, None, NET).expect("the convention");
    let mut d = c6::with_decl(&c6::raw_keyless(template), decl);
    let at = || seats.iter().zip(0u8..);
    d.tlv.fingerprints = fps.then(|| at().map(|((_, f), i)| (i, *f)).collect());
    d.tlv.pubkeys = Some(at().map(|((r, _), i)| (i, account_key(r))).collect());
    let mut v = s(&["upgrade"]);
    v.extend(mr_codec::card::md1_card(&d).expect("md1 card").strings);
    v.extend(s(&[
        "--network",
        "testnet",
        "--room",
        "4",
        "--preset",
        "none",
        "--no-other-cards-on-these-paths",
    ]));
    v.extend(s(extra));
    v.extend(tip());
    let o = crate::m13a_common::run_with_stdin(&v, DEVICE);
    made_from(&v, &o)
}

fn fp_bytes(l: char, seat: usize) -> [u8; 4] {
    seed(l, seat).master_fingerprint().to_bytes()
}

/// A wrong key or plate at a seat only UK uses is refused as UK alone
/// refuses it, however it is given, and `--digest` of the first card does
/// not lift it.
#[test]
fn verify_chain_wrong_key_at_another_cards_seat_refused_as_alone() {
    let (uk, ak, _) = three();
    let bad = wrong('C', 1, 0);
    let bound = format!("@1={bad}");
    let plate = plate(&uk, 'C', 1, &bad);
    for k in [bad.clone(), bound, plate.clone()] {
        let k = [k];
        refused_as_alone(&chain(&[&ak, &uk]).keys(&k), 2, &chain(&[&uk]).keys(&k));
        refused_as_alone(
            &chain(&[&ak, &uk]).keys(&k).with(&["--digest", &ak.digest]),
            2,
            &chain(&[&uk]).keys(&k),
        );
    }
    for (name, text) in [("record", bad), ("plate", plate)] {
        let file = scratch(&format!("chain-key-{name}"), &format!("{text}\n"));
        let f = ["--keys-file", &file];
        refused_as_alone(&chain(&[&ak, &uk]).with(&f), 2, &chain(&[&uk]).with(&f));
    }
    // Beside a right key of the first card.
    let two = [rec('B', 0, 0), wrong('C', 1, 0)];
    refused_as_alone(&chain(&[&ak, &uk]).keys(&two), 2, &chain(&[&uk]).keys(&two));
    // A seat the first card does not have.
    let k = [wrong('G', 3, 0)];
    refused_as_alone(&chain(&[&uk, &ak]).keys(&k), 2, &chain(&[&ak]).keys(&k));
}

/// The same at a seat a retired or a newer base card uses alone.
#[test]
fn verify_chain_wrong_key_at_a_retired_cards_seat_refused_as_alone() {
    let uk = uk();
    let sk = successor(&uk, 'H');
    let k = [wrong('F', 2, 0)];
    refused_as_alone(&chain(&[&sk, &uk]).keys(&k), 2, &chain(&[&uk]).keys(&k));
    let k = [wrong('H', 2, 1)];
    refused_as_alone(&chain(&[&uk, &sk]).keys(&k), 2, &chain(&[&sk]).keys(&k));
}

/// A wrong seed at a seat only the other card uses, on cards with and
/// without a Fingerprints TLV.
#[test]
fn verify_chain_wrong_seed_at_another_cards_seat_refused_as_alone() {
    let (uk, ak, _) = three();
    let c = [other_words('C', 1)];
    refused_as_alone(&chain(&[&ak, &uk]).seeds(&c), 2, &chain(&[&uk]).seeds(&c));
    let g = [other_words('G', 3)];
    refused_as_alone(&chain(&[&uk, &ak]).seeds(&g), 2, &chain(&[&ak]).seeds(&g));
    let (un, an) = no_fingerprints();
    refused_as_alone(&chain(&[&an, &un]).seeds(&c), 2, &chain(&[&un]).seeds(&c));
    // Beside a right seed of the first card.
    let o = chain(&[&uk, &ak])
        .seeds(&[words('B', 0), other_words('G', 3)])
        .go();
    let r = refusal(&o);
    assert!(r.starts_with("card 2: seat @3, letter G: "), "{r}");
}

/// `card` as the `--card` commands take it.
fn made(card: &mr_codec::card::Card) -> Made {
    let ds: Vec<_> = (0..card.shape_count())
        .map(|k| card.shape(k).expect("shape").descriptor().clone())
        .collect();
    Made {
        args: Vec::new(),
        stdout: String::new(),
        stderr: String::new(),
        strings: mr_codec::chunked::encode_card_shapes(&card.header, &ds, NET).expect("writes"),
        digest: card.digest().to_hex(),
        set_id: card.set_id().to_hex(),
    }
}

/// A base card over B, C and F that keys @0 and @1 alone; `shared`: @0 sits
/// at @1's origin path (such a card is off the path convention).
fn partly_keyed(shared: bool, fps: bool) -> Made {
    partly_keyed_with(&seed('C', 1), shared, fps)
}

/// [`partly_keyed`] with seed `c` at seat @1.
fn partly_keyed_with(c: &mr_codec::seeds::Seed, shared: bool, fps: bool) -> Made {
    use md_codec::origin_path::PathDeclPaths;
    use mr_codec::corpus_m6 as c6;
    let template = "wsh(multi(2,@0,@1,@2))";
    let mut decl = mr_codec::card::convention_path_decl(3, None, NET).expect("the convention");
    if let (true, PathDeclPaths::Divergent(p)) = (shared, &mut decl.paths) {
        p[0] = p[1].clone();
    }
    let mut d = c6::with_decl(&c6::raw_keyless(template), decl);
    let owners = [
        fp_bytes('B', 0),
        c.master_fingerprint().to_bytes(),
        fp_bytes('F', 2),
    ];
    d.tlv.fingerprints = fps.then(|| (0u8..).zip(owners).collect());
    let b = record_of(&seed('B', 0), &path(u8::from(shared), 0), NET);
    let c = record_of(c, &path(1, 0), NET);
    d.tlv.pubkeys = Some(vec![(0, account_key(&b)), (1, account_key(&c))]);
    let letters = crate::fj1_common::letter_values(&['B', 'C', 'F']);
    let mut h = Fx::new(template).header(&d, &letters);
    h.path_convention = !shared;
    h.room = if shared { 0 } else { 4 };
    let strings = mr_codec::chunked::encode_card_shapes(&h, &[d], NET).expect("writes");
    made(&mr_codec::chunked::decode_strings(&strings, NET).expect("decodes"))
}

/// The chain whose first card uses none of `p`'s seats: an addendum with no
/// xpub over @3 and @4, then `p`. A card off the path convention takes no
/// addendum: there it is the addendum of `p`'s successor, given between.
fn behind_an_addendum(p: &Made, fps: bool) -> Vec<Made> {
    let copy = made(&p.card());
    if p.card().header.path_convention {
        return vec![keyless_addendum(p, fps), copy];
    }
    let next = keyless_successor(p, fps);
    vec![keyless_addendum(&next, fps), next, copy]
}

/// A hand-built successor of `p`, a card over B, C and F, with no xpub;
/// `fps`: it declares the seats' fingerprints.
fn keyless_successor(p: &Made, fps: bool) -> Made {
    let c = p.card();
    let next = hand::Hand {
        link: Some(CardLink::Successor {
            pred_digest: *c.digest().as_bytes(),
            pred_set_id: *c.set_id().as_bytes(),
        }),
        letters: crate::fj1_common::letter_values(&['B', 'C', 'F']),
        s_total: 5,
        shapes: vec![("wsh(multi(2,@0,@1,@2))", vec![0, 1, 2])],
        rounds: None,
        axis: mr_codec::eval::EpochAxis::none(),
        horizon: None,
        bundle: None,
    }
    .card(&|i| {
        let i = usize::from(i);
        fps.then(|| fp_bytes(['B', 'C', 'F'][i], i))
    });
    made(&next)
}

/// Seed K's own record at seat @1's path: another key, another fingerprint.
fn foreign() -> String {
    record_of(&seed('K', 1), &path(1, 0), NET)
}

/// A wrong key bound at a keyed seat, two keyed seats sharing its origin
/// path, is refused with the text of the complete run when the card's
/// keyless seat @2 is given nothing: the card alone, and behind another.
#[test]
fn verify_wrong_bound_key_at_a_keyed_seat_refused_with_a_seat_missing() {
    let f = rec('F', 2, 0);
    for fps in [true, false] {
        let p = partly_keyed(true, fps);
        let cards = behind_an_addendum(&p, fps);
        let cards: Vec<&Made> = cards.iter().collect();
        // With fingerprints declared a key with seat @1's own fingerprint is
        // compared by it; without, the binding alone ties the key.
        let bad = if fps { foreign() } else { wrong('C', 1, 0) };
        for bad in [bad, foreign()] {
            let bound = format!("@1={bad}");
            let want = refusal(&chain(&[&p]).keys(&[bound.clone(), f.clone()]).go());
            assert!(
                want.starts_with(
                    "seat 1: the card carries its xpub and record 1 derives another: "
                ),
                "{want}"
            );
            assert_eq!(refusal(&chain(&[&p]).keys(&[bound.clone()]).go()), want);
            let n = cards.len();
            for rest in [vec![], vec![f.clone()]] {
                let keys = [vec![bound.clone()], rest].concat();
                assert_eq!(
                    refusal(&chain(&cards).keys(&keys).go()),
                    format!("card {n}: {want}")
                );
            }
        }
        // The other seat's own key, bound at seat @1: that seat is named.
        let b = record_of(&seed('B', 0), &path(1, 0), NET);
        let swapped = format!("@1={b}");
        let want = refusal(&chain(&[&p]).keys(&[swapped.clone(), f.clone()]).go());
        assert_eq!(refusal(&chain(&[&p]).keys(&[swapped.clone()]).go()), want);
        assert_eq!(
            refusal(&chain(&cards).keys(&[swapped]).go()),
            format!("card {}: {want}", cards.len())
        );
        // The right one: alone the missing seat is named, behind another
        // card it is not.
        let right = [format!("@1={}", rec('C', 1, 0))];
        let o = chain(&[&p]).keys(&right).go();
        code(&o, 2);
        assert!(err(&o).contains("seat @2, letter F: no seed and no plate given"));
        let [c] = right;
        let keys = [rec('G', 3, 0), rec('J', 4, 0), c];
        code(&chain(&cards).keys(&keys).go(), 0);
    }
}

/// The guards beside it: at a keyed seat with its own origin path a wrong
/// record, plate or seed is refused whether or not @2 is given a key, bound
/// or not, and so are a wrong plate and seed on a shared path.
#[test]
fn verify_wrong_key_at_a_keyed_seat_refused_with_a_seat_missing() {
    let f = rec('F', 2, 0);
    let bad = wrong('C', 1, 0);
    for (shared, fps) in [(false, true), (false, false), (true, true), (true, false)] {
        let p = partly_keyed(shared, fps);
        let cards = behind_an_addendum(&p, fps);
        let cards: Vec<&Made> = cards.iter().collect();
        let n = cards.len();
        let mut keys = vec![plate(&p, 'C', 1, &bad)];
        if fps || !shared {
            keys.push(bad.clone());
        }
        for k in keys {
            for k in [k.clone(), format!("@1={k}")] {
                let want = refusal(&chain(&[&p]).keys(&[k.clone(), f.clone()]).go());
                assert_eq!(refusal(&chain(&[&p]).keys(&[k.clone()]).go()), want);
                let o = chain(&cards).keys(&[k]).go();
                assert_eq!(refusal(&o), format!("card {n}: {want}"));
            }
        }
        let c = [other_words('C', 1)];
        let want = refusal(&chain(&[&p]).seeds(&c).keys(&[f.clone()]).go());
        assert_eq!(refusal(&chain(&[&p]).seeds(&c).go()), want);
        let o = chain(&cards).seeds(&c).go();
        assert_eq!(refusal(&o), format!("card {n}: {want}"));
    }
}

/// An unbound record at an origin path two keyed seats share, with neither
/// seat's key, is refused with the sentence a plate there gets: the card
/// alone, with and without a key for @2, and behind another card.
#[test]
fn verify_unbound_record_on_a_shared_path_refused_as_a_plate() {
    let f = rec('F', 2, 0);
    for fps in [true, false] {
        let p = partly_keyed(true, fps);
        let cards = behind_an_addendum(&p, fps);
        let cards: Vec<&Made> = cards.iter().collect();
        let mut bads = vec![('K', foreign())];
        if !fps {
            bads.push(('C', wrong('C', 1, 0)));
        }
        for (l, bad) in bads {
            let plate = plate_of(&format!(
                "mk encode --xpub {} --origin-fingerprint {} --origin-path \"{}\" {}",
                xpub_of(&bad),
                fp(&seed(l, 1)),
                path(1, 0),
                names(&p),
            ));
            let of_plate = refusal(&chain(&[&p]).keys(&[plate, f.clone()]).go());
            let at = path(1, 0);
            assert!(
                of_plate.contains(&format!(
                    "plate 1 at {at}: not the key of any seat there (the card carries the keys of seats @0 and @1 for this path)"
                )),
                "{of_plate}"
            );
            // What names the input says record; the rule's own words stay.
            let want = of_plate
                .replace("plate 1", "record 1")
                .replace("a plate of another card", "a record of another card");
            for rest in [vec![], vec![f.clone()]] {
                let keys = [vec![bad.clone()], rest].concat();
                assert_eq!(refusal(&chain(&[&p]).keys(&keys).go()), want);
                assert_eq!(
                    refusal(&chain(&cards).keys(&keys).go()),
                    format!("card {}: {want}", cards.len())
                );
            }
        }
        // Either seat's own record is compared, as before.
        for r in [rec('C', 1, 0), record_of(&seed('B', 0), &path(1, 0), NET)] {
            let o = chain(&[&p]).keys(&[r.clone(), f.clone()]).go();
            code(&o, 0);
            lacks(&all(&o), "no seat of this card");
        }
        let keys = [rec('G', 3, 0), rec('J', 4, 0), rec('C', 1, 0)];
        code(&chain(&cards).keys(&keys).go(), 0);
    }
}

/// A run in which one given value was compared and another was not ends so,
/// and a line above names the one that was not.
#[test]
fn verify_not_everything_given_was_compared() {
    let uk = uk();
    let ak = create(&a_args(&uk, &[]));
    let (k, kn) = (keyless_addendum(&uk, true), keyless_addendum(&uk, false));
    let b = rec('B', 0, 0);
    let stray = format!("record at {}: no seat of this card", path(7, 0));
    // A record at no seat's path, beside a key, a digest and `--card`.
    for run in [
        chain(&[&uk]).keys(&[b.clone(), rec('G', 7, 0)]),
        chain(&[&uk, &ak]).keys(&[b.clone(), rec('G', 7, 0)]),
        chain(&[&uk])
            .keys(&[rec('G', 7, 0)])
            .with(&["--digest", &uk.digest]),
    ] {
        let o = run.go();
        ends(&o, NOT_EVERYTHING);
        has_line(&out(&o), &stray);
    }
    // A key only another card was compared with, beside one nothing was: the
    // same ending, not the first card's.
    let o = chain(&[&ak, &uk])
        .keys(&[rec('C', 1, 0), rec('G', 7, 0)])
        .go();
    ends(&o, NOT_EVERYTHING);
    // A seed that fills no seat of any card.
    let o = chain(&[&uk]).seeds(&[words('B', 0), words('M', 2)]).go();
    ends(&o, NOT_EVERYTHING);
    assert!(
        err(&o).contains("fills no seat of this card: not checked here"),
        "{}",
        all(&o)
    );
    // A seed for a seat of the other card with no xpub and no fingerprint.
    for w in [words('G', 3), other_words('G', 3)] {
        let o = chain(&[&uk, &kn]).seeds(&[words('B', 0), w]).go();
        ends(&o, NOT_EVERYTHING);
        has_line(
            &out(&o),
            &format!(
                "seat @3: in no shape of this card, and card {} carries no key for it, so seed 2 checks nothing",
                kn.digest
            ),
        );
    }
    // With the card's fingerprint it is compared (as before).
    let o = chain(&[&uk, &k])
        .seeds(&[words('B', 0), words('G', 3)])
        .go();
    ends(&o, &uncompared(&["@1", "@2", "@4 of card 2"]));
    // Every key of a chain whose cards carry its keys.
    let every = [b, rec('C', 1, 0), rec('F', 2, 0), rec('G', 3, 0)];
    for cards in [[&uk, &ak], [&ak, &uk]] {
        ends(&chain(&cards).keys(&every).go(), "verify: passed");
        let seeds = [words('B', 0), words('C', 1), words('F', 2), words('G', 3)];
        ends(&chain(&cards).seeds(&seeds).go(), "verify: passed");
    }
}

/// A seat check covers the key of every seat its card uses: with another
/// card's value given, the keys at that card's seats are compared by it.
#[test]
fn verify_chain_keys_compared_by_another_cards_seat_check() {
    let n = n();
    let a = a(&n);
    let values = |c: &Made, seats: &[u8]| -> Vec<String> {
        seats
            .iter()
            .flat_map(|&i| ["--seat-check".to_owned(), sheet_value(c, i)])
            .collect()
    };
    let mine = values(&a, &[0, 3]);
    let both = [mine.clone(), values(&n, &[1])].concat();
    let run = |c: String, checks: &[String]| {
        let checks: Vec<&str> = checks.iter().map(String::as_str).collect();
        chain(&[&a, &n])
            .keys(&[rec('B', 0, 0), c, rec('F', 2, 0), rec('G', 3, 0)])
            .with(&checks)
            .go()
    };
    ends(&run(rec('C', 1, 0), &both), "verify: passed");
    // The value is what compares it: another key differs from it.
    let r = refusal(&run(wrong('C', 1, 0), &both));
    assert!(r.starts_with("seat @1: record 2 has sc:"), "{r}");
    // Without it nothing does.
    for c in [rec('C', 1, 0), wrong('C', 1, 0)] {
        ends(&run(c, &mine), NOT_EVERYTHING);
    }
}

/// A `--seat-check` value that checks nothing beside a digest that matches.
#[test]
fn verify_seat_check_that_checks_nothing_beside_a_digest() {
    let fx = Fx::new(MULTI);
    let value = format!("@0={}", fx.sc(0));
    let digest = fx.card().digest().to_hex();
    let o = verify(&fx, &["--digest", &digest, "--seat-check", &value]);
    ends(&o, NOT_EVERYTHING);
    assert!(err(&o).contains("`--seat-check` value 1 checks nothing"));
}

/// The roles of [`hot_chain`]'s first card.
const HOT_ROLES: [&str; 2] = ["alice=creator:B,D,E", "bob=heir:D"];

/// A card with no xpub whose seat @2 is child 24/0 of seed E, which fills no
/// seat, and its addendum over @0 and the new seat @3 (C), which does not
/// use @2; `fps`: with fingerprints.
fn hot_chain(fps: bool) -> (Made, Made) {
    let mut v = crate::fj1_common::hs_args(&HOT_ROLES);
    if !fps {
        v.extend(s(&["--no-fingerprints"]));
        for at in ["@0", "@1"] {
            v.extend(s(&["--accept-typed-letter", at]));
        }
    }
    let hs = create(&v);
    let mut v = crate::fj1_common::add_seats_args(
        &hs,
        &[],
        ('B', 0),
        &[('C', 3)],
        &["alice=creator:B,D,E", "bob=heir:D", "dan=cosigner:C"],
    );
    // @0 spends alone on the first card and sits in a quorum here.
    v.push("--hot-cold-seed".to_owned());
    let ahs = create(&v);
    (hs, ahs)
}

/// The ms1 plate of child 24/`index` of E, and one of another seed of its
/// letter.
fn hot_plates(index: u32) -> (String, String) {
    let y = child(&seed('E', NO_SEAT), index);
    let l = mr_codec::header::letter_char(y.letter());
    (ms1(&y), ms1(&seed(l, 9)))
}

/// A hot parent whose child nothing compares: another card's hot seat with
/// neither xpub nor fingerprint. Right and wrong, the seed is named.
#[test]
fn verify_chain_hot_parent_nothing_compares_is_named() {
    let (hs, ahs) = hot_chain(false);
    for e in [words('E', NO_SEAT), words('E', 9)] {
        let o = chain(&[&ahs, &hs])
            .seeds(&[words('B', 0), words('C', 3), e])
            .keys(&[rec('B', 0, 0), rec('C', 3, 0)])
            .go();
        ends(&o, NOT_EVERYTHING);
        assert!(err(&o).contains("seed 3 (letter E, "), "{}", all(&o));
    }
}

/// The hot seat of another card that has no xpub but declares its
/// fingerprint: the parent's child, or the child's own ms1 plate, is
/// compared with it, and another seed refused as that card alone refuses it.
#[test]
fn verify_chain_hot_seat_of_a_card_without_xpubs_compared() {
    let (hs, ahs) = hot_chain(true);
    let e = words('E', NO_SEAT);
    let (y, bad_y) = hot_plates(0);
    let every = |w: &String| [words('B', 0), words('D', 1), words('C', 3), w.clone()];
    // Right, in both orders: nothing is left uncompared.
    for cards in [[&ahs, &hs], [&hs, &ahs]] {
        for w in [&e, &y] {
            let o = chain(&cards).seeds(&every(w)).go();
            ends(&o, "verify: passed");
            lacks(&all(&o), "not checked here");
        }
    }
    // The parent alone: compared, and the first card's own seats are missing.
    let o = chain(&[&ahs, &hs]).seeds(std::slice::from_ref(&e)).go();
    code(&o, 2);
    assert!(
        err(&o).contains("mr: seat @0, letter B: no seed and no plate given"),
        "{}",
        all(&o)
    );
    // Wrong, alone and beside right seeds.
    let bad_e = words('E', 9);
    for w in [&bad_e, &bad_y] {
        for seeds in [vec![w.clone()], every(w).to_vec()] {
            let alone = chain(&[&hs]).seeds(&seeds);
            refused_as_alone(&chain(&[&ahs, &hs]).seeds(&seeds), 2, &alone);
            // The positional card is not named.
            let o = chain(&[&hs, &ahs]).seeds(&seeds).go();
            assert_eq!(refusal(&o), refusal(&alone.go()));
        }
    }
    // `--digest` of the first card does not lift it.
    let seeds = every(&bad_e);
    refused_as_alone(
        &chain(&[&ahs, &hs])
            .seeds(&seeds)
            .with(&["--digest", &ahs.digest]),
        2,
        &chain(&[&hs]).seeds(&seeds),
    );
}

/// The same where the first card has another hot child at the seat: the
/// other card's child by its own ms1 plate, whose letter the first lacks.
#[test]
fn verify_chain_replaced_hot_childs_plate_compared() {
    let (hs, _) = hot_chain(true);
    let args = crate::fj1_common::hn1_args(&hs, &HOT_ROLES, &[]);
    let args = swap(args, "B:24", "E:24");
    let next = create(&swap(args, &words('B', 0), &words('E', NO_SEAT)));
    for (cards, own, other) in [([&next, &hs], 1, 0), ([&hs, &next], 0, 1)] {
        let (mine, _) = hot_plates(own);
        let (y, bad) = hot_plates(other);
        let every = |w: String| [words('B', 0), words('D', 1), mine.clone(), w];
        ends(&chain(&cards).seeds(&every(y)).go(), "verify: passed");
        for seeds in [vec![bad.clone()], every(bad).to_vec()] {
            refused_as_alone(
                &chain(&cards).seeds(&seeds),
                2,
                &chain(&[cards[1]]).seeds(&seeds),
            );
        }
    }
}

/// The endings for untied seats and for `--against` keep their place (spec
/// §7 `verify`); the value nothing compared is named above them.
#[test]
fn verify_not_compared_value_named_above_the_untied_ending() {
    let uk = uk();
    let k = keyless_addendum(&uk, true);
    let o = chain(&[&k, &uk])
        .keys(&[rec('G', 3, 0), rec('J', 4, 0), rec('G', 7, 0)])
        .go();
    code(&o, 0);
    has_line(
        &out(&o),
        &format!("record at {}: no seat of this card", path(7, 0)),
    );
    let last = out(&o).lines().last().expect("a last line").to_owned();
    assert!(
        last.starts_with("verify: passed, but seats @3, @4 are only filled: "),
        "{last}"
    );
    // Two cards with no xpub, and every record of theirs.
    let n = n();
    let a = a(&n);
    let o = chain(&[&n, &a])
        .keys(&[
            rec('B', 0, 0),
            rec('C', 1, 0),
            rec('F', 2, 0),
            rec('G', 3, 0),
        ])
        .go();
    code(&o, 0);
    has_line(
        &out(&o),
        &format!(
            "seat @3: in no shape of this card, and card {} carries no key for it, so record 4 checks nothing",
            a.digest
        ),
    );
    let last = out(&o).lines().last().expect("a last line").to_owned();
    assert!(
        last.starts_with("verify: passed, but seats @0, @1, @2 are only filled: "),
        "{last}"
    );
}

/// UK and AK without a Fingerprints TLV.
fn no_fingerprints() -> (Made, Made) {
    let (b, c, f) = (rec('B', 0, 0), rec('C', 1, 0), rec('F', 2, 0));
    let mut extra = vec!["--seat-map", "B,C,F", "--no-fingerprints"];
    for at in ["@0", "@1", "@2"] {
        extra.extend(["--accept-typed-letter", at]);
    }
    for r in crate::fj1_common::N_ROLES {
        extra.extend(["--role", r]);
    }
    let un = upgraded(
        "wsh(multi(2,@0,@1,@2))",
        [(&b, [0; 4]), (&c, [0; 4]), (&f, [0; 4])],
        false,
        &extra,
    );
    let an = create(&a_args(&un, &[]));
    (un, an)
}

/// Two seeds of one letter at another card's seat, no fingerprint on the
/// card: the one that derives the card's xpub is compared, the other is set
/// aside, compared with nothing.
#[test]
fn verify_chain_seed_set_aside_at_another_card_is_not_compared() {
    let (un, an) = no_fingerprints();
    let (good, bad) = (words('G', 3), other_words('G', 3));
    for (seeds, right, aside) in [
        ([good.clone(), bad.clone()], 1, 2),
        ([bad.clone(), good.clone()], 2, 1),
    ] {
        for digest in [None, Some(&un.digest)] {
            let run = chain(&[&un, &an]).seeds(&seeds);
            let o = match digest {
                Some(d) => run.with(&["--digest", d]).go(),
                None => run.go(),
            };
            ends(&o, NOT_EVERYTHING);
            has_line(
                &out(&o),
                &format!(
                    "card 2: seed {aside}: seed {right} derives seat 3's xpub and is letter G's seed: set aside"
                ),
            );
            lacks(&all(&o), "checks nothing");
        }
    }
    let o = chain(&[&un, &an])
        .seeds(&[good])
        .with(&["--digest", &un.digest])
        .go();
    ends(&o, &uncompared(&["@0", "@1", "@2"]));
}

/// The hot seat of the other card: its parent's words (a letter no seat has)
/// and its child's record.
#[test]
fn verify_chain_hot_seat_of_another_card_compared() {
    let e = seed('E', NO_SEAT);
    let y = child(&e, 0);
    let yr = record_of(&y, &path(2, 0), NET);
    let (b, c) = (rec('B', 0, 0), rec('C', 1, 0));
    let e_words = words('E', NO_SEAT);
    let uh = upgraded(
        "wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),older(52560))))",
        [
            (&b, fp_bytes('B', 0)),
            (&c, fp_bytes('C', 1)),
            (&yr, y.master_fingerprint().to_bytes()),
        ],
        true,
        &[
            "--seat-map",
            "B,C,hot",
            "--hot-child",
            "E:24",
            "--hot",
            "@2",
            "--first-hot-child",
            "E",
            "--seeds",
            &e_words,
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--role",
            "alice=creator:B,E",
            "--role",
            "bob=heir:C",
        ],
    );
    let mut v = s(&[
        "--addendum-to",
        &uh.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@3))"]),
        "--word1",
        &format!("@3={}", word1('D', 3)),
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('D', 3, 0)]);
    v.extend(roles(&[
        "alice=creator:B,E",
        "bob=heir:C",
        "dan=cosigner:D",
    ]));
    let ah = create(&v);
    // Right: compared with UH, and no line says it was not checked.
    let o = chain(&[&ah, &uh])
        .seeds(std::slice::from_ref(&e_words))
        .go();
    ends(&o, FIRST_NOTHING);
    lacks(&all(&o), "not checked here");
    ends(
        &chain(&[&ah, &uh]).keys(std::slice::from_ref(&yr)).go(),
        FIRST_NOTHING,
    );
    ends(
        &chain(&[&ah, &uh]).seeds(&[words('B', 0), e_words]).go(),
        &uncompared(&["@3", "@1 of card 2"]),
    );
    // Wrong.
    let head = yr.split_once(']').expect("a record").0;
    let k = [format!("{head}]{}", xpub_of(&rec('K', 2, 0)))];
    refused_as_alone(&chain(&[&ah, &uh]).keys(&k), 2, &chain(&[&uh]).keys(&k));
    let e = [other_words('E', 1)];
    refused_as_alone(&chain(&[&ah, &uh]).seeds(&e), 2, &chain(&[&uh]).seeds(&e));
    let o = chain(&[&ah, &uh])
        .seeds(&[words('B', 0), other_words('E', 1)])
        .go();
    let r = refusal(&o);
    assert!(r.starts_with("card 2: seed 2 (letter E, "), "{r}");
}

/// Three cards: the refusal names the card that keys the seat, in the order
/// the cards are given.
#[test]
fn verify_chain_of_three_wrong_key_refused_as_alone() {
    let (uk, ak, ak2) = three();
    let c = [wrong('C', 1, 0)];
    let f = [wrong('F', 2, 0)];
    let b = [wrong('B', 0, 0)];
    let g = [wrong('G', 3, 0)];
    for (cards, k, n) in [
        ([&ak, &ak2, &uk], &c, 2),
        ([&ak, &uk, &ak2], &c, 2),
        ([&ak, &ak2, &uk], &f, 3),
        ([&ak2, &uk, &ak], &b, 2),
        ([&ak2, &ak, &uk], &b, 2),
        ([&uk, &ak2, &ak], &g, 2),
    ] {
        refused_as_alone(&chain(&cards).keys(k), n, &chain(&[cards[n - 1]]).keys(k));
    }
    let seeds = [other_words('F', 2)];
    refused_as_alone(
        &chain(&[&ak, &ak2, &uk]).seeds(&seeds),
        3,
        &chain(&[&uk]).seeds(&seeds),
    );
    ends(
        &chain(&[&ak, &ak2, &uk]).keys(&[rec('F', 2, 0)]).go(),
        FIRST_NOTHING,
    );
}

/// A right key or seed at a seat only the other card uses compares nothing
/// with the first card, which the addendum link does not prove: another
/// addendum of the same set passes too, another set's card does not.
#[test]
fn verify_chain_only_another_card_compared_names_the_first() {
    let (uk, ak, _) = three();
    let mut v = swap(a_args(&uk, &[]), &key('G', 3, 0), &key('H', 3, 0));
    v = swap(
        v,
        &format!("@3={}", word1('G', 3)),
        &format!("@3={}", word1('H', 3)),
    );
    let other = create(&swap(v, "dan=cosigner:G", "dan=cosigner:H"));
    assert_ne!(other.digest, ak.digest);
    let k = [rec('C', 1, 0)];
    let p = [plate(&uk, 'C', 1, &k[0])];
    for first in [&ak, &other] {
        ends(&chain(&[first, &uk]).keys(&k).go(), FIRST_NOTHING);
        ends(&chain(&[first, &uk]).keys(&p).go(), FIRST_NOTHING);
        ends(
            &chain(&[first, &uk]).seeds(&[words('C', 1)]).go(),
            FIRST_NOTHING,
        );
    }
    ends(
        &chain(&[&uk, &ak]).keys(&[rec('G', 3, 0)]).go(),
        FIRST_NOTHING,
    );
    // The advised flag tells the two apart.
    let digest = ["--digest", &ak.digest];
    ends(
        &chain(&[&ak, &uk]).keys(&k).with(&digest).go(),
        &uncompared(&["@0", "@3", "@2 of card 2"]),
    );
    refusal(&chain(&[&other, &uk]).keys(&k).with(&digest).go());
    // Another set's card is not linked.
    code(&chain(&[&x(), &uk]).keys(&k).go(), 2);
    // A key of the first card beside it.
    ends(
        &chain(&[&ak, &uk])
            .keys(&[rec('B', 0, 0), rec('C', 1, 0)])
            .go(),
        &uncompared(&["@3", "@2 of card 2"]),
    );
}

/// UK's successor with seed `l` in place of F at @2.
fn successor(uk: &Made, l: char) -> Made {
    let mut v = s(&[
        "--supersedes",
        &uk.value(),
        "--no-other-addenda",
        "--replace",
        "@2",
        "--word1",
        &format!("@2={}", word1(l, 2)),
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('C', 1, 0), key(l, 2, 1)]);
    let carol = format!("carol=cosigner:{l}");
    v.extend(roles(&["alice=creator:B", "bob=heir:C", &carol]));
    create(&v)
}

/// A successor names its predecessor by its digest, every byte of it: a
/// first card that is the predecessor of a compared card is that card. A
/// first card that is the successor is named by nothing.
#[test]
fn verify_chain_first_card_named_by_digest_passes() {
    let uk = uk();
    let (sk, sj) = (successor(&uk, 'H'), successor(&uk, 'J'));
    ends(
        &chain(&[&uk, &sk]).keys(&[rec('H', 2, 1)]).go(),
        &uncompared(&["@0", "@1", "@2"]),
    );
    for first in [&sk, &sj] {
        ends(
            &chain(&[first, &uk]).keys(&[rec('F', 2, 0)]).go(),
            FIRST_NOTHING,
        );
    }
}

/// A key or seed at a seat no shape of the one card uses.
#[test]
fn verify_card_only_key_at_an_unused_seat_compares_nothing() {
    let (uk, ak, _) = three();
    let unused = "seat @1: in no shape of this card, which needs no key there; check this seat's seed or plate with a card that uses it";
    for k in [rec('C', 1, 0), wrong('C', 1, 0)] {
        let o = chain(&[&ak]).keys(&[k]).go();
        ends(&o, ONE_NOTHING);
        has_line(&out(&o), unused);
        has_line(&out(&o), "record 1 → seat @1");
    }
    for w in [words('C', 1), other_words('C', 1)] {
        let o = chain(&[&ak]).seeds(&[w]).go();
        ends(&o, ONE_NOTHING);
        has_line(&out(&o), unused);
    }
    // Beside a key that is compared.
    let o = chain(&[&ak]).keys(&[rec('B', 0, 0), rec('C', 1, 0)]).go();
    ends(&o, NOT_EVERYTHING);
    has_line(&out(&o), unused);
    // A seed and a record of the unused seat agree with each other, and with
    // nothing on the card.
    let named = "seat @1: in no shape of any card given, so record 1 checks nothing";
    let o = chain(&[&ak])
        .seeds(&[words('C', 1)])
        .keys(&[rec('C', 1, 0)])
        .go();
    ends(&o, ONE_NOTHING);
    has_line(&out(&o), named);
    has_line(&out(&o), &named.replace("record", "seed"));
    // At no seat's path.
    let stray = [rec('G', 7, 0)];
    let named = format!("record at {}: no seat of this card", path(7, 0));
    let o = chain(&[&uk]).keys(&stray).go();
    ends(&o, ONE_NOTHING);
    has_line(&out(&o), &named);
    let o = chain(&[&uk, &ak]).keys(&stray).go();
    ends(&o, SEVERAL_NOTHING);
    has_line(&out(&o), &named);
}

/// The line of a seat no shape of the first card uses sends the holder to a
/// card that uses it only where no value for the seat was compared with one.
#[test]
fn verify_unused_seat_line_without_advice_once_compared() {
    let (uk, ak, _) = three();
    let (un, an) = no_fingerprints();
    let line = |o: &Output, i: u8, advised: bool| {
        let want = format!("seat @{i}: {UNUSED}{}", if advised { ADVICE } else { "" });
        code(o, 0);
        has_line(&out(o), &want);
    };
    // C's seat @1 by each kind of value; F's seat @2, given nothing.
    let c = rec('C', 1, 0);
    let two = [&ak, &uk];
    for run in [
        chain(&two).keys(&[c.clone()]),
        chain(&two).keys(&[format!("@1={c}")]),
        chain(&two).keys(&[plate(&uk, 'C', 1, &c)]),
        chain(&[&an, &un]).seeds(&[words('C', 1)]),
        chain(&[&an, &un]).seeds(&[ms1(&seed('C', 1))]),
    ] {
        let o = run.go();
        line(&o, 1, false);
        line(&o, 2, true);
    }
    // The card that uses it not given.
    line(&chain(&[&ak]).keys(&[c.clone()]).go(), 1, true);
    // By a seat check of the other card.
    let n = n();
    let a = a(&n);
    let keys = [
        rec('B', 0, 0),
        rec('C', 1, 0),
        rec('F', 2, 0),
        rec('G', 3, 0),
    ];
    let checks = |seats: &[(&Made, u8)]| -> Vec<String> {
        seats
            .iter()
            .flat_map(|&(m, i)| ["--seat-check".to_owned(), sheet_value(m, i)])
            .collect()
    };
    let own = checks(&[(&a, 0), (&a, 3)]);
    let both = [own.clone(), checks(&[(&n, 1)])].concat();
    let o = chain(&[&a, &n]).keys(&keys).vals(&both).go();
    line(&o, 1, false);
    line(&o, 2, false);
    // Nothing compares it.
    let o = chain(&[&a, &n]).keys(&keys).vals(&own).go();
    line(&o, 1, true);
    line(&o, 2, true);
    // The hot seat, by the child's parent.
    let (hs, ahs) = hot_chain(true);
    let e = [words('B', 0), words('C', 3), words('E', NO_SEAT)];
    let o = chain(&[&ahs, &hs]).seeds(&e).go();
    line(&o, 2, false);
    line(&o, 1, true);
    // Another key at the seat number: the successor's round.
    let sk = successor(&uk, 'H');
    let o = chain(&[&ak, &sk]).keys(&[rec('H', 2, 1)]).go();
    line(&o, 2, true);
}

/// A key at a seat only a card without its xpub uses, or at a seat no shape
/// of any card given uses: a line names it.
#[test]
fn verify_chain_key_no_given_card_keys_compares_nothing() {
    let uk = uk();
    let (k, kn) = (keyless_addendum(&uk, true), keyless_addendum(&uk, false));
    let line = |c: &Made, i: u8, what: &str| {
        format!(
            "seat @{i}: in no shape of this card, and card {} carries no key for it, so {what} checks nothing",
            c.digest
        )
    };
    for c in [&k, &kn] {
        for r in [rec('G', 3, 0), wrong('G', 3, 0)] {
            let o = chain(&[&uk, c]).keys(std::slice::from_ref(&r)).go();
            ends(&o, SEVERAL_NOTHING);
            has_line(&out(&o), &line(c, 3, "record 1"));
            let p = plate(c, 'G', 3, &r);
            let o = chain(&[&uk, c]).keys(&[p]).go();
            ends(&o, SEVERAL_NOTHING);
            has_line(&out(&o), &line(c, 3, "plate 1"));
        }
        let both = [rec('G', 3, 0), rec('J', 4, 0)];
        let o = chain(&[&uk, c]).keys(&both).go();
        ends(&o, SEVERAL_NOTHING);
        has_line(&out(&o), &line(c, 3, "record 1"));
        has_line(&out(&o), &line(c, 4, "record 2"));
        // Beside a key that is compared.
        let o = chain(&[&uk, c])
            .keys(&[rec('B', 0, 0), rec('G', 3, 0)])
            .go();
        ends(&o, NOT_EVERYTHING);
        has_line(&out(&o), &line(c, 3, "record 2"));
        lacks(&out(&o), "record 1 checks nothing");
    }
    // Without fingerprints a seed there is compared with nothing either.
    for w in [words('G', 3), other_words('G', 3)] {
        let o = chain(&[&uk, &kn]).seeds(&[w]).go();
        ends(&o, SEVERAL_NOTHING);
        has_line(&out(&o), &line(&kn, 3, "seed 1"));
    }
    // With them its fingerprint is the card's.
    let o = chain(&[&uk, &k]).seeds(&[words('G', 3)]).go();
    ends(&o, FIRST_NOTHING);
    // A retired card's seat that no shape of a card given uses: F's round-0
    // seat @2 of the addendum, with the successor.
    let (_, ak, _) = three();
    let sk = successor(&uk, 'H');
    let o = chain(&[&sk, &ak]).keys(&[rec('F', 2, 0)]).go();
    ends(&o, SEVERAL_NOTHING);
    has_line(
        &out(&o),
        "seat @2: in no shape of any card given, so record 1 checks nothing",
    );
}

/// A `--seat-check` value naming a seat no shape of the first card uses, which
/// a record fills there, checks nothing: the run never ends bare.
#[test]
fn verify_chain_seat_check_at_an_unused_filled_seat_checks_nothing() {
    let (uk, ak, value) = keyed_chain();
    let digits = value.split_once('=').expect("a value").1;
    let unused = format!("{}:@1={digits}", ak.set_id);
    let o = chain(&[&ak, &uk])
        .keys(&[rec('C', 1, 0)])
        .with(&["--seat-check", &unused])
        .go();
    ends(&o, NOT_EVERYTHING);
    assert!(err(&o).contains("checks nothing"), "{}", all(&o));
}

/// A plate without an origin fingerprint at a seat only the other card has is
/// refused as that card alone refuses it.
#[test]
fn verify_chain_plate_without_fingerprint_refused_as_alone() {
    let (uk, ak, _) = three();
    let bare = |card: &Made, l: char, seat: u8| {
        [plate_of(&format!(
            "mk encode --xpub {} --origin-path \"{}\" --tie {}",
            xpub_of(&rec(l, seat, 0)),
            path(seat, 0),
            ties_of(card)[0],
        ))]
    };
    // A seat the first card does not have: nothing else reads the plate.
    let k = bare(&ak, 'G', 3);
    refused_as_alone(&chain(&[&uk, &ak]).keys(&k), 2, &chain(&[&ak]).keys(&k));
    let k = bare(&uk, 'C', 1);
    refused_as_alone(&chain(&[&ak, &uk]).keys(&k), 2, &chain(&[&uk]).keys(&k));
}

/// A key at no seat beside another card's `--seat-check` value that matches:
/// something was compared, and the stray key was not.
#[test]
fn verify_stray_key_beside_a_compared_seat_check() {
    let (uk, ak, value) = keyed_chain();
    for cards in [vec![&uk], vec![&ak, &uk]] {
        let o = chain(&cards)
            .keys(&[rec('G', 7, 0)])
            .with(&["--seat-check", &value])
            .go();
        ends(&o, NOT_EVERYTHING);
    }
}

/// An addendum given beside its parent's successor, without the parent: a
/// plate of the parent's set with the key a given card has for the seat is
/// right, so the run asks for the parent card, in both orders. Another key's plate
/// keeps the refusal it had.
#[test]
fn verify_plate_of_a_parent_not_given_asks_for_the_parent() {
    let asks = |o: &Output, lead: &str| {
        code(o, 2);
        lacks(&all(o), "re-mint");
        has_line(
            &err(o),
            &format!(
                "mr: {lead}no plate names this addendum's wallets: the plates were made for the parent card; give the parent card with --card, and with --keys the mk1 plate of each new seat as well, your own new seat's too, and no record of a seat whose plate you give: the older plates name the older card"
            ),
        );
    };
    let (uk, ak, _) = three();
    let sk = successor(&uk, 'H');
    let right = |l: char, i: u8| plate(&uk, l, i, &rec(l, i, 0));
    for (l, i) in [('B', 0), ('C', 1)] {
        let k = [right(l, i)];
        for (cards, lead) in [([&ak, &sk], ""), ([&sk, &ak], "card 2: ")] {
            asks(&chain(&cards).keys(&k).go(), lead);
            // As advised.
            let o = chain(&[cards[0], cards[1], &uk]).keys(&k).go();
            code(&o, 0);
        }
    }
    // Beside another key's plate the wrong key is named, by its seat.
    let bad = plate(&uk, 'C', 1, &wrong('C', 1, 0));
    let both = [right('B', 0), bad.clone()];
    const OTHERS_PLATE: &str = "most likely another wallet's plate";
    let derives = |r: &str, k: usize| {
        assert!(
            r.contains(&format!(
                "seat 1: the card carries its xpub and plate {k} derives another"
            )),
            "{r}"
        );
    };
    derives(&refusal(&chain(&[&sk, &ak]).keys(&both).go()), 2);
    // Another key's plate, with the seat's fingerprint and with its own.
    let foreign = plate(&uk, 'K', 1, &foreign());
    for k in [bad, foreign.clone()] {
        for cards in [[&ak, &sk], [&sk, &ak]] {
            let r = refusal(&chain(&cards).keys(std::slice::from_ref(&k)).go());
            derives(&r, 1);
        }
    }
    // The right key's plate without an origin fingerprint is refused for that
    // where the cards declare fingerprints, as before; the parent is asked
    // for where they do not.
    let bare = |p: &Made, l: char, i: u8| {
        plate_of(&format!(
            "mk encode --xpub {} --origin-path \"{}\" --tie {}",
            xpub_of(&rec(l, i, 0)),
            path(i, 0),
            ties_of(p)[0],
        ))
    };
    for i in [0, 1] {
        let k = [bare(&uk, ['B', 'C'][usize::from(i)], i)];
        for cards in [[&ak, &sk], [&sk, &ak]] {
            let r = refusal(&chain(&cards).keys(&k).go());
            assert!(r.contains("plate 1 carries no origin fingerprint"), "{r}");
        }
    }
    let (un, an) = no_fingerprints();
    let next = keyless_successor(&un, false);
    let k = [bare(&un, 'B', 0)];
    asks(&chain(&[&an, &next]).keys(&k).go(), "");
    // The successor first: it has no key for its other seats, which it asks
    // for before the plates' names are judged.
    let wants_keys = |o: &Output| {
        code(o, 2);
        assert!(
            err(o).contains(": no seed and no plate given"),
            "{}",
            all(o)
        );
    };
    wants_keys(&chain(&[&next, &an]).keys(&k).go());
    // Cards without xpubs that declare fingerprints: the plate's is the
    // seat's, or it is not.
    let (a, next) = (keyless_addendum(&uk, true), keyless_successor(&uk, true));
    let k = [right('C', 1)];
    wants_keys(&chain(&[&a, &next]).keys(&k).go());
    wants_keys(&chain(&[&next, &a]).keys(&k).go());
    let r = refusal(&chain(&[&next, &a]).keys(&[foreign]).go());
    assert!(r.contains(OTHERS_PLATE), "{r}");
}

/// The same run given the parent's plate and the successor's plate of one
/// seat, both right: the parent's is surplus beside a plate of a card given,
/// so nothing is asked for and the run passes, in both orders.
#[test]
fn verify_parents_plate_beside_a_given_plate_is_surplus() {
    let (uk, ak, _) = three();
    let sk = successor(&uk, 'H');
    let keys = [
        plate(&uk, 'C', 1, &rec('C', 1, 0)),
        plate(&sk, 'C', 1, &rec('C', 1, 0)),
    ];
    for cards in [[&ak, &sk], [&sk, &ak]] {
        let o = chain(&cards).keys(&keys).go();
        code(&o, 2);
        assert!(
            err(&o).contains(
                "plate 1 and plate 2 carry the same key: the same key is given twice; drop one"
            ),
            "{}",
            all(&o)
        );
        // The parent's own, dropped: the other plate stands for the key.
        code(&chain(&cards).keys(&keys[1..]).go(), 0);
    }
}

/// Right keys of the whole chain, each bound `@i=` to the first card's seats.
#[test]
fn verify_chain_bound_right_keys_pass() {
    let (uk, ak, _) = three();
    let keys = [
        key('B', 0, 0),
        key('C', 1, 0),
        key('F', 2, 0),
        key('G', 3, 0),
    ];
    ends(&chain(&[&ak, &uk]).keys(&keys).go(), "verify: passed");
}

/// Two shared-path seats, both keyed, one bound to the other's key, every seat
/// of the card filled: behind other cards too the binding is named.
#[test]
fn verify_chain_swapped_binding_refused_as_alone() {
    let p = {
        use md_codec::origin_path::PathDeclPaths;
        use mr_codec::corpus_m6 as c6;
        let template = "wsh(multi(2,@0,@1,@2))";
        let mut decl = mr_codec::card::convention_path_decl(3, None, NET).expect("the convention");
        if let PathDeclPaths::Divergent(p) = &mut decl.paths {
            p[0] = p[1].clone();
        }
        let mut d = c6::with_decl(&c6::raw_keyless(template), decl);
        let at_one = record_of(&seed('B', 0), &path(1, 0), NET);
        let all = [at_one, rec('C', 1, 0), rec('F', 2, 0)];
        d.tlv.pubkeys = Some((0u8..).zip(all.iter().map(|r| account_key(r))).collect());
        let letters = crate::fj1_common::letter_values(&['B', 'C', 'F']);
        let mut h = Fx::new(template).header(&d, &letters);
        h.path_convention = false;
        h.room = 0;
        let strings = mr_codec::chunked::encode_card_shapes(&h, &[d], NET).expect("writes");
        made(&mr_codec::chunked::decode_strings(&strings, NET).expect("decodes"))
    };
    let cards = behind_an_addendum(&p, false);
    let cards: Vec<&Made> = cards.iter().collect();
    let b = record_of(&seed('B', 0), &path(1, 0), NET);
    let keys = [format!("@1={b}"), rec('C', 1, 0), rec('F', 2, 0)];
    let want = refusal(&chain(&[&p]).keys(&keys).go());
    assert_eq!(
        refusal(&chain(&cards).keys(&keys).go()),
        format!("card {}: {want}", cards.len())
    );
}

/// The first card is named through two successor links.
#[test]
fn verify_chain_first_card_named_through_two_successors() {
    let uk = uk();
    let sk = successor(&uk, 'H');
    let mut v = s(&[
        "--supersedes",
        &sk.value(),
        "--card",
        &uk.value(),
        "--no-other-retired-cards",
        "--no-other-addenda",
        "--replace",
        "@2",
        "--word1",
        &format!("@2={}", word1('J', 2)),
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('C', 1, 0), key('J', 2, 2)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:J",
    ]));
    let sj = create(&v);
    ends(
        &chain(&[&uk, &sk, &sj]).keys(&[rec('J', 2, 2)]).go(),
        &uncompared(&["@0", "@1", "@2"]),
    );
}

/// A warning of the comparison with another card is printed, led by that
/// card's place, as its set-aside lines are.
#[test]
fn verify_chain_warning_at_another_card_led_by_its_place() {
    let (hs, ahs) = hot_chain(true);
    let warned = |o: &Output, lead: &str| -> Vec<String> {
        let lead = format!("warning: {lead}seed 1 has letter E but its child 24/0 has letter ");
        err(o)
            .lines()
            .filter_map(|l| l.strip_prefix(&lead).map(str::to_owned))
            .collect()
    };
    let e = [words('E', 9)];
    let want = warned(&chain(&[&hs]).seeds(&e).go(), "");
    assert_eq!(want.len(), 1, "{want:?}");
    let o = chain(&[&ahs, &hs]).seeds(&e).go();
    assert_eq!(warned(&o, "card 2: "), want, "{}", all(&o));
}

/// An ms1 plate for another card's seat, whose words in another list have
/// the fingerprint that card declares: refused with the card's own hint.
#[test]
fn verify_chain_plate_in_another_word_list_refused_as_alone() {
    let c = seed('C', 1);
    let french = c
        .in_language(mr_codec::seeds::SeedLanguage::French)
        .expect("the French reading");
    let p = partly_keyed_with(&french, false, true);
    let cards = behind_an_addendum(&p, true);
    let cards: Vec<&Made> = cards.iter().collect();
    let plate = [ms1(&c)];
    let alone = chain(&[&p]).seeds(&plate);
    let r = refusal(&alone.go());
    assert!(r.contains("French"), "{r}");
    refused_as_alone(&chain(&cards).seeds(&plate), cards.len(), &alone);
    // The flags the hint names, beside the first card's own records.
    let o = chain(&cards)
        .seeds(&plate)
        .keys(&[rec('G', 3, 0), rec('J', 4, 0)])
        .with(&["--seed-language", "1=french", "--accept-seed-language", "1"])
        .go();
    code(&o, 0);
    lacks(&all(&o), "not checked here");
}

/// A key bound at a keyed seat that the card's key differs from is named
/// before a missing seat by `verify` alone: `member` and `address` name the
/// missing seat, as they did.
#[test]
fn verify_wrong_bound_key_before_a_missing_seat_is_verify_alone() {
    let p = partly_keyed(true, false);
    let k = [format!("@1={}", wrong('C', 1, 0))];
    let r = refusal(&chain(&[&p]).keys(&k).go());
    assert!(
        r.starts_with("seat 1: the card carries its xpub and "),
        "{r}"
    );
    for (verb, more) in [
        ("member", &["--epoch", "0", "--slot", "0"][..]),
        (
            "address",
            &["--epoch", "0", "--slot", "0", "--index", "0"][..],
        ),
    ] {
        let o = Cmd::new(verb).card(&p).net().keys(&k).with(more).tip().go();
        code(&o, 2);
        assert!(
            err(&o).contains("mr: seat @2, letter F: no seed and no plate given"),
            "{verb}: {}",
            all(&o)
        );
    }
}

/// A first card without xpubs whose seats the given keys fill ends as
/// before; a wrong key of the other card's seat is refused beside them.
#[test]
fn verify_chain_keyless_first_card_ends_as_before() {
    let uk = uk();
    let k = keyless_addendum(&uk, true);
    let own = vec![rec('G', 3, 0), rec('J', 4, 0)];
    let last = |keys: &[String]| {
        let o = chain(&[&k, &uk]).keys(keys).go();
        code(&o, 0);
        out(&o).lines().last().expect("a last line").to_owned()
    };
    let want = last(&own);
    assert!(
        want.starts_with("verify: passed, but seats @3, @4 are only filled: "),
        "{want}"
    );
    let with = |r: String| [own.clone(), vec![r]].concat();
    assert_eq!(last(&with(rec('C', 1, 0))), want);
    let r = refusal(&chain(&[&k, &uk]).keys(&with(wrong('C', 1, 0))).go());
    assert!(
        r.starts_with("card 2: seat 1: the card carries its xpub and record 3 derives another"),
        "{r}"
    );
    let n = n();
    let a = a(&n);
    let o = chain(&[&a, &n])
        .seeds(&[words('B', 0), words('G', 3), words('C', 1)])
        .go();
    ends(&o, &uncompared(&["@2 of card 2"]));
}

#[test]
fn address_addendum_does_not_use_parent_only_record() {
    // a_args fixes the addendum at multi(2,@0,@3). Parent seat @1 is absent.
    let (parent, addendum, _) = three();
    let address = Cmd::new("address")
        .card(&addendum)
        .net()
        .flag_card(&parent)
        .seeds(&[words('B', 0), words('G', 3)])
        .with(&["--kits-updated", &addendum.digest])
        .with(&["--epoch", "0", "--slot", "0", "--index", "0"])
        .tip();
    let alone = address.go();
    code(&alone, 0);
    let receive = |o: &Output| {
        out(o)
            .lines()
            .filter(|line| line.starts_with("address (receive, index 0,"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let lines = receive(&alone);
    assert_eq!(lines.len(), 1, "one receive address");
    for key in [rec('C', 1, 0), wrong('C', 1, 0)] {
        let supplied = Cmd(address.0.clone()).keys(&[key]).go();
        code(&supplied, 0);
        assert_eq!(receive(&supplied), lines);
    }
}

#[test]
fn parent_only_key_warning_identifies_position_without_echo() {
    let (parent, addendum, _) = three();
    for verb in ["address", "member"] {
        let mut c = Cmd::new(verb)
            .card(&addendum)
            .net()
            .flag_card(&parent)
            .seeds(&[words('B', 0), words('G', 3)])
            .with(&[
                "--kits-updated",
                &addendum.digest,
                "--epoch",
                "0",
                "--slot",
                "0",
            ])
            .tip();
        if verb == "address" {
            c = c.with(&["--index", "0"]);
        }
        let base = c.go();
        code(&base, 0);
        assert!(!err(&base).contains("was not checked"));
        let bad = wrong('C', 1, 0);
        let supplied = c.keys(std::slice::from_ref(&bad)).go();
        code(&supplied, 0);
        if verb == "address" {
            assert_eq!(out(&base), out(&supplied));
        }
        let message = err(&supplied);
        let expected = format!(
            "record 1: no seat used by this {verb} takes this key, so it was not checked. Run `mr verify` with the card that uses it and this key."
        );
        assert_eq!(message.matches(&expected).count(), 1, "{verb}");
        assert!(!message.contains(&bad));
    }
}
