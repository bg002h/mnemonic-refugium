//! W1T S27 rows (plan section 3), on the approval route. The `Hand-back` write, the waiting
//! `Wallet check` screen, its lock, its poll and Skip are retired with the legacy route
//! (SPEC_backup_workflow_v0_1.md:225-228: `Wallet check` is removed; the finalized wallet is
//! delivered before the hand-back); the verdicts are in
//! `design/agent-reports/build-bw-mr-2b-decisions-fix-1211.md` (D6).
use super::Driver;
use super::steps::text;

/// mr#272 s2 I5: the plate check's banner is green only for a seed that matched (the practice's
/// backup read-back of seed C's paper plate).
#[test]
fn ms_w1t_banner_polarity_plate_check() {
    let mut d = Driver::practice("one-seed");
    d.enter_until("Check seed C from its backup", 60);
    // The practice fills in the plate's words: take them out and send nothing.
    d.keys(&[0x7f; 400]);
    d.keys(b"\r");
    assert_eq!(
        super::banner_is_good(&d.frame(), "COULD NOT READ SEED"),
        Some(false),
        "{}",
        d.rows_text()
    );
    assert!(
        text(&d).contains("COULD NOT READ SEED"),
        "{}",
        d.rows_text()
    );
    // Asked again, the practice's own words (and no passphrase) match: the banner turns green.
    d.keys(&[0x7f; 8]);
    d.keys(b"a\r");
    d.enter_until("SEED MATCHED", 8);
    assert_eq!(
        super::banner_is_good(&d.frame(), "SEED MATCHED"),
        Some(true),
        "{}",
        d.rows_text()
    );
}
