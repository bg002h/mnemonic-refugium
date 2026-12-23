//! Spec PR 59 (journeys round 7, R7-2; errata E57 "R7-2"): the seat check
//! made wallet-specific, `sc:` and 32 hex digits in two halves (spec §7
//! `member`). Each test is one TRACE row; the function name is the row's
//! name. The values are the spec's own test vectors, computed by the spec
//! thread with Python's `hashlib`; here they are recomputed from the bytes
//! the spec gives, and the library must produce them.

use bitcoin::hashes::{Hash, sha256};

/// The spec's set id for the three-seat card (§7 `member`).
const SET_ID: &str = "17df92c526428c7b";

/// BIP 32 test vectors 1, 2 and 3: each master key's chain code and
/// compressed key, as the spec gives them.
const TV: [(&str, &str); 3] = [
    (
        "873dff81c02f525623fd1fe5167eac3a55a049de3d314bb42ee227ffed37d508",
        "0339a36013301597daef41fbe593a02cc513d0b55527ec2df1050e2e8ff49c85c2",
    ),
    (
        "60499f801b896d83179a4374aeb7822aaeaceaa0db1f85ee3e904c4defbd9689",
        "03cbcaa9c98c877a26977d00825c956a238e8dddfbd322cce4f74b0b5bd6ace4a7",
    ),
    (
        "01d28a3e53cffa419ec122c968b3259e16b65076495494d97cae10bbfec3c36f",
        "03683af1ba5743bdfc798cf814efeeab2735ec52d95eced528e692b8e34c4e5669",
    ),
];

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

fn id(s: &str) -> [u8; 8] {
    hex(s).try_into().expect("8 bytes")
}

fn keys() -> Vec<([u8; 32], [u8; 33])> {
    TV.iter()
        .map(|(cc, k)| {
            (
                hex(cc).try_into().expect("32 bytes"),
                hex(k).try_into().expect("33 bytes"),
            )
        })
        .collect()
}

fn sha(parts: &[&[u8]]) -> String {
    let mut v = Vec::new();
    for p in parts {
        v.extend_from_slice(p);
    }
    bitcoin::hex::DisplayHex::to_lower_hex_string(&sha256::Hash::hash(&v).to_byte_array()[..])
}

fn grouped(h: &str) -> String {
    let g: Vec<&str> = (0..h.len() / 4).map(|k| &h[4 * k..4 * k + 4]).collect();
    format!("sc:{}", g.join("-"))
}

#[test]
fn jf7_r72_seat_check_spec_vectors() {
    // The three-seat card of BIP 32 test vectors 1 to 3's master keys.
    let k = keys();
    let want = [
        "sc:fe28-2294-e1d5-c4f0-146d-9d55-9651-902f",
        "sc:5d5a-945b-d8e7-459d-a7ff-0c47-ac45-da99",
        "sc:47a4-fda6-7e26-fb8d-ae6a-0285-b6d3-94f9",
    ];
    for (i, w) in want.iter().enumerate() {
        assert_eq!(
            mr_codec::render::seat_check_over(&id(SET_ID), i as u8, &k),
            *w,
            "seat @{i}"
        );
    }
    // The master keys are BIP 32's: TV1's seed 000102…0f gives seat @0's.
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let seed: Vec<u8> = (0u8..16).collect();
    let m = bitcoin::bip32::Xpriv::new_master(bitcoin::Network::Bitcoin, &seed).expect("master");
    let x = bitcoin::bip32::Xpub::from_priv(&secp, &m);
    assert_eq!(
        (x.chain_code.to_bytes(), x.public_key.serialize()),
        k[0],
        "TV1's master"
    );
    // Each half recomputed from the spec's bytes: seat @0's key-half
    // preimage is 84 bytes, its wallet-half preimage 218.
    let sid = id(SET_ID);
    let kpre: Vec<u8> = [&b"mr1/sc-key"[..], &sid, &[0], &k[0].0, &k[0].1].concat();
    assert_eq!(kpre.len(), 84);
    assert!(sha(&[&kpre]).starts_with("fe282294e1d5c4f06bae6d2c"));
    let mut wpre: Vec<u8> = [&b"mr1/sc-wallet"[..], &sid, &[0, 3]].concat();
    for (cc, key) in &k {
        wpre.extend_from_slice(cc);
        wpre.extend_from_slice(key);
    }
    assert_eq!(wpre.len(), 218);
    assert!(sha(&[&wpre]).starts_with("146d9d559651902fbbf6c31f7f546082"));
    // The committed codec vector (`mr vectors`).
    let path = format!(
        "{}/tests/vectors/m3_render_seat_check_vec_bip32_tv1.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let j: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("vector committed"))
            .expect("json");
    assert_eq!(j["set_id"], SET_ID);
    for (i, w) in want.iter().enumerate() {
        assert_eq!(j["seat_checks"][i], *w, "vector seat @{i}");
        assert_eq!(j["seats"][i]["chain_code"], TV[i].0);
        assert_eq!(j["seats"][i]["key"], TV[i].1);
    }
}

#[test]
fn jf7_r72_seat_check_halves_follow_the_keys() {
    let sc = |sid: &str, i: u8, k: &[([u8; 32], [u8; 33])]| {
        mr_codec::render::seat_check_over(&id(sid), i, k)
    };
    let k = keys();
    // Another set id changes both halves.
    assert_eq!(
        sc("17df92c526428c7c", 0, &k),
        "sc:b51c-70ac-37e6-613c-dd92-3928-0232-15b7"
    );
    // Seats @1 and @2's entries swapped: seat @0's wallet half alone.
    let swapped = vec![k[0], k[2], k[1]];
    assert_eq!(
        sc(SET_ID, 0, &swapped),
        "sc:fe28-2294-e1d5-c4f0-4054-010f-a4ef-4b54"
    );
    // Their keys alone swapped, each chain code kept.
    let keys_swapped = vec![k[0], (k[1].0, k[2].1), (k[2].0, k[1].1)];
    assert_eq!(
        sc(SET_ID, 0, &keys_swapped),
        "sc:fe28-2294-e1d5-c4f0-6491-623e-6924-a804"
    );
    // Seat @1's chain code replaced by seat @0's: both halves at @1, the
    // wallet half alone at @0 and @2.
    let cc = vec![k[0], (k[0].0, k[1].1), k[2]];
    assert_eq!(
        sc(SET_ID, 1, &cc),
        "sc:2d0c-4ac1-26ad-f134-fbea-3010-e11b-b6d6"
    );
    assert_eq!(
        sc(SET_ID, 0, &cc),
        "sc:fe28-2294-e1d5-c4f0-fa14-ba00-8494-0a22"
    );
    assert_eq!(
        sc(SET_ID, 2, &cc),
        "sc:47a4-fda6-7e26-fb8d-3d2c-1313-1b15-9919"
    );
    // Must not be produced, at seat @0: a key half without the set id and
    // seat index, with the set id but no seat index, over the key before
    // its chain code; the wallet hash alone in all 32 digits; review r233's
    // 40-bit halves; the former one-key value.
    let got = sc(SET_ID, 0, &k);
    let sid = id(SET_ID);
    for (bad, what) in [
        (sha(&[b"mr1/sc-key", &k[0].0, &k[0].1]), "0e996e00d93f1df0"),
        (
            sha(&[b"mr1/sc-key", &sid, &k[0].0, &k[0].1]),
            "6b31b1a3d8a59a8d",
        ),
        (
            sha(&[b"mr1/sc-key", &sid, &[0], &k[0].1, &k[0].0]),
            "3447ef57d47c1351",
        ),
    ] {
        assert!(bad.starts_with(what), "{what}: {bad}");
        assert!(!got.replace('-', "").starts_with(&format!("sc:{what}")));
    }
    for bad in [
        "sc:146d-9d55-9651-902f-bbf6-c31f-7f54-6082",
        "sc:fe28-2294-e114-6d9d-5596",
        "sc:d3f5-7d6c-628c-99c4-1d6c",
    ] {
        assert_ne!(got, bad);
    }
    assert_eq!(
        grouped(&sha(&[b"mr1/sc", &k[0].0, &k[0].1])[..20]),
        "sc:d3f5-7d6c-628c-99c4-1d6c"
    );
}

#[test]
fn jf7_r72_former_form_refused_before_a_shared_prefix() {
    // Spec §5c (review r237 N-5, r238 M-2): a former-form value whose set id
    // prefix matches two given cards is refused with the former-form text,
    // before the refusal of a prefix two given cards share.
    use mr_codec::seatcheck::{Refusal, parse, resolve};
    let v = parse("aaaaaaaa:@1=sc:d3f5-7d6c-628c-99c4-1d6c").expect("a former form parses");
    let cards = vec![
        ("aaaaaaaa11111111".to_owned(), 3),
        ("aaaaaaaa22222222".to_owned(), 3),
    ];
    match resolve(&[v], &cards, false, false) {
        Err(Refusal::Error(e)) => {
            let t = e.to_string();
            assert!(
                t.contains("`--seat-check` value 1 is a seat check in a former form (20 hex digits): re-print your kit notes from the kit's re-mint note (`create` or `upgrade` again, which gives the same card), and give the new value"),
                "{t}"
            );
            assert!(!t.contains("give the full set id"), "{t}");
        }
        other => panic!("{other:?}"),
    }
}
