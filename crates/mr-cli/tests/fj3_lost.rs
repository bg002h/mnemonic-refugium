//! Fold J slice J3 rows (TRACE section "Fold J, slice J3"; plan
//! `design/PLAN_build_fold-j3.md` §4.3).

#[allow(unused_imports)]
use crate::fj1_common::*;
#[allow(unused_imports)]
use crate::fj2_common::*;
#[allow(unused_imports)]
use crate::fj3_common::*;

/// TRACE `fj3_compute_openings_epoch0` (spec §5f *Paths*, "at **every
/// member (0, s), s each slot of the shape**"; plan decision D8: a codec
/// row, in mr-cli's tests because its fixture is a card `mr create`
/// makes): `lost::openings` of N's shape 1 for {@1} is the earliest
/// opening over `member_key_sets(0, s)` for every slot s of the shape (the
/// C path, `older(52560)`: now to old deposits), for {@0} it is now (the B
/// path), and for N's shape 0 and {@2} there is none (F alone signs no
/// path of `multi(2,@0,@1,@2)`).
#[test]
fn fj3_compute_openings_epoch0() {
    use mr_codec::lost::{At, Form, Rel, openings};
    use mr_codec::paths::Quorum;
    use std::collections::BTreeSet;
    let n = n();
    let card = n.card();
    let tip = mr_codec::eval::Tip { height: H, time: T };
    let set = |v: &[u8]| v.iter().copied().collect::<BTreeSet<u8>>();
    // N's shape 1 numbers its seats as the card does, so the oracle reads
    // `member_key_sets` as card seats.
    let shape = card.shape(1).expect("N's shape 1");
    assert_eq!(shape.seats(), vec![0, 1], "N's shape 1's mapping");
    let ev = shape.evaluator();
    // The oracle: each path of each member (0, s) that {@1} signs, with its
    // wait (its absolute locks' blocks from the tip) and whether it has a
    // relative lock; the earliest by (wait, relative, slot, path order).
    let mut found = Vec::new();
    for s in 0..ev.slot_count() {
        if !ev.member_valid(0, s) {
            continue;
        }
        for (i, (p, q)) in ev
            .member_key_sets(0, s)
            .expect("key sets")
            .into_iter()
            .enumerate()
        {
            let Quorum::Sets(sets) = &q else {
                panic!("N's shape 1: a quorum past the cap");
            };
            if !sets.iter().any(|x| x.is_subset(&set(&[1]))) {
                continue;
            }
            let wait = p
                .locks
                .iter()
                .filter(|l| l.kind.is_absolute())
                .map(|l| (l.value - H).max(0))
                .max()
                .unwrap_or(0);
            let relative = p.locks.iter().any(|l| !l.kind.is_absolute());
            found.push((wait, relative, s, i, p));
        }
    }
    found.sort_by_key(|(w, r, s, i, _)| (*w, *r, *s, *i));
    let (wait, _, slot, index, path) = found.into_iter().next().expect("a path {@1} signs");
    let o = openings(&card, 1, &set(&[1]), At::Zero, tip).expect("{@1}'s opening on shape 1");
    assert_eq!(o.form, Form::Relative(Rel::Blocks(52560)), "{o:?}");
    assert_eq!(
        (o.wait, o.epoch, o.slot, o.path_index),
        (wait, 0, slot, index),
        "{o:?}"
    );
    assert_eq!(o.path, path, "{o:?}");
    assert_eq!(o.signers, set(&[1]), "{o:?}");
    // {@0}: the B path, open now.
    let b = openings(&card, 1, &set(&[0]), At::Zero, tip).expect("{@0}'s opening on shape 1");
    assert_eq!((b.form, b.wait, b.epoch), (Form::Now, 0, 0), "{b:?}");
    assert_eq!(b.path.keys, set(&[0]), "{b:?}");
    assert_eq!(b.signers, set(&[0]), "{b:?}");
    // {@2} on shape 0: F alone signs no path.
    assert_eq!(openings(&card, 0, &set(&[2]), At::Zero, tip), None);
}

/// TRACE `fj3_at48_letters_alternatives` (spec §5f *AT48*, <letters>: "each
/// set's letters joined as a list", several sets of the fewest size "joined
/// by \" or \""; J3-PLAN-OPEN Q8, A; plan decision D8: a codec row; step
/// H). Mutations it kills: the joiner " or " changed, a set joined other
/// than by `seeds::and_list`, and `member`'s "any 2 of" form.
#[test]
fn fj3_at48_letters_alternatives() {
    use std::collections::BTreeSet;
    assert_eq!(
        mr_codec::lost_text::h_letters(
            &[BTreeSet::from([1u8, 2]), BTreeSet::from([1, 3])],
            &[1, 2, 3, 5]
        ),
        "C and D or C and F"
    );
    assert_eq!(
        mr_codec::lost_text::h_letters(
            &[BTreeSet::from([0u8, 1, 2]), BTreeSet::from([0, 1, 3])],
            &[1, 2, 3, 5]
        ),
        "B, C and D or B, C and F"
    );
}
