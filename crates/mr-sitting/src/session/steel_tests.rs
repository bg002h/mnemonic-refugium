//! S3 G4 unit row of the steel set (spec K13 `ms_kit_payload_holds_the_steel_set`), in the
//! session's own scope: it reads the plate records `build_plates` makes.

use super::*;
use mr_codec::sitting::blob;

/// Puts `s` on the approval `-3` route (the only route a sitting runs; RF-M1, RF-M2).
fn on_route2(s: &mut Session) {
    s.offline = Some(crate::offline::Offline::for_test(
        serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet"}),
        PathBuf::from("/nonexistent/mr-finalize-sitting"),
    ));
}

fn made(letter: char, kind: Kind, brought: bool, fill: u8, len: usize) -> Made {
    Made {
        key_ix: 0,
        brought,
        letter,
        person: "p".to_owned(),
        role: "r".to_owned(),
        name: format!("Seed {letter}"),
        entropy: Zeroizing::new(vec![fill; len]),
        pass: Zeroizing::new(String::new()),
        fingerprint: String::new(),
        records: Vec::new(),
        kind,
        asks: false,
        rolls: None,
    }
}

#[test]
fn ms_kit_payload_holds_the_steel_set() {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plan-full.txt"),
    )
    .expect("plan-full.txt");
    let plan: &'static Plan = Box::leak(Box::new(
        mr_codec::sitting::plan::parse(&bytes).expect("parse"),
    ));
    let inp = Inputs {
        plan,
        plan_sha256: String::new(),
        hand_back: Path::new("/nonexistent/hb"),
        networked: false,
        retest: None,
        network: plan.network.clone(),
        runtime: None,
        closing_in: None,
        closing_out: None,
        rng: os_rng,
        start_warnings: &[],
        locked: true,
        swaps: Path::new("/proc/swaps"),
        rename: &os_rename,
        hold: None,
    };
    let mut ui = crate::net::LineUi;
    let mut s = Session::new(inp, &mut ui);
    on_route2(&mut s);
    // plan-full.txt: root 1 (B, D), keys B, D, C, a brought key read as K, `hot B 12` with
    // `hot-plate yes`: the made records in `sit`'s order (roots, keys in plan order, the hot seed).
    s.made = vec![
        made(
            '-',
            Kind::Root {
                number: 1,
                children: vec![1, 2],
            },
            false,
            0x55,
            32,
        ),
        made('B', Kind::Grown { root: 0, index: 1 }, false, 0x11, 32),
        made('D', Kind::Grown { root: 0, index: 3 }, false, 0x33, 32),
        made('C', Kind::Own, false, 0x22, 32),
        made('K', Kind::Own, true, 0xaa, 32),
        made(
            'E',
            Kind::Hot {
                parent: 1,
                words: 12,
                index: 0,
            },
            false,
            0x44,
            16,
        ),
    ];
    s.build_plates();
    // On route 2 the steel set is the plates the holder chose for steel: all of them here.
    s.r2_steel = (0..s.plates.len()).collect();
    let set = s.steel_set();
    let titles: Vec<&str> = set.iter().map(|&i| s.plates[i].title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "SEED B: SIGNING DEVICE ONLY",
            "SEED C: SIGNING DEVICE ONLY",
            "SEED D: SIGNING DEVICE ONLY",
            "SEED K: SIGNING DEVICE ONLY",
            "ROOT 1: OFFLINE COMPUTER ONLY",
            "HOT SEED E"
        ]
    );
    // The steel and the payload carry the short forms (E-SIT-83).
    let steel: Vec<String> = set.iter().map(|&i| s.plates[i].steel_title()).collect();
    assert_eq!(
        steel,
        [
            "SEED B: DEVICE",
            "SEED C: DEVICE",
            "SEED D: DEVICE",
            "SEED K: DEVICE",
            "ROOT 1: OFFLINE PC",
            "HOT SEED E"
        ]
    );
    let words = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo";
    let salt = [0xdeu8; 16];
    let key = PlatesKey {
        key: mr_codec::sitting::sealed::plates_key(words, &salt, 600_000),
        salt,
    };
    s.pw_drawn = Some(Zeroizing::new(words.to_owned()));
    // A distinctive synthetic display fingerprint must not enter either payload field.
    s.made[0].fingerprint = "deadbeef".to_owned();
    let dir = tempfile::tempdir().unwrap();
    s.ram = Some(wipe::Ram::create(dir.path()).unwrap());
    s.pw_key = Some(key);
    s.steel_write(&set).expect("write the route 2 plates file");
    let image = std::fs::read(dir.path().join("refugium-sitting/plates")).unwrap();
    assert_eq!(s.ram.take().unwrap().wipe(0, &mut |_| {}), 0);
    assert_eq!(image.len(), blob::REGION_LEN);
    assert_eq!(image[11], 12, "byte 11 is the pw_form given");
    let o = blob::open(&image, words).expect("opens");
    let want: Vec<String> = set
        .iter()
        .map(|&i| {
            mr_codec::root::entropy_plate_string(&s.made[s.plates[i].key].entropy).expect("ms1")
        })
        .collect();
    assert_eq!(*o.secret, want);
    assert_eq!(o.titles, Some(steel.clone()));
}

/// A `Ui` that collects what is said and answers nothing (the end of input).
struct Quiet(Vec<String>);

impl crate::net::Ui for Quiet {
    fn say(&mut self, text: &str) {
        self.0.push(text.to_owned());
    }
    fn ask(&mut self) -> Option<String> {
        None
    }
}

fn plan_c() -> &'static Plan {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plan-c.txt"),
    )
    .expect("plan-c.txt");
    Box::leak(Box::new(
        mr_codec::sitting::plan::parse(&bytes).expect("parse"),
    ))
}

fn inputs(plan: &'static Plan) -> Inputs<'static> {
    Inputs {
        plan,
        plan_sha256: String::new(),
        hand_back: Path::new("/nonexistent/hb"),
        networked: false,
        retest: None,
        network: plan.network.clone(),
        runtime: None,
        closing_in: None,
        closing_out: None,
        rng: os_rng,
        start_warnings: &[],
        locked: true,
        swaps: Path::new("/proc/swaps"),
        rename: &os_rename,
        hold: None,
    }
}

/// K7.5: a write since the last blank erase is erased at the row's end, also when no plate is
/// owed (a re-entry with the device holding the payload): ST-SH-15 comes before ST-SH-19.
#[test]
fn ms_kit_steel_end_erases_a_device_that_may_hold_the_payload() {
    let mut ui = Quiet(Vec::new());
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    on_route2(&mut s);
    s.made = vec![made('C', Kind::Own, false, 0x22, 32)];
    s.build_plates();
    s.r2_steel = (0..s.plates.len()).collect();
    for p in &mut s.plates {
        p.steel = Steel::Checked;
    }
    s.device_set(Device::May);
    assert!(s.steel_plates().is_err(), "the end of input is a stop");
    drop(s);
    let said = ui.0.join("\n");
    assert!(
        said.contains("erase the sealed payload from the SeedHammer now"),
        "{said}"
    );
    assert!(!said.contains("steel plates: checked on steel"), "{said}");
}

/// K7.6: a change to a plate's entropy makes its steel copy not current and voids "no steel
/// copy"; a passphrase alone (the same entropy) changes nothing.
#[test]
fn ms_kit_set_made_voids_the_steel_copy_of_a_changed_seed() {
    let mut ui = Quiet(Vec::new());
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    s.made = vec![made('C', Kind::Own, false, 0x22, 32)];
    s.build_plates();
    s.plates[0].steel = Steel::Checked;
    s.set_made(0, made('C', Kind::Own, false, 0x22, 32));
    s.build_plates();
    assert_eq!(s.plates[0].steel, Steel::Checked, "the same entropy");
    s.set_made(0, made('C', Kind::Own, false, 0x23, 32));
    s.build_plates();
    assert_eq!(s.plates[0].steel, Steel::Owed, "new entropy: owed");
    s.plates[0].steel = Steel::NoCopy;
    s.set_made(0, made('C', Kind::Own, false, 0x24, 32));
    s.build_plates();
    assert_eq!(
        s.plates[0].steel,
        Steel::Owed,
        "a `no steel copy` mark is void"
    );
}

/// K7.6 (TUI unit, on the approval route): after `Steel plates` is done, a change to a seed's
/// entropy marks the row `!` and owes its plate again; a change of its passphrase alone
/// (the same entropy) leaves the done mark and the plate as they were.
#[test]
fn ms_kit_change_marks_steel() {
    use crate::steps::{Id, Steps};
    let mut ui = Quiet(Vec::new());
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    on_route2(&mut s);
    s.steps = Steps::new_r2(plan_c(), false);
    s.steps.add_steel_rows();
    s.made = vec![made('C', Kind::Own, false, 0x22, 32)];
    s.build_plates();
    s.plates[0].steel = Steel::Checked;
    s.steps.at(Id::SteelPlates);
    s.steps.taken();
    assert!(!s.steps.is_stale(Id::SteelPlates));
    // Plan leg 1: only the passphrase changes: no `!`, the plate keeps its steel copy.
    let mut same = made('C', Kind::Own, false, 0x22, 32);
    same.pass = Zeroizing::new("huge holiday".to_owned());
    s.set_made(0, same);
    s.build_plates();
    assert!(!s.steps.is_stale(Id::SteelPlates), "a passphrase alone");
    assert_eq!(s.plates[0].steel, Steel::Checked);
    // Leg 2: the random bits change: `Steel plates` is marked `!`, the plate is owed again.
    s.set_made(0, made('C', Kind::Own, false, 0x23, 32));
    s.build_plates();
    assert!(s.steps.is_stale(Id::SteelPlates), "new entropy");
    assert_eq!(s.plates[0].steel, Steel::Owed);
}
