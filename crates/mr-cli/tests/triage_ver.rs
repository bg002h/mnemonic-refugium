//! FIX_mra1205_verify (errata E110): `verify --against` names the seats whose
//! xpub only this card carries (ver-1), and `--seat-lines` refuses `--seat-check` (ver-2).
use crate::m11_common;
use crate::m12_common;
use m11_common::*;
use m12_common::OH;

#[test]
fn tv1_against_keyed_mr1_keyless_md1_is_qualified() {
    let fp_only = Fx::new(OH);
    let keyed = Fx::new(OH).fully_keyed();
    let md1 = |fx: &Fx| fx.card().md1_00().unwrap().strings.join(" ");
    let mut bad = vec![];
    for (name, card, against) in [
        ("mr1 keyed, md1 fp-only", &keyed, &fp_only),
        ("mr1 fp-only, md1 keyed", &fp_only, &keyed),
    ] {
        let o = mr(&args(
            "verify",
            &card.strings(),
            &["--network", "testnet", "--against", &md1(against)],
        ));
        let (so, se) = (out(&o), err(&o));
        eprintln!(
            "== {name}: code {:?}\nSTDOUT:\n{so}\nSTDERR:\n{se}",
            o.status.code()
        );
        assert_eq!(o.status.code(), Some(0));
        let all = format!("{so}\n{se}");
        if !all.contains("passed, but") {
            bad.push(name);
        }
    }
    assert!(bad.is_empty(), "bare pass: {bad:?}");
    // GRADE ver-1 exact text, orientation A (mr1 keyed, md1 fingerprint-only).
    let o = mr(&args(
        "verify",
        &keyed.strings(),
        &["--network", "testnet", "--against", &md1(&fp_only)],
    ));
    let so = out(&o);
    assert_eq!(
        so.lines().last().unwrap(),
        "verify: passed, but the md1 card was compared at seats @0 and @1 by fingerprint only: this card's xpubs there are not checked, since the md1 card carries none; compare those seats' seat checks with their holders'",
        "{so}"
    );
    // Orientation B keeps its text.
    let o = mr(&args(
        "verify",
        &fp_only.strings(),
        &["--network", "testnet", "--against", &md1(&keyed)],
    ));
    let so = out(&o);
    assert_eq!(
        so.lines().last().unwrap(),
        "verify: passed, but the md1 card was compared at seats @0 and @1 by fingerprint only: the md1 card's xpubs there are not checked, since this card carries none; compare those seats' seat checks with their holders'",
        "{so}"
    );
}

fn line_of(fx: &Fx, i: u8) -> String {
    let seed = fx.owners[usize::from(i)].seed().expect("seed");
    mr_codec::seatkey::line_text(
        i,
        &format!("letter {}", mr_codec::header::letter_char(i)),
        &format!("m/{}", fx.path(i)),
        &fx.xpub(i),
        Some(seed.master_fingerprint()),
    )
}

#[test]
fn tv2_seat_lines_seat_check_is_refused() {
    let fx = Fx::new(OH);
    // a seat-check value that is certainly wrong for any seat
    let bogus = "@1=sc:0000-0000-0000-0000-0000-0000-0000-0000";
    let base = ["verify", "--network", "testnet", "--seeds"];
    let seeds = fx.ms1(1);
    let lines = line_of(&fx, 1);
    let o_plain = mr(&[
        base[0],
        base[1],
        base[2],
        base[3],
        &seeds,
        "--seat-lines",
        &lines,
    ]);
    let o_sc = mr(&[
        base[0],
        base[1],
        base[2],
        base[3],
        &seeds,
        "--seat-lines",
        &lines,
        "--seat-check",
        bogus,
    ]);
    eprintln!(
        "plain {:?} | with bogus seat-check {:?}\n{}{}",
        o_plain.status.code(),
        o_sc.status.code(),
        out(&o_sc),
        err(&o_sc)
    );
    assert_eq!(o_plain.status.code(), Some(0));
    assert_ne!(
        o_sc.status.code(),
        Some(0),
        "bogus --seat-check accepted with exit 0"
    );
    assert_eq!(o_sc.status.code(), Some(64), "usage (E105)");
    assert_eq!(
        err(&o_sc).trim_end(),
        "mr: `--seat-lines` reads no card: give it with `--seeds` alone"
    );
    assert_eq!(out(&o_sc), "", "refused before any output");
}

#[test]
fn rv_against_seed_tied_seat_is_not_named() {
    let fp_only = Fx::new(OH);
    let keyed = Fx::new(OH).fully_keyed();
    let md1 = fp_only.card().md1_00().unwrap().strings.join(" ");
    let o = mr(&args(
        "verify",
        &keyed.strings(),
        &[
            "--network",
            "testnet",
            "--seeds",
            &keyed.ms1(1),
            "--against",
            &md1,
        ],
    ));
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(
        out(&o).lines().last().unwrap(),
        "verify: passed, but the md1 card was compared at seat @0 by fingerprint only: this card's xpub there is not checked, since the md1 card carries none; compare that seat's seat check with its holder's"
    );
    let o = mr(&args(
        "verify",
        &keyed.strings(),
        &[
            "--network",
            "testnet",
            "--seeds",
            &keyed.ms1(0),
            &keyed.ms1(1),
            "--against",
            &md1,
        ],
    ));
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(out(&o).lines().last().unwrap(), "verify: passed");
}
