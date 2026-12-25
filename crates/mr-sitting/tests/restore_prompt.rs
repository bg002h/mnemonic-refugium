//! `restore-sheet`'s seat check question on a card without fingerprints: what
//! it tells its reader to do can be done (errata E-SIT-PRT-1).

use crate::common::{self, Opts, RuntimeDir};
use mr_codec::Network;
use mr_codec::seeds::{Seed, SeedLanguage};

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
