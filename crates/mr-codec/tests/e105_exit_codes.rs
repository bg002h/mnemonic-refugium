//! Errata E105: the constellation exit codes (SPEC_constellation_exit_codes.md
//! rev 6) in mr-codec: the numbers, the bit set, every `Error` variant's class
//! (R13's table) and `repair`'s sums (decisions 6 and 7).

use mr_codec::Error;
use mr_codec::app::exit_codes as X;

/// §3's table, as numbers, and the legend's text (R11).
#[test]
fn e105_codec_exit_codes_pinned() {
    assert_eq!(
        (
            X::OK,
            X::NO,
            X::INVALID,
            X::UNVERIFIED,
            X::REFUSED,
            X::REPAIRED,
            X::IO
        ),
        (0, 1, 2, 4, 8, 16, 32)
    );
    assert_eq!((X::USAGE, X::INTERNAL, X::STOPPED), (64, 101, 130));
    let mut b = X::Bits::EMPTY;
    b |= X::REPAIRED;
    let b = b | X::UNVERIFIED | X::INVALID;
    assert!(b.contains(X::UNVERIFIED) && !b.contains(X::NO));
    assert_eq!(b.to_exit_code(), 22);
    assert_eq!(X::Bits::from_code(63).map(X::Bits::to_exit_code), Some(63));
    assert_eq!(X::Bits::from_code(64), None);
    // R8's write error adds 32 to a class, never to 64, 101 or a stop.
    assert_eq!(X::add(X::NO, X::IO), 33);
    assert_eq!(X::add(X::OK, X::IO), 32);
    assert_eq!(X::add(X::USAGE, X::IO), 64);
    assert_eq!(X::add(X::INTERNAL, X::IO), 101);
    assert_eq!(
        X::LEGEND,
        "Exit status: 0 = done, every check passed. 64 = bad command line, nothing ran. 101 = internal error. 130 = stopped by the operator. Other codes from 128 up = killed by a signal. Otherwise the sum (1 to 63) of: 1 a check said no; 2 an input is invalid; 4 verify the result before trusting it; 8 refused (network mismatch, secret on the command line, unsafe output); 16 a correction was applied; 32 a file, device or helper failed."
    );
}

/// The variants that are not 2 (INVALID), by class. Every other variant
/// of `Error` is an invalid or insufficient input (§3 test 6).
const NO: &[&str] = &[
    "BindingDiffers",
    "BindingNotSatisfying",
    "DeclaredFingerprintMistyped",
    "FingerprintOverLetter",
    "HotOnParentMismatch",
    "KeyedSeatMismatch",
    "KeyedSeatOtherSeat",
    "NoSeedChecked",
    "RecordDisproves",
    "SeatLineFingerprint",
    "SeatLineWrongLetter",
    "SeatLineXpub",
    "SeatNoFingerprintSeed",
    "SeatedXpubMismatch",
    "SeatingRule",
    "SeatingRulePlate",
    "SeatingRuleZeroFingerprint",
    "SeedFillsNoSeat",
    "SeedLanguageHint",
    "SeedLetterNotSeat",
    "SeedNotHotParent",
    "SeedPlateDisagree",
    "StubMismatch",
    "StubMismatchVerify",
    "UpgradeWitnessFingerprint",
    "UpgradeWitnessMismatch",
];
const REFUSED: &[&str] = &[
    "ExportSeatsUnconfirmed",
    "FirstHotChildBesideDisprovedCard",
    "Guardrail",
    "HeirHotPath",
    "HotColdSeed",
    "LetterTypedUnconfirmed",
    "LettersTypedTwoSeats",
    "LettersTypedUnconfirmed",
    "Md1ConventionOtherNetwork",
    "NoReceivableEpoch",
    "SameSeed",
    "SeatLineNetwork",
    "SeatNoFingerprintKnown",
    "SeatsUnconfirmed",
    "Seed12Word",
    "SeedLanguageConsent",
    "Seeds12Word",
    "TlvHandoutNetworkNotGiven",
    "TooManySeatings",
];
const INTERNAL: &[&str] = &[
    "CorpusStillProvisional",
    "CostSelfCheck",
    "Manifest",
    "RowCodecMissing",
    "WrittenFormInvalid",
    "WrittenFormInvalidSlot",
];

/// The variant names of `pub enum Error` in `src/error.rs`.
fn variants(src: &str) -> Vec<String> {
    let start = src.find("pub enum Error {").expect("the enum");
    let body = &src[start..];
    let end = body.find("\n}\n").expect("the enum's end");
    body[..end]
        .lines()
        .filter_map(|l| {
            let t = l.strip_prefix("    ")?;
            let first = t.chars().next()?;
            if !first.is_ascii_uppercase() {
                return None;
            }
            let name: String = t
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            Some(name)
        })
        .collect()
}

/// `exit_class`'s arms: each variant name with the class it maps to.
fn arms(src: &str) -> Vec<(String, String)> {
    let start = src
        .find("pub fn exit_class(&self) -> u8 {")
        .expect("exit_class");
    let body = &src[start..];
    let end = body.find("\n    }\n").expect("exit_class's end");
    let mut out = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    for l in body[..end].lines() {
        let mut rest = l;
        while let Some(i) = rest.find("E::") {
            let name: String = rest[i + 3..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            pending.push(name);
            rest = &rest[i + 3..];
        }
        if let Some(i) = l.find("=> X::") {
            let class: String = l[i + 6..]
                .chars()
                .take_while(|c| c.is_ascii_uppercase())
                .collect();
            for n in pending.drain(..) {
                out.push((n, class.clone()));
            }
        } else if l.contains("=>") {
            // Unknown arms stay unclassified so the table check catches them.
            pending.clear();
        }
    }
    out
}

/// R13: no failure goes unclassified. Every `Error` variant has exactly one
/// arm in `Error::exit_class` (the match has no wildcard, so a new variant
/// does not compile unclassed), and its class is this table's.
#[test]
fn e105_error_exit_class_table() {
    // A Windows checkout may give CRLF; the parsers below split on "\n".
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/error.rs"))
        .expect("read src/error.rs")
        .replace("\r\n", "\n");
    let vs = variants(&src);
    assert!(vs.len() > 300, "{} variants parsed", vs.len());
    let arms = arms(&src);
    let mut seen = std::collections::BTreeMap::new();
    for (n, c) in &arms {
        assert!(seen.insert(n.clone(), c.clone()).is_none(), "{n} twice");
    }
    for v in &vs {
        if v == "InString" {
            continue;
        }
        let want = if NO.contains(&v.as_str()) {
            "NO"
        } else if REFUSED.contains(&v.as_str()) {
            "REFUSED"
        } else if INTERNAL.contains(&v.as_str()) {
            "INTERNAL"
        } else {
            "INVALID"
        };
        assert_eq!(seen.get(v).map(String::as_str), Some(want), "{v}");
    }
    assert_eq!(seen.len() + 1, vs.len(), "an arm names no variant");
    for n in NO.iter().chain(REFUSED).chain(INTERNAL) {
        assert!(vs.iter().any(|v| v == n), "{n} is no variant");
    }
    // The classes, at run time, and through a string's wrapper.
    assert_eq!(Error::ChecksumInvalid.exit_class(), X::INVALID);
    assert_eq!(Error::UnknownNetwork("x".into()).exit_class(), X::INVALID);
    assert_eq!(Error::NoSeedChecked.exit_class(), X::NO);
    // Ruling 4: parts of the one wallet a mint makes that disagree are 2.
    assert_eq!(
        Error::Upgrade00Mismatch("x".into()).exit_class(),
        X::INVALID
    );
    assert_eq!(Error::Seed12Word(0).exit_class(), X::REFUSED);
    assert_eq!(
        Error::CorpusStillProvisional("q".into()).exit_class(),
        X::INTERNAL
    );
    let wrapped = Error::InString {
        index: 1,
        error: Box::new(Error::Seed12Word(0)),
    };
    assert_eq!(wrapped.exit_class(), X::REFUSED);
    // `mr`'s blanket mapping (R13) keeps the class.
    assert_eq!(
        mr_codec::app::common::Failure::from(Error::NoSeedChecked).code,
        X::NO
    );
}

/// Decisions 6 and 7: `repair` sums 16 (corrected), 4 (no oracle: not
/// chunks) and 2 (the result is no card); a clean card is 0.
#[test]
fn e105_repair_exit_sums() {
    use mr_codec::Network;
    use mr_codec::repair;
    // The §3 vector: one substitution, no card.
    let r = repair::repair(&["mr1pqpqqqqqqqqqqqqqkp84zc4lkrsth"]).expect("corrects");
    assert!(r.corrected());
    assert_eq!(r.form, repair::Form::Single);
    assert_eq!(r.exit_code(Network::Main), 22);
    assert_eq!(r.exit_code_with(true), 20);
    // One corrected string that is not chunked prints even as no card.
    assert!(r.prints(false));
    // Clean and no card: 2 only.
    let r = repair::repair(&["mr1pqqqqqqqqqqqqqqqkp84zc4lkrsth"]).expect("clean");
    assert!(!r.corrected());
    assert_eq!(r.exit_code(Network::Main), 2);
    // ... and prints nothing (decision 6 as ruled 2026-11-26), as a whole
    // chunk set that reassembles to no card does.
    assert!(!r.prints(false));
    assert!(r.prints(true));
    assert_eq!(repair::EXIT_FAILED, X::INVALID);
}

#[test]
fn literal_arm_never_inherits_next_class() {
    let source =
        "pub fn exit_class(&self) -> u8 {\n E::First => 77,\n E::Second => X::INVALID,\n    }\n";
    assert_eq!(
        arms(source),
        vec![("Second".to_owned(), "INVALID".to_owned())]
    );
}
