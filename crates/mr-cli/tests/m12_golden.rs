//! M12 golden texts: whole `mr export` runs (exit code, stdout, stderr)
//! over fixture cards. Every card is built from public test seeds; a seed
//! reaches `mr` only on its command line, which no snapshot records, and
//! `m11_golden_no_secret_in_snapshots` checks the `m12_golden` snapshots
//! too.

use crate::m11_common;
use crate::m12_common;

use m11_common::*;
use m12_common::*;
use std::process::Output;

/// A run as text: its exit code, stdout and stderr, line ends normalised.
fn run_text(o: &Output) -> String {
    format!(
        "exit: {}\n--- stdout\n{}--- stderr\n{}",
        o.status.code().map_or("none".into(), |c| c.to_string()),
        out(o).replace("\r\n", "\n"),
        err(o).replace("\r\n", "\n")
    )
}

#[test]
fn m12_golden_export_oh_plates() {
    insta::assert_snapshot!(
        "export_oh_plates",
        run_text(&export_plates(&Fx::new(OH), &[]))
    );
}

#[test]
fn m12_golden_export_oh_history() {
    insta::assert_snapshot!(
        "export_oh_history",
        run_text(&export_plates(&Fx::new(OH), &["--history"]))
    );
}

#[test]
fn m12_golden_export_try_seatings() {
    let mut fx = Fx::new(OLDER).no_fingerprints();
    fx.shared_path = true;
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--try-seatings"]);
    insta::assert_snapshot!("export_try_seatings", run_text(&o));
}

#[test]
fn m12_golden_export_kfact_refused() {
    let mut fx = Fx::new(OLDER).no_fingerprints();
    fx.shared_path = true;
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--try-seatings", "1"]);
    insta::assert_snapshot!("export_kfact_refused", run_text(&o));
}

#[test]
fn m12_golden_export_r21_seeds() {
    // The r21 I3 card from seeds A and H: the hot seat from A's child, the
    // cheap wallet at four purposes (discovery left out for size).
    let fx = r21_fx(true);
    let s = seeds_of(&[&fx.owners[0], &fx.owners[2]]);
    let o = export_tip(&fx, &["--seeds", &s, "--no-child-discovery"]);
    insta::assert_snapshot!("export_r21_seeds", run_text(&o));
}
