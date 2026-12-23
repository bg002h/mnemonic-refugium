//! M1 rows for the `layout` module, `Network` and the vector corpus gate.
//!
//! TRACE rows `m1_net_coin_type` (spec §3 "**coin** is the SLIP-44 coin type
//! of `--network`"), `m1_pr_placeholder_constant` (changed by spec PR 35:
//! §9 Q35 is closed, the purpose number 270028 is normative and nothing is
//! registered as provisional) and `m1_corpus_provisional_gate` (spec §9
//! "**Layout and vectors** (Q1, Q11)"; Q1, Q11 and Q35 closed, so no tag
//! remains).

use mr_codec::Error;
use mr_codec::corpus::{Manifest, VectorEntry};
use mr_codec::layout::{self, Question};
use mr_codec::network::Network;

#[test]
fn m1_net_coin_type() {
    // Spec §3: 0 on mainnet, 1 on signet, testnet and regtest.
    assert_eq!(Network::Main.coin_type(), 0);
    assert_eq!(Network::Signet.coin_type(), 1);
    assert_eq!(Network::Testnet.coin_type(), 1);
    assert_eq!(Network::Regtest.coin_type(), 1);

    // The `--network` spellings (spec §7: "mainnet by default, or signet,
    // testnet, regtest"); plan D7 keeps `main` the default and canonical form.
    for (s, n) in [
        ("main", Network::Main),
        ("signet", Network::Signet),
        ("testnet", Network::Testnet),
        ("regtest", Network::Regtest),
    ] {
        assert_eq!(s.parse::<Network>().unwrap(), n);
        assert_eq!(n.to_string(), s);
    }
    assert_eq!(Network::default(), Network::Main);
    // `mainnet`, md-cli's and ms-cli's spelling, is an alias of `main`; it
    // still prints as `main`.
    assert_eq!("mainnet".parse::<Network>().unwrap(), Network::Main);
    assert_eq!("mainnet".parse::<Network>().unwrap().to_string(), "main");
    for bad in ["bitcoin", "Main", "MAINNET", "testnet3", ""] {
        assert!(
            matches!(bad.parse::<Network>(), Err(Error::UnknownNetwork(_))),
            "{bad:?} is refused"
        );
    }

    // The rust-bitcoin network it selects (address format, xpub vs tpub).
    assert_eq!(Network::Main.to_bitcoin(), bitcoin::Network::Bitcoin);
    assert_eq!(Network::Signet.to_bitcoin(), bitcoin::Network::Signet);
    assert_eq!(Network::Testnet.to_bitcoin(), bitcoin::Network::Testnet);
    assert_eq!(Network::Regtest.to_bitcoin(), bitcoin::Network::Regtest);
}

#[test]
fn m1_pr_placeholder_constant() {
    // Spec PR 35 (owner 2026-10-05, closing §9 Q35): the purpose number is
    // on the card, and version 0 writes 270028; it is normative, so it
    // carries no `PROVISIONAL_` prefix and no registry item. (Plan D13's
    // placeholder 499 and plan D7's mainnet refusal are retired.)
    assert_eq!(layout::PURPOSE_NUMBER, 270_028);

    // Every PROVISIONAL_* item declared anywhere in the crate's source is
    // declared in `layout` and registered, and every registered name exists
    // (D6: an unregistered constant's vectors would escape tagging).
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut declared = std::collections::BTreeSet::new();
    let mut files: Vec<_> = std::fs::read_dir(&src)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    while let Some(path) = files.pop() {
        if path.is_dir() {
            files.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
            continue;
        }
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for line in text.lines() {
            let decl = line
                .trim_start()
                .trim_start_matches("pub(crate) ")
                .trim_start_matches("pub ");
            let Some(rest) = decl
                .strip_prefix("const ")
                .or_else(|| decl.strip_prefix("static "))
            else {
                continue;
            };
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if name.starts_with("PROVISIONAL_") {
                assert!(
                    path.ends_with("layout.rs"),
                    "{name} is declared outside layout.rs: {path:?}"
                );
                declared.insert(name);
            }
        }
    }
    let registered: std::collections::BTreeSet<String> = layout::PROVISIONAL
        .iter()
        .map(|p| p.name.to_owned())
        .collect();
    assert_eq!(
        registered.len(),
        layout::PROVISIONAL.len(),
        "a name is registered twice"
    );
    assert_eq!(
        declared, registered,
        "PROVISIONAL_* constants and the PROVISIONAL registry differ"
    );
    // Spec PR 28 closed Q1 and spec PR 35 Q35: nothing is left.
    assert!(declared.is_empty(), "{declared:?}");
    assert!(layout::PROVISIONAL.is_empty());
}

#[test]
fn m1_corpus_provisional_gate() {
    let tagged = VectorEntry {
        name: "hdr_example".into(),
        trace_rows: vec!["m4_hdr_example".into()],
        provisional: vec![Question::Q11],
    };
    let untagged = VectorEntry {
        name: "str_zero16".into(),
        trace_rows: vec!["m2_str_zero16".into()],
        provisional: vec![],
    };

    // A non-final manifest may carry any tags.
    let mut m = Manifest::empty();
    m.vectors = vec![tagged.clone(), untagged.clone()];
    m.validate().unwrap();

    // "final" is refused while any Q11 tag remains (plan §4: v0.1.0 requires
    // no Q1 or Q11 tag; Q1 is closed and its tag retired, spec PR 28) ...
    m.is_final = true;
    match m.validate() {
        Err(Error::CorpusStillProvisional(msg)) => {
            assert!(msg.contains("hdr_example"), "{msg}");
            assert!(msg.contains("Q11"), "{msg}");
        }
        other => panic!("final with a Q11 tag must be refused, got {other:?}"),
    }
    let q11 = VectorEntry {
        provisional: vec![Question::Q11],
        ..untagged.clone()
    };
    m.vectors = vec![q11];
    assert!(matches!(
        m.validate(),
        Err(Error::CorpusStillProvisional(_))
    ));
    // RB (`e69c7f1`): Q11 is closed by the owner's ruling (spec PR 6), so the
    // layout carries no Q11 item and the generated corpus no Q11 tag; a Q11
    // tag would be left only for a vector of Q11's open sub-item (the
    // `--no-fingerprints` capacity lever, M13a/M13b), none of which exists
    // before M13. "final" still needs no Q1 or Q11 tag.
    assert!(
        mr_codec::layout::PROVISIONAL
            .iter()
            .all(|p| p.question != Question::Q11),
        "no Q11 layout item"
    );
    let (generated, _) = mr_codec::corpus::generate().unwrap();
    let q11_tagged: Vec<&str> = generated
        .vectors
        .iter()
        .filter(|v| v.provisional.contains(&Question::Q11))
        .map(|v| v.name.as_str())
        .collect();
    assert!(q11_tagged.is_empty(), "{q11_tagged:?}");
    // Spec PR 28 closed Q1 and spec PR 35 Q35: no tag stays.
    assert!(
        generated.vectors.iter().all(|v| v.provisional.is_empty()),
        "no tag stays"
    );
    // An untagged corpus may be final.
    m.vectors = vec![untagged.clone()];
    m.validate().unwrap();

    // The directory form runs the gate over the manifest.
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("m1-corpus-readme");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("manifest.json"), m.to_json()).unwrap();
    assert_eq!(Manifest::validate_dir(&dir).unwrap(), m);

    // Names are unique.
    let mut dup = m.clone();
    dup.vectors.push(untagged.clone());
    assert!(matches!(dup.validate(), Err(Error::Manifest(_))));

    // Round trip through the committed JSON form, and the tags spell "Q11".
    m.vectors = vec![tagged.clone()];
    let json = m.to_json();
    assert!(json.contains("\"Q11\""), "{json}");
    assert_eq!(Manifest::from_json(&json).unwrap(), m);

    // A vector must trace to at least one TRACE row.
    let mut m = Manifest::empty();
    m.vectors = vec![VectorEntry {
        trace_rows: vec![],
        ..untagged
    }];
    assert!(matches!(m.validate(), Err(Error::Manifest(_))));

    // The committed corpus parses and passes the gate.
    Manifest::validate_dir(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors"))
        .unwrap();
}

#[test]
fn m1_q1_closed_layout_normative() {
    // Spec PR 28 (owner, "Keep both", 2026-10-04, closing §9 Q1): the set
    // id is SHA-256("mr1/set" ‖ preimage) cut to 8 bytes, and the format
    // version is a 3-bit field written as 0 (the format the spec calls
    // v1). As with Q11's, the five constants are normative: declared in
    // `layout` without the `PROVISIONAL_` prefix and out of the registry;
    // no generated or committed vector carries a Q1 tag; and the registry
    // is empty (Q35 closed too, spec PR 35).
    let layout_rs = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/layout.rs"),
    )
    .unwrap();
    for decl in [
        "pub const VERSION_BITS: u32 = 5;",
        "pub const VERSION: u8 = 1;",
        "pub const SET_ID_HASH: SetIdHash = SetIdHash::PrefixedSha256;",
        "pub const SET_ID_TAG: &[u8] = b\"mr1/set\";",
        "pub const SET_ID_BYTES: usize = 8;",
    ] {
        assert!(layout_rs.contains(decl), "layout.rs declares {decl}");
    }
    for old in [
        "PROVISIONAL_VERSION_BITS",
        "PROVISIONAL_VERSION",
        "PROVISIONAL_SET_ID_HASH",
        "PROVISIONAL_SET_ID_TAG",
        "PROVISIONAL_SET_ID_BYTES",
    ] {
        assert!(
            layout::PROVISIONAL.iter().all(|p| p.name != old),
            "{old} is not registered"
        );
    }
    assert!(layout::PROVISIONAL.is_empty(), "nothing stays registered");
    let (generated, _) = mr_codec::corpus::generate().unwrap();
    let q1: Vec<&str> = generated
        .vectors
        .iter()
        .filter(|v| v.provisional.iter().any(|q| q.to_string() == "Q1"))
        .map(|v| v.name.as_str())
        .collect();
    assert!(q1.is_empty(), "Q1-tagged vectors: {q1:?}");
    let committed = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/manifest.json"),
    )
    .unwrap();
    assert!(!committed.contains("\"Q1\""), "the committed manifest");
}
