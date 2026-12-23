//! `mr --version` names the commit it was built from (process audit
//! 2026-10-06, Part 2 item A): `mr <version> (<8 hex digits>)`, with
//! `-dirty` when the tree had uncommitted changes to tracked files, or
//! `(unknown)` when the build could not read a git checkout of this
//! repository (a crate tarball, a vendored copy, no `git` on the PATH, or
//! git refused the checkout).

use std::process::Command;

/// The stamp inside the brackets, if the line has the expected shape.
fn stamp(line: &str) -> Option<&str> {
    let rest = line.strip_prefix(concat!("mr ", env!("CARGO_PKG_VERSION"), " ("))?;
    let s = rest.strip_suffix(')')?;
    let hash = s.strip_suffix("-dirty").unwrap_or(s);
    let ok = s == "unknown"
        || (hash.len() == 8 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
    ok.then_some(s)
}

#[test]
fn audit_a_version_line_names_the_commit() {
    let o = Command::new(env!("CARGO_BIN_EXE_mr"))
        .arg("--version")
        .output()
        .expect("run mr");
    assert!(o.status.success(), "{o:?}");
    let out = String::from_utf8(o.stdout).expect("utf-8");
    let line = out.strip_suffix('\n').expect("one line");
    assert!(!line.contains('\n'), "{out}");
    assert!(
        stamp(line).is_some(),
        "not `mr <version> (<hash>|unknown)`: {line}"
    );
}

#[test]
fn audit_a_version_line_matches_this_checkout() {
    // Built from this repo's checkout, the stamp is HEAD's first 8 digits,
    // not `unknown`, wherever `git` can read the checkout (CI and the dev box).
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let Some(head) = Command::new("git")
        .args(["-C", root, "rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .get(..8)
                .map(str::to_owned)
        })
    else {
        eprintln!("no git here: the stamp is `unknown` and this row has nothing to compare");
        return;
    };
    let o = Command::new(env!("CARGO_BIN_EXE_mr"))
        .arg("--version")
        .output()
        .expect("run mr");
    let out = String::from_utf8_lossy(&o.stdout);
    let s = stamp(out.trim_end()).unwrap_or_else(|| panic!("bad version line: {out}"));
    assert_eq!(s.strip_suffix("-dirty").unwrap_or(s), head, "{out}");
}

#[test]
fn audit_a_stamp_shape() {
    let v = env!("CARGO_PKG_VERSION");
    for (line, ok) in [
        (format!("mr {v} (ee692025)"), true),
        (format!("mr {v} (ee692025-dirty)"), true),
        (format!("mr {v} (unknown)"), true),
        (format!("mr {v}"), false),
        (format!("mr {v} (ee69202)"), false),
        (format!("mr {v} (EE692025)"), false),
        (format!("mr {v} (unknown-dirty)"), false),
    ] {
        assert_eq!(stamp(&line).is_some(), ok, "{line}");
    }
}
