//! The sitting receipt `refugium-sitting-receipt-1` (spec 4.4): public facts only. Pure: the
//! session gathers the facts, this module orders and names them, so one text builds both the
//! result file and (through the same rows) SI-8.
use serde_json::{Value, json};

/// One seed of the receipt's `seeds[]`.
pub(crate) struct SeedFact {
    /// A seed letter, or "root `<n>`".
    pub letter: String,
    pub holder: String,
    /// "drawn" | "brought" | "grown root `<n>`" | "phone child of `<L>`" | "phone brought".
    pub origin: String,
    pub passphrase: bool,
    /// B10 and B11 (owner-heir): "sitting" (Enter) or "later" (`l`); absent for every other seed.
    pub device: Option<&'static str>,
}

/// One item of `items[]`; its index is its place in the list.
pub(crate) struct ItemFact {
    pub kit: String,
    pub label: String,
    pub kind: &'static str,
    /// The forms of the copies read back ("paper" | "steel"); empty with the skip.
    pub copies: Vec<&'static str>,
    /// A printed public item whose read-back was skipped (`state` "printed-not-read-back").
    pub unread: bool,
}

/// One row of `recovery[]` (the same rows SI-8 prints).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RecoveryRow {
    pub refuge: String,
    pub path: String,
    pub holders: Vec<String>,
    pub restorable: bool,
    /// SI-8's words after "Restored from: ", on the screen only: which kits are needed together,
    /// and whether they are one choice of several.
    pub from: String,
}

pub(crate) struct Facts {
    pub core_sha256: String,
    pub inventory_sha256: String,
    pub network: String,
    pub skip: bool,
    pub made_by: String,
    pub seeds: Vec<SeedFact>,
    /// Inventory items first, then the SI-7b items, in the order asked.
    pub items: Vec<ItemFact>,
    pub sheet: bool,
    pub bags: Vec<String>,
    pub seedhammer_cleared: bool,
    pub recovery: Vec<RecoveryRow>,
}

/// (`core_sha256`, `inventory_sha256`) of 4.3/4.4: the SHA-256 hex of `core.to_string()` and of the
/// UTF-8 bytes of the string `core["inventory"]` ("" when absent).
pub(crate) fn hashes(core: &Value) -> (String, String) {
    use crate::session::sha256_hex;
    (
        sha256_hex(core.to_string().as_bytes()),
        sha256_hex(core["inventory"].as_str().unwrap_or_default().as_bytes()),
    )
}

/// The receipt. A skipped receipt on `main` is never written (4.4): that is a refusal.
pub(crate) fn receipt(f: &Facts) -> Result<Value, String> {
    if f.skip && f.network == "main" {
        return Err("a main wallet's receipt is never skipped".into());
    }
    // W0 (architect I1): outside the test-network skip, an item with no read-back copy is only a
    // D28 skip (`unread`); any other is refused, so "verified" is never written over no copy.
    if !f.skip {
        if let Some(i) = f.items.iter().find(|i| !i.unread && i.copies.is_empty()) {
            return Err(format!(
                "{} · {} has no backup that was read back",
                i.kit, i.label
            ));
        }
    }
    let items: Vec<Value> = f
        .items
        .iter()
        .enumerate()
        .map(|(index, i)| {
            json!({
                "index": index,
                "kit": i.kit,
                "label": i.label,
                "kind": i.kind,
                "state": if f.skip { "skipped-test-network" } else if i.unread { "printed-not-read-back" } else { "verified" },
                "copies": i.copies.iter().map(|c| json!({"form": c})).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(json!({
        "format": "refugium-sitting-receipt-1",
        "core_sha256": f.core_sha256,
        "inventory_sha256": f.inventory_sha256,
        "network": f.network,
        "test_network_skip": f.skip,
        "wallet_check": "passed",
        "made_by": f.made_by,
        "seeds": f.seeds.iter().map(|s| {
            let mut v = json!({
                "letter": s.letter,
                "holder": s.holder,
                "origin": s.origin,
                "passphrase": if s.passphrase { "set" } else { "none" },
            });
            if let Some(d) = s.device {
                v["device"] = json!(d);
            }
            v
        }).collect::<Vec<_>>(),
        "items": items,
        "creator_sheet": if f.sheet { "verified" } else { "none" },
        "bags": f.bags.iter().map(|k| json!({"kit": k, "state": "sealed (holder's word)"})).collect::<Vec<_>>(),
        "seedhammer_cleared": f.seedhammer_cleared,
        "recovery": f.recovery.iter().map(|r| json!({
            "refuge": r.refuge,
            "path": r.path,
            "holders": r.holders,
            "restorable": r.restorable && !f.skip,
        })).collect::<Vec<_>>(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kit: &str, label: &str, kind: &'static str, copies: &[&'static str]) -> ItemFact {
        ItemFact {
            kit: kit.into(),
            label: label.into(),
            kind,
            copies: copies.to_vec(),
            unread: false,
        }
    }

    /// The fixed inputs of the PD-6 golden: a hand-back made by 0.0.0 (00000000) on signet, the
    /// skip not taken, one inventory item per kind, the SI-7b label and md1 items, every item
    /// verified on paper.
    pub(crate) fn fixed() -> Facts {
        Facts {
            core_sha256: "a".repeat(64),
            inventory_sha256: "b".repeat(64),
            network: "signet".into(),
            skip: false,
            made_by: "mr-sitting 0.0.0 (00000000)".into(),
            seeds: vec![
                SeedFact {
                    letter: "K".into(),
                    holder: "Dave".into(),
                    origin: "brought".into(),
                    passphrase: true,
                    device: None,
                },
                SeedFact {
                    letter: "root 1".into(),
                    holder: "Dave".into(),
                    origin: "drawn".into(),
                    passphrase: false,
                    device: None,
                },
            ],
            items: vec![
                item("Dave", "Seed K", "seed", &["paper"]),
                item("Dave", "Root 1", "root", &["paper", "steel"]),
                item("Dave", "Refugium card (mr1) part 1 of 1", "mr1", &["paper"]),
                item(
                    "Erin",
                    "Key plate (mk1) seat 0 part 1 of 1",
                    "mk1",
                    &["paper"],
                ),
                item("Dave", "Root 1 label plate", "label", &["paper"]),
                item("Dave", "Wallet card (md1) (0, 0)", "md1", &["paper"]),
            ],
            sheet: false,
            bags: vec!["Erin".into()],
            seedhammer_cleared: true,
            recovery: vec![RecoveryRow {
                refuge: "Family".into(),
                path: "2 of seed K (Dave), seed B (Erin), any time".into(),
                holders: vec!["Dave".into(), "Erin".into()],
                restorable: true,
                from: String::new(),
            }],
        }
    }

    /// M7 (3.3): a seed with a `device` fact carries it in `seeds[]`; any other seed has no key.
    #[test]
    fn ms_receipt_device_field() {
        let mut f = fixed();
        f.seeds[0].device = Some("later");
        f.seeds[1].device = Some("sitting");
        f.seeds.push(SeedFact {
            letter: "C".into(),
            holder: "Erin".into(),
            origin: "drawn".into(),
            passphrase: false,
            device: None,
        });
        let r = receipt(&f).expect("receipt");
        let seeds = r["seeds"].as_array().expect("seeds");
        assert_eq!(seeds[0]["device"], "later");
        assert_eq!(seeds[1]["device"], "sitting");
        assert!(seeds[2].get("device").is_none(), "{}", seeds[2]);
    }

    /// Pm24 (4.4): items in inventory order, then the SI-7b items with the next indexes; the PD-6
    /// result file from the fixed inputs equals `tests/fixtures/receipt-v1.golden.json` byte for
    /// byte (`MR_GOLDEN_WRITE=1` rewrites it).
    #[test]
    fn ms_receipt_items_and_optional_indexes() {
        let r = receipt(&fixed()).expect("receipt");
        let items = r["items"].as_array().expect("items");
        let order: Vec<(u64, &str)> = items
            .iter()
            .map(|i| (i["index"].as_u64().unwrap(), i["kind"].as_str().unwrap()))
            .collect();
        assert_eq!(
            order,
            [
                (0, "seed"),
                (1, "root"),
                (2, "mr1"),
                (3, "mk1"),
                (4, "label"),
                (5, "md1")
            ],
            "inventory items first, then the SI-7b items"
        );
        assert_eq!(
            items.iter().filter(|i| i["kind"] == "label").count(),
            1,
            "at most one label item per root"
        );
        // The core is the PD-7 reference finalizer's on a committed hand-back, so the golden's
        // hashes and inventory items are the ones a 4.4 reader recomputes (PD-6).
        let hb = include_str!("../practice/full-1/hand-back.txt");
        let core =
            crate::finalize::reference(&serde_json::json!({"names": {}}), hb)["core"].clone();
        let (_, inv, _): (String, Vec<(String, String, String)>, Vec<String>) =
            serde_json::from_str(core["inventory"].as_str().expect("inventory")).expect("json");
        let named =
            crate::finalize::reference(&serde_json::json!({"names":{"alice":"Alice Example"}}), hb);
        let (_, renamed, _): (String, Vec<(String, String, String)>, Vec<String>) =
            serde_json::from_str(named["core"]["inventory"].as_str().unwrap()).unwrap();
        let mut expected = inv.clone();
        assert!(expected.iter().any(|(name, _, _)| name == "alice"));
        for (name, _, _) in &mut expected {
            if name == "alice" {
                *name = "Alice Example".into();
            }
        }
        assert_eq!(renamed, expected);
        let creator = inv
            .iter()
            .find(|(_, _, v)| v.starts_with("root "))
            .map(|(k, _, _)| k.clone())
            .expect("a root item");
        let mut f = fixed();
        (f.core_sha256, f.inventory_sha256) = hashes(&core);
        f.items = inv
            .iter()
            .map(|(k, l, v)| item(k, l, crate::session::backups_r2::kind_of(v), &["paper"]))
            .collect();
        f.items
            .push(item(&creator, "Root 1 label plate", "label", &["paper"]));
        f.items.push(item(
            &creator,
            "Wallet card (md1) (0, 0)",
            "md1",
            &["paper"],
        ));
        let r = receipt(&f).expect("receipt");
        let file = crate::offline::Offline::result_file_v2(&core, &r);
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/receipt-v1.golden.json");
        if std::env::var_os("MR_GOLDEN_WRITE").is_some() {
            std::fs::write(&path, &file).expect("write the golden");
        }
        let golden = std::fs::read(&path).expect("tests/fixtures/receipt-v1.golden.json");
        assert_eq!(file, golden, "the result file of the fixed inputs");
    }

    /// Pm28 (4.4): a `main` receipt never has `test_network_skip` true.
    #[test]
    fn ms_main_receipt_never_skipped() {
        let mut f = fixed();
        f.network = "main".into();
        let r = receipt(&f).expect("a main receipt without the skip");
        assert_eq!(r["test_network_skip"], false);
        assert!(
            r["items"]
                .as_array()
                .unwrap()
                .iter()
                .all(|i| i["state"] == "verified")
        );
        f.skip = true;
        assert!(receipt(&f).is_err(), "a skipped main receipt is refused");
    }

    /// W0 (architect I1): a receipt is refused for an item with no read-back copy that is neither
    /// a D28 skip (`unread`) nor under the test-network skip; a D28 item is "printed-not-read-back".
    #[test]
    fn ms_receipt_refuses_item_without_read_back_copy() {
        let mut f = fixed();
        f.items[4].copies.clear();
        let e = receipt(&f).expect_err("an item with no copy is refused");
        assert!(e.contains("Root 1 label plate"), "{e}");
        f.items[4].unread = true;
        let r = receipt(&f).expect("a D28 item may have no copy");
        assert_eq!(r["items"][4]["state"], "printed-not-read-back");
        assert_eq!(r["items"][4]["copies"], serde_json::json!([]));
        f.items[4].unread = false;
        f.skip = true;
        for i in &mut f.items {
            i.copies.clear();
        }
        assert!(receipt(&f).is_ok(), "the test-network skip has no copies");
    }

    /// With the skip every item is skipped, its copies are empty by construction of the caller and
    /// no path is restorable whatever the rows say.
    #[test]
    fn ms_skipped_receipt_states() {
        let mut f = fixed();
        f.skip = true;
        for i in &mut f.items {
            i.copies.clear();
        }
        let r = receipt(&f).expect("receipt");
        assert_eq!(r["test_network_skip"], true);
        assert!(r["items"].as_array().unwrap().iter().all(|i| {
            i["state"] == "skipped-test-network" && i["copies"].as_array().unwrap().is_empty()
        }));
        assert_eq!(r["recovery"][0]["restorable"], false);
    }
}
