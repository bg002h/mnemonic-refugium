use super::*;
use crate::creator_verify::tests::{fixture, photo, write_public_fixture};
use serde_json::json;

fn packet(data: &Value, seeds: &[&str]) -> Vec<String> {
    let raw = data.to_string();
    let id = crate::session::sha256_hex(raw.as_bytes());
    let parts = raw.as_bytes().chunks(512).collect::<Vec<_>>();
    let mut records = parts
        .iter()
        .enumerate()
        .map(|(i, s)| {
            format!(
                "refugium-sheet-v1 {id} {}/{}\n{}",
                i + 1,
                parts.len(),
                std::str::from_utf8(s).unwrap()
            )
        })
        .collect::<Vec<_>>();
    records.extend(seeds.iter().map(|s| s.to_string()));
    records
}

fn holder(original: &Value, owner: &str, role: &str, slots: &[usize], records: &[String]) -> Value {
    json!({"holder":{"person":owner,"role":role}, "network":"signet","scope":"holder","plan_id":"abcdef01",
        "seeds":slots.iter().map(|&i|&original["seeds"][i]).collect::<Vec<_>>(),"public_records":records})
}

#[test]
fn holder_scan_and_photo_reproduce_assigned_keys_without_the_creators_other_seeds() {
    let (original, seeds) = fixture();
    let public = Vec::<String>::deserialize(&original["public_records"])
        .unwrap()
        .into_iter()
        .filter(|s| {
            s.starts_with("mr1")
                || s.starts_with("card digest: ")
                || s.starts_with("@1=")
                || s.starts_with("--seat-check ") && s.contains(":@1=")
        })
        .collect::<Vec<_>>();
    let info = holder(&original, "bob", "cosigner", &[2, 3], &public);
    let qr = packet(&info, &[&seeds[2], &seeds[3]]);
    let batch = qr.join("\r\n");
    write_public_fixture("MR_SITTING_TEST_HOLDER_BATCH", batch.as_bytes());
    for frame in [
        crate::sheet::scanner_batch(&batch).unwrap(),
        photo(&qr, Some("MR_SITTING_TEST_HOLDER_PNG")),
    ] {
        let recovered = serde_json::from_str(&frame.creator_manifest().unwrap()).unwrap();
        let mut asks = Vec::new();
        let (text, summary) = verify(&recovered, &frame, Network::Signet, |label| {
            asks.push(label.to_owned());
            Ok(Zeroizing::new(
                "public test independent passphrase".to_owned(),
            ))
        })
        .unwrap();
        assert_eq!(asks, ["key C"]);
        assert!(summary.contains("2 assigned"));
        assert!(
            text.contains("seat key: seat @1")
                && !text.contains("seat @0")
                && !text.contains("ms1")
        );
        assert!(
            verify(&recovered, &frame, Network::Signet, |_| Ok(Zeroizing::new(
                "wrong".into()
            )))
            .is_err()
        );
        let mut wrong = recovered.clone();
        wrong["holder"]["person"] = json!("alice");
        assert!(
            verify(&wrong, &frame, Network::Signet, |_| panic!(
                "wrong holder privacy gate"
            ))
            .is_err()
        );
        let mut wrong = recovered.clone();
        wrong["seeds"][1]["index"] = json!(14);
        assert!(
            verify(&wrong, &frame, Network::Signet, |_| Ok(Zeroizing::new(
                "public test independent passphrase".into()
            )))
            .is_err()
        );
    }
}

#[test]
fn isolated_root_is_recoverable_without_asking_an_unverifiable_password() {
    let (original, seeds) = fixture();
    let info = holder(&original, "owner", "creator", &[0], &[]);
    let frame = crate::sheet::scanner_batch(&packet(&info, &[&seeds[0]]).join("\n")).unwrap();
    let (public, summary) = verify(&info, &frame, Network::Signet, |_| {
        panic!("root passphrase cannot be tested")
    })
    .unwrap();
    assert!(public.is_empty() && summary.contains("passphrase remains unverified"));
    let mut foreign = info.clone();
    foreign["scope"] = json!("creator");
    assert!(verify(&foreign, &frame, Network::Signet, |_| panic!()).is_err());
}

#[test]
fn executor_public_only_subset_decodes_plate_and_refuses_secret_export() {
    let (original, _) = fixture();
    let records = Vec::<String>::deserialize(&original["public_records"]).unwrap();
    let cards = records
        .iter()
        .filter(|s| s.starts_with("mr1"))
        .cloned()
        .collect::<Vec<_>>();
    let keys = records
        .iter()
        .filter(|s| s.starts_with('@'))
        .cloned()
        .collect();
    let plates = mr_codec::api::record_plates(
        cards.clone(),
        keys,
        Network::Signet,
        mr_codec::api::PlateUse::Cut,
    )
    .unwrap();
    let (binding, chunks) = plates[1].split_once('=').unwrap();
    let mut subset = records
        .into_iter()
        .filter(|s| {
            s.starts_with("mr1")
                || s.starts_with("card digest: ")
                || s.starts_with("--seat-check ") && s.contains(":@1=")
        })
        .collect::<Vec<_>>();
    subset.extend(chunks.split_whitespace().map(|s| format!("{binding}={s}")));
    let info = holder(&original, "helper", "executor", &[], &subset);
    let frame = crate::sheet::scanner_batch(&packet(&info, &[]).join("\n")).unwrap();
    let (text, result) = verify(&info, &frame, Network::Signet, |_| {
        panic!("public kit prompted for a password")
    })
    .unwrap();
    assert!(result.starts_with("Public-only") && text.contains("@1=mk1") && !text.contains("@0="));
    for bad in [
        "# copy secret here",
        "ms1-invalid",
        "card digest: 12345678\nsecret",
        "--seat-check 0000000000000000:@1=sc:0000-0000-0000-0000-0000-0000-0000-0000",
    ] {
        let mut info = info.clone();
        info["public_records"]
            .as_array_mut()
            .unwrap()
            .push(json!(bad));
        assert!(verify(&info, &frame, Network::Signet, |_| panic!()).is_err());
    }
    let mut dropped = info.clone();
    dropped["public_records"].as_array_mut().unwrap().pop();
    assert!(verify(&dropped, &frame, Network::Signet, |_| panic!()).is_err());
}

#[test]
fn creator_holder_checks_only_present_root_links_and_emergency_seed_passwords() {
    let (original, seeds) = fixture();
    let mut info = holder(&original, "alice", "creator", &[0, 1], &[]);
    info["seeds"][0]["person"] = json!("alice");
    info["seeds"][1]["person"] = json!("alice-emergency");
    info["seeds"][1]["asks_passphrase"] = json!(true);
    let frame =
        crate::sheet::scanner_batch(&packet(&info, &[&seeds[0], &seeds[1]]).join("\r")).unwrap();
    let callback = |label: &str| {
        Ok(Zeroizing::new(
            match label {
                "root 1" => "public test root passphrase",
                "key B" => "",
                _ => panic!(),
            }
            .to_owned(),
        ))
    };
    let (_, summary) = verify(&info, &frame, Network::Signet, callback).unwrap();
    assert!(summary.contains("children included here"));
    assert!(
        verify(&info, &frame, Network::Signet, |_| Ok(Zeroizing::new(
            String::new()
        )))
        .unwrap_err()
        .contains("did not reproduce")
    );
    let mut other = info.clone();
    other["seeds"][1]["role"] = json!("cosigner");
    assert!(
        verify(&other, &frame, Network::Signet, |_| panic!(
            "foreign emergency seat"
        ))
        .is_err()
    );
}

#[test]
fn independently_derive_every_public_seat_marked_with_a_held_letter() {
    let (original, seeds) = fixture();
    let path = "m/270028h/1h/3h";
    let foreign = Seed::from_entropy(SeedLanguage::English, &[0x29; 32], "").unwrap();
    let xpub = foreign
        .xpub_at(&path.parse().unwrap(), Network::Signet)
        .unwrap();
    let line = mr_codec::seatkey::line_text(3, "letter C", path, &xpub, None);
    let info = holder(
        &original,
        "bob",
        "cosigner",
        &[2],
        std::slice::from_ref(&line),
    );
    let frame = crate::sheet::scanner_batch(&packet(&info, &[&seeds[2]]).join("\n")).unwrap();
    assert!(
        verify(&info, &frame, Network::Signet, |_| Ok(Zeroizing::new(
            "public test independent passphrase".into()
        )))
        .is_err()
    );
    let unsafe_text = line.replace("(letter C)", "(typed @do-not-export-this, letter C)");
    let info = holder(&original, "helper", "executor", &[], &[unsafe_text]);
    let frame = crate::sheet::scanner_batch(&packet(&info, &[]).join("\n")).unwrap();
    assert!(verify(&info, &frame, Network::Signet, |_| panic!()).is_err());
}

/// The key plates of a holder's packet are judged by the wallet that all keys
/// make: none named is said beside the result, another one stops the restore;
/// with a seat's key missing there is no verdict.
#[test]
fn holder_restore_judges_what_the_key_plates_name() {
    use crate::native_restore::tests::plates_naming;
    let (original, _) = fixture();
    let records = Vec::<String>::deserialize(&original["public_records"]).unwrap();
    let run = |plates: &[String]| {
        let mut own = records
            .iter()
            .filter(|s| {
                s.starts_with("mr1")
                    || s.starts_with("card digest: ")
                    || plates.iter().any(|p| {
                        let (binding, _) = p.split_once('=').unwrap();
                        s.starts_with("--seat-check ") && s.contains(&format!(":{binding}="))
                    })
            })
            .cloned()
            .collect::<Vec<_>>();
        for p in plates {
            let (binding, strings) = p.split_once('=').unwrap();
            own.extend(strings.split(' ').map(|s| format!("{binding}={s}")));
        }
        let info = holder(&original, "helper", "executor", &[], &own);
        let frame = crate::sheet::scanner_batch(&packet(&info, &[]).join("\n")).unwrap();
        verify(&info, &frame, Network::Signet, |_| {
            panic!("public kit prompted for a password")
        })
        .map(|(_, status)| status)
    };
    let none =
        " These key plates name no wallet. Compare the first two addresses with ones you know.";
    let tied = plates_naming(&original, |t, _| t);
    let said = run(&tied).unwrap();
    assert!(!said.contains("wallet. Compare"), "{said}");
    let untied = plates_naming(&original, |_, _| Vec::new());
    assert_eq!(run(&untied).unwrap(), format!("{said}{none}"));
    let odd = plates_naming(&original, |_, _| vec![[0xde, 0xad, 0xbe, 0xef]]);
    assert_eq!(run(&odd).unwrap_err(), CONFLICT);
    // Seat @0's key is missing: nothing to compare with.
    assert_eq!(run(&odd[1..]).unwrap(), run(&tied[1..]).unwrap());
}

/// E-SIT-96: the holder's reader takes the owner's grown seed with and without a passphrase.
#[test]
fn ms_holder_sheet_grown_passphrase_any_setting() {
    for (asks, own) in [(false, ""), (true, "own words"), (true, "")] {
        let (original, seeds) = crate::creator_verify::tests::fixture_with("owner", asks, own);
        let public = Vec::<String>::deserialize(&original["public_records"])
            .unwrap()
            .into_iter()
            .filter(|s| {
                s.starts_with("mr1")
                    || s.starts_with("card digest: ")
                    || s.starts_with("@0=")
                    || s.starts_with("--seat-check ") && s.contains(":@0=")
            })
            .collect::<Vec<_>>();
        let info = holder(&original, "owner", "creator", &[0, 1], &public);
        let batch = packet(&info, &[&seeds[0], &seeds[1]]).join("\n");
        let frame = crate::sheet::scanner_batch(&batch).unwrap();
        let r = verify(&info, &frame, Network::Signet, |label| {
            Ok(Zeroizing::new(match label {
                "root 1" => "public test root passphrase".to_owned(),
                "key B" => own.to_owned(),
                l => panic!("{l}"),
            }))
        });
        let (_, summary) = r.unwrap_or_else(|e| panic!("{asks} {own:?}: {e}"));
        assert!(summary.contains("2 assigned"), "{summary}");
    }
}
