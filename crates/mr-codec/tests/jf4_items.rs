//! Journeys round 4 fix log (phase JF4, errata E54): the library rows of
//! the journeys round 4 fix list. Each batch appends its rows.

use mr_codec::Error;

#[test]
fn jf4_nit_seen_duplicate_row_has_a_next_step() {
    // J7 "also seen": a `--slots` row that repeats another gave "…so the
    // heir would scan it for nothing" and no next step.
    let e = Error::DuplicateRow {
        slot: 27,
        same_as: 14,
    }
    .to_string();
    assert!(
        e.ends_with(
            "so the heir would scan it for nothing: drop the row, or change it so that it differs from slot 14 (`--slots`)"
        ),
        "{e}"
    );
}

// ---- Minors review fold r1 --------------------------------------------------

#[test]
fn jf4_r1_n4_presets_are_none_and_classic_only() {
    // Review N4: the kit re-mint note names a typed preset (`--preset
    // classic`) and a one-slot card by `--preset none`; those are the only
    // presets, so no other name has a text to print. A third preset must
    // come with its note text: this row fails until it does.
    let names: Vec<&str> = mr_codec::rows::Preset::ALL
        .iter()
        .map(|p| p.name())
        .collect();
    assert_eq!(names, ["none", "classic"]);
}
