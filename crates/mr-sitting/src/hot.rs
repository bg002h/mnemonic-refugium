//! The phone wallet seed's search (spec §8.5); built at S18-S19.

use std::collections::BTreeSet;

use mr_codec::sitting::plan::Plan;

/// §8.5, E-SIT-43: the taken set as nibbles (`A` = 0 ... `P` = 15, the
/// type of `history::search_above`'s `taken`): the plan's `hot-taken`, the
/// letter of every plan `key <L>` block, and `read`, the letters read for
/// its `key ?` blocks.
pub fn taken(plan: &Plan, read: &[char]) -> BTreeSet<u8> {
    let nibble = |c: char| u8::try_from(u32::from(c) - u32::from('A')).expect("a letter A-P");
    let hot = plan.hot.iter().flat_map(|h| h.taken.iter().copied());
    let keys = plan.keys.iter().filter_map(|k| k.letter);
    hot.chain(keys)
        .chain(read.iter().copied())
        .map(nibble)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// §18.2 `ms_sit_hot_taken_read_letters`: plan-full (`hot-taken B,C,D`,
    /// `key ?` among its keys) with brought letter K read.
    #[test]
    fn ms_sit_hot_taken_read_letters() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plan-full.txt");
        let plan = mr_codec::sitting::plan::parse(&std::fs::read(path).expect("plan-full"))
            .expect("plan-full parses");
        let got = taken(&plan, &['K']);
        assert_eq!(got, BTreeSet::from([1u8, 2, 3, 10]));
    }
}
