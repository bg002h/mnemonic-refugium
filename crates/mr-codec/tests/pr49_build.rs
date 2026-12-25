//! Spec PR 49 (errata E55, item (7)) in the library: the refusal of key plates
//! that name another wallet names each plate, in `member`, `create` and
//! `upgrade`. Each test is one TRACE row (its name is the row's).

use mr_codec::Error;
use mr_codec::corpus_m10a::{KeySpec, SeatCase, SeedSpec};
use mr_codec::plates::SeatVerb;
use mr_codec::ties::tie_hex;

use crate::m10a_common::judged;

/// A 2-of-3 template; its seeds are public test seeds.
const M3: &str = "wsh(multi(2,@0,@1,@2))";

/// The refusal's text in `verb` over the plates of seats 0, 1 and 2, those in
/// `bad` naming a wallet that is not the keys', the others none; and the
/// keys' wallet.
fn refusal(verb: SeatVerb, bad: &[u8]) -> (String, String) {
    let mut case = SeatCase::new(
        M3,
        vec![
            SeedSpec::tag(0, "a"),
            SeedSpec::tag(1, "b"),
            SeedSpec::tag(2, "c"),
        ],
        verb,
    );
    case.keys = (0..3u8)
        .map(|i| KeySpec {
            tie: bad.contains(&i).then_some([1, 2, 3, i]),
            ..KeySpec::plate(i)
        })
        .collect();
    let (j, t) = judged(&case);
    match j.report(verb, &|_| true, false, false).refusal {
        Some(e @ Error::TieMismatch { .. }) => (e.to_string(), tie_hex(&t)),
        other => panic!("{verb:?}: {other:?}"),
    }
}

/// The refusal names every key plate of the shape and what each one names,
/// in `member`, `create` and `upgrade` (`upgrade` adding its funded witness).
#[test]
fn pr49_tie_mismatch_lists_each_plate() {
    for (verb, name) in [
        (SeatVerb::Member, "member"),
        (SeatVerb::Create, "create"),
        (SeatVerb::Upgrade, "upgrade"),
    ] {
        let tail = if verb == SeatVerb::Upgrade {
            "; or confirm the keys with --funded-address ADDRESS --index I."
        } else {
            "."
        };
        for (bad, plates) in [
            (
                &[1u8][..],
                "plate 1 names no wallet; plate 2 names 01020301; plate 3 names no wallet",
            ),
            (
                &[1, 2][..],
                "plate 1 names no wallet; plate 2 names 01020301; plate 3 names 01020302",
            ),
        ] {
            let (text, t) = refusal(verb, bad);
            assert_eq!(
                text,
                format!(
                    "key plates of another wallet may be among these: the keys make {t}, and no plate names it: {plates}. Do not make a plate again with {t}: it is the name of whatever these keys make, right or wrong. Compare each plate with the person who holds its seed. If you know that these keys belong together, pass --accept-tie-mismatch to mr {name}, and compare the first two addresses before you trust it{tail}"
                )
            );
        }
    }
}
