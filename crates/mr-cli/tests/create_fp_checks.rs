//! `mr create` refuses a master fingerprint that the seat's own key
//! disproves, and says the one that nothing in the run checks (errata
//! E150), as `mr upgrade` does (E135, `upgrade_fp_checks.rs`). Public
//! test seeds, testnet only.

use std::process::Output;

use crate::m11_common::{POINTER, all, code, has, lacks, mr, record_xpub, seeds_arg};
use crate::m13a_common::{Cr, OH, OH_SWAPPED, card_strings, minted};

/// A `create` run of the owner-heir `template`.
fn oh(template: &str) -> Cr {
    Cr::new(template).with(&["--delta-blocks", "52560"])
}

/// Typed `@j`'s record in `c`, written with fingerprint `f`.
fn says(c: &mut Cr, j: u32, f: &str) {
    let r = c.record(j);
    c.record_over.insert(j, format!("[{f}{}", &r[9..]));
}

/// The fingerprint that the card in `o` declares for stored seat `i`.
fn declared(o: &Output, i: u8) -> Option<String> {
    let card = minted(o, mr_codec::Network::Testnet);
    let fps = card.descriptor().tlv.fingerprints.as_ref()?;
    let (_, f) = fps.iter().find(|(k, _)| *k == i)?;
    Some(bitcoin::bip32::Fingerprint::from(*f).to_string())
}

/// The line of an unchecked fingerprint, `seat` as the run prints it.
fn unchecked(seat: &str, f: &str) -> String {
    format!(
        "seat {seat}: the key given for it says fingerprint {f}, and nothing in this run checks that: its holder's check below is the only check"
    )
}

#[test]
fn cfp_xpubs_own_fingerprint_refused() {
    // Typed in order, and out of order: typed @0 is stored seat @1 there.
    for (template, seat) in [(OH, "@0"), (OH_SWAPPED, "@1 (typed @0)")] {
        let mut c = oh(template);
        let r = c.record(0);
        let own = record_xpub(&r).fingerprint().to_string();
        let origin = &r[10..r.find(']').expect("an origin")];
        let path = format!("m/{}", origin.replace('h', "'"));
        says(&mut c, 0, &own);
        let o = c.run();
        code(&o, 2);
        has(
            &o,
            &format!(
                "mr: seat {seat}: this card would declare master fingerprint {own}, but that is the fingerprint of the seat's own xpub, which is not the master key: its path is {path}. A signer finds its key by the master fingerprint; {POINTER}"
            ),
        );
        lacks(&o, "card:");
        // A card that declares no fingerprint declares no wrong one.
        let consent = ["--accept-typed-letter", "@0", "--accept-typed-letter", "@1"];
        let o = c.with(&["--no-fingerprints"]).with(&consent).run();
        code(&o, 0);
        assert_eq!(declared(&o, 0), None);
        lacks(&o, "nothing in this run checks that");
    }
}

#[test]
fn cfp_unchecked_record_fingerprint_is_said() {
    let mut c = oh(OH);
    says(&mut c, 0, "deadbeef");
    let line = unchecked("0", "deadbeef");
    let o = c.run();
    code(&o, 0);
    assert_eq!(declared(&o, 0).as_deref(), Some("deadbeef"));
    let t = all(&o);
    let at = t.find(&line).unwrap_or_else(|| panic!("no line: {t}"));
    let letter = t
        .find("seat 0: letter A typed, not checked")
        .expect("the letter line");
    assert!(at < letter, "above the letter line: {t}");
    // The line says what is so: the holder's check refuses this card.
    let mut v = vec!["verify".to_owned()];
    v.extend(card_strings(&o));
    let a = seeds_arg(&[&c.owners[0]]);
    v.extend(["--network", "testnet", "--seeds", &a, "--keys"].map(str::to_owned));
    v.push(format!("@0={}", oh(OH).record(0)));
    let r = mr(&v);
    assert_ne!(r.status.code(), Some(0), "{}", all(&r));
    // With the seat's seed the seed decides, and the line is gone there; the
    // other seat, which no seed checks, keeps its own.
    let honest = oh(OH);
    let b: String = honest.record(1)[1..9].to_owned();
    let o = honest.seeds_of(&[0]).run();
    code(&o, 0);
    lacks(&o, "seat 0: the key given for it says");
    has(&o, &unchecked("1", &b));
    // `00000000` declares nothing to check: its own warning stands.
    let mut z = oh(OH).with(&["--accept-typed-letter", "@0"]);
    says(&mut z, 0, "00000000");
    let o = z.run();
    code(&o, 0);
    lacks(&o, "seat 0: the key given for it says");
}
