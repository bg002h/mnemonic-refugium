//! A cold read of one rotated composite PNG. All material here is public test data.
use super::*;
use crate::session::sha256_hex;
use serde_json::json;

const ROOT_PASS: &str = "public test root passphrase";
const KEY_PASS: &str = "public test independent passphrase";

fn origin(seed: &Seed, path: &str) -> String {
    let xpub = seed
        .xpub_at(&format!("m/{path}").parse().unwrap(), Network::Signet)
        .unwrap();
    format!("[{}/{path}]{xpub}", seed.master_fingerprint())
}

pub(crate) fn fixture() -> (Value, Vec<String>) {
    fixture_with("alice", false, "")
}

/// [`fixture`] with the grown seed B given to `person`, its recorded `asks_passphrase` and the
/// passphrase it was made with.
pub(crate) fn fixture_with(person: &str, asks: bool, own: &str) -> (Value, Vec<String>) {
    use mr_codec::api::{CreateRequest, ScriptedIo, create};
    let network = Network::Signet;
    let mut root = [0; 32];
    root[0] = 8; // A, mask B only.
    let link = mr_codec::bip85::grown(
        &mr_codec::root::root_master(&root, ROOT_PASS).unwrap(),
        1,
        1,
    )
    .unwrap();
    let grown = mr_codec::root::words_entropy(&link.words).unwrap();
    let independent = [0x21; 32];
    let key_b = Seed::from_entropy(SeedLanguage::English, &grown, own).unwrap();
    let key_c = Seed::from_entropy(SeedLanguage::English, &independent, KEY_PASS).unwrap();
    let (index, phone) = (0..=15)
        .map(|i| (i, key_c.bip85_child(ChildLength::Words12, i).unwrap()))
        .find(|(_, c)| c.letter() > 2)
        .unwrap();
    let phone_entropy = mr_codec::root::words_entropy(&phone.words_text()).unwrap();
    let seeds = [root.as_slice(), &grown, &independent, &phone_entropy]
        .map(|e| mr_codec::root::entropy_plate_string(e).unwrap());
    let ids = seeds.each_ref().map(|e| sha256_hex(e.as_bytes()));
    let records = [
        format!("@0={}", origin(&key_b, "270028h/1h/0h")),
        format!("@1={}", origin(&key_c, "270028h/1h/1h")),
    ];
    let mut req = CreateRequest::default();
    req.template = Some("wsh(sortedmulti(2,@0,@1))".into());
    req.keys.keys = records.to_vec();
    req.seat_map = Some("B,C".into());
    req.role = vec!["alice=creator:B".into(), "bob=cosigner:C".into()];
    req.preset = Some("none".into());
    req.height = Some(1_000_000);
    req.time = Some(1_900_000_000);
    req.accept_tip = true;
    req.no_other_cards_on_these_paths = true;
    let hot = [86, 84, 49, 44].map(|n| origin(&phone, &format!("{n}h/1h/0h")));
    req.hot_child = Some("C:12".into());
    req.first_hot_child = vec!["C".into()];
    req.hot_record = vec![format!("C/12/{index}={}", phone.word1())];
    req.hot_key = hot.to_vec();
    req.hot_parent_passphrase = Some("yes".into());
    req.hot_parent_fp = Some(key_c.master_fingerprint().to_string());
    let mint = create(req, network, &mut ScriptedIo::new("bob phone\n"));
    let card = mint.result.unwrap().1.unwrap();
    let public =
        crate::session::wallet_sheet::wallet_records(network, &card.strings, &records).unwrap();
    let manifest = json!({
        "scope":"creator","network":"signet","plan_id":"abcdef01","public_records":public,
        "seeds":[
            {"slot":"root 1","letter":"A","person":"owner","role":"creator","words":24,"parent":null,"index":null,"asks_passphrase":true,"fingerprint":null,"ms1_sha256":ids[0],"records":[],"hot_keys":[]},
            {"slot":"key B","letter":"B","person":person,"role":"creator","words":24,"parent":"root 1","index":link.index,"asks_passphrase":asks,"fingerprint":key_b.master_fingerprint().to_string(),"ms1_sha256":ids[1],"records":[records[0]],"hot_keys":[]},
            {"slot":"key C","letter":"C","person":"bob","role":"cosigner","words":24,"parent":null,"index":null,"asks_passphrase":true,"fingerprint":key_c.master_fingerprint().to_string(),"ms1_sha256":ids[2],"records":[records[1]],"hot_keys":[]},
            {"slot":"hot","letter":char::from(b'A'+phone.letter()),"person":"bob","role":"","words":12,"parent":"key C","index":index,"asks_passphrase":false,"fingerprint":phone.master_fingerprint().to_string(),"ms1_sha256":ids[3],"records":[],"hot_keys":hot},
        ]
    });
    (manifest, seeds.into())
}

fn typed(label: &str) -> Result<Zeroizing<String>, String> {
    Ok(Zeroizing::new(match label {
        "root 1" => ROOT_PASS.to_owned(),
        "key C" => KEY_PASS.to_owned(),
        _ => panic!("unexpected manual prompt"),
    }))
}

pub(crate) fn write_public_fixture(variable: &str, bytes: &[u8]) {
    use std::io::Write;
    if let Some(path) = std::env::var_os(variable) {
        std::fs::File::create_new(path)
            .unwrap()
            .write_all(bytes)
            .unwrap();
    }
}

pub(crate) fn photo(records: &[String], export: Option<&str>) -> Sheet {
    let tiles = records
        .iter()
        .enumerate()
        .map(|(i, s)| crate::tui::recovery_sheet::Tile {
            label: format!("Fixture {i}"),
            text: s,
        })
        .collect::<Vec<_>>();
    let native = crate::tui::recovery_sheet::fixture_frame(&tiles);
    let rotated = image::imageops::rotate90(&native);
    let mut png = std::io::Cursor::new(Vec::new());
    rotated.write_to(&mut png, image::ImageFormat::Png).unwrap();
    if let Some(variable) = export {
        write_public_fixture(variable, png.get_ref());
    }
    crate::sheet::decode(image::load_from_memory(png.get_ref()).unwrap().into_luma8()).unwrap()
}

#[test]
fn creator_photo_rebuilds_root_grown_independent_and_phone_and_every_seat() {
    let (manifest, seeds) = fixture();
    let json = manifest.to_string();
    assert!(!json.contains(ROOT_PASS) && !json.contains(KEY_PASS));
    let digest = sha256_hex(json.as_bytes());
    let chunks: Vec<_> = json.as_bytes().chunks(512).collect();
    let mut records: Vec<_> = chunks
        .iter()
        .enumerate()
        .map(|(i, chunk)| {
            format!(
                "refugium-sheet-v1 {digest} {}/{}\n{}",
                i + 1,
                chunks.len(),
                std::str::from_utf8(chunk).unwrap()
            )
        })
        .collect();
    // An unchanged frame may be read in any detection order.
    records.extend(seeds);
    records.reverse();
    let batch = records.join("\r\n");
    write_public_fixture("MR_SITTING_TEST_CREATOR_BATCH", batch.as_bytes());
    let wedge = crate::sheet::scanner_batch(&batch).unwrap();
    verify(
        &serde_json::from_str(&wedge.creator_manifest().unwrap()).unwrap(),
        &wedge,
        typed,
    )
    .unwrap();
    let frame = photo(&records, Some("MR_SITTING_TEST_CREATOR_PNG"));
    let recovered: Value = serde_json::from_str(&frame.creator_manifest().unwrap()).unwrap();
    crate::restore_sheet::public_kit(&recovered, Network::Signet).unwrap();
    let mut prompted = Vec::new();
    verify(&recovered, &frame, |label| {
        prompted.push(label.to_owned());
        typed(label)
    })
    .unwrap();
    assert_eq!(prompted, ["root 1", "key C"]);

    for bad in ["root 1", "key C"] {
        assert!(
            verify(&recovered, &frame, |label| if label == bad {
                Ok(Zeroizing::new("wrong".to_owned()))
            } else {
                typed(label)
            })
            .is_err()
        );
    }
    let mut changed = recovered.clone();
    changed["seeds"][1]["index"] = json!(1);
    assert!(verify(&changed, &frame, typed).is_err());
    let mut wrong_phone = recovered.clone();
    wrong_phone["seeds"][3]["index"] = json!(8);
    assert!(verify(&wrong_phone, &frame, typed).is_err());
    let mut absent_seat = recovered.clone();
    absent_seat["seeds"][1]["records"] = json!([]);
    assert!(verify(&absent_seat, &frame, typed).is_err());
    let mut extra_slot = recovered.clone();
    extra_slot["seeds"][1]["ms1_sha256"] = extra_slot["seeds"][0]["ms1_sha256"].clone();
    assert!(
        verify(&extra_slot, &frame, |_| panic!(
            "prompt before validating all seed QRs"
        ))
        .is_err()
    );
    // The full-size image cannot borrow a missing QR from an earlier try.
    let missing_seed = records.iter().position(|s| s.starts_with("ms1")).unwrap();
    let mut damaged = records.clone();
    damaged.remove(missing_seed);
    let incomplete = photo(&damaged, None);
    let present: Value = serde_json::from_str(&incomplete.creator_manifest().unwrap()).unwrap();
    assert!(
        verify(&present, &incomplete, |_| panic!(
            "prompt before requiring missing seed QR"
        ))
        .is_err()
    );

    let mut damaged = records.clone();
    let missing_part = damaged
        .iter()
        .position(|s| s.starts_with("refugium-sheet-v1 "))
        .unwrap();
    damaged.remove(missing_part);
    assert!(photo(&damaged, None).creator_manifest().is_err());
    let mut altered_origin = recovered.clone();
    let wrong = altered_origin["seeds"][1]["records"][0]
        .as_str()
        .unwrap()
        .replace("0h]", "1h]");
    for r in altered_origin["public_records"].as_array_mut().unwrap() {
        if r.as_str().unwrap().starts_with("@0=") {
            *r = json!(wrong);
        }
    }
    altered_origin["seeds"][1]["records"][0] = json!(wrong);
    assert!(verify(&altered_origin, &frame, typed).is_err());
}

#[test]
fn external_signer_requires_declared_distinct_seat_and_all_local_seeds() {
    let (mut manifest, seeds) = fixture();
    manifest["seeds"].as_array_mut().unwrap().drain(..2);
    let sheet = crate::sheet::scanner_batch(&seeds[2..].join("\n")).unwrap();
    assert!(verify(&manifest, &sheet, typed).is_err());
    manifest["scope"] = json!("creator-with-external");
    manifest["external_seats"] = json!([0]);
    verify(&manifest, &sheet, typed).unwrap();
    manifest["external_seats"] = json!([1]);
    assert!(verify(&manifest, &sheet, typed).is_err());
}

/// The packet of `manifest` and `seeds` as one photo.
fn sheet_photo(manifest: &Value, seeds: &[String]) -> Sheet {
    let json = manifest.to_string();
    let digest = sha256_hex(json.as_bytes());
    let chunks: Vec<_> = json.as_bytes().chunks(512).collect();
    let mut records: Vec<_> = chunks
        .iter()
        .enumerate()
        .map(|(i, chunk)| {
            format!(
                "refugium-sheet-v1 {digest} {}/{}\n{}",
                i + 1,
                chunks.len(),
                std::str::from_utf8(chunk).unwrap()
            )
        })
        .collect();
    records.extend(seeds.iter().cloned());
    photo(&records, None)
}

/// E-SIT-96: the reader takes a grown seed whatever the route's rule for its passphrase was; the
/// fingerprint, made with the passphrase typed, decides.
#[test]
fn ms_sheet_grown_passphrase_any_setting() {
    for (person, asks, own) in [
        ("owner", false, ""),
        ("owner", true, "own words"),
        ("owner", true, ""),
        ("alice", true, "own words"),
        ("alice", true, ""),
        ("alice", false, ""),
    ] {
        let (manifest, seeds) = fixture_with(person, asks, own);
        let frame = sheet_photo(&manifest, &seeds);
        let recovered: Value = serde_json::from_str(&frame.creator_manifest().unwrap()).unwrap();
        let mut asked = Vec::new();
        let r = verify(&recovered, &frame, |label| {
            asked.push(label.to_owned());
            if label == "key B" {
                Ok(Zeroizing::new(own.to_owned()))
            } else {
                typed(label)
            }
        });
        assert_eq!(r, Ok(()), "{person} {asks} {own:?}");
        assert_eq!(asked.iter().any(|l| l == "key B"), asks, "{asked:?}");
    }
}

/// E-SIT-96: another passphrase than the seed's own is refused by the fingerprint.
#[test]
fn ms_sheet_wrong_grown_passphrase_refused() {
    let (manifest, seeds) = fixture_with("owner", true, "own words");
    let sheet = crate::sheet::scanner_batch(&seeds.join("\n")).unwrap();
    let r = verify(&manifest, &sheet, |label| {
        if label == "key B" {
            Ok(Zeroizing::new("other".to_owned()))
        } else {
            typed(label)
        }
    });
    assert_eq!(
        r,
        Err("The recovered seed and passphrase did not reproduce key B.".to_owned())
    );
}
