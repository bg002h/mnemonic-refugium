//! Secret M/N batch B3 (secmn-mr-1): `mr-seed-read-as-echo-cli-verbs`
//! (architect R5, 2026-11-24): the "read as" line prints the words only when
//! reading them changed something.

use mr_codec::seeds::{SeedOptions, read_seeds};

const CANON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn first_print(input: &str) -> String {
    let set = read_seeds(&[input], &SeedOptions::default()).unwrap();
    set.prints[0].clone()
}

#[test]
fn mr_seed_read_as_echo_cli_verbs_as_given() {
    assert_eq!(first_print(CANON), "seed 1 read as English: as given");
    // Trimmed and with the spaces collapsed.
    let spaced = format!("  {}  ", CANON.replace(' ', "   "));
    assert_eq!(first_print(&spaced), "seed 1 read as English: as given");
}

#[test]
fn mr_seed_read_as_echo_cli_verbs_expanded() {
    // Four-letter prefixes expand to the list words: the words are printed.
    let prefixes = "aban aban aban aban aban aban aban aban aban aban aban abou";
    assert_eq!(
        first_print(prefixes),
        format!("seed 1 read as English: {CANON}")
    );
}
