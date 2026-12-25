//! Kits plan A, step S1: the kit request, the check file and the check code
//! (`mr_codec::sitting::kit_files`). The two examples are the spec's.

use bitcoin::bip32::{Xpriv, Xpub};
use bitcoin::secp256k1::Secp256k1;
use mr_codec::Network;
use mr_codec::sitting::FileError;
use mr_codec::sitting::kit_files::{
    CopyKind, From, KitFileError, MAX_BYTES, Passphrase, SeedHammer, check_code, read_check,
    read_request, request_sha256,
};

const REQUEST: &str = "\
refugium-kit-request 1
request 3f9c0a7de1b24c5886d2f0417b9e6a35
network signet
set 13c4b468c0602615
card 6fcdb7f8d5f32c31
seeds 2
seed E fay
key @1 c54303d1 m/270028'/1'/1' tpubDDMjX4f7Neaw4J4wGiuPrpQVXKnYFYcLtMbomxRZt2fkLueHMgrN66jDpJbzbJYkEk2U8uMe3RcLQr7FDr24rWdnuHB6nVE4mUvk114ehiC
seed F bob
key @2 0d9dbf98 m/270028'/1'/2' tpubDCytpUXawMApMn6CTyFkqrfhgR24YfgzRrChqX4LDAq99PpEEand4c7PMgtWMQVJHLgA48bjBd7qzqAH37SYCKaJXCgXzrChCdmwM7CwZkE
end
";

const CHECK: &str = "\
refugium-kit-check 1
request 3f9c0a7de1b24c5886d2f0417b9e6a35
request-sha256 130cb0dca23269a7cdc9a99f928ba3852dc4663c23068576d6db09c069057da3
network signet
set 13c4b468c0602615
card 6fcdb7f8d5f32c31
seed F @2
from plate
passphrase none
copy steel
read-back full
seedhammer erased
end
";

fn line(line: usize, reason: &str) -> KitFileError {
    KitFileError::Line(FileError {
        line,
        reason: reason.to_owned(),
    })
}

fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}

fn join(lines: &[String]) -> Vec<u8> {
    let mut s = lines.join("\n");
    s.push('\n');
    s.into_bytes()
}

/// `text` with line `n` (1-based) replaced.
fn with(text: &str, n: usize, new: &str) -> Vec<u8> {
    let mut l = lines(text);
    l[n - 1] = new.to_owned();
    join(&l)
}

fn refused_request(bytes: &[u8]) -> Option<KitFileError> {
    read_request(bytes).err()
}

fn refused_check(bytes: &[u8]) -> Option<KitFileError> {
    read_check(bytes).err()
}

/// Every line dropped, doubled, swapped with the next, and renamed, against
/// the expected line and reason of each, in that order.
fn moved_lines(
    text: &str,
    refused: fn(&[u8]) -> Option<KitFileError>,
    dropped: &[(usize, &str)],
    doubled: &[(usize, &str)],
    swapped: &[(usize, &str)],
    renamed: &[&str],
) {
    let all = lines(text);
    assert_eq!(dropped.len(), all.len());
    assert_eq!(doubled.len(), all.len());
    assert_eq!(swapped.len(), all.len() - 1);
    assert_eq!(renamed.len(), all.len());
    for i in 0..all.len() {
        let mut l = all.clone();
        l.remove(i);
        let (n, why) = dropped[i];
        assert_eq!(refused(&join(&l)), Some(line(n, why)), "dropped {}", i + 1);

        let mut l = all.clone();
        l.insert(i, all[i].clone());
        let (n, why) = doubled[i];
        assert_eq!(refused(&join(&l)), Some(line(n, why)), "doubled {}", i + 1);

        if i + 1 < all.len() {
            let mut l = all.clone();
            l.swap(i, i + 1);
            let (n, why) = swapped[i];
            assert_eq!(refused(&join(&l)), Some(line(n, why)), "swapped {}", i + 1);
        }

        let mut l = all.clone();
        l[i] = format!("x{}", all[i]);
        assert_eq!(
            refused(&join(&l)),
            Some(line(i + 1, renamed[i])),
            "renamed {}",
            i + 1
        );
    }
}

#[test]
fn kit_files_closed_grammar() {
    // Both examples read, and are written back byte for byte.
    let request = read_request(REQUEST.as_bytes()).map(|r| r.to_text());
    assert_eq!(request.as_deref(), Ok(REQUEST));
    let request = read_request(REQUEST.as_bytes()).unwrap();
    assert_eq!(request.request, "3f9c0a7de1b24c5886d2f0417b9e6a35");
    assert_eq!(request.network, Network::Signet);
    assert_eq!(request.set, "13c4b468c0602615");
    assert_eq!(request.card, "6fcdb7f8d5f32c31");
    assert_eq!(request.seeds.len(), 2);
    let bob = &request.seeds[1];
    assert_eq!((bob.letter, bob.name.as_str()), ('F', "bob"));
    assert_eq!(bob.keys.len(), 1);
    assert_eq!(bob.keys[0].seat, 2);
    assert_eq!(bob.keys[0].fingerprint.to_string(), "0d9dbf98");
    assert_eq!(bob.keys[0].path.to_string(), "270028'/1'/2'");

    let check = read_check(CHECK.as_bytes()).map(|c| c.to_text());
    assert_eq!(check.as_deref(), Ok(CHECK));
    let check = read_check(CHECK.as_bytes()).unwrap();
    assert_eq!((check.letter, check.seat), ('F', 2));
    assert_eq!(check.from, From::Plate);
    assert_eq!(check.passphrase, Passphrase::None);
    assert_eq!(check.copy, CopyKind::Steel);
    assert_eq!(check.seedhammer, SeedHammer::Erased);

    let magic = "expected refugium-kit-request 1";
    let end = "the file does not end with end";
    let after = "there is a line after end";
    moved_lines(
        REQUEST,
        refused_request,
        &[
            (1, magic),
            (2, "expected request"),
            (3, "expected network"),
            (4, "expected set"),
            (5, "expected card"),
            (6, "expected seeds"),
            (7, "expected seed"),
            (8, "expected key"),
            (10, "expected seed"),
            (10, "expected key"),
            (11, end),
        ],
        &[
            (2, "expected request"),
            (3, "expected network"),
            (4, "expected set"),
            (5, "expected card"),
            (6, "expected seeds"),
            (7, "expected seed"),
            (8, "expected key"),
            (9, "seat @1 appears twice"),
            (10, "expected key"),
            (11, "seat @2 appears twice"),
            (12, after),
        ],
        &[
            (1, magic),
            (2, "expected request"),
            (3, "expected network"),
            (4, "expected set"),
            (5, "expected card"),
            (6, "expected seeds"),
            (7, "expected seed"),
            (8, "expected key"),
            (11, "expected key"),
            (10, "expected key"),
        ],
        &[
            magic,
            "expected request",
            "expected network",
            "expected set",
            "expected card",
            "expected seeds",
            "expected seed",
            "expected key",
            "expected seed",
            "expected key",
            "expected end",
        ],
    );

    let keys = [
        "expected refugium-kit-check 1",
        "expected request",
        "expected request-sha256",
        "expected network",
        "expected set",
        "expected card",
        "expected seed",
        "expected from",
        "expected passphrase",
        "expected copy",
        "expected read-back",
        "expected seedhammer",
        "expected end",
    ];
    let mut dropped: Vec<(usize, &str)> = (0..12).map(|i| (i + 1, keys[i])).collect();
    dropped.push((13, end));
    let mut doubled: Vec<(usize, &str)> = (1..13).map(|i| (i + 1, keys[i])).collect();
    doubled.push((14, after));
    let swapped: Vec<(usize, &str)> = (0..12).map(|i| (i + 1, keys[i])).collect();
    moved_lines(CHECK, refused_check, &dropped, &doubled, &swapped, &keys);

    // `end` with something after it.
    let end_x = "expected end";
    assert_eq!(
        refused_request(&with(REQUEST, 11, "end x")),
        Some(line(11, end_x))
    );
    assert_eq!(
        refused_check(&with(CHECK, 13, "end x")),
        Some(line(13, end_x))
    );

    // The closed sets of the check file, and its other forms.
    for (n, value, why) in [
        (2, "request 3F9C", "request: 32 lower-case hex digits"),
        (
            3,
            "request-sha256 130c",
            "request-sha256: 64 lower-case hex digits",
        ),
        (
            4,
            "network mainnet",
            "network: main, signet, testnet or regtest",
        ),
        (5, "set 13C4B468C0602615", "set: 16 lower-case hex digits"),
        (6, "card", "card: 16 lower-case hex digits"),
        (
            7,
            "seed Q @2",
            "seed: a letter A to P, one space, @ and a seat from 0 to 31",
        ),
        (
            7,
            "seed F @32",
            "seed: a letter A to P, one space, @ and a seat from 0 to 31",
        ),
        (
            7,
            "seed F @02",
            "seed: a letter A to P, one space, @ and a seat from 0 to 31",
        ),
        (8, "from words", "from: plate or root"),
        (9, "passphrase yes", "passphrase: none or typed"),
        (10, "copy words", "copy: steel, paper or have"),
        (11, "read-back part", "read-back: full"),
        (12, "seedhammer wiped", "seedhammer: erased, left or unused"),
    ] {
        assert_eq!(
            refused_check(&with(CHECK, n, value)),
            Some(line(n, why)),
            "{value}"
        );
    }
    for (n, value) in [
        (8, "from root"),
        (9, "passphrase typed"),
        (10, "copy paper"),
        (10, "copy have"),
        (12, "seedhammer left"),
        (12, "seedhammer unused"),
    ] {
        let bytes = with(CHECK, n, value);
        let read = read_check(&bytes).map(|c| c.to_text().into_bytes());
        assert_eq!(read, Ok(bytes), "{value}");
    }

    // Another version, and a line 1 that names none.
    let version = |l: &str| Some(KitFileError::Version(l.to_owned()));
    for v in ["refugium-kit-request 2", "refugium-kit-request 0"] {
        assert_eq!(refused_request(&with(REQUEST, 1, v)), version(v));
    }
    let v = "refugium-kit-check 2";
    assert_eq!(refused_check(&with(CHECK, 1, v)), version(v));
    for v in [
        "refugium-kit-request x",
        "refugium-kit-request 02",
        "refugium-kit-request -2",
        "refugium-kit-request ",
        "refugium-kit-check 2",
    ] {
        let expected = if v.ends_with(' ') {
            "not plain text"
        } else {
            magic
        };
        assert_eq!(
            refused_request(&with(REQUEST, 1, v)),
            Some(line(1, expected)),
            "{v}"
        );
    }
}

#[test]
fn kit_check_code_vector() {
    let sha = "130cb0dca23269a7cdc9a99f928ba3852dc4663c23068576d6db09c069057da3";
    assert_eq!(request_sha256(REQUEST.as_bytes()), sha);
    assert!(CHECK.contains(&format!("\nrequest-sha256 {sha}\n")));
    assert_eq!(check_code(CHECK.as_bytes()), "AF6E-5FA4");
}

/// A request of `seeds` blocks, block `i` with letter `A + i % 16` and seat
/// `i`, every one with Bob's public key.
fn many(seeds: usize) -> Vec<u8> {
    let key = lines(REQUEST)[9].clone();
    let rest = key.split_once("@2 ").unwrap().1.to_owned();
    let mut l: Vec<String> = lines(REQUEST)[..5].to_vec();
    l.push(format!("seeds {seeds}"));
    for i in 0..seeds {
        let letter = char::from(b'A' + u8::try_from(i % 16).unwrap());
        l.push(format!("seed {letter} person {i}"));
        l.push(format!("key @{i} {rest}"));
    }
    l.push("end".to_owned());
    join(&l)
}

#[test]
fn kit_request_limits() {
    let plain = "not plain text";
    let seed = "seed: a letter A to P, one space, and a name of 1 to 64 allowed characters";
    let key = "key: @ and a seat from 0 to 31, 8 lower-case hex digits, the path from m, and the extended public key of this network, with one space between them";

    // The size.
    let size = Some(line(1, "more than 65,536 bytes"));
    assert_eq!(MAX_BYTES, 65_536);
    assert_eq!(refused_request(&[b'x'; 65_537]), size);
    assert_eq!(refused_check(&[b'x'; 65_537]), size);
    assert_eq!(refused_request(&[b'x'; 65_536]), Some(line(1, plain)));
    assert_eq!(refused_check(&[b'x'; 65_536]), Some(line(1, plain)));

    // Bytes that are not this kind of text.
    assert_eq!(
        refused_request(&[]),
        Some(line(1, "the file does not end with end"))
    );
    assert_eq!(refused_request(b"\n"), Some(line(1, plain)));
    for bad in [
        "network signet\r",
        "network\tsignet",
        " network signet",
        "network signet ",
        "",
    ] {
        assert_eq!(
            refused_request(&with(REQUEST, 3, bad)),
            Some(line(3, plain)),
            "{bad:?}"
        );
    }
    let mut not_utf8 = with(REQUEST, 7, "seed E fa?");
    let at = not_utf8.iter().position(|&b| b == b'?').unwrap();
    not_utf8[at] = 0xff;
    assert_eq!(refused_request(&not_utf8), Some(line(7, plain)));
    let cut = &REQUEST.as_bytes()[..REQUEST.len() - 1];
    assert_eq!(refused_request(cut), Some(line(11, plain)));

    // Forms of the request's values.
    for (n, value, why) in [
        (
            3,
            "network mainnet",
            "network: main, signet, testnet or regtest",
        ),
        (6, "seeds 0", "seeds: a number from 1 to 32"),
        (6, "seeds 33", "seeds: a number from 1 to 32"),
        (6, "seeds 02", "seeds: a number from 1 to 32"),
        (6, "seeds +2", "seeds: a number from 1 to 32"),
        (7, "seed Q fay", seed),
        (7, "seed e fay", seed),
        (7, "seed E  fay", seed),
        (7, "seed E fay;", seed),
        (7, "seed E", seed),
    ] {
        assert_eq!(
            refused_request(&with(REQUEST, n, value)),
            Some(line(n, why)),
            "{value}"
        );
    }

    // The name.
    for name in [
        "a".repeat(64),
        "\u{eb}".repeat(64),
        "Jos\u{e9} O'Brien, (jr.) - \u{2019}_2".to_owned(),
    ] {
        let read = read_request(&with(REQUEST, 7, &format!("seed E {name}")));
        assert_eq!(read.map(|r| r.seeds[0].name.clone()), Ok(name));
    }
    for name in ["a".repeat(65), "\u{eb}".repeat(65)] {
        assert_eq!(
            refused_request(&with(REQUEST, 7, &format!("seed E {name}"))),
            Some(line(7, seed))
        );
    }

    // The key line.
    let good = lines(REQUEST)[7].clone();
    let parts: Vec<&str> = good.split(' ').collect();
    let [_, seat, fp, path, xpub] = parts[..] else {
        panic!("five parts");
    };
    let secp = Secp256k1::new();
    let test = Xpriv::new_master(bitcoin::Network::Testnet, &[7; 32]).unwrap();
    let main = Xpriv::new_master(bitcoin::Network::Bitcoin, &[7; 32]).unwrap();
    let test_prv = test.to_string();
    let main_pub = Xpub::from_priv(&secp, &main).to_string();
    let long_path = format!("m{}", "/0".repeat(256));
    for bad in [
        format!("key @32 {fp} {path} {xpub}"),
        format!("key @01 {fp} {path} {xpub}"),
        format!("key 1 {fp} {path} {xpub}"),
        format!("key {seat} C54303D1 {path} {xpub}"),
        format!("key {seat} {fp} m/270028h/1'/1' {xpub}"),
        format!("key {seat} {fp} m/270028'/01'/1' {xpub}"),
        format!("key {seat} {fp} 270028'/1'/1' {xpub}"),
        format!("key {seat} {fp} m/2147483648 {xpub}"),
        format!("key {seat} {fp} {long_path} {xpub}"),
        format!("key {seat} {fp} {path} {test_prv}"),
        format!("key {seat} {fp} {path} {main_pub}"),
        format!("key {seat} {fp} {path} {}", "t".repeat(60_000)),
        format!("key {seat} {fp} {path}"),
        format!("key {seat} {fp} {path} {xpub} x"),
        format!("key {seat}  {fp} {path} {xpub}"),
    ] {
        assert_eq!(
            refused_request(&with(REQUEST, 8, &bad)),
            Some(line(8, key)),
            "{bad:.80}"
        );
    }
    // The same key is read in a `main` request only.
    let mut l = lines(REQUEST);
    l[2] = "network main".to_owned();
    l[7] = format!("key {seat} {fp} {path} {main_pub}");
    assert_eq!(refused_request(&join(&l)), Some(line(10, key)));

    // A seat twice, also before the line's other faults; seats that fall.
    let twice = "seat @1 appears twice";
    let other = lines(REQUEST)[9].replace("@2", "@1");
    assert_eq!(
        refused_request(&with(REQUEST, 10, &other)),
        Some(line(10, twice))
    );
    assert_eq!(
        refused_request(&with(REQUEST, 10, "key @1 junk")),
        Some(line(10, twice))
    );
    let two_keys = |a: u8, b: u8| {
        let mut l = lines(REQUEST);
        l[7] = good.replace("@1", &format!("@{a}"));
        l.insert(8, good.replace("@1", &format!("@{b}")));
        join(&l)
    };
    assert_eq!(
        read_request(&two_keys(3, 4)).map(|r| r.seeds[0].keys.len()),
        Ok(2)
    );
    assert_eq!(refused_request(&two_keys(4, 3)), Some(line(9, key)));

    // 32 seeds, seats 0 to 31, letters that repeat.
    let bytes = many(32);
    let read = read_request(&bytes).map(|r| r.to_text().into_bytes());
    assert_eq!(read, Ok(bytes.clone()));
    let read = read_request(&bytes).unwrap();
    assert_eq!(read.seeds.len(), 32);
    assert_eq!(read.seeds[0].keys[0].seat, 0);
    assert_eq!(read.seeds[31].keys[0].seat, 31);
    assert_eq!(read.seeds[0].letter, read.seeds[16].letter);
    assert_eq!(
        refused_request(&many(33)),
        Some(line(6, "seeds: a number from 1 to 32"))
    );
    let zero = good.replace(fp, "00000000");
    let read = read_request(&with(REQUEST, 8, &zero));
    assert_eq!(
        read.map(|r| r.seeds[0].keys[0].fingerprint.to_string()),
        Ok("00000000".to_owned())
    );

    // No input makes a reader panic: every prefix of both examples, and
    // every byte of both replaced.
    for text in [REQUEST.as_bytes(), CHECK.as_bytes()] {
        for n in 0..text.len() {
            assert!(refused_request(&text[..n]).is_some());
            assert!(refused_check(&text[..n]).is_some());
            for b in [0, b'\n', b' ', b'0', b'/', b'\'', b'@', 0x80, 0xff] {
                let mut t = text.to_vec();
                t[n] = b;
                let _ = (read_request(&t), read_check(&t));
            }
        }
    }
}

#[test]
fn request_rejects_inconsistent_master_metadata() {
    let mut r = read_request(REQUEST.as_bytes()).unwrap();
    let k = &mut r.seeds[0].keys[0].xpub;
    k.depth = 0;
    k.child_number = bitcoin::bip32::ChildNumber::from(0);
    k.parent_fingerprint = bitcoin::bip32::Fingerprint::from([0; 4]);
    assert!(read_request(r.to_text().as_bytes()).is_ok());
    r.seeds[0].keys[0].xpub.child_number = bitcoin::bip32::ChildNumber::from(1);
    assert!(read_request(r.to_text().as_bytes()).is_err());
    r.seeds[0].keys[0].xpub.child_number = bitcoin::bip32::ChildNumber::from(0);
    r.seeds[0].keys[0].xpub.parent_fingerprint = bitcoin::bip32::Fingerprint::from([0, 0, 0, 1]);
    assert!(read_request(r.to_text().as_bytes()).is_err());
}
