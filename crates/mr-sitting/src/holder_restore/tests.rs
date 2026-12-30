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
    // A plate that names only another wallet, beside one that names this one,
    // is said by the end of a string on it, wherever it stands in the packet.
    let mixed = plates_naming(&original, |t, i| {
        if i == 0 {
            t
        } else {
            vec![[0xde, 0xad, 0xbe, 0xef]]
        }
    });
    let stray = |plate: &String| {
        format!(
            " The key plate with a string that ends in {} was made for another wallet. Its key may be in both wallets, or the plate may have been put in by mistake. Compare the first two addresses with ones you know.",
            &plate[plate.len() - 8..]
        )
    };
    assert_eq!(run(&mixed).unwrap(), format!("{said}{}", stray(&mixed[1])));
    let turned = [mixed[1].clone(), mixed[0].clone()];
    assert_eq!(run(&turned).unwrap(), format!("{said}{}", stray(&mixed[1])));
}

/// An addendum of the fixture's card with the shapes `templates`, on seats @0,
/// @2 and, where a template holds it, the parent's @1; with its records (@0,
/// @2, then @1) and the fixture's manifest.
fn addendum(templates: &[&str]) -> (Value, Vec<String>, Vec<String>) {
    use mr_codec::api::{CreateRequest, ScriptedIo, create};
    let (original, _) = fixture();
    let public = Vec::<String>::deserialize(&original["public_records"]).unwrap();
    let parent: Vec<&str> = public
        .iter()
        .filter(|s| s.starts_with("mr1"))
        .map(String::as_str)
        .collect();
    let dan = mr_codec::seeds::Seed::from_entropy(
        mr_codec::seeds::SeedLanguage::English,
        &[0x35; 32],
        "",
    )
    .unwrap();
    let record = public.iter().find_map(|s| s.strip_prefix("@0=")).unwrap();
    let mut records = vec![
        format!("@0={record}"),
        format!(
            "@2=[{}/270028h/1h/2h]{}",
            dan.master_fingerprint(),
            dan.xpub_at(&"m/270028h/1h/2h".parse().unwrap(), Network::Signet)
                .unwrap()
        ),
    ];
    if templates.iter().any(|t| t.contains("@1")) {
        records.push(
            public
                .iter()
                .find(|s| s.starts_with("@1=["))
                .unwrap()
                .clone(),
        );
    }
    let mut req = CreateRequest::default();
    req.addendum_to = Some(parent.join(" "));
    req.no_other_addenda = true;
    let dir = tempfile::tempdir().unwrap();
    let shapes = dir.path().join("shapes.txt");
    let text: Vec<String> = templates
        .iter()
        .map(|t| format!("template {t}\nslots none\n"))
        .collect();
    std::fs::write(&shapes, text.join("\n")).unwrap();
    req.shapes = Some(shapes);
    req.keys.keys = records.clone();
    req.word1 = vec![format!("@2={}", dan.word1())];
    req.role = vec![
        "alice=creator:B".into(),
        "bob=cosigner:C".into(),
        format!("dan=cosigner:{}", char::from(b'A' + dan.letter())),
    ];
    req.preset = Some("none".into());
    req.height = Some(1_000_000);
    req.time = Some(1_900_000_000);
    req.accept_tip = true;
    req.no_other_cards_on_these_paths = true;
    let mut io = ScriptedIo::new("bob phone\n");
    let mint = create(req, Network::Signet, &mut io);
    let card = mint.result.unwrap().1.unwrap();
    (original, card.strings, records)
}

/// A key plate of `plate` (`@n=mk1…`) that names `ties`.
fn naming(plate: &str, ties: Vec<[u8; 4]>) -> String {
    let (binding, strings) = plate.split_once('=').unwrap();
    let strings: Vec<&str> = strings.split(' ').collect();
    let mut card = mk_codec::decode(&strings).unwrap();
    card.wallet_ties = ties;
    format!("{binding}={}", mk_codec::encode(&card).unwrap().join(" "))
}

/// The addendum card `strings` with the keys of its first shape's seats written
/// into it, as an addendum of an upgraded card carries them.
fn keyed_first_shape(strings: &[String], records: &[String]) -> Vec<String> {
    let lines: Vec<&str> = strings.iter().map(String::as_str).collect();
    let card = mr_codec::chunked::decode_strings(&lines, Network::Signet).unwrap();
    let mut shapes: Vec<_> = (0..card.header.shape_count())
        .map(|k| card.shape(k).unwrap().descriptor().clone())
        .collect();
    let entry = |record: &str| {
        let (_, body) = record.split_once('=').unwrap();
        let xpub = mr_codec::plates::parse_record(1, body).unwrap().xpub;
        let mut entry = [0; 65];
        entry[..32].copy_from_slice(&xpub.chain_code.to_bytes());
        entry[32..].copy_from_slice(&xpub.public_key.serialize());
        entry
    };
    shapes[0].tlv.pubkeys = Some(vec![(0, entry(&records[0])), (1, entry(&records[1]))]);
    // A seat's entry stands in every shape that uses it: the second shape's
    // @2 is its own second key.
    if let Some(second) = shapes.get_mut(1) {
        second.tlv.pubkeys = Some(vec![(1, entry(&records[1]))]);
    }
    mr_codec::chunked::encode_card_shapes(&card.header, &shapes, Network::Signet).unwrap()
}

/// A packet that holds an addendum card and not its parent card. Plates that
/// name the parent's wallet or a third one stop the reading. Where only `mr
/// verify`'s want of the parent card stands against the plates, the reading
/// goes on and says so, with the note on a wallet that was not compared.
#[test]
fn holder_restore_says_an_addendum_without_its_parent() {
    use crate::native_restore::tests::plates_naming;
    let (original, strings, records) = addendum(&["wsh(multi(2,@0,@2))"]);
    let run = |card: &[String], own: &[String]| {
        let mut lines = card.to_vec();
        for p in own {
            match p.split_once('=').unwrap() {
                (binding, plates) if plates.starts_with("mk1") => {
                    lines.extend(plates.split(' ').map(|s| format!("{binding}={s}")));
                }
                _ => lines.push(p.clone()),
            }
        }
        let info = holder(&original, "helper", "executor", &[], &lines);
        let frame = crate::sheet::scanner_batch(&packet(&info, &[]).join("\n")).unwrap();
        verify(&info, &frame, Network::Signet, |_| {
            panic!("public kit prompted for a password")
        })
        .map(|(_, status)| status)
    };
    let cut = mr_codec::api::PlateUse::Cut;
    let plates_of = |card: &[String], records: &[String]| {
        mr_codec::api::record_plates(card.to_vec(), records.to_vec(), Network::Signet, cut).unwrap()
    };
    let own = plates_of(&strings, &records);
    assert_eq!(own.len(), 2);
    let parent = plates_naming(&original, |t, _| t);
    let parent_tie = mk_codec::decode(
        &parent[1]
            .split_once('=')
            .unwrap()
            .1
            .split(' ')
            .collect::<Vec<_>>(),
    )
    .unwrap()
    .wallet_ties;
    let third = vec![[0xde, 0xad, 0xbe, 0xef]];
    let all = |ties: &[[u8; 4]]| -> Vec<String> {
        own.iter().map(|p| naming(p, ties.to_vec())).collect()
    };
    // Seats @0 and @2 by their records, and the parent's plate of seat @1,
    // which the addendum does not use.
    let unused = |first: &str| vec![first.to_owned(), records[1].clone(), parent[1].clone()];
    let untied = naming(&own[0], Vec::new());
    // The addendum's own plates name it: nothing is said of the plates.
    let base = run(&strings, &own).unwrap();
    assert!(!base.contains("plate"), "{base}");
    for (name, plates) in [
        ("plates that name the parent's wallet", all(&parent_tie)),
        ("plates that name a third wallet", all(&third)),
    ] {
        assert_eq!(
            run(&strings, &plates),
            Err("The holder's assigned recovery records disagree.".to_owned()),
            "{name}"
        );
    }
    let warning = "No key plate was found to name a wallet of this addendum. The plates may have been made for its parent card, or for another wallet. Compare the first two addresses with ones you know.";
    let warned = Ok(format!("{base} {warning}"));
    for (name, plates) in [
        ("the parent's plate of an unused seat", unused(&records[0])),
        ("that plate beside an untied one", unused(&untied)),
    ] {
        assert_eq!(run(&strings, &plates), warned, "{name}");
    }

    // Two shapes, the first one's keys on the card, and no record of @1: the
    // second shape's wallet cannot be compared.
    let (_, strings, records) = addendum(&["wsh(multi(2,@0,@2))", "wsh(multi(2,@1,@2))"]);
    let keyed = keyed_first_shape(&strings, &records);
    let own = plates_of(&keyed, &records);
    assert_eq!(own.len(), 3);
    let of = |seat: &str| own.iter().find(|p| p.starts_with(seat)).unwrap().clone();
    let (zero, two) = (of("@0="), of("@2="));
    let note =
        "note: the wallet that the key plates name was not compared: the key of seat @1 is missing";
    let base = run(&keyed, &[records[0].clone(), records[1].clone()]).unwrap();
    assert!(!base.contains("plate"), "{base}");
    let plates = [naming(&zero, parent_tie.clone()), naming(&two, parent_tie)];
    assert_eq!(
        run(&keyed, &plates),
        Ok(format!("{base} {warning} {note}")),
        "the first shape keyed"
    );
    // A stray plate beside that note: the note stands last.
    let plates = [zero.clone(), naming(&two, third)];
    let end = &plates[1][plates[1].len() - 8..];
    let stray = format!(
        "The key plate with a string that ends in {end} was made for another wallet. Its key may be in both wallets, or the plate may have been put in by mistake. Compare the first two addresses with ones you know."
    );
    assert_eq!(
        run(&keyed, &plates),
        Ok(format!("{base} {stray} {note}")),
        "a stray plate and a note"
    );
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
