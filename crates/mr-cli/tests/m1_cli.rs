//! M1 rows for the `mr` binary skeleton.
//!
//! The skeleton's own checks (the row `m1_net_main_refused_pr_placeholder`
//! is retired by spec PR 35: the purpose number is allocated, and `create`
//! and `upgrade` mint mainnet cards): the stubbed verbs,
//! D9 exit codes, the hidden `vectors` verb (D12) and the corpus drift gate
//! (plan §4).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn mr(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(args)
        .output()
        .expect("run mr")
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn skeleton_every_verb_is_stubbed() {
    // No verb is a stub any more: `upgrade` (M13b) was the last. An md1
    // string it cannot read is its own refusal, never "not implemented".
    let o = mr(&["upgrade", "md1qqqq", "--network", "signet"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        !stderr(&o).contains("not implemented yet"),
        "{}",
        stderr(&o)
    );
    assert!(
        stderr(&o).contains("not an md1 card `upgrade` can read"),
        "{}",
        stderr(&o)
    );
}

#[test]
fn skeleton_usage_errors_exit_2() {
    // D9: clap errors and bad-argument values exit 2; since errata E105 a
    // bad command line or setting value exits 64 (the name is TRACE's).
    assert_eq!(mr(&["frobnicate"]).status.code(), Some(64));
    assert_eq!(mr(&[]).status.code(), Some(64));
    let o = mr(&["decode", "x", "--network", "bitcoin"]);
    assert_eq!(o.status.code(), Some(64), "{}", stderr(&o));
    // `mainnet` is accepted as an alias of `main`, so not a usage error:
    // the card itself is refused (exit 1; 2 since errata E105).
    let o = mr(&["decode", "x", "--network", "mainnet"]);
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert!(!stderr(&o).contains("--network"), "{}", stderr(&o));
    assert_eq!(mr(&["--help"]).status.code(), Some(0));
}

#[test]
fn skeleton_vectors_is_hidden() {
    let o = mr(&["--help"]);
    let help = String::from_utf8_lossy(&o.stdout);
    for verb in ["create", "upgrade", "export", "units"] {
        assert!(help.contains(verb), "{verb} listed in --help");
    }
    assert!(!help.contains("vectors"), "vectors is hidden (D12): {help}");
}

fn committed_corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../mr-codec/tests/vectors")
}

/// Plan §4 drift gate: regenerate the corpus into a fresh directory and
/// compare it file for file with the committed tree.
#[test]
fn corpus_drift_gate() {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("corpus-drift");
    let _ = std::fs::remove_dir_all(&out);
    let o = mr(&["vectors", "--out", out.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));

    let list = |dir: &Path| -> Vec<(String, Vec<u8>)> {
        let mut v: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| {
                let p = e.unwrap().path();
                assert!(p.is_file(), "flat corpus: {p:?}");
                (
                    p.file_name().unwrap().to_string_lossy().into_owned(),
                    std::fs::read(&p).unwrap(),
                )
            })
            .collect();
        v.sort();
        v
    };
    let generated = list(&out);
    // `fold_i_identity.json` and `fold_j1_identity.json` are
    // `scripts/fold-i-identity.py`'s and `scripts/fold-j1-identity.py`'s,
    // not `mr vectors`'s (plan fold I D4; the fold J J1 build plan): the two
    // files outside the comparison.
    let committed: Vec<_> = list(&committed_corpus())
        .into_iter()
        .filter(|(n, _)| n != "fold_i_identity.json" && n != "fold_j1_identity.json")
        .collect();
    let names = |v: &[(String, Vec<u8>)]| v.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
    assert_eq!(
        names(&generated),
        names(&committed),
        "corpus file set drifted"
    );
    for ((name, g), (_, c)) in generated.iter().zip(&committed) {
        assert!(
            g == c,
            "corpus file {name} drifted; rerun `mr vectors --out`"
        );
    }
    // The manifest is always written (M1: empty; M2 on: the vector families).
    assert!(generated.iter().any(|(n, _)| n == "manifest.json"));
}

#[test]
fn skeleton_vectors_requires_out() {
    assert_eq!(mr(&["vectors"]).status.code(), Some(64));
}
