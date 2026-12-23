//! A clean public record can settle a damaged copy only for its own slot.
use super::super::scanner_batch;

#[test]
fn clean_reread_must_match_the_specific_damaged_public_record() {
    let cards = ["mr1abcdef", "mr1nnnnnn", "mr1qqqqqq", "mr1xxxxxx"];
    let manifest = serde_json::json!({
        "scope": "holder",
        "holder": {"person": "heir1", "role": "heir"},
        "seeds": [],
        "public_records": cards,
    })
    .to_string();
    let digest = crate::session::sha256_hex(manifest.as_bytes());
    let batch = format!("refugium-sheet-v1 {digest} 1/1\n{manifest}\nmr1abcde\n");
    let error = scanner_batch(&format!("{batch}{}\n", cards[3]))
        .err()
        .unwrap();
    assert!(error.contains("CORRECTION NEEDED"), "{error}");
    assert!(scanner_batch(&format!("{batch}{}\n", cards[0])).is_ok());
}

#[test]
fn holder_readback_rejects_other_participants_valid_manifest() {
    let kit = |person: &str, octet| {
        let seed = mr_codec::root::entropy_plate_string(&[octet; 32]).unwrap();
        let manifest = serde_json::json!({
            "scope": "holder", "holder": {"person": person, "role": "creator"},
            "network": "signet", "plan_id": "abcdef01",
            "seeds": [{
                "slot":"root 1", "letter":"A", "person":person, "role":"creator",
                "words":24, "parent":null, "index":null, "asks_passphrase":true,
                "fingerprint":null, "ms1_sha256":crate::session::sha256_hex(seed.as_bytes()),
                "records":[], "hot_keys":[]
            }],
            "public_records": []
        });
        let raw = manifest.to_string();
        let digest = crate::session::sha256_hex(raw.as_bytes());
        let header = format!("refugium-sheet-v1 {digest} 1/1\n{raw}");
        let frame = scanner_batch(&format!("{header}\n{seed}")).unwrap();
        crate::holder_restore::verify(&manifest, &frame, mr_codec::Network::Signet, |_| {
            panic!("there is no verifiable passphrase for this isolated root")
        })
        .unwrap();
        (header, frame)
    };
    let (liz, _) = kit("liz", 4);
    let (other, frame) = kit("brian", 5);
    assert!(frame.matches_creator_parts(&[other]));
    assert!(!frame.matches_creator_parts(&[liz]));
}
