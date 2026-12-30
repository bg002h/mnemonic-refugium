//! mr#278 review rows at Session level (s1 C1; s2 I1-I4, I7, I8; Brian 2026-12-06, ruling 1):
//! a brought seed whose holder has not answered yes to ST-PL-12 reaches no shared creator page
//! (view, print, photo); in an offline sitting its seat is an external one, named as held by its
//! holder alone. Also the call-site pins of the creator readback and the receipt. All keys here
//! are public test data on signet.
use super::*;
use mr_codec::api::{CreateRequest, ScriptedIo, create};
use mr_codec::sitting::closing::ClosingIn;
use std::collections::VecDeque;

/// Seed C (a plain creator key) and seed E (the brought one), each at its own seat.
struct Fixture {
    cards: Vec<String>,
    /// The wallet's public records: the card, the seat origins and the seat checks.
    public: Vec<String>,
    ms1: [String; 2],
    made: [Made; 2],
}

fn origin(seed: &Seed, path: &str) -> String {
    let xpub = seed
        .xpub_at(&format!("m/{path}").parse().unwrap(), Network::Signet)
        .unwrap();
    format!("[{}/{path}]{xpub}", seed.master_fingerprint())
}

/// The two-seat wallet of `template`, minted from the two fixed seeds.
fn fixture(template: &str) -> Fixture {
    let entropies = [[0x21u8; 32], [0x41u8; 32]];
    let seeds = entropies.map(|e| Seed::from_entropy(SeedLanguage::English, &e, "").unwrap());
    let paths = ["270028h/1h/0h", "270028h/1h/1h"];
    let records = [0, 1].map(|i| format!("@{i}={}", origin(&seeds[i], paths[i])));
    let mut req = CreateRequest::default();
    req.template = Some(template.into());
    req.keys.keys = records.to_vec();
    req.seat_map = Some("C,E".into());
    req.role = vec!["alice=creator:C".into(), "bob=cosigner:E".into()];
    req.preset = Some("none".into());
    req.height = Some(1_000_000);
    req.time = Some(1_900_000_000);
    req.accept_tip = true;
    req.no_other_cards_on_these_paths = true;
    let card = create(req, Network::Signet, &mut ScriptedIo::new(""))
        .result
        .unwrap()
        .1
        .unwrap();
    let keys: Vec<String> = [0, 1]
        .map(|i| format!("@{i}={}", origin(&seeds[i], paths[i])))
        .to_vec();
    let public =
        crate::session::wallet_sheet::wallet_records(Network::Signet, &card.strings, &keys)
            .unwrap();
    let made = |i: usize, person: &str, role: &str, brought: bool| {
        let xpub = seeds[i]
            .xpub_at(&format!("m/{}", paths[i]).parse().unwrap(), Network::Signet)
            .unwrap()
            .to_string();
        Made {
            key_ix: i,
            brought,
            letter: crate::brought::letter_of(&entropies[i]),
            person: person.into(),
            role: role.into(),
            name: format!("seed {i}"),
            entropy: Zeroizing::new(entropies[i].to_vec()),
            pass: Zeroizing::new(String::new()),
            fingerprint: seeds[i].master_fingerprint().to_string(),
            records: vec![Record {
                seat: i as u32,
                fingerprint: seeds[i].master_fingerprint().to_string(),
                path: paths[i].into(),
                xpub,
            }],
            kind: Kind::Own,
            asks: true,
            rolls: None,
        }
    };
    Fixture {
        cards: card.strings,
        public,
        ms1: entropies.map(|e| mr_codec::root::entropy_plate_string(&e).unwrap()),
        made: [
            made(0, "alice", "creator", false),
            made(1, "bob", "cosigner", true),
        ],
    }
}

const TWO_OF_TWO: &str = "wsh(sortedmulti(2,@0,@1))";
const ONE_OF_TWO: &str = "wsh(sortedmulti(1,@0,@1))";

/// A `Ui` that answers every passphrase with none and every seat-check request with the
/// wallet's own check; anything else with an empty line.
struct Script {
    /// Questions asked so far; past 500 the input ends (a looping prompt cannot hang a test).
    asks: usize,
    seat_checks: Vec<String>,
    said: Vec<String>,
    queued: VecDeque<String>,
}

impl crate::net::Ui for Script {
    fn say(&mut self, text: &str) {
        self.said.push(text.to_owned());
    }
    fn ask(&mut self) -> Option<String> {
        self.asks += 1;
        if self.asks > 500 {
            return None;
        }
        if let Some(q) = self.queued.pop_front() {
            return Some(q);
        }
        let last = self.said.last().cloned().unwrap_or_default();
        if let Some(rest) = last.split("seat check for @").nth(1) {
            let n: String = rest.chars().take_while(char::is_ascii_digit).collect();
            return self
                .seat_checks
                .iter()
                .find(|c| c.contains(&format!(":@{n}=")))
                .cloned();
        }
        Some(String::new())
    }
}

fn script(fx: &Fixture) -> Script {
    Script {
        asks: 0,
        seat_checks: fx
            .public
            .iter()
            .filter(|r| r.starts_with("--seat-check "))
            .cloned()
            .collect(),
        said: Vec::new(),
        queued: VecDeque::new(),
    }
}

/// How the session under test is set up.
#[derive(Clone, Copy)]
struct Setup {
    offline: bool,
    /// Only the creator's seed was made here (the brought one never was).
    only_creator: bool,
    /// The seats the approved wallet names as external signing seats.
    external_records: bool,
}

const ORDINARY: Setup = Setup {
    offline: false,
    only_creator: false,
    external_records: false,
};

fn with_session<T>(fx: &Fixture, setup: Setup, f: impl FnOnce(&mut Session<'_, '_>) -> T) -> T {
    with_answers(fx, setup, &[], f).0
}

/// As `with_session`, with typed `answers` queued first; also returns every line the sitting said.
fn with_answers<T>(
    fx: &Fixture,
    setup: Setup,
    answers: &[&str],
    f: impl FnOnce(&mut Session<'_, '_>) -> T,
) -> (T, Vec<String>) {
    let plan: &'static Plan = Box::leak(Box::new(
        mr_codec::sitting::plan::parse(include_bytes!("../../../tests/fixtures/plan-kk.txt"))
            .unwrap(),
    ));
    let mut ui = script(fx);
    ui.queued = answers.iter().map(|a| (*a).to_owned()).collect();
    let mut s = Session::new(
        Inputs {
            plan,
            network: plan.network.clone(),
            plan_sha256: String::new(),
            hand_back: Path::new("unused"),
            networked: false,
            retest: None,
            runtime: None,
            closing_in: None,
            closing_out: None,
            rng: os_rng,
            start_warnings: &[],
            locked: true,
            swaps: Path::new("/proc/swaps"),
            rename: &os_rename,
            hold: None,
        },
        &mut ui,
    );
    s.made = if setup.only_creator {
        vec![fx.made[0].clone()]
    } else {
        fx.made.to_vec()
    };
    s.build_plates();
    s.passed_i8 = Some(ClosingIn {
        network: "signet".into(),
        plan_id: plan.plan_id.clone(),
        plan_sha256: "0".repeat(64),
        handback_sha256: "0".repeat(64),
        cards: fx.cards.clone(),
        records: if setup.external_records {
            vec![format!("@1={}", fx.public[1].split_once('=').unwrap().1)]
        } else {
            Vec::new()
        },
        args: Vec::new(),
    });
    if setup.offline {
        s.offline = Some(crate::offline::Offline::for_test(
            json!({"format":"refugium-offline-sitting-1"}),
            PathBuf::from("/nonexistent/mr-finalize-sitting"),
        ));
        s.finalized = Some(json!({"approval":"x"}));
    }
    let out = f(&mut s);
    drop(s);
    (out, ui.said)
}

/// A photo of `sheet`'s records and seeds as a single manifest-bearing capture.
fn manifest_photo(sheet: &RecoverySheet) -> crate::sheet::Sheet {
    let mut records: Vec<String> = sheet.metadata.clone();
    records.extend(sheet.seeds.iter().map(|(_, r)| r.as_str().to_owned()));
    crate::sheet::scanner_batch(&records.join("\r\n")).unwrap()
}

/// A native capture (no manifest): the sheet's public codes and the seeds it carries.
fn native_photo(public_of: &RecoverySheet, seeds: &[&str]) -> crate::sheet::Sheet {
    let mut lines: Vec<String> = public_of.public.iter().map(|(_, t)| t.clone()).collect();
    lines.extend(seeds.iter().map(|s| (*s).to_owned()));
    crate::sheet::scanner_batch(&lines.join("\n")).unwrap()
}

// ---- s1 C1, s2 I7: a brought seed kept off shared pages ----

// ---- s2 I2, I3, I4: the creator readback's bindings (call-site pins) ----

/// s2 I2: a native capture of ANOTHER wallet (a different card, the same seeds) is not this
/// sitting's wallet.
#[test]
fn rv_native_readback_of_another_wallet_is_refused() {
    let fx = fixture(TWO_OF_TWO);
    let other = fixture(ONE_OF_TWO);
    with_session(&other, ORDINARY, |o| {
        let other_sheet = o.creator_sheet().unwrap();
        let own_seeds = [fx.ms1[0].as_str(), fx.ms1[1].as_str()];
        with_session(&fx, ORDINARY, |s| {
            let photo = native_photo(&other_sheet, &own_seeds);
            let got = s.verify_creator_photo(&photo).ok().expect("a stop");
            let err = got.expect_err("another wallet's card was accepted");
            assert!(err.contains("differ from the minted wallet"), "{err}");
            // Control: this wallet's own card is accepted by the same call.
            let mine = s.creator_sheet().unwrap();
            let photo = native_photo(&mine, &own_seeds);
            assert_eq!(s.verify_creator_photo(&photo).ok().expect("a stop"), Ok(()));
        });
    });
}

/// s2 I3: a native capture holding only a public record for a seat that is not an external seat
/// does not reproduce that seat's key, so the bind refuses it; naming the seat external accepts it.
#[test]
fn rv_native_readback_with_an_unaccounted_seat_is_refused() {
    let fx = fixture(TWO_OF_TWO);
    with_session(&fx, ORDINARY, |s| {
        let sheet = s.creator_sheet().unwrap();
        let photo = native_photo(&sheet, &[fx.ms1[0].as_str()]);
        let wallet = crate::native_restore::recover(&photo, "signet".parse().unwrap(), |p| {
            use crate::native_restore::Prompt;
            Ok(Zeroizing::new(match p {
                Prompt::Password(_) => String::new(),
                Prompt::SeatCheck { seat, .. } => fx
                    .public
                    .iter()
                    .find(|r| r.starts_with("--seat-check ") && r.contains(&format!(":@{seat}=")))
                    .cloned()
                    .expect("a seat check"),
            }))
        })
        .expect("the capture recovers with seat @1 public only");
        let reference = s.creator_wallet_records().unwrap();
        let err = super::super::creator_readback::bind_to_minted(
            &wallet,
            &Default::default(),
            &reference,
        )
        .expect_err("an unaccounted seat was accepted");
        assert!(
            err.contains("A locally issued signing key was not reproduced"),
            "{err}"
        );
        let external = [1u8].into_iter().collect();
        assert_eq!(
            super::super::creator_readback::bind_to_minted(&wallet, &external, &reference),
            Ok(())
        );
    });
}

/// s2 I4: a valid creator sheet of ANOTHER wallet is refused: its records are not this sitting's.
#[test]
fn rv_manifest_readback_of_another_wallet_is_refused() {
    let fx = fixture(TWO_OF_TWO);
    let other = fixture(ONE_OF_TWO);
    let other_photo = with_session(&other, ORDINARY, |o| {
        manifest_photo(&o.creator_sheet().unwrap())
    });
    with_session(&fx, ORDINARY, |s| {
        let got = s.verify_creator_photo(&other_photo).ok().expect("a stop");
        let err = got.expect_err("another wallet's sheet was accepted");
        assert!(err.contains("differs from this minted wallet"), "{err}");
        // Control: this wallet's own sheet is accepted by the same call.
        let mine = manifest_photo(&s.creator_sheet().unwrap());
        assert_eq!(s.verify_creator_photo(&mine).ok().expect("a stop"), Ok(()));
    });
}

// ---- s2 I1: a replaced hand-back drops the creator verification ----

#[test]
fn rv_replacing_the_hand_back_clears_the_creator_verification() {
    let fx = fixture(TWO_OF_TWO);
    let dir = tempfile::tempdir().unwrap();
    let hand_back: &'static Path = Box::leak(dir.path().join("hand-back").into_boxed_path());
    std::fs::write(hand_back, b"old").unwrap();
    let plan: &'static Plan = Box::leak(Box::new(
        mr_codec::sitting::plan::parse(include_bytes!("../../../tests/fixtures/plan-full.txt"))
            .unwrap(),
    ));
    let mut ui = script(&fx);
    let mut s = Session::new(
        Inputs {
            plan,
            network: plan.network.clone(),
            plan_sha256: String::new(),
            hand_back,
            networked: false,
            retest: None,
            runtime: None,
            closing_in: None,
            closing_out: None,
            rng: os_rng,
            start_warnings: &[],
            locked: true,
            swaps: Path::new("/proc/swaps"),
            rename: &os_rename,
            hold: None,
        },
        &mut ui,
    );
    s.creator_sheet_verified = true;
    s.carry_out_renames().unwrap();
    assert!(
        !s.creator_sheet_verified,
        "the old wallet's verification survived"
    );
}

// ---- s2 I8: no public output holds private material ----

/// The public files a sitting writes (the hand-back and the creator receipt) hold no seed record,
/// entropy, passphrase or private extended key.
#[test]
fn rv_public_outputs_hold_no_private_material() {
    let mut fx = fixture(TWO_OF_TWO);
    for m in &mut fx.made {
        m.pass = Zeroizing::new("public-test-passphrase".into());
    }
    let dir = tempfile::tempdir().unwrap();
    let out: &'static Path = Box::leak(dir.path().join("closing-out.txt").into_boxed_path());
    let hand_back: &'static Path = Box::leak(dir.path().join("hand-back").into_boxed_path());
    let plan: &'static Plan = Box::leak(Box::new(
        mr_codec::sitting::plan::parse(include_bytes!("../../../tests/fixtures/plan-kk.txt"))
            .unwrap(),
    ));
    let mut ui = script(&fx);
    let mut s = Session::new(
        Inputs {
            plan,
            network: plan.network.clone(),
            plan_sha256: "0".repeat(64),
            hand_back,
            networked: false,
            retest: None,
            runtime: None,
            closing_in: None,
            closing_out: Some(out),
            rng: os_rng,
            start_warnings: &[],
            locked: true,
            swaps: Path::new("/proc/swaps"),
            rename: &os_rename,
            hold: None,
        },
        &mut ui,
    );
    s.made = fx.made.to_vec();
    s.build_plates();
    s.passed_i8 = Some(ClosingIn {
        network: "signet".into(),
        plan_id: plan.plan_id.clone(),
        plan_sha256: "0".repeat(64),
        handback_sha256: "0".repeat(64),
        cards: fx.cards.clone(),
        records: Vec::new(),
        args: Vec::new(),
    });
    s.last_hb = Some((
        mr_codec::sitting::handback::HandBack {
            network: "signet".into(),
            plan_id: plan.plan_id.clone(),
            plan_sha256: "0".repeat(64),
            made_by_version: "0".into(),
            made_by_commit: "00000000".into(),
            networked: false,
            roots: Vec::new(),
            keys: fx
                .made
                .iter()
                .map(|m| mr_codec::sitting::handback::Key {
                    letter: m.letter,
                    person: m.person.clone(),
                    role: m.role.clone(),
                    fingerprint: m.fingerprint.clone(),
                    records: Vec::new(),
                    verified: true,
                })
                .collect(),
            hot: None,
            practice: false,
        },
        "0".repeat(64),
    ));
    s.publish_creator_receipt().unwrap();
    let receipt = std::fs::read_to_string(out.with_extension("creator-check.json")).unwrap();
    let i8_text = String::from_utf8(mr_codec::sitting::closing::write_i8(
        s.passed_i8.as_ref().unwrap(),
    ))
    .unwrap();
    let hex = |b: &[u8]| {
        use std::fmt::Write as _;
        b.iter().fold(String::new(), |mut acc, x| {
            let _ = write!(acc, "{x:02x}");
            acc
        })
    };
    for (name, text) in [("creator-check.json", &receipt), ("closing-in", &i8_text)] {
        for m in &fx.made {
            assert!(
                !text.contains(&mr_codec::root::entropy_plate_string(&m.entropy).unwrap()),
                "{name}: ms1"
            );
            assert!(!text.contains(&hex(&m.entropy)), "{name}: entropy");
        }
        assert!(
            !text.contains("public-test-passphrase"),
            "{name}: passphrase"
        );
        assert!(
            !text.contains("xprv") && !text.contains("tprv"),
            "{name}: private key"
        );
    }
}

/// A TUI `Ui` that logs headings, banners, said lines and asks in order.
struct Tape(Vec<String>);

impl crate::net::Ui for Tape {
    fn is_tui(&self) -> bool {
        true
    }
    fn task_heading(&mut self, title: &'static str) {
        self.0.push(format!("heading:{title}"));
    }
    fn result_banner(&mut self, _positive: bool, heading: &str) {
        self.0.push(format!("banner:{heading}"));
    }
    fn say(&mut self, text: &str) {
        self.0.push(format!("say:{text}"));
    }
    fn ask(&mut self) -> Option<String> {
        self.0.push("ask".to_owned());
        Some(String::new())
    }
}

/// Brian 2026-12-08: the finalize result flashed by and the wallet check followed on its own. The
/// finalize result stays until Enter, before the hand-back banner replaces it.
#[test]
fn fp_finalize_result_waits_for_enter_before_the_wallet_check() {
    use std::os::unix::fs::PermissionsExt;
    let fx = fixture(TWO_OF_TWO);
    let dir = tempfile::tempdir().unwrap();
    let approved = json!({"format":"refugium-offline-sitting-1"});
    let id = sha256_hex(approved.to_string().as_bytes());
    let packet =
        json!({"approval":id,"digest":"d1g3st","inventory":"{}","holders":"{}","closing":"{}"});
    let script = dir.path().join("mr-finalize-sitting");
    std::fs::write(
        &script,
        format!("#!/bin/sh\ncat >/dev/null\necho '{packet}'\n"),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let hand_back = dir.path().join("hand-back.txt");
    let cin = dir.path().join("closing-in.txt");
    let cout = dir.path().join("closing-out.txt");
    let plan: &'static Plan = Box::leak(Box::new(
        mr_codec::sitting::plan::parse(include_bytes!("../../../tests/fixtures/plan-kk.txt"))
            .unwrap(),
    ));
    let mut ui = Tape(Vec::new());
    let mut s = Session::new(
        Inputs {
            plan,
            network: plan.network.clone(),
            plan_sha256: String::new(),
            hand_back: &hand_back,
            networked: false,
            retest: None,
            runtime: None,
            closing_in: Some(&cin),
            closing_out: Some(&cout),
            rng: os_rng,
            start_warnings: &[],
            locked: true,
            swaps: Path::new("/proc/swaps"),
            rename: &os_rename,
            hold: None,
        },
        &mut ui,
    );
    s.made = fx.made.to_vec();
    s.build_plates();
    s.offline = Some(crate::offline::Offline::for_test(approved, script));
    assert!(s.write_hand_back().is_ok());
    drop(s);
    let at = |needle: &str| {
        ui.0.iter()
            .position(|e| e.contains(needle))
            .unwrap_or_else(|| panic!("{needle} missing: {:#?}", ui.0))
    };
    let result = at("say:Offline wallet");
    let banner = at("banner:HAND-BACK FILE WRITTEN");
    assert!(
        ui.0[result..banner].iter().any(|e| e == "ask"),
        "no Enter between the finalize result and the hand-back banner: {:#?}",
        ui.0
    );
    assert!(result < banner);
}

/// Brian 2026-12-08: the HAND-BACK FILE WRITTEN screen flashed by on the offline route; it stays until
/// Enter, before the wallet check heading replaces it.
#[test]
fn fp_handback_written_waits_for_enter_before_the_wallet_check() {
    use std::os::unix::fs::PermissionsExt;
    let fx = fixture(TWO_OF_TWO);
    let dir = tempfile::tempdir().unwrap();
    let approved = json!({"format":"refugium-offline-sitting-1"});
    let id = sha256_hex(approved.to_string().as_bytes());
    let packet =
        json!({"approval":id,"digest":"d1g3st","inventory":"{}","holders":"{}","closing":"{}"});
    let script = dir.path().join("mr-finalize-sitting");
    std::fs::write(
        &script,
        format!("#!/bin/sh\ncat >/dev/null\necho '{packet}'\n"),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let hand_back = dir.path().join("hand-back.txt");
    let cin = dir.path().join("closing-in.txt");
    let cout = dir.path().join("closing-out.txt");
    let plan: &'static Plan = Box::leak(Box::new(
        mr_codec::sitting::plan::parse(include_bytes!("../../../tests/fixtures/plan-kk.txt"))
            .unwrap(),
    ));
    let mut ui = Tape(Vec::new());
    let mut s = Session::new(
        Inputs {
            plan,
            network: plan.network.clone(),
            plan_sha256: String::new(),
            hand_back: &hand_back,
            networked: false,
            retest: None,
            runtime: None,
            closing_in: Some(&cin),
            closing_out: Some(&cout),
            rng: os_rng,
            start_warnings: &[],
            locked: true,
            swaps: Path::new("/proc/swaps"),
            rename: &os_rename,
            hold: None,
        },
        &mut ui,
    );
    s.made = fx.made.to_vec();
    s.build_plates();
    s.offline = Some(crate::offline::Offline::for_test(approved, script));
    assert!(s.write_hand_back().is_ok());
    drop(s);
    let at = |needle: &str| {
        ui.0.iter()
            .position(|e| e.contains(needle))
            .unwrap_or_else(|| panic!("{needle} missing: {:#?}", ui.0))
    };
    let banner = at("banner:HAND-BACK FILE WRITTEN");
    assert!(
        ui.0[banner..].iter().any(|e| e == "ask"),
        "no Enter after the hand-back banner: {:#?}",
        ui.0
    );
    assert!(
        ui.0.iter()
            .any(|e| e.contains("Press Enter to check the wallet."))
    );
}

// ---- E-SIT-96: no passphrase question for a seed that has none by the route ----

/// The owner-heir sitting asks at its own sheet only for the seeds whose passphrase it asked for
/// when it made them, in a capture with the manifest and in a native one; the sheet's text does
/// not change by it, so `restore-sheet` reads it as before.
#[test]
fn moh_sheet_readback_asks_no_root_passphrase() {
    let fx = fixture(TWO_OF_TWO);
    let setup = Setup {
        offline: true,
        ..ORDINARY
    };
    let owner_heir = || {
        crate::offline::Offline::for_test(
            json!({"format":"refugium-offline-sitting-3","policy":"preset owner-heir"}),
            PathBuf::from("/nonexistent/mr-finalize-sitting"),
        )
    };
    let text_before = with_session(&fx, setup, |s| {
        s.offline = Some(owner_heir());
        s.creator_sheet().unwrap().metadata
    });
    for asks in [false, true] {
        for native in [false, true] {
            let ((), said) = with_answers(&fx, setup, &[], |s| {
                s.offline = Some(owner_heir());
                s.made[0].asks = false;
                s.made[1].asks = asks;
                let sheet = s.creator_sheet().unwrap();
                assert_eq!(sheet.metadata, text_before, "the sheet's text changed");
                let photo = if native {
                    native_photo(&sheet, &[fx.ms1[0].as_str(), fx.ms1[1].as_str()])
                } else {
                    manifest_photo(&sheet)
                };
                assert_eq!(s.verify_creator_photo(&photo).ok().expect("a stop"), Ok(()));
            });
            let asked: Vec<&String> = said
                .iter()
                .filter(|l| l.starts_with("Type the passphrase for "))
                .collect();
            assert_eq!(asked.len(), usize::from(asks), "{native}: {asked:?}");
            assert!(asked.iter().all(|l| l.contains('E')), "{asked:?}");
        }
    }
}
