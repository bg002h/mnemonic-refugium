//! Spec PR 49 ("Journeys round 5 spec items, errata E55", item (7)) in the
//! library: the stub-mismatch remedy counts its plates, "to use it" when
//! the refusal names one plate, "to use them" for two (§2, journeys r5 J4
//! N2), in `member`, `create` and `upgrade`, whose remedy is its own text.
//! Each test is one TRACE row (its name is the row's).

use mr_codec::Error;
use mr_codec::corpus_m10a::{KeySpec, SeatCase, SeedSpec};
use mr_codec::plates::{self, SeatVerb, check_stubs};

/// A 2-of-3 template; its seeds are public test seeds.
const M3: &str = "wsh(multi(2,@0,@1,@2))";

/// The plates of seats 0, 1 and 2, those in `bad` carrying a stub that is
/// not the card's; with the card's stub.
fn keys(bad: &[u8]) -> (Vec<mr_codec::plates::KeyInput>, [u8; 4]) {
    let mut case = SeatCase::new(
        M3,
        vec![
            SeedSpec::tag(0, "a"),
            SeedSpec::tag(1, "b"),
            SeedSpec::tag(2, "c"),
        ],
        SeatVerb::Member,
    );
    case.keys = (0..3u8)
        .map(|i| {
            if bad.contains(&i) {
                KeySpec {
                    stub: Some([1, 2, 3, i]),
                    ..KeySpec::plate(i)
                }
            } else {
                KeySpec::plate(i)
            }
        })
        .collect();
    let card = case.card().unwrap();
    (
        case.key_inputs().unwrap(),
        plates::card_stub(&card.descriptor).unwrap(),
    )
}

/// The refusal's text in `verb` over the plates in `bad`.
fn refusal(verb: SeatVerb, bad: &[u8]) -> String {
    let (k, stub) = keys(bad);
    match check_stubs(stub, &k, verb, false, false) {
        Err(e @ Error::StubMismatch { .. }) => e.to_string(),
        other => panic!("{verb:?}: {other:?}"),
    }
}

/// §2 (spec PR 49 (7), journeys r5 J4 N2): a refusal naming one plate ends
/// its remedy "to use it", one naming two "to use them", in `member`,
/// `create` and `upgrade` (`upgrade` adding its funded witness).
#[test]
fn pr49_stub_remedy_counts_plates() {
    for (verb, name) in [
        (SeatVerb::Member, "mr member"),
        (SeatVerb::Create, "mr create"),
        (SeatVerb::Upgrade, "mr upgrade"),
    ] {
        let tail = if verb == SeatVerb::Upgrade {
            ", or confirm the keys with `--funded-address ADDRESS --index I`"
        } else {
            ""
        };
        let one = refusal(verb, &[1]);
        assert!(
            one.ends_with(&format!(
                "plate 2 carries 01020301: pass `--accept-stub-mismatch` to `{name}` to use it{tail}"
            )),
            "{one}"
        );
        let two = refusal(verb, &[1, 2]);
        assert!(
            two.ends_with(&format!(
                "plate 2 carries 01020301; plate 3 carries 01020302: pass `--accept-stub-mismatch` to `{name}` to use them{tail}"
            )),
            "{two}"
        );
    }
}
