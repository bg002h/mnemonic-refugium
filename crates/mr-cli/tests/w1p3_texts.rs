//! W1 phase 3 (`design/SPEC_mr_sitting.md` §15 ST-C-02, E79; plan
//! `design/PLAN_w1_sitting.md` S26): the passphrase line `create --root -`
//! prints for every root reads ST-C-02, never K16's text. The expected text
//! is a literal of the spec's row, never built by the code under test.

use mr_codec::Network;

use crate::m11_common::{code, err, out};
use crate::m13a_common::run_with_stdin;
use crate::root_fixtures;

/// ST-C-02 for root `n` (the spec's row, `<n>` filled in).
fn st_c_02(n: usize) -> String {
    format!(
        "if root {n} has a passphrase, it is your secret alone; no heir needs it (an heir needs only the passphrase their own seed was given, if any); with the root plate it spends every shape at once; keep it apart from every plate and every kit"
    )
}

/// K16, the shipped text ST-C-02 replaces.
const K16_TAIL: &str = "no heir needs it (heirs' plates carry no passphrase)";

#[test]
fn ms_create_root_passphrase_line_text() {
    // Fixture `fi6`'s J1: two `create --root -` runs, the root typed with no
    // passphrase and with one; the line is ST-C-02 in both, and K16's
    // sentence is in neither.
    for pass in ["", "pw"] {
        let mut j = root_fixtures::j1();
        j.keys_from_children(Network::Main, pass);
        let stdin = j.stdin(&[pass]);
        let o = run_with_stdin(&j.create_args("main", true), &stdin);
        code(&o, 0);
        let lines: Vec<String> = out(&o)
            .lines()
            .filter(|l| l.contains("it is your secret alone"))
            .map(str::to_owned)
            .collect();
        assert_eq!(lines, vec![st_c_02(1)], "passphrase {pass:?}:\n{}", out(&o));
        assert!(!out(&o).contains(K16_TAIL), "K16 printed on stdout");
        assert!(!err(&o).contains(K16_TAIL), "K16 printed on stderr");
    }
    // Two roots: one line each, root 1's and root 2's.
    let mut j = root_fixtures::j3b();
    j.keys_from_children(Network::Main, "");
    let stdin = j.stdin(&["", ""]);
    let o = run_with_stdin(&j.create_args("main", true), &stdin);
    code(&o, 0);
    let lines: Vec<String> = out(&o)
        .lines()
        .filter(|l| l.contains("it is your secret alone"))
        .map(str::to_owned)
        .collect();
    assert_eq!(lines, vec![st_c_02(1), st_c_02(2)], "{}", out(&o));
    assert!(!out(&o).contains(K16_TAIL), "K16 printed");
}
