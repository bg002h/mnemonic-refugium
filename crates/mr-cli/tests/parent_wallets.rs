//! Stored wallets whose keys name the parent fingerprint of the signer, none
//! (`00000000`) or another one, on signet, from published or throwaway test
//! keys.
//!
//! Two are made by `create` from key plates (short and long mixed), two by
//! `upgrade` from a keyed md1 card. Each stored address is the one Bitcoin
//! Core 31.1 derives from the stored descriptor.

use crate::m11_common::{args, code, mr, out};
use serde_json::Value;

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("a list")
        .iter()
        .map(|x| x.as_str().expect("a string").to_owned())
        .collect()
}

/// `create` or `upgrade`, `verify`, `export` and `address` of each stored
/// wallet give the stored card, verdict, descriptors and addresses. The
/// verdict rows of the two keyed cards: with no key; twice with plates of
/// other parent fingerprints (accepted); with a plate of another key
/// (refused).
#[test]
fn stored_wallets_with_parent_fingerprints() {
    let cases: Value =
        serde_json::from_str(include_str!("fixtures/parent_wallets.json")).expect("the fixture");
    for case in cases.as_array().expect("a list") {
        let name = case["name"].as_str().expect("a name");
        let card = strings(&case["card"]);
        let made = mr(&strings(&case["make"]));
        code(&made, 0);
        for s in &card {
            assert!(out(&made).contains(&format!("  {s}\n")), "{name}: {s}");
        }
        for row in case["verify"].as_array().expect("a list") {
            code(
                &mr(&strings(&row[0])),
                row[1].as_i64().expect("a code") as i32,
            );
        }
        let read = strings(&case["read"]);
        let read: Vec<&str> = read.iter().map(String::as_str).collect();
        let exported = mr(&args("export", &card, &read));
        code(&exported, 0);
        for m in case["members"].as_array().expect("a list") {
            let (epoch, slot) = (m["epoch"].to_string(), m["slot"].to_string());
            for (chain, key) in ["receive", "change"].into_iter().enumerate() {
                let desc = m[key].as_str().expect("a descriptor");
                assert!(out(&exported).contains(desc), "{name}: {desc}");
                for (index, want) in strings(&m["addresses"][chain]).iter().enumerate() {
                    let index = index.to_string();
                    let mut a = read.clone();
                    a.extend(["--epoch", &epoch, "--slot", &slot, "--index", &index]);
                    if chain == 1 {
                        a.push("--change");
                    }
                    let got = mr(&args("address", &card, &a));
                    code(&got, 0);
                    assert!(
                        out(&got).contains(&format!(": {want}\n")),
                        "{name}: {want}\n{}",
                        out(&got)
                    );
                }
            }
        }
    }
}
