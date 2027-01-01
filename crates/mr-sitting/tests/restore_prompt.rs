//! `restore-sheet`'s seat check question on a card without fingerprints: what
//! it tells its reader to do can be done (errata E-SIT-86).

use crate::common::{self, Opts, RuntimeDir};
use mr_codec::Network;
use mr_codec::seeds::{Seed, SeedLanguage};
use sha2::{Digest, Sha256};
use std::fmt::Write;

/// Runs `mr` with `a`; its exit code and stdout.
fn mr(a: Vec<String>) -> (u8, String) {
    std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || {
            let cli = mr_cli::parse_cli(&a).expect("arguments");
            let mut r = mr_codec::app::common::Report::default();
            match mr_cli::run(cli, &mut r) {
                Ok(code) => (code, r.out.join("\n")),
                Err(f) => panic!("{}: {}", f.code, f.message),
            }
        })
        .expect("spawn")
        .join()
        .expect("mr")
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

#[test]
fn ms_restore_sheet_seat_check_question_says_the_way_on() {
    // Public test seeds: letters A and B, 16 bytes.
    let seeds: Vec<Seed> = [0x05, 0x15]
        .map(|b| Seed::from_entropy(SeedLanguage::English, &[b; 16], "").expect("a seed"))
        .into();
    let mut a = s(&[
        "mr",
        "create",
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(4320))))",
        "--network",
        "testnet",
        "--height",
        "1000000",
        "--time",
        "1900000000",
        "--accept-tip",
        "--no-other-cards-on-these-paths",
        "--preset",
        "none",
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--seat-map",
        "A,B",
        "--role",
        "alice=creator:A,B",
        "--keys",
    ]);
    for (i, seed) in seeds.iter().enumerate() {
        let path = format!("270028'/1'/{i}'");
        let x = seed
            .xpub_at(
                &format!("m/{path}").parse().expect("a path"),
                Network::Testnet,
            )
            .expect("an xpub");
        a.push(format!("@{i}=[{}/{path}]{x}", seed.master_fingerprint()));
    }
    let (code, text) = mr(a);
    assert_eq!(code, 0, "{text}");
    let card: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("mr1"))
        .map(str::to_owned)
        .collect();
    assert!(!card.is_empty(), "{text}");

    let rt = RuntimeDir::new();
    let mut p = common::Pty::start(
        &common::sitting_bin(),
        &["restore-sheet", "--scan", "--network", "testnet"],
        &Opts::wrapped(&rt.0),
    );
    p.wait_for("\x1b[?1049h");
    p.settle();
    let plates = [[0x05; 16], [0x15; 16]]
        .map(|e| mr_codec::root::entropy_plate_string(&e).expect("a plate"));
    for l in card
        .iter()
        .map(String::as_str)
        .chain(plates.iter().map(|x| x.as_str()))
    {
        p.send(&format!("{l}\r"));
        p.settle();
    }
    // Ctrl-G: the plates alone.
    p.send("\x07");
    for _ in 0..2 {
        p.wait_for("(hidden; Enter for none):");
        p.send("\r");
    }
    p.wait_for("Independent seat check for @0 of set ");
    p.wait_for(". Scan the previously confirmed value from the holder or kit notes. If your kit gives none for this seat (kits of a card without fingerprints give none for their own seats), press Enter twice to stop and run `mr export` with the same card, seeds and plates and `--accept-unconfirmed-seeds`:");
    // As it says: Enter twice stops the run.
    p.send("\r");
    p.wait_for("Enter stops recovery.");
    p.send("\r");
    assert_eq!(p.finish(), i32::from(mr_cli::exit_codes::INVALID));

    // As it says: `mr export` with the same card and seeds, and that flag.
    let export = |flags: &[&str]| {
        let mut a = s(&["mr", "export"]);
        a.extend(card.iter().cloned());
        a.extend(s(&["--network", "testnet", "--no-child-discovery"]));
        a.extend(s(&["--height", "1000000", "--time", "1900000000"]));
        a.extend(s(flags));
        let words: Vec<String> = seeds.iter().map(|x| x.words_text().to_string()).collect();
        let file = rt.0.join("seeds");
        std::fs::write(&file, words.join("\n") + "\n").expect("the seeds");
        let mode = std::os::unix::fs::PermissionsExt::from_mode(0o600);
        std::fs::set_permissions(&file, mode).expect("the file's mode");
        a.extend(["--seeds-file".to_owned(), file.display().to_string()]);
        mr(a)
    };
    let (code, text) = export(&["--accept-unconfirmed-seeds"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("scantxoutset"), "{text}");
}

/// One seed's card whose passphrase is `pass`, and the seed's plate.
fn one_seed_card(pass: &str) -> Vec<String> {
    let e = [0x05; 16];
    let seed = Seed::from_entropy(SeedLanguage::English, &e, pass).expect("a seed");
    let mut a = s(&[
        "mr",
        "create",
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(4320))))",
        "--network",
        "testnet",
        "--height",
        "1000000",
        "--time",
        "1900000000",
        "--accept-tip",
        "--no-other-cards-on-these-paths",
        "--preset",
        "none",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--seat-map",
        "A,A",
        "--role",
        "alice=creator:A",
        "--keys",
    ]);
    for i in 0..2 {
        let path = format!("270028'/1'/{i}'");
        let x = seed
            .xpub_at(
                &format!("m/{path}").parse().expect("a path"),
                Network::Testnet,
            )
            .expect("a key");
        a.push(format!("@{i}=[{}/{path}]{x}", seed.master_fingerprint()));
    }
    let (code, text) = mr(a);
    assert_eq!(code, 0, "{text}");
    let mut plates: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("mr1") && !l.contains(' '))
        .map(str::to_owned)
        .collect();
    assert!(!plates.is_empty(), "{text}");
    plates.push(
        mr_codec::root::entropy_plate_string(&e)
            .expect("a plate")
            .as_str()
            .to_owned(),
    );
    plates
}

/// `restore-sheet` with `flags` over the scanned lines `plates`, up to its passphrase question,
/// answered with `typed`.
fn ask(rt: &RuntimeDir, plates: &[String], flags: &[&str], typed: &str) -> common::Pty {
    let mut a = vec!["restore-sheet", "--scan", "--network", "testnet"];
    a.extend(flags);
    let mut p = common::Pty::start(&common::sitting_bin(), &a, &Opts::wrapped(&rt.0));
    p.wait_for("\x1b[?1049h");
    p.settle();
    for l in plates {
        p.send(&format!("{l}\r"));
        p.settle();
    }
    // Ctrl-G checks plates alone; an older sheet's metadata needs Ctrl-D.
    let sheet = plates[0].starts_with("refugium-sheet-v1 ");
    p.send(if sheet { "\x04" } else { "\x07" });
    p.wait_for("(hidden; Enter for none):");
    p.send(&format!("{typed}\r"));
    p
}

const REMOVED: &str = "mr-sitting: the passphrase from the prompt began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command.";

/// Errata E196: `restore-sheet` reads a passphrase as `verify` does.
#[test]
fn ms_restore_sheet_reads_a_passphrase_as_verify_does() {
    let rt = RuntimeDir::new();
    let plain = one_seed_card("TREZOR");
    let mut p = ask(&rt, &plain, &[], "TREZOR ");
    p.wait_for(REMOVED);
    p.wait_for("Signing keys for every wallet seat were reproduced.");
    assert_eq!(p.finish(), 0);

    let edge = one_seed_card("TREZOR ");
    let mut p = ask(&rt, &edge, &["--passphrase-exact"], "TREZOR ");
    p.wait_for("Signing keys for every wallet seat were reproduced.");
    assert_eq!(p.finish(), 0);

    // Without the flag: the note, then no match.
    let mut p = ask(&rt, &edge, &[], "TREZOR ");
    p.wait_for(REMOVED);
    p.wait_for("Enter stops recovery.");
    p.send("\r");
    assert_eq!(p.finish(), i32::from(mr_cli::exit_codes::INVALID));
}

/// Only spaces: the run ends with exit 8, and offers no further scan.
#[test]
fn ms_restore_sheet_refuses_a_passphrase_of_only_spaces() {
    let rt = RuntimeDir::new();
    let mut p = ask(&rt, &one_seed_card("TREZOR"), &[], "  ");
    p.wait_for("mr-sitting: the passphrase from the prompt held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, answer with an empty line.");
    assert_eq!(p.finish(), i32::from(mr_cli::exit_codes::REFUSED));
}

/// The lines a scan of an older recovery sheet gives: the sheet's metadata
/// parts, then the seed's plate. The wallet is [`one_seed_card`]'s, and its
/// passphrase is `pass`; `holder` makes the holder's own packet.
fn older_sheet(pass: &str, holder: bool) -> Vec<String> {
    let e = [0x05; 16];
    let seed = Seed::from_entropy(SeedLanguage::English, &e, pass).expect("a seed");
    let mut card = one_seed_card(pass);
    let plate = card.pop().expect("the seed's plate");
    let keys = [0, 1].map(|i| {
        let path = format!("270028'/1'/{i}'");
        seed.xpub_at(
            &format!("m/{path}").parse().expect("a path"),
            Network::Testnet,
        )
        .expect("a key")
    });
    let decoded = mr_codec::chunked::decode_strings(&card, Network::Testnet).expect("the card");
    let id = decoded.set_id();
    let mut public = card.clone();
    public.push(format!("card digest: {}", decoded.digest()));
    let mut records = Vec::new();
    for (i, key) in keys.iter().enumerate() {
        let record = format!("@{i}=[{}/270028'/1'/{i}']{key}", seed.master_fingerprint());
        let check = mr_codec::render::seat_check_xpubs(id.as_bytes(), i as u8, &keys);
        public.push(record.clone());
        public.push(format!("--seat-check {id}:@{i}={check}"));
        records.push(record);
    }
    let mut manifest = serde_json::json!({
        "scope": if holder { "holder" } else { "creator" },
        "network": "testnet",
        "plan_id": "abcdef01",
        "public_records": public,
        "seeds": [{
            "slot": "key A", "letter": "A", "person": "alice", "role": "creator", "words": 12,
            "parent": null, "index": null, "asks_passphrase": true,
            "fingerprint": seed.master_fingerprint().to_string(),
            "ms1_sha256": sha256_hex(plate.as_bytes()),
            "records": records, "hot_keys": [],
        }],
    });
    if holder {
        manifest["holder"] = serde_json::json!({"person": "alice", "role": "creator"});
    }
    let raw = manifest.to_string();
    let digest = sha256_hex(raw.as_bytes());
    let parts: Vec<&[u8]> = raw.as_bytes().chunks(512).collect();
    let mut lines = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        lines.push(format!(
            "refugium-sheet-v1 {digest} {}/{}",
            i + 1,
            parts.len()
        ));
        lines.push(std::str::from_utf8(part).expect("ASCII").to_owned());
    }
    lines.push(plate);
    lines
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hex = String::new();
    for b in Sha256::digest(bytes) {
        write!(hex, "{b:02x}").expect("a string takes it");
    }
    hex
}

/// An older creator sheet's passphrase question reads as the plates' does.
#[test]
fn ms_restore_sheet_older_creator_sheet_reads_a_passphrase_as_verify_does() {
    let rt = RuntimeDir::new();
    let mut p = ask(&rt, &older_sheet("TREZOR", false), &[], "TREZOR ");
    p.wait_for(REMOVED);
    p.wait_for(
        "Creator recovery sheet verified. Every seed, signing key and wallet record matched.",
    );
    assert_eq!(p.finish(), 0);
}

/// An older holder sheet's passphrase question reads as the plates' does.
#[test]
fn ms_restore_sheet_older_holder_sheet_reads_a_passphrase_as_verify_does() {
    let rt = RuntimeDir::new();
    let mut p = ask(&rt, &older_sheet("TREZOR", true), &["--holder"], "TREZOR ");
    p.wait_for(REMOVED);
    p.wait_for("Holder packet read. 1 assigned seed backup(s) recovered; all included signing-key records reproduced.");
    assert_eq!(p.finish(), 0);
}
