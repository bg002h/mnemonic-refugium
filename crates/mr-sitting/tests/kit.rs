//! The kit day's binary rows (spec `design/SPEC_sitting_kit_day.md` K13): the three subcommands
//! `kit-write`, `kit-wipe` and `erase-sealed` and `--help`, each driven against the fake
//! picotool (K12a).

use std::path::{Path, PathBuf};

use crate::common::{
    self, FakeDir, Opts, Pty, Run, RuntimeDir, SI_Q_B, SI_Q_C, fake_log, fake_region,
};
use mr_codec::sitting::sealed;

const KIT: &str = include_str!("fixtures/kit-two-cards.txt");
const ALPHABET: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const NO_DEVICE: &str = "No accessible RP-series devices in BOOTSEL mode were found.";

/// Runs `mr-sitting args` (no wrapper: these subcommands read no secret and run no host check)
/// with the fake picotool's folder `fake` and `extra` environment.
fn dev(args: &[&str], rt: Option<&Path>, fake: &Path, extra: &[(&'static str, String)]) -> Run {
    let mut env: Vec<(&str, String)> = vec![("FAKE_PICOTOOL_DIR", fake.display().to_string())];
    env.extend(extra.iter().cloned());
    let opts = Opts {
        env,
        runtime: rt,
        wrapped: false,
        memlock_8m: false,
    };
    common::run(&common::sitting_bin(), args, "", &opts)
}

/// The `refugium-device-` entries of a runtime folder.
fn device_files(rt: &Path) -> Vec<String> {
    std::fs::read_dir(rt)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("refugium-device-"))
                .collect()
        })
        .unwrap_or_default()
}

fn plan_records(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.strip_prefix("record "))
        .map(str::to_owned)
        .collect()
}

fn digest_of(records: &[String]) -> String {
    let refs: Vec<&str> = records.iter().map(String::as_str).collect();
    sealed::format_hash(&sealed::public_data_hash(&refs, false))
}

fn st_kit_07(done: &str, code: u32, last: &str) -> String {
    format!(
        "mr-sitting: the SeedHammer was not {done} (picotool exit {code}: {last}): check that it is the only board plugged into this computer and that it is in BOOTSEL, then run this command again"
    )
}

#[test]
fn ms_kit_write_ok() {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let plan = common::fixture("kit-two-cards.txt");
    let records = plan_records(KIT);
    let digest = digest_of(&records);
    assert!(
        KIT.contains(&format!("digest {digest}\n")),
        "the fixture's digest line is the computed one"
    );
    let r = dev(
        &["kit-write", "--kit", plan.to_str().unwrap()],
        Some(&rt.0),
        &fake.0,
        &[],
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(
        r.err.trim_end(),
        format!(
            "kit payload 1 of 1 ({} records, Payload Digest {digest}) is written to the SeedHammer and read back the same. Unplug it, connect it to its power supply, and compare the Payload Digest it shows with this one, all 8 groups, before you engrave",
            records.len()
        )
    );
    let log = fake_log(&fake.0);
    assert_eq!(log.len(), 2, "{log:?}");
    assert_eq!(log[0], "version");
    let want_head = format!("load --verify {}/refugium-device-", rt.0.display());
    assert!(log[1].starts_with(&want_head), "{}", log[1]);
    assert!(log[1].ends_with(".bin -t bin -o 0x10D00000"), "{}", log[1]);
    let refs: Vec<&str> = records.iter().map(String::as_str).collect();
    let mut want = sealed::pack_public(&refs).unwrap();
    want.resize(65_536, 0xff);
    assert_eq!(fake_region(&fake.0, "10D00000"), want);
    assert_eq!(
        device_files(&rt.0),
        Vec::<String>::new(),
        "the file is gone"
    );
}

/// The fixture's lines with `edit` applied, as one text.
fn edited(edit: impl FnOnce(&mut Vec<String>)) -> String {
    let mut lines: Vec<String> = KIT.lines().map(str::to_owned).collect();
    edit(&mut lines);
    let mut t = lines.join("\n");
    t.push('\n');
    t
}

#[test]
fn ms_kit_write_refusals() {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let path: PathBuf = rt.0.join("plan.txt");
    let p = path.display().to_string();
    let reasons = |n: u32, line: usize, reason: &str| {
        let _ = n;
        format!("mr-sitting: kit payload plan {p} line {line}: {reason}")
    };
    let long: String = ALPHABET.chars().cycle().take(127).collect();
    let r13 = {
        let mut t = String::from(
            "refugium-kit-payload 1\nset 0123456789abcdef\npayload 1 of 1\ndigest 223b 4539 a78f dc55 e906 aefe 294a 519a\nrecords 255\ncard 1 mr1\n",
        );
        for _ in 0..255 {
            t.push_str(&format!("record mr1{long}\n"));
        }
        t.push_str("end\n");
        t
    };
    let cases: Vec<(&str, String, String)> = vec![
        (
            "r1",
            edited(|l| l[1].push('\r')),
            reasons(
                1,
                2,
                "the plan is ASCII text, each line ended by one line feed, with no empty line",
            ),
        ),
        (
            "r2",
            edited(|l| l[0] = "refugium-kit-payload 2".into()),
            reasons(
                2,
                1,
                "refugium-kit-payload version 2 is not one this release reads (it reads 1)",
            ),
        ),
        (
            // R53: a first line that is not a version number at all.
            "r2n",
            edited(|l| l[0] = "refugium-kit-payload x".into()),
            reasons(2, 1, "line 1 must be refugium-kit-payload 1"),
        ),
        (
            "r3",
            edited(|l| l[1] = "set ABCDEF0123456789".into()),
            reasons(3, 2, "expected set and 16 lower-case hex digits"),
        ),
        (
            "r4",
            edited(|l| l[2] = "payload 2 of 1".into()),
            reasons(4, 3, "expected payload <x> of <y>, with 1 <= x <= y"),
        ),
        (
            "r5",
            edited(|l| l[3] = "digest 6c12 d9f 77a8 00cb a93b 1c90 deb0 43fa".into()),
            reasons(
                5,
                4,
                "expected digest and 8 groups of 4 lower-case hex digits",
            ),
        ),
        (
            "r6",
            edited(|l| l[4] = "records 0".into()),
            reasons(6, 5, "expected records and a number from 1 to 255"),
        ),
        (
            "r7",
            edited(|l| l[5] = "card 2 mr1".into()),
            reasons(7, 6, "expected card 1 mr1, card 1 mk1 or card 1 md1"),
        ),
        (
            "r8",
            edited(|l| {
                l.drain(6..8);
            }),
            reasons(8, 6, "card 1 holds no record"),
        ),
        (
            "r9",
            edited(|l| l[9] = l[9].replacen("record mk1", "record mr1", 1)),
            reasons(
                9,
                10,
                &format!(
                    "a record of an mk1 card starts mk1 and then holds only the characters {ALPHABET}"
                ),
            ),
        ),
        (
            "r10",
            edited(|l| l.insert(11, "foo".into())),
            reasons(10, 12, "expected a record line, the next card or end"),
        ),
        (
            "r11",
            edited(|l| l.push("extra".into())),
            reasons(11, 13, "nothing may follow end"),
        ),
        (
            "r12",
            edited(|l| l[4] = "records 5".into()),
            reasons(12, 5, "records says 5 but the plan holds 4 record lines"),
        ),
        (
            "r13",
            r13.clone(),
            reasons(
                13,
                5,
                &format!(
                    "the records joined by line feeds are {} bytes; a kit payload holds at most 32734",
                    255 * (3 + long.len()) + 254
                ),
            ),
        ),
        (
            "digest",
            edited(|l| l[3] = l[3].replacen("223b", "223c", 1)),
            format!(
                "mr-sitting: kit payload plan {p}: its digest line says 223c 4539 a78f dc55 e906 aefe 294a 519a, but its records give {}: the plan changed after mr-gui wrote it; save it again from mr-gui",
                digest_of(&plan_records(KIT))
            ),
        ),
    ];
    for (name, text, want) in cases {
        std::fs::write(&path, text).unwrap();
        let r = dev(&["kit-write", "--kit", &p], Some(&rt.0), &fake.0, &[]);
        assert_eq!(r.code, 2, "{name}: {}", r.err);
        assert_eq!(r.err.trim_end(), want, "{name}");
        assert!(fake_log(&fake.0).is_empty(), "{name}: no picotool call");
    }
    // a missing file: ST-KIT-01
    let _ = std::fs::remove_file(&path);
    let r = dev(&["kit-write", "--kit", &p], Some(&rt.0), &fake.0, &[]);
    assert_eq!(r.code, 32);
    assert_eq!(
        r.err.trim_end(),
        format!(
            "mr-sitting: the kit payload plan {p} cannot be read: No such file or directory (os error 2)"
        )
    );
    assert!(fake_log(&fake.0).is_empty());
}

/// `kit-write` refuses a plan with a card this release does not read, for every such row of the
/// shared vectors: exit 2, the sentence last, nothing written (SPEC_versioning R49).
#[test]
fn versioning_kit_write_refuses_unread_cards() {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let path = rt.0.join("plan.txt");
    let p = path.display().to_string();
    let mut ran = 0;
    for line in include_str!("../../../testdata/version-rule.tsv").lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let [
            id,
            format @ ("md1" | "mk1" | "mr1"),
            result,
            strings,
            sentence,
            ..,
        ] = f[..]
        else {
            continue;
        };
        if !["version", "mismatch", "field", "reserved"].contains(&result) {
            continue;
        }
        let records: Vec<String> = strings.split(',').map(str::to_owned).collect();
        let mut text = format!(
            "refugium-kit-payload 1\nset 0123456789abcdef\npayload 1 of 1\ndigest {}\nrecords {}\ncard 1 {format}\n",
            digest_of(&records),
            records.len()
        );
        for r in &records {
            text.push_str(&format!("record {r}\n"));
        }
        text.push_str("end\n");
        std::fs::write(&path, text).unwrap();
        let r = dev(&["kit-write", "--kit", &p], Some(&rt.0), &fake.0, &[]);
        assert_eq!(
            (r.code, r.out.as_str(), r.err.trim_end()),
            (
                2,
                "",
                format!(
                    "mr-sitting: kit payload plan {p}: nothing was written: card 1: {sentence}"
                )
                .as_str()
            ),
            "{id}"
        );
        assert!(fake_log(&fake.0).is_empty(), "{id}: no picotool call");
        ran += 1;
    }
    assert!(ran > 180, "{ran}");

    // Every card is looked at, not the first alone, and the refusal gives its number.
    let row = |want: &str| {
        include_str!("../../../testdata/version-rule.tsv")
            .lines()
            .map(|line| line.split('\t').collect::<Vec<_>>())
            .find(|f| f[0] == want)
            .expect("the row")
    };
    let good = row("mr1-ok-single")[3];
    let bad = row("mr1-content-version-2");
    let records: Vec<String> = std::iter::once(good)
        .chain(bad[3].split(','))
        .map(str::to_owned)
        .collect();
    let mut text = format!(
        "refugium-kit-payload 1\nset 0123456789abcdef\npayload 1 of 1\ndigest {}\nrecords {}\ncard 1 mr1\nrecord {good}\ncard 2 mr1\n",
        digest_of(&records),
        records.len()
    );
    for r in &records[1..] {
        text.push_str(&format!("record {r}\n"));
    }
    text.push_str("end\n");
    std::fs::write(&path, text).unwrap();
    let r = dev(&["kit-write", "--kit", &p], Some(&rt.0), &fake.0, &[]);
    assert_eq!(
        (r.code, r.err.trim_end()),
        (
            2,
            format!(
                "mr-sitting: kit payload plan {p}: nothing was written: card 2: {}",
                bad[4]
            )
            .as_str()
        ),
    );
    assert!(fake_log(&fake.0).is_empty(), "no picotool call");
}

fn rv_row(id: &str) -> Vec<String> {
    include_str!("../../../testdata/version-rule.tsv")
        .lines()
        .find_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f[0] == id).then(|| f[3].split(',').map(str::to_owned).collect())
        })
        .expect("the row")
}

/// The exit status of `kit-write` on a plan of `cards`.
fn rv_plan(cards: &[(&str, Vec<String>)]) -> i32 {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let path = rt.0.join("plan.txt");
    let records: Vec<String> = cards.iter().flat_map(|c| c.1.clone()).collect();
    let mut text = format!(
        "refugium-kit-payload 1\nset 0123456789abcdef\npayload 1 of 1\ndigest {}\nrecords {}\n",
        digest_of(&records),
        records.len()
    );
    for (k, (kind, strings)) in cards.iter().enumerate() {
        text.push_str(&format!("card {} {kind}\n", k + 1));
        for r in strings {
            text.push_str(&format!("record {r}\n"));
        }
    }
    text.push_str("end\n");
    std::fs::write(&path, text).unwrap();
    dev(
        &["kit-write", "--kit", &path.display().to_string()],
        Some(&rt.0),
        &fake.0,
        &[],
    )
    .code
}

/// A string given twice hides no fault (R49).
#[test]
fn rv_row_kit_twice() {
    let mut written = Vec::new();
    for (kind, id) in [
        ("mr1", "mr1-content-version-2"),
        ("mk1", "mk1-content-version-2"),
        ("mk1", "mk1-content-reserved-09"),
        ("mr1", "mr1-carried-md1-version-2"),
    ] {
        let mut s = rv_row(id);
        s.push(s[0].clone());
        if rv_plan(&[(kind, s)]) != 2 {
            written.push(id);
        }
    }
    let mut good = rv_row("mr1-ok-two-chunks");
    good.push(good[0].clone());
    assert_eq!(rv_plan(&[("mr1", good)]), 0, "good, string 1 twice");
    assert_eq!(written, Vec::<&str>::new());
}

/// A refusal of a `kit-` subcommand puts no control character on the terminal, whatever the plan's
/// path holds, and a long version number gives a short line.
#[test]
fn kit_refusal_has_no_control_characters() {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let odd = rt.0.join("a\u{1b}[2Jb\u{9b}c");
    std::fs::create_dir(&odd).expect("make the folder");
    let path = odd.join("plan.txt");
    std::fs::write(
        &path,
        edited(|l| l[0] = format!("refugium-kit-payload {}", "7".repeat(10_000))),
    )
    .expect("write the plan");
    let shown = path
        .display()
        .to_string()
        .replace(['\u{1b}', '\u{9b}'], " ");
    let p = path.to_str().expect("utf-8");
    for args in [
        ["kit-write", "--kit", p].as_slice(),
        &["kit-view", "--kit", p, "--network", "signet"],
    ] {
        let r = dev(args, Some(&rt.0), &fake.0, &[]);
        assert_eq!((r.code, r.out.as_str()), (2, ""), "{r:?}");
        assert_eq!(
            r.err,
            format!(
                "mr-sitting: kit payload plan {shown} line 1: refugium-kit-payload version {}... is not one this release reads (it reads 1)\n",
                "7".repeat(40)
            )
        );
    }
    assert!(fake_log(&fake.0).is_empty());
}

#[test]
fn ms_kit_write_device_failure() {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let plan = common::fixture("kit-two-cards.txt");
    let r = dev(
        &["kit-write", "--kit", plan.to_str().unwrap()],
        Some(&rt.0),
        &fake.0,
        &[("FAKE_PICOTOOL_FAIL", "2:249".into())],
    );
    assert_eq!(r.code, 32, "{}", r.err);
    assert_eq!(r.err.trim_end(), st_kit_07("written", 249, NO_DEVICE));
    assert_eq!(
        device_files(&rt.0),
        Vec::<String>::new(),
        "the file is gone"
    );
}

#[test]
fn ms_kit_wipe() {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let mut images = Vec::new();
    for _ in 0..2 {
        let r = dev(&["kit-wipe"], Some(&rt.0), &fake.0, &[]);
        assert_eq!(r.code, 0, "{}", r.err);
        assert_eq!(
            r.err.trim_end(),
            "the SeedHammer's kit payload region is overwritten with random bytes and read back the same: the kit payload is gone from it. This does not touch the sealed payload region: if a sitting stopped or ended with its payload on this SeedHammer, run mr-sitting erase-sealed too"
        );
        let img = fake_region(&fake.0, "10D00000");
        assert_eq!(img.len(), 65_536);
        assert!(img.iter().any(|b| *b != 0x00), "not all 0x00");
        assert!(img.iter().any(|b| *b != 0xff), "not all 0xFF");
        images.push(img);
        assert_eq!(device_files(&rt.0), Vec::<String>::new());
    }
    assert_ne!(images[0], images[1], "the two images differ");
}

#[test]
fn ms_kit_erase_sealed() {
    let rt = RuntimeDir::new();
    let empty = RuntimeDir::new(); // a folder with no picotool in it
    // Each run has a fake folder of its own, so its call numbers start at 1.
    let fresh = || {
        let f = FakeDir::new();
        std::fs::write(f.0.join("10E00000.bin"), vec![0x5au8; 65_536]).unwrap();
        f
    };

    // clean
    let fake = fresh();
    let r = dev(&["erase-sealed"], Some(&rt.0), &fake.0, &[]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(
        r.err.trim_end(),
        "the SeedHammer's sealed payload region is erased and reads back blank"
    );
    let log = fake_log(&fake.0);
    assert_eq!(log.len(), 3, "{log:?}");
    assert_eq!(log[0], "version");
    assert_eq!(log[1], "erase -r 0x10E00000 0x10E10000");
    assert!(
        log[2].starts_with(&format!(
            "save -r 0x10E00000 0x10E10000 {}/refugium-device-",
            rt.0.display()
        )) && log[2].ends_with(".bin -t bin"),
        "{}",
        log[2]
    );
    assert!(fake_region(&fake.0, "10E00000").iter().all(|b| *b == 0xff));
    assert_eq!(
        device_files(&rt.0),
        Vec::<String>::new(),
        "clean: no device file"
    );

    // a byte left not erased (call 2 is the erase)
    let fake = fresh();
    let r = dev(
        &["erase-sealed"],
        Some(&rt.0),
        &fake.0,
        &[("FAKE_PICOTOOL_DIRTY", "2:0".into())],
    );
    assert_eq!(r.code, 32, "{}", r.err);
    assert_eq!(
        r.err.trim_end(),
        "mr-sitting: the SeedHammer's sealed payload region did not read back blank (1 of 65536 bytes are not erased): run this command again"
    );
    assert_eq!(
        device_files(&rt.0),
        Vec::<String>::new(),
        "dirty: no device file"
    );

    // picotool fails at the erase
    let fake = fresh();
    let r = dev(
        &["erase-sealed"],
        Some(&rt.0),
        &fake.0,
        &[("FAKE_PICOTOOL_FAIL", "2:249".into())],
    );
    assert_eq!(r.code, 32, "{}", r.err);
    assert_eq!(r.err.trim_end(), st_kit_07("erased", 249, NO_DEVICE));
    assert_eq!(
        device_files(&rt.0),
        Vec::<String>::new(),
        "failed: no device file"
    );

    // no RAM folder
    let fake = fresh();
    let r = dev(&["erase-sealed"], None, &fake.0, &[]);
    assert_eq!(r.code, 32, "{}", r.err);
    assert_eq!(
        r.err.trim_end(),
        "mr-sitting: no RAM-only folder was found (XDG_RUNTIME_DIR is not set): this command needs one for the file picotool reads"
    );

    // no picotool on PATH
    let fake = fresh();
    let r = dev(
        &["erase-sealed"],
        Some(&rt.0),
        &fake.0,
        &[("PATH", empty.0.display().to_string())],
    );
    assert_eq!(r.code, 32, "{}", r.err);
    assert_eq!(
        r.err.trim_end(),
        "mr-sitting: picotool, the program that writes the SeedHammer, cannot be used: no program named picotool is on this computer's PATH"
    );
    assert_eq!(
        device_files(&rt.0),
        Vec::<String>::new(),
        "no picotool: no device file"
    );
}

#[test]
fn ms_kit_help() {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let top = dev(&["--help"], Some(&rt.0), &fake.0, &[]);
    assert_eq!(top.code, 0, "{}", top.err);
    assert!(
        top.out.contains(
            "the plan-driven sitting, `verify`, `root`, `child`, `practice`, `glossary`, `kit-write`, `kit-wipe`, `erase-sealed`, `kit-seed`"
        ),
        "{}",
        top.out
    );
    for line in [
        "Write a kit payload plan from mr-gui to the SeedHammer (in BOOTSEL)",
        "Overwrite the SeedHammer's kit payload with random bytes (in BOOTSEL)",
        "Erase a sitting's sealed payload from the SeedHammer (in BOOTSEL)",
        "Make a second seed plate of one person's seed for a kit, check it, and write a check file",
    ] {
        assert!(top.out.contains(line), "{line}: {}", top.out);
    }
    let kw = dev(&["kit-write", "--help"], Some(&rt.0), &fake.0, &[]);
    assert_eq!(kw.code, 0, "{}", kw.err);
    assert!(kw.out.contains("--kit <FILE>"), "{}", kw.out);
    assert!(
        kw.out.contains("The kit payload plan file mr-gui saved"),
        "{}",
        kw.out
    );
}

// ---- G4: the Steel plates row of `sit` (spec K7), the fake picotool in the harness ----

const ST_SH_15_HEAD: &str =
    "erase the sealed payload from the SeedHammer now: connect it to this computer in BOOTSEL";
const ST_SH_15_ESCAPE: &str =
    "type leave the payload on the SeedHammer to go on without erasing it";
const ST_SH_15_NONE: &str = "; the sitting cannot end before this is done";
/// ST-END-04's `<device>` (K11) and ST-Q-02's, without their first character.
const DEVICE_TAIL: &str = "the SeedHammer may still hold this sitting's sealed payload: destroy the plates password paper when this sitting ends, then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed. If the SeedHammer leaves your custody before that, your seeds stand while the plates password paper is in your custody; if that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it";

fn c_ms1() -> String {
    mr_codec::root::entropy_plate_string(&common::c_entropy()).expect("ms1")
}

/// The approval route's steel sitting: `plan-kc-main.txt` (Dave's brought seed K, seed C drawn, main),
/// every backup made and read back (PLAN section 8: the route-2 sitting that makes a plate on steel).
/// K's form is paper; C's is steel when `c_steel`, else paper; the public cards stay on paper.
pub(crate) fn steel_drive(c_steel: bool) -> common::drive::Drive {
    let mut d = common::drive::approval_drive("plan-kc-main.txt").bounded(300);
    d.forms = vec![String::new(), if c_steel { "steel" } else { "" }.to_owned()];
    d
}

/// A steel sitting in the runtime folder `rt` with the environment `env`, driven by `d`.
fn steel_in(rt: &RuntimeDir, env: &[(&'static str, String)], d: &common::drive::Drive) -> Run {
    let opts = Opts {
        env: env.to_vec(),
        runtime: Some(&rt.0),
        wrapped: true,
        memlock_8m: true,
    };
    common::sit_approval_in(rt, "plan-kc-main.txt", "", d, &opts).1
}

/// [`steel_in`] in a fresh runtime folder.
pub(crate) fn steel(env: &[(&'static str, String)], d: &common::drive::Drive) -> (RuntimeDir, Run) {
    let rt = RuntimeDir::new();
    let r = steel_in(&rt, env, d);
    (rt, r)
}

/// Whether each text of `want` is in `r.err` (single-spaced, a wrapped sentence found whole),
/// each after the end of the one before it.
pub(crate) fn flat_order(r: &Run, want: &[String]) {
    assert_eq!(common::flat_in_order(r, want), Ok(()), "{r:?}");
}

fn ram_of(rt: &RuntimeDir) -> PathBuf {
    rt.0.join("refugium-sitting")
}

/// ST-SH-01 for a steel set of `list` in `n` payloads: its head (the rest is the text's tail).
fn st_sh_01_head(list: &str, payloads: &str) -> String {
    format!("steel plates: the SeedHammer can cut {list} on steel from {payloads}.")
}

/// The ST-SH-17 (a) text.
fn st_sh_17(code: u32) -> String {
    format!(
        "the SeedHammer was not erased (picotool exit {code}: {NO_DEVICE}): check that it is the only board plugged into this computer and that it is in BOOTSEL"
    )
}

#[test]
fn ms_kit_order_steel_after_wallet_check() {
    let (rt, r) = steel(&[], &steel_drive(true));
    assert_eq!(r.code, 0, "{r:?}");
    let want: Vec<String> = vec![
        "Wallet check passed".to_owned(),
        "Press Enter when the backup is done".to_owned(),
        "plates password. The SeedHammer cuts".to_owned(),
        "plates password set: the sealed payload for the SeedHammer is encrypted with it"
            .to_owned(),
        st_sh_01_head("\"SEED C: DEVICE\"", "one sealed payload"),
        "payload 1 of 1: connect the SeedHammer to this computer in BOOTSEL".to_owned(),
        "check seed C's plate \"SEED C: DEVICE\": type it from the steel".to_owned(),
        "seed C's plate \"SEED C: DEVICE\" on steel is checked: it matches".to_owned(),
        ST_SH_15_HEAD.to_owned(),
        "steel plates: checked on steel: \"SEED C: DEVICE\"".to_owned(),
        "The recovery sheet is not offered on this computer".to_owned(),
    ];
    flat_order(&r, &want);
    let ram = ram_of(&rt);
    let log = fake_log(&common::default_fake_dir(Some(&rt.0)));
    assert_eq!(
        log,
        vec![
            "version".to_owned(),
            "version".to_owned(),
            format!(
                "load --verify {}/plates -t bin -o 0x10E00000",
                ram.display()
            ),
            "version".to_owned(),
            "erase -r 0x10E00000 0x10E10000".to_owned(),
            format!(
                "save -r 0x10E00000 0x10E10000 {}/erase-check -t bin",
                ram.display()
            ),
        ],
        "{r:?}"
    );
    // The receipt: seed C was read back from steel.
    let c = common::receipt_item(&rt, "Seed C");
    assert_eq!(c["state"], "verified", "{c}");
    assert!(
        c["copies"]
            .as_array()
            .expect("copies")
            .iter()
            .any(|x| x["form"] == "steel"),
        "{c}"
    );
}

#[test]
fn ms_kit_no_payload_at_paper_step() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-kc-main.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    // The first paper copy's read-back (the wallet is finalized, nothing is written to a device).
    let d = steel_drive(true).until("type it from the paper");
    let bodies = common::drive::drive(&mut p, &d);
    assert!(
        !ram_of(&rt).join("plates").exists(),
        "a plates entry while the paper copies show"
    );
    // SAFETY: a signal to the child this test started.
    let k = unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(k, 0);
    let code = p.finish();
    let signal = p.signal();
    let r = common::drive::run_of(&p, code, &bodies, &[]);
    // Errata E105 (R10): after the wipe the run ends by the signal itself.
    assert_eq!(code, -1, "{r:?}");
    assert_eq!(signal, Some(libc::SIGTERM), "{r:?}");
    assert_eq!(
        common::before_19(&r.err_lines()),
        Some(common::SI_STOP_B),
        "{r:?}"
    );
    assert_eq!(
        fake_log(&common::default_fake_dir(Some(&rt.0))),
        vec!["version".to_owned()],
        "only the Start screen's version"
    );
}

#[test]
fn ms_kit_readback() {
    let ms1 = c_ms1();
    // C's ms1 upper-cased in groups of 4.
    let grouped: String = ms1
        .to_ascii_uppercase()
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect::<Vec<_>>()
        .join(" ");
    let mut changed: Vec<u8> = ms1.clone().into_bytes();
    let at = changed.len() - 7;
    changed[at] = if changed[at] == b'q' { b'p' } else { b'q' };
    let changed = String::from_utf8(changed).unwrap();
    // A valid ms1 string of another seed that is not in the steel set.
    let other = mr_codec::root::entropy_plate_string(&[0x77u8; 32]).expect("ms1");
    // The steel read-back is the seed form, which the drive reads as the steel read-back rule;
    // seed C's steel tries are its 0th to 4th.
    let at_steel = "type it from the steel itself, not from your paper copy or from memory";
    let d = steel_drive(true)
        .over(at_steel, 0, &[&format!("{changed}\r"), "\r"])
        .over(at_steel, 1, &[&format!("{other}\r"), "\r"])
        .over(at_steel, 2, &["abc\r", "\r"])
        .over(at_steel, 3, &[&format!("{}\r", common::c_words()), "\r"])
        .over(at_steel, 4, &[&format!("{grouped}\r"), "\r"]);
    let (_rt, r) = steel(&[], &d);
    assert_eq!(r.code, 0, "{r:?}");
    // §W6: the seed form's instruction (ST-SF-09) is the first sign of the read-back in the TUI.
    let ask = "Use SEED C: DEVICE. Type its ms1 string from the steel".to_owned();
    let want: Vec<String> = vec![
        ask.clone(),
        "seed C's plate \"SEED C: DEVICE\" was not read:".to_owned(),
        "type it again (a), make it again (e), make it on paper instead (f), or stop the sitting (q)?"
            .to_owned(),
        "this is not the seed of seed C's plate \"SEED C: DEVICE\":".to_owned(),
        "seed C's plate \"SEED C: DEVICE\" was not read: the steel plate's string begins with ms1"
            .to_owned(),
        // The seed's own words, right as they are, are refused: the steel holds none.
        "seed C's plate \"SEED C: DEVICE\" was not read: those are words: the steel plate holds the ms1 string, not the words; type the ms1 string"
            .to_owned(),
        "seed C's plate \"SEED C: DEVICE\" on steel is checked: it matches".to_owned(),
    ];
    flat_order(&r, &want);
    // Another plate's ms1 names the other plate (seed K's, typed for seed C's).
    let k_ms1 =
        mr_codec::root::entropy_plate_string(&common::entropy_of(&common::k_words())).expect("ms1");
    let mut d2 = steel_drive(true).over(at_steel, 0, &[&format!("{k_ms1}\r"), "\r"]);
    d2.forms = vec!["steel".to_owned(), "steel".to_owned()];
    let (_rt2, r2) = steel(&[], &d2);
    assert_eq!(r2.code, 0, "{r2:?}");
    let want2: Vec<String> = vec![
        "steel plates: the SeedHammer can cut \"SEED C: DEVICE\", \"SEED K: DEVICE\" on steel".to_owned(),
        "Use SEED C: DEVICE. Type its ms1 string from the steel".to_owned(),
        "this is seed K's plate \"SEED K: DEVICE\", not seed C's plate \"SEED C: DEVICE\": type seed C's plate \"SEED C: DEVICE\""
            .to_owned(),
        "check seed C's plate \"SEED C: DEVICE\": type it from the steel".to_owned(),
    ];
    flat_order(&r2, &want2);
}

#[test]
fn ms_kit_write_failure() {
    let sf = "Type a to try again, or f to make them on paper instead:";
    let d = steel_drive(true).over(sf, 0, &["a\r"]);
    let (rt, r) = steel(&[("FAKE_PICOTOOL_FAIL", "3:249".to_owned())], &d);
    assert_eq!(r.code, 0, "{r:?}");
    let want: Vec<String> = vec![
        format!(
            "the SeedHammer was not written (picotool exit 249: {NO_DEVICE}): check that it is the only board plugged into this computer and that it is in BOOTSEL"
        ),
        "The SeedHammer write or its readback failed: SEED C: DEVICE are not made.".to_owned(),
        "Press Enter when it is connected".to_owned(),
    ];
    flat_order(&r, &want);
    // The plates file was written twice: a different iv (bytes 32-43), the same salt (16-31).
    let fake = common::default_fake_dir(Some(&rt.0));
    let (a, b) = (
        std::fs::read(fake.join("load-3.bin")).expect("load-3.bin"),
        std::fs::read(fake.join("load-5.bin")).expect("load-5.bin"),
    );
    assert_eq!(a[16..32], b[16..32], "the same salt");
    assert_ne!(a[32..44], b[32..44], "a fresh iv");
    // Leg 1: `f` at SI-SF makes seed C on paper; the SeedHammer is erased (the plates file was written).
    let d = steel_drive(true).over(sf, 0, &["f\r"]);
    let (rt, r) = steel(&[("FAKE_PICOTOOL_FAIL", "3:249".to_owned())], &d);
    assert_eq!(r.code, 0, "{r:?}");
    let want: Vec<String> = vec![
        "the SeedHammer was not written (picotool exit 249".to_owned(),
        "The SeedHammer write or its readback failed: SEED C: DEVICE are not made.".to_owned(),
        ST_SH_15_HEAD.to_owned(),
    ];
    flat_order(&r, &want);
    let ram = ram_of(&rt);
    assert_eq!(
        fake_log(&common::default_fake_dir(Some(&rt.0)))[3..].to_vec(),
        vec![
            "version".to_owned(),
            "erase -r 0x10E00000 0x10E10000".to_owned(),
            format!(
                "save -r 0x10E00000 0x10E10000 {}/erase-check -t bin",
                ram.display()
            ),
        ],
        "{r:?}"
    );
    let c = common::receipt_item(&rt, "Seed C");
    assert_eq!(c["state"], "verified", "{c}");
    assert!(
        c["copies"]
            .as_array()
            .expect("copies")
            .iter()
            .all(|x| x["form"] == "paper"),
        "{c}"
    );
}

#[test]
fn ms_kit_picotool_unusable() {
    let empty = RuntimeDir::new();
    let cases: [(Vec<(&'static str, String)>, &str); 3] = [
        (
            vec![("PATH", empty.0.display().to_string())],
            "no program named picotool is on this computer's PATH",
        ),
        (
            vec![(
                "FAKE_PICOTOOL_VERSION",
                "picotool v1.1.2 (Linux, GNU-12, Release)".to_owned(),
            )],
            "it is version 1.1.2, and the SeedHammer needs 2.0 or later",
        ),
        (
            vec![("FAKE_PICOTOOL_FAIL", "1:3,2:3".to_owned())],
            &format!("picotool version failed (exit 3: {NO_DEVICE})"),
        ),
    ];
    for (env, why) in cases {
        // SI-SF: `f` makes seed C on paper instead.
        let d = steel_drive(true).over(
            "Type a to try again, or f to make them on paper instead:",
            0,
            &["f\r"],
        );
        let (rt, r) = steel(&env, &d);
        assert_eq!(r.code, 0, "{why}: {r:?}");
        let want: Vec<String> = vec![
            format!(
                "picotool, the program that writes the SeedHammer, cannot be used: {why}. Install picotool 2.0 or later to write the SeedHammer from this computer"
            ),
            "The SeedHammer write or its readback failed: SEED C: DEVICE are not made.".to_owned(),
        ];
        flat_order(&r, &want);
        assert!(
            !fake_log(&common::default_fake_dir(Some(&rt.0)))
                .iter()
                .any(|l| l.starts_with("load")),
            "{why}: no load"
        );
    }
}

#[test]
fn ms_kit_erase_not_blank() {
    let (rt, r) = steel(
        &[("FAKE_PICOTOOL_DIRTY", "5:4096".to_owned())],
        &steel_drive(true),
    );
    assert_eq!(r.code, 0, "{r:?}");
    let want: Vec<String> = vec![
        "the SeedHammer's sealed payload region did not read back blank (1 of 65536 bytes are not erased): erase it again".to_owned(),
        format!("Press Enter when it is connected. If it cannot be erased (it is lost or broken, or this keeps failing), {ST_SH_15_ESCAPE}"),
    ];
    flat_order(&r, &want);
    assert!(!ram_of(&rt).join("erase-check").exists());
}

/// K9.3 / ST-KIT-12 (FOLLOWUPS kitday-erase-read-seam): the read-back of the
/// erased region comes back short; `erase-sealed` says so and exits 32 (errata
/// E105: a read failure; was 1), never
/// reporting the region erased (the fake's `FAKE_PICOTOOL_SHORT=3:100`: its
/// call 3, the save, writes 100 bytes).
#[test]
fn ms_kit_erase_sealed_short_read() {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    std::fs::write(fake.0.join("10E00000.bin"), vec![0x5au8; 65_536]).unwrap();
    let r = dev(
        &["erase-sealed"],
        Some(&rt.0),
        &fake.0,
        &[("FAKE_PICOTOOL_SHORT", "3:100".into())],
    );
    assert_eq!(r.code, 32, "{}", r.err);
    assert_eq!(
        r.err.trim_end(),
        "mr-sitting: the SeedHammer's sealed payload region could not be read back: it read back 100 bytes, not 65536"
    );
}

#[test]
fn ms_kit_erase_short_read() {
    let (_rt, r) = steel(
        &[("FAKE_PICOTOOL_SHORT", "6:100".to_owned())],
        &steel_drive(true),
    );
    assert_eq!(r.code, 0, "{r:?}");
    let lines = r.err_lines();
    let flat = common::flat_err(&r);
    let failed = flat
        .find("the SeedHammer was not erased (its region could not be read back: it read back 100 bytes, not 65536): ")
        .unwrap_or_else(|| panic!("{r:?}"));
    // The erase is tried again; a blank line, if any, comes only from that second erase, after the
    // failure.
    let blank = flat.find("is erased and reads back blank");
    assert!(blank.is_none_or(|b| b > failed), "{r:?}");
    assert!(!lines.is_empty(), "{r:?}");
}

#[test]
fn ms_kit_erase_failure() {
    let (_rt, r) = steel(
        &[("FAKE_PICOTOOL_FAIL", "5:249".to_owned())],
        &steel_drive(true),
    );
    assert_eq!(r.code, 0, "{r:?}");
    let want: Vec<String> = vec![
        st_sh_17(249),
        format!(
            "Press Enter when it is connected. If it cannot be erased (it is lost or broken, or this keeps failing), {ST_SH_15_ESCAPE}"
        ),
    ];
    flat_order(&r, &want);
}

/// The steel sitting stopped (Ctrl-Q, then `y`: SI-STOP-B, exit 130) when the body shows `until`.
fn stop_at(until: &str) -> (RuntimeDir, Run) {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-kc-main.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let bodies = common::drive::drive(&mut p, &steel_drive(true).until(until));
    p.send("\x11");
    p.wait_body("SI-Q-B after Ctrl-Q", |r| overlay(r).starts_with(SI_Q_B));
    p.send("y");
    let code = p.finish();
    let r = common::drive::run_of(&p, code, &bodies, &[]);
    (rt, r)
}

#[test]
fn ms_kit_stop_names_erase_sealed() {
    // The stop while the SeedHammer may hold the payload (ST-SH-15 shows).
    let (rt, r) = stop_at("erase the sealed payload from the SeedHammer now");
    assert_eq!(r.code, 130, "{r:?}");
    let last = common::before_19(&r.err_lines())
        .expect("a last line")
        .to_owned();
    assert_eq!(
        last,
        format!("{}; {DEVICE_TAIL}", common::SI_STOP_B),
        "{r:?}"
    );
    assert!(!ram_of(&rt).exists(), "the RAM folder is wiped");
    // The printed command, with the same fake.
    let fake = common::default_fake_dir(Some(&rt.0));
    let e = dev(&["erase-sealed"], Some(&rt.0), &fake, &[]);
    assert_eq!(e.code, 0, "{}", e.err);
    assert_eq!(
        e.err.trim_end(),
        "the SeedHammer's sealed payload region is erased and reads back blank"
    );
}

#[test]
fn ms_kit_stop_after_erase_no_device_clause() {
    // The stop at the steel row's end, after ST-SH-16: nothing is left on the SeedHammer.
    let (_rt, r) = stop_at("steel plates: checked on steel");
    assert_eq!(r.code, 130, "{r:?}");
    let last = common::before_19(&r.err_lines())
        .expect("a last line")
        .to_owned();
    assert_eq!(last, common::SI_STOP_B, "{r:?}");
    assert!(
        !last.contains("erase-sealed") && !last.contains("exposed"),
        "{last}"
    );
}

/// ST-Q-02's `<device>` (K11, wipe.rs `device_q02`): DEVICE_TAIL capitalised, after a space, with
/// its full stop.
fn device_q() -> String {
    format!(" The{}.", &DEVICE_TAIL[3..])
}

/// The overlay text of the quit question, single-spaced.
fn overlay(r: &[String]) -> String {
    r.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The steel sitting driven until the body shows `until`, then Ctrl-Q; the quit question's text.
fn quit_text_at(p: &mut Pty, until: &str) -> (Vec<Vec<String>>, String) {
    let bodies = common::drive::drive(p, &steel_drive(true).until(until));
    p.send("\x11");
    p.wait_body("the quit question after Ctrl-Q", |r| {
        overlay(r).contains("quit the sitting?")
    });
    p.settle();
    let t = overlay(&p.term().body());
    (bodies, t)
}

/// RED row (ports ms_kit_quit_names_custody to route 2; architect-bw-mr2b-quit-custody-1211 Q2):
/// a quit while the SeedHammer may hold the sealed payload (written, its plate not yet read back)
/// names the device in the question (SI-Q-B with `<device>`); `n` changes nothing; `y` is
/// SI-STOP-B with the device clause, exit 130.
#[test]
fn ms_r2_quit_names_custody() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-kc-main.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let (bodies, t) = quit_text_at(
        &mut p,
        "check seed C's plate \"SEED C: DEVICE\": type it from the steel",
    );
    let fake = common::default_fake_dir(Some(&rt.0));
    let calls = fake_log(&fake).len();
    assert_eq!(t, format!("{SI_Q_B}{}", device_q()), "the quit question");
    p.send("n");
    p.wait_body("the plate prompt again after n", |r| {
        overlay(r).contains("type it from the steel") && !overlay(r).contains("quit the sitting?")
    });
    assert_eq!(fake_log(&fake).len(), calls, "n touches no device");
    p.send("\x11");
    p.wait_body("the quit question again", |r| {
        overlay(r).contains("quit the sitting?")
    });
    p.send("y");
    let code = p.finish();
    let r = common::drive::run_of(&p, code, &bodies, &[]);
    assert_eq!(r.code, 130, "{r:?}");
    assert_eq!(
        common::before_19(&r.err_lines()),
        Some(format!("{}; {DEVICE_TAIL}", common::SI_STOP_B).as_str()),
        "{r:?}"
    );
}

/// RED row (same ruling, Q1): after SI-5 with nothing on the SeedHammer (before the steel stage, and
/// after ST-SH-16's blank erase) the quit question is SI-Q-B with no `<device>`.
#[test]
fn ms_r2_quit_stage_b_no_device() {
    for until in [
        "how are the 6 words drawn?",
        "steel plates: checked on steel",
    ] {
        let rt = RuntimeDir::new();
        let approval = common::approval_fixture("plan-kc-main.txt", &rt.0);
        let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
        p.wait_tui_or_end();
        let (bodies, t) = quit_text_at(&mut p, until);
        assert_eq!(t, SI_Q_B, "{until}");
        p.send("y");
        let code = p.finish();
        let r = common::drive::run_of(&p, code, &bodies, &[]);
        assert_eq!(r.code, 130, "{until}: {r:?}");
        assert_eq!(
            common::before_19(&r.err_lines()),
            Some(common::SI_STOP_B),
            "{until}: {r:?}"
        );
    }
}

/// RED row (same ruling, Q1): once the result is saved the quit question keeps every backup
/// (SI-Q-C), never ST-Q-01's "Destroy any plate"; `y` is SI-STOP-C, exit 130.
#[test]
fn ms_r2_quit_after_delivery_keeps_backups() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let d = common::drive::approval_drive("plan-c.txt").until("Press Enter to continue.");
    let bodies = common::drive::drive(&mut p, &d);
    p.send("\x11");
    p.wait_body("the quit question after Ctrl-Q", |r| {
        overlay(r).contains("quit the sitting?")
    });
    p.settle();
    let t = overlay(&p.term().body());
    assert_eq!(t, SI_Q_C, "the quit question");
    p.send("y");
    let code = p.finish();
    let r = common::drive::run_of(&p, code, &bodies, &[]);
    assert_eq!(r.code, 130, "{r:?}");
    assert_eq!(
        common::before_19(&r.err_lines()),
        Some(common::SI_STOP_C),
        "{r:?}"
    );
}

/// RED row (same ruling, Q2 item 4): SIGTERM while the SeedHammer write hangs (the fake's `load`,
/// call 3, sleeps 8 s): the 5 s fallback prints SI-STOP-B with the stop-beat-the-wipe sentence and
/// the device clause (SPEC_backup_workflow 3.2), not ST-END-16; the run ends by SIGTERM.
#[test]
fn ms_r2_signal_stuck_write_names_device() {
    let (_rt, r) = steel(
        &[
            ("FAKE_PICOTOOL_SIGNAL", "3:TERM".to_owned()),
            ("FAKE_PICOTOOL_SLEEP", "3:8".to_owned()),
        ],
        &steel_drive(true),
    );
    assert_eq!(r.signal, Some(libc::SIGTERM), "{r:?}");
    let want = format!(
        "{}; {DEVICE_TAIL}",
        common::SI_STOP_B.replace(
            "The seeds and passphrases are wiped from mr-sitting's memory",
            "mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else"
        )
    );
    assert_eq!(
        common::before_19(&r.err_lines()),
        Some(want.as_str()),
        "{r:?}"
    );
}

#[test]
fn ms_kit_ram_none_no_steel() {
    // No XDG_RUNTIME_DIR: the state folder is set by hand (the harness seam, Q3).
    let rt = RuntimeDir::new();
    let opts = Opts {
        env: vec![("XDG_STATE_HOME", rt.0.join("state").display().to_string())],
        runtime: None,
        wrapped: true,
        memlock_8m: true,
    };
    let (_hb, r) = common::sit_approval_in(&rt, "plan-kc-main.txt", "", &steel_drive(false), &opts);
    assert_eq!(r.code, 0, "{r:?}");
    let want: Vec<String> = vec![
        "warning: no RAM-only folder was found (XDG_RUNTIME_DIR is not set)".to_owned(),
        "The recovery sheet is not offered on this computer".to_owned(),
    ];
    flat_order(&r, &want);
    assert!(
        !r.err.contains("plates password. The SeedHammer cuts"),
        "{r:?}"
    );
    assert!(
        !r.err.contains("steel plates: the SeedHammer can cut"),
        "{r:?}"
    );
    assert_eq!(
        fake_log(&common::default_fake_dir(None)),
        Vec::<String>::new()
    );
}

/// ST-SH-22 (K11): the escape's text.
const ST_SH_22: &str = "the SeedHammer was not erased and may still hold this sitting's sealed payload; mr-sitting goes on without erasing it. Keep the SeedHammer in your custody: destroy the plates password paper when this sitting ends, then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed until it says the region reads back blank. If the SeedHammer is already out of your custody, your seeds stand while the plates password paper is in your custody: destroy it when this sitting ends. If that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it. Your paper plates and the steel plates checked here stay good while the plates password paper is in your custody.";

const ST_SH_19_LEFT: &str = "steel plates: checked on steel: \"SEED C: DEVICE\"; the SeedHammer was not erased: run mr-sitting erase-sealed before it leaves your custody";

/// The ST-SH-15 line with the escape fill, whole.
fn st_sh_15_escape() -> String {
    format!(
        "{ST_SH_15_HEAD} (unplug every other board, then hold the SeedHammer's BOOTSEL button while you plug its USB cable into this computer, and let go). Press Enter when it is connected. If it cannot be erased (it is lost or broken, or this keeps failing), {ST_SH_15_ESCAPE}"
    )
}

/// The ST-SH-15 line with the ordinary fill, whole.
fn st_sh_15_plain() -> String {
    format!(
        "{ST_SH_15_HEAD} (unplug every other board, then hold the SeedHammer's BOOTSEL button while you plug its USB cable into this computer, and let go). Press Enter when it is connected{ST_SH_15_NONE}"
    )
}

#[test]
fn ms_kit_stuck_escape_end() {
    let phrase = "leave the payload on the SeedHammer";
    let plain = "the sitting cannot end before this is done";
    let esc = "to go on without erasing it";
    // The row's answers: the phrase before any try is refused, an empty line tries (call 5 fails),
    // `leave it` is refused, the spaced and capitalised phrase is taken.
    let d = steel_drive(true)
        .over(plain, 0, &[&format!("{phrase}\r")])
        .over(esc, 0, &["leave it\r"])
        .over(esc, 1, &["  Leave  the payload ON the SeedHammer \r"]);
    let (rt, r) = steel(&[("FAKE_PICOTOOL_FAIL", "5:249".to_owned())], &d);
    assert_eq!(r.code, 0, "{r:?}");
    let want: Vec<String> = vec![
        st_sh_15_plain(),
        st_sh_15_plain(),
        st_sh_17(249),
        st_sh_15_escape(),
        st_sh_15_escape(),
        ST_SH_22.to_owned(),
        "press Enter to go on".to_owned(),
        ST_SH_19_LEFT.to_owned(),
    ];
    flat_order(&r, &want);
    let fake = common::default_fake_dir(Some(&rt.0));
    assert_eq!(fake_log(&fake).len(), 5, "{:?}", fake_log(&fake));
    assert!(!ram_of(&rt).join("erase-check").exists());
    // Plan leg 1: `none` and `skip` at the first ST-SH-15 are refused (ST-SH-15 again).
    let d = steel_drive(true)
        .over(plain, 0, &["none\r"])
        .over(plain, 1, &["skip\r"]);
    let (rt, r) = steel(&[("FAKE_PICOTOOL_FAIL", "5:249".to_owned())], &d);
    assert_eq!(r.code, 0, "{r:?}");
    // The two refused answers ran no picotool: the erase was tried twice only (call 5 fails, then
    // the empty line's second try).
    let log = fake_log(&common::default_fake_dir(Some(&rt.0)));
    assert_eq!(
        log.iter().filter(|l| l.starts_with("erase")).count(),
        2,
        "{log:?}"
    );
    assert!(
        !r.err.contains("cut no more steel plates in this sitting?"),
        "no ST-SH-03: {r:?}"
    );
}

/// ST-KIT-05's second branch: a folder that exists but is not tmpfs or ramfs
/// (`/proc`) is refused by all three subcommands, exit 2, no picotool call.
#[test]
fn ms_kit_ram_folder_not_tmpfs() {
    let plan = common::fixture("kit-two-cards.txt");
    for args in [
        vec!["kit-write", "--kit", plan.to_str().unwrap()],
        vec!["kit-wipe"],
        vec!["erase-sealed"],
    ] {
        let fake = FakeDir::new();
        let r = dev(&args, Some(Path::new("/proc")), &fake.0, &[]);
        assert_eq!(r.code, 32, "{args:?}: {}", r.err);
        assert_eq!(
            r.err.trim_end(),
            "mr-sitting: no RAM-only folder was found (XDG_RUNTIME_DIR is not on tmpfs or ramfs): this command needs one for the file picotool reads",
            "{args:?}"
        );
        assert!(fake_log(&fake.0).is_empty(), "{args:?}: no picotool call");
    }
}

/// K9.1's last sentence: the file picotool read is overwritten with zeros, then
/// unlinked. A wrapper picotool keeps a hard link to it; the link must read all
/// zero after the command (a plain unlink would leave the ciphertext there).
#[test]
fn ms_kit_device_file_zeroed() {
    use std::os::unix::fs::PermissionsExt;
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let wrap = FakeDir::new();
    let keep = wrap.0.join("kept.bin");
    let real = common::fake_picotool_dir().join("picotool");
    assert!(real.is_file(), "the fake picotool script exists");
    let script = wrap.0.join("picotool");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nfor a in \"$@\"; do case $a in */refugium-device-*.bin) ln \"$a\" '{}' ;; esac; done\nexec '{}' \"$@\"\n",
            keep.display(),
            real.display()
        ),
    )
    .expect("write the wrapper");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let path = format!(
        "{}:{}:{}",
        wrap.0.display(),
        common::fake_picotool_dir().display(),
        std::env::var("PATH").expect("PATH")
    );
    let plan = common::fixture("kit-two-cards.txt");
    let r = dev(
        &["kit-write", "--kit", plan.to_str().unwrap()],
        Some(&rt.0),
        &fake.0,
        &[("PATH", path)],
    );
    assert_eq!(r.code, 0, "{}", r.err);
    let kept = std::fs::read(&keep).expect("the wrapper kept a link");
    assert!(kept.len() > 100, "the link is the payload file's inode");
    assert!(
        kept.iter().all(|b| *b == 0),
        "overwritten with zeros before the unlink"
    );
}

/// K9 (R5): a signal does not leave the device file behind. A signal before the first device
/// step: ST-KIT-14, exit 1, no device step. One during a device step that picotool survives
/// (SIGTERM to mr-sitting alone): the step's own result; the file is unlinked either way.
#[test]
fn ms_kit_signal_unlinks_device_file() {
    let rt = RuntimeDir::new();
    // erase-sealed, SIGTERM during the erase (call 2): the erase and its check finish.
    for sig in ["TERM", "INT", "HUP"] {
        let fake = FakeDir::new();
        std::fs::write(fake.0.join("10E00000.bin"), vec![0x5au8; 65_536]).unwrap();
        let r = dev(
            &["erase-sealed"],
            Some(&rt.0),
            &fake.0,
            &[("FAKE_PICOTOOL_SIGNAL", format!("2:{sig}"))],
        );
        assert_eq!(r.code, 0, "{sig}: {}", r.err);
        assert_eq!(
            r.err.trim_end(),
            "the SeedHammer's sealed payload region is erased and reads back blank",
            "{sig}"
        );
        assert_eq!(fake_log(&fake.0).len(), 3, "{sig}");
        assert_eq!(
            device_files(&rt.0),
            Vec::<String>::new(),
            "{sig}: no device file"
        );
    }
    // A signal during `picotool version` (call 1), before any device step: ST-KIT-14.
    let plan = common::fixture("kit-two-cards.txt");
    for (args, done) in [
        (
            vec!["kit-write", "--kit", plan.to_str().unwrap()],
            "written",
        ),
        (vec!["erase-sealed"], "erased"),
        (vec!["kit-wipe"], "written"),
    ] {
        let fake = FakeDir::new();
        let r = dev(
            &args,
            Some(&rt.0),
            &fake.0,
            &[("FAKE_PICOTOOL_SIGNAL", "1:TERM".into())],
        );
        // Errata E105 (R10): the run ends by the signal itself.
        assert_eq!(r.code, -1, "{args:?}: {}", r.err);
        assert_eq!(r.signal, Some(libc::SIGTERM), "{args:?}: {}", r.err);
        assert_eq!(
            r.err.trim_end(),
            format!(
                "mr-sitting: stopped by a signal before changing the device: the SeedHammer was not {done}. Check the connected device and repeat the intended command."
            ),
            "{args:?}"
        );
        assert_eq!(
            fake_log(&fake.0),
            vec!["version".to_owned()],
            "{args:?}: no device step"
        );
        assert_eq!(device_files(&rt.0), Vec::<String>::new(), "{args:?}");
    }
}

/// K9 (R6): the kit commands need only a tmpfs or ramfs `$XDG_RUNTIME_DIR`; a
/// `refugium-sitting` folder of another user in it (E-SIT-45's check, a folder these
/// commands never use) does not stop them. The folder is another user's inside
/// `unshare -rm`: a bind mount of `/usr` (root's, unmapped there) at that name.
#[test]
fn ms_kit_foreign_folder_does_not_block() {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let bin = common::sitting_bin();
    let opts = Opts {
        env: vec![(
            "FAKE_PICOTOOL_DIR",
            fake.0.to_str().expect("utf-8").to_owned(),
        )],
        runtime: Some(&rt.0),
        wrapped: false,
        memlock_8m: false,
    };
    let out = common::command(
        std::path::Path::new("unshare"),
        &[
            "-rm",
            "sh",
            "-c",
            "mkdir \"$XDG_RUNTIME_DIR/refugium-sitting\" && mount --bind /usr \"$XDG_RUNTIME_DIR/refugium-sitting\" && [ \"$(stat -c %u \"$XDG_RUNTIME_DIR/refugium-sitting\")\" != \"$(id -u)\" ] && exec \"$0\" erase-sealed",
            bin.to_str().expect("utf-8"),
        ],
        &opts,
    )
    .output()
    .expect("unshare");
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{err}");
    assert_eq!(
        err.trim_end(),
        "the SeedHammer's sealed payload region is erased and reads back blank"
    );
    assert_eq!(device_files(&rt.0), Vec::<String>::new());
}

/// ST-KIT-05 (R7 item 4): an empty `XDG_RUNTIME_DIR` is `not set` (XDG: empty is unset).
#[test]
fn ms_kit_empty_runtime_is_not_set() {
    let fake = FakeDir::new();
    let r = dev(
        &["kit-wipe"],
        None,
        &fake.0,
        &[("XDG_RUNTIME_DIR", String::new())],
    );
    assert_eq!(r.code, 32, "{}", r.err);
    assert_eq!(
        r.err.trim_end(),
        "mr-sitting: no RAM-only folder was found (XDG_RUNTIME_DIR is not set): this command needs one for the file picotool reads"
    );
}

/// `mr-sitting kit-view args` on a pty, no wrapper (it reads no secret).
fn view_pty(args: &[&str], rt: &Path) -> Pty {
    let opts = Opts {
        env: Vec::new(),
        runtime: Some(rt),
        wrapped: false,
        memlock_8m: false,
    };
    Pty::start(&common::sitting_bin(), args, &opts)
}

fn view_alice(rt: &Path) -> Pty {
    let plan = common::fixture("public-kit-alice.txt");
    let mut p = view_pty(
        &[
            "kit-view",
            "--kit",
            plan.to_str().unwrap(),
            "--network",
            "signet",
        ],
        rt,
    );
    p.wait_screen("the viewer", |r| r.join("\n").contains("Public kit"));
    p
}

/// ST-QV-05: in kit-view a signal stop exits 128 + signal number.
#[test]
fn ms_kit_view_sigterm_ends_by_the_signal() {
    let rt = RuntimeDir::new();
    let mut p = view_alice(&rt.0);
    // SAFETY: a signal to the child this test started.
    let k = unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(k, 0);
    let code = p.finish();
    assert_eq!((code, p.signal()), (-1, Some(libc::SIGTERM)));
}

/// Ctrl-C and Ctrl-Q close the viewer as Esc does.
#[test]
fn ms_kit_view_ctrl_c_and_ctrl_q_exit_0() {
    for key in ["\x03", "\x11"] {
        let rt = RuntimeDir::new();
        let mut p = view_alice(&rt.0);
        p.send(key);
        assert_eq!(p.finish(), 0, "{key:?}");
    }
}

/// `[` and `]` move through the records in the plan's order across a card
/// boundary, the title names kit, card and part, and the exact-text view (T)
/// shows the record the title names.
#[test]
fn ms_kit_view_parts_in_order() {
    let rt = RuntimeDir::new();
    let plan = common::fixture("kit-two-cards.txt");
    let records = plan_records(KIT);
    let mut p = view_pty(
        &[
            "kit-view",
            "--kit",
            plan.to_str().unwrap(),
            "--network",
            "signet",
        ],
        &rt.0,
    );
    let titles = [
        "Kit 1/1  Card 1  Part 1/2",
        "Kit 1/1  Card 1  Part 2/2",
        "Kit 1/1  Card 2  Part 1/2",
        "Kit 1/1  Card 2  Part 2/2",
    ];
    // Forward through every part, then back through every part.
    let order = [0usize, 1, 2, 3, 2, 1, 0];
    for (step, &i) in order.iter().enumerate() {
        if step > 0 {
            p.send(if step <= 3 { "]" } else { "[" });
        }
        let want = titles[i];
        p.wait_screen(want, |r| r.join("\n").contains(want));
        p.send("t");
        let head = &records[i][..40];
        p.wait_screen(head, |r| r.join("\n").contains(head));
        // The mode is not kept across a move: the next screen is the QR again.
    }
    p.send("\x1b");
    assert_eq!(p.finish(), 0, "Esc closes the viewer with exit 0");
}

/// kit-view's refusals: its own, and `kit-write`'s shared plan checks (the
/// plan's digest and grammar, exit 2; an unreadable file, exit 32).
#[test]
fn ms_kit_view_refusals() {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let plan = common::fixture("kit-two-cards.txt");
    // A file that is no kit plan: line 1 is refused, exit 2.
    let bad: PathBuf = rt.0.join("not-a-kit.txt");
    std::fs::write(&bad, "this is not a kit\n").unwrap();
    let p = bad.display();
    let r = dev(
        &["kit-view", "--kit", bad.to_str().unwrap()],
        Some(&rt.0),
        &fake.0,
        &[],
    );
    assert_eq!(r.code, 2, "{}", r.err);
    assert_eq!(
        r.err.trim_end(),
        format!(
            "mr-sitting: {p} is neither a public kit nor a kit payload plan (line 1 is not \"# Refugium public kit v1\" or \"refugium-kit-payload 1\"): open a public kit file. Refugium Wallet saves one: on Restore, open the saved wallet, press Get public records from this wallet, then View records, then Export kit file. `mr-sitting restore-sheet --public-out FILE` writes one too"
        )
    );
    // A file that is not there: exit 32.
    let gone = rt.0.join("gone.txt");
    let r = dev(
        &["kit-view", "--kit", gone.to_str().unwrap()],
        Some(&rt.0),
        &fake.0,
        &[],
    );
    assert_eq!(r.code, 32, "{}", r.err);
    assert_eq!(
        r.err.trim_end(),
        format!(
            "mr-sitting: the kit file {} cannot be read: No such file or directory (os error 2)",
            gone.display()
        )
    );
    // A good plan, no terminal: exit 32 and its own text; nothing on stdout.
    let r = dev(
        &[
            "kit-view",
            "--kit",
            plan.to_str().unwrap(),
            "--network",
            "signet",
        ],
        Some(&rt.0),
        &fake.0,
        &[],
    );
    assert_eq!(r.code, 32, "{}", r.err);
    assert_eq!(
        r.err.trim_end(),
        "mr-sitting: kit-view needs an interactive terminal"
    );
    assert!(r.out.is_empty(), "{}", r.out);
}

// ---- RED rows, architect-walk1205-rulings F5 ----

/// F5: kit-view reads the public kit mr-gui exports (`# Refugium public kit v1`): with no
/// terminal it passes the file and stops at ST-QV-05, as a good plan does.
#[test]
fn ms_kit_view_reads_public_kit() {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let kit = common::fixture("public-kit-alice.txt");
    let r = dev(
        &[
            "kit-view",
            "--kit",
            kit.to_str().unwrap(),
            "--network",
            "signet",
        ],
        Some(&rt.0),
        &fake.0,
        &[],
    );
    assert_eq!(r.code, 32, "{}", r.err);
    assert_eq!(
        r.err.trim_end(),
        "mr-sitting: kit-view needs an interactive terminal"
    );
    assert!(r.out.is_empty(), "{}", r.out);
}

/// F5: a public kit's entries in file order, their titles, and T's exact text (a seat's key
/// record without its `@<n>=`).
#[test]
fn ms_kit_view_public_kit_parts_in_order() {
    let rt = RuntimeDir::new();
    let kit = common::fixture("public-kit-alice.txt");
    let mut p = view_pty(
        &[
            "kit-view",
            "--kit",
            kit.to_str().unwrap(),
            "--network",
            "signet",
        ],
        &rt.0,
    );
    // Each entry: its title, T's first text, and what D shows (ruling F5 rule 6: a card as for
    // a plan, decoded from every record of the card; a kit line, its fixed sentence).
    let entries = [
        (
            "Public kit  Card digest",
            "card digest: 84dba54d7cff73f6",
            "Card digest line. T shows its exact text.",
        ),
        (
            "Public kit  Card 1  Part 1/1",
            "mr1ppgqsppqqyf027ejqpqggqpsfj2ye5hw",
            "",
        ),
        (
            "Public kit  Card 2  Part 1/2  Seat @1",
            "mk1ppj7gapqpnyc72r9lcpue0vssqygrqyqs",
            "Fingerprint: c98f2865",
        ),
        (
            "Public kit  Card 2  Part 2/2  Seat @1",
            "mk1ppj7gappgm7kc5frcmgewuszpt4fjqk48",
            "Fingerprint: c98f2865",
        ),
        (
            "Public kit  Seat check",
            "--seat-check 96ca388197b15abc:@1=sc:",
            "Mint-issued seat check line. T shows its exact text.",
        ),
    ];
    for (step, (title, head, decoded)) in entries.iter().enumerate() {
        if step > 0 {
            p.send("]");
        }
        p.wait_screen(title, |r| r.join("\n").contains(title));
        p.send("t");
        p.wait_screen(head, |r| {
            let s = r.join("\n");
            s.contains(head) && !s.contains("@1=mk1")
        });
        if !decoded.is_empty() {
            p.send("d");
            p.wait_screen(decoded, |r| r.join("\n").contains(decoded));
        }
    }
    p.send("\x1b");
    assert_eq!(p.finish(), 0, "Esc closes the viewer with exit 0");
}

/// A public key plate of a mainnet key (the published BIP-32 test vector 1).
const MAIN_PLATE: &str = "\
mk1ppqk4spqps6yyxf7lcpcpqyqsqyqrq5qszqqspygkg0taadzlyzyv6uuerskr6txgzw222vxckz0ql5aeq0hxhdks0pl7tge8lmx44pav5p0
mk1ppqk4sppdmrmz5plqdtmlc0rg8gpc6072e2rpx2ke049z6pzlw52vqt58gqj57yka6xuypdtqc6sz3ct8drsk5lav
";

/// The wallet card line of the public kit fixture, which decodes on every network.
fn wallet_card() -> String {
    let kit = std::fs::read_to_string(common::fixture("public-kit-alice.txt")).expect("fixture");
    kit.lines()
        .find(|l| l.starts_with("mr1"))
        .expect("a wallet card")
        .to_owned()
}

/// kit-view takes the network from the kit's key plates: a mainnet kit opened without
/// `--network` is shown as a mainnet wallet.
#[test]
fn ms_kit_view_mainnet_kit_shown_as_mainnet() {
    let rt = RuntimeDir::new();
    let kit = rt.0.join("main.txt");
    std::fs::write(
        &kit,
        format!("# Refugium public kit v1\n{}\n{MAIN_PLATE}", wallet_card()),
    )
    .unwrap();
    let mut p = view_pty(&["kit-view", "--kit", kit.to_str().unwrap()], &rt.0);
    let title = "Public kit  Card 1  Part 1/1";
    p.wait_screen(title, |r| r.join("\n").contains(title));
    p.send("d");
    p.wait_screen("the network", |r| {
        let s = r.join("\n");
        assert!(!s.contains("(signet)"), "{s}");
        s.contains("Wallet card (main)")
    });
    p.send("\x1b");
    assert_eq!(p.finish(), 0, "Esc closes the viewer with exit 0");
}

/// Where the key plates do not tell the network, kit-view asks for it; where they contradict
/// the one given, or each other, it refuses. A kit without a wallet card needs none.
#[test]
fn ms_kit_view_network_asked_for_never_assumed() {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let alice = std::fs::read_to_string(common::fixture("public-kit-alice.txt")).unwrap();
    let card = wallet_card();
    let p = rt.0.join("kit.txt");
    let shown = p.display().to_string();
    let run = |kit: &str, network: &[&str]| {
        std::fs::write(&p, kit).unwrap();
        let mut args = vec!["kit-view", "--kit", p.to_str().unwrap()];
        args.extend_from_slice(network);
        let r = dev(&args, Some(&rt.0), &fake.0, &[]);
        assert!(r.out.is_empty(), "{}", r.out);
        (r.code, r.err.trim_end().to_owned())
    };
    let opened = (
        32,
        "mr-sitting: kit-view needs an interactive terminal".to_owned(),
    );
    assert_eq!(
        run(&alice, &[]),
        (
            2,
            format!(
                "mr-sitting: kit-view: the key plates in {shown} are for a test network, but do not say which one: add --network signet, --network testnet or --network regtest, the network this wallet was made for"
            )
        )
    );
    assert_eq!(run(&alice, &["--network", "testnet"]), opened);
    assert_eq!(
        run(&alice, &["--network", "main"]),
        (
            8,
            format!(
                "mr-sitting: kit-view: --network main does not fit the key plates in {shown}, which are for a test network: give signet, testnet or regtest, the network this wallet was made for"
            )
        )
    );
    let main = format!("# Refugium public kit v1\n{card}\n{MAIN_PLATE}");
    assert_eq!(run(&main, &[]), opened);
    assert_eq!(run(&main, &["--network", "main"]), opened);
    assert_eq!(
        run(&main, &["--network", "signet"]),
        (
            8,
            format!(
                "mr-sitting: kit-view: --network signet does not fit the key plates in {shown}, which are for mainnet: give --network main, or leave --network out"
            )
        )
    );
    let bare = format!("# Refugium public kit v1\n{card}\n");
    assert_eq!(
        run(&bare, &[]),
        (
            2,
            format!(
                "mr-sitting: kit-view: no key plate in {shown} says which network its wallet card is for: add --network main, --network signet, --network testnet or --network regtest, the network this wallet was made for"
            )
        )
    );
    assert_eq!(run(&bare, &["--network", "main"]), opened);
    let mixed = format!("{}\n{MAIN_PLATE}", alice.trim_end());
    for network in [&[][..], &["--network", "main"]] {
        assert_eq!(
            run(&mixed, network),
            (
                2,
                format!(
                    "mr-sitting: kit-view: {shown} holds key plates of mainnet and of a test network, so they are not of one wallet: export the kit file again from Refugium Wallet"
                )
            )
        );
    }
    let plates = format!("# Refugium public kit v1\n{MAIN_PLATE}");
    assert_eq!(run(&plates, &[]), opened);
}

/// F5: the refusals of a file that is neither kind, a public kit of another version, a
/// public kit line that is no record, and a public kit with no record (exit 2 each).
#[test]
fn ms_kit_view_public_kit_refusals() {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let cases: [(&str, &str); 4] = [
        ("neither.txt", "this is not a kit\n"),
        (
            "v2.txt",
            "# Refugium public kit v2\nmr1qpzry9x8gf2tvdw0s3jn54khce6mua7l\n",
        ),
        (
            "unknown.txt",
            "# Refugium public kit v1\n# Alice's kit\nhello\n",
        ),
        ("empty.txt", "# Refugium public kit v1\n# Alice's kit\n"),
    ];
    for (name, body) in &cases {
        let f = rt.0.join(name);
        std::fs::write(&f, body).unwrap();
        let p = f.display().to_string();
        let r = dev(
            &["kit-view", "--kit", f.to_str().unwrap()],
            Some(&rt.0),
            &fake.0,
            &[],
        );
        let want = match *name {
            "neither.txt" => format!(
                "mr-sitting: {p} is neither a public kit nor a kit payload plan (line 1 is not \"# Refugium public kit v1\" or \"refugium-kit-payload 1\"): open a public kit file. Refugium Wallet saves one: on Restore, open the saved wallet, press Get public records from this wallet, then View records, then Export kit file. `mr-sitting restore-sheet --public-out FILE` writes one too"
            ),
            "v2.txt" => format!(
                "mr-sitting: {p} is a Refugium public kit in a version other than v1, the only one this mr-sitting reads: install the mr-sitting released with your mr-gui, then open the file again"
            ),
            "unknown.txt" => format!(
                "mr-sitting: public kit {p} line 3: not a public record (an mr1, mk1 or md1 record, a card digest, a seat key or a seat check line): export the kit file again from Refugium Wallet"
            ),
            _ => format!(
                "mr-sitting: public kit {p} holds no record: export the kit file again from Refugium Wallet"
            ),
        };
        assert_eq!((r.code, r.err.trim_end()), (2, want.as_str()), "{name}");
        assert!(r.out.is_empty(), "{name}: {}", r.out);
    }
}

/// F5: kit-write given a public kit names the file's kind and the file it takes (exit 2).
#[test]
fn ms_kit_write_refuses_public_kit_by_kind() {
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let kit = common::fixture("public-kit-alice.txt");
    let p = kit.display();
    let r = dev(
        &["kit-write", "--kit", kit.to_str().unwrap()],
        Some(&rt.0),
        &fake.0,
        &[],
    );
    assert_eq!(r.code, 2, "{}", r.err);
    assert_eq!(
        r.err.trim_end(),
        format!(
            "mr-sitting: {p} is a Refugium public kit, not a kit payload plan: kit-write writes only a kit payload plan, which Refugium Wallet no longer saves. To read a public kit, run `mr-sitting kit-view --kit FILE`"
        )
    );
}

/// REPLACE ms_w1t_line_plates_password_eof on route 2: a stop at the plates password's source
/// question (Ctrl-Q, y) is SI-STOP-B, exit 130, no hand-back, the RAM folder wiped.
#[test]
fn ms_r2_plates_password_stop() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-kc-main.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let d = steel_drive(true).until("how are the 6 words drawn?");
    let bodies = common::drive::drive(&mut p, &d);
    p.send("\x11");
    p.wait_body("SI-Q-B after Ctrl-Q", |r| overlay(r).starts_with(SI_Q_B));
    p.send("y");
    let code = p.finish();
    let r = common::drive::run_of(&p, code, &bodies, &[]);
    assert!(
        r.err.contains("plates password. The SeedHammer cuts"),
        "{r:?}"
    );
    assert_eq!(r.code, 130, "{r:?}");
    assert_eq!(
        common::before_19(&r.err_lines()),
        Some(common::SI_STOP_B),
        "{r:?}"
    );
    assert!(!rt.0.join("hb").exists(), "no hand-back");
    assert!(!ram_of(&rt).exists(), "the RAM folder is wiped");
}

/// RED row of the ST-SH-02 fix (architect-bw-mr2a-notported-1210 Q2b): on route 2 no ST-SH-02 form
/// offers `none` and ST-SH-04 is not shown.
#[test]
fn ms_r2_st_sh_02_offers_no_none() {
    let (_rt, r) = steel(&[], &steel_drive(true));
    assert_eq!(r.code, 0, "{r:?}");
    assert!(r.err.contains("Press Enter when it is connected"), "{r:?}");
    assert!(!r.err.contains(", or type none to cut no"), "{r:?}");
    assert!(!r.err.contains("press Enter, or type none"), "{r:?}");
}

/// The plates password check (drawn from the fixed 66 flips: words 1 and 5 are asked) refuses a
/// right first word with a wrong second and shows the words again.
#[test]
fn ms_r2_plates_password_check_refuses_wrong_word() {
    let flips = format!("{}\r", common::PW_FLIPS);
    let d = steel_drive(true)
        .over("Press Enter for 0, or type 1, 2, 3 or 4:", 0, &["3\r"])
        .over(
            "type your 66 coin flips (H or T), on as many lines as you like, then an empty line to end:",
            0,
            &[&flips, "\r"],
        )
        .over(
            "of the plates password, from your paper, on one line:",
            0,
            &["huge cotton\r"],
        );
    let (_rt, r) = steel(&[], &d);
    assert_eq!(r.code, 0, "{r:?}");
    let flat = r.err.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains(
            "those are not words 1 and 5 of the plates password: here are the words again"
        ),
        "{r:?}"
    );
}

#[test]
fn versioning_sitting_versions() {
    let approve = "Approve the Refugium in the Refugium Wallet that belongs to this mr-sitting, and start the sitting from there.";
    for (format, says) in [
        (
            "refugium-offline-sitting-1",
            "refugium-offline-sitting version 1 is not one this release reads (it reads 3).",
        ),
        (
            "refugium-offline-sitting-2",
            "refugium-offline-sitting version 2 is not one this release reads (it reads 3).",
        ),
        (
            "refugium-offline-sitting-9",
            "refugium-offline-sitting version 9 is not one this release reads (it reads 3).",
        ),
        (
            "refugium-offline-sitting",
            "format \"refugium-offline-sitting\" is not one this release reads (it reads refugium-offline-sitting-3).",
        ),
    ] {
        let rt = RuntimeDir::new();
        let approval = crate::start::approval_with_format("plan-c.txt", &rt.0, format);
        let (seam, hb) = (common::seam(), rt.0.join("hb"));
        let r = common::run(
            &seam.bin(),
            &[
                "sit",
                "--plan",
                approval.to_str().unwrap(),
                "--hand-back",
                hb.to_str().unwrap(),
            ],
            "",
            &Opts::wrapped(&rt.0),
        );
        assert_eq!(
            r.err_lines(),
            [format!(
                "mr-sitting: {}: {says} {approve}",
                approval.display()
            )],
            "{format}: {r:?}"
        );
        assert_eq!((r.code, r.out.as_str()), (8, ""), "{format}: {r:?}");
    }
    let rt = RuntimeDir::new();
    let fake = FakeDir::new();
    let path: PathBuf = rt.0.join("plan.txt");
    let p = path.display().to_string();
    for n in ["3", "9"] {
        std::fs::write(
            &path,
            edited(|l| l[0] = format!("refugium-kit-payload {n}")),
        )
        .unwrap();
        for command in ["kit-write", "kit-view"] {
            let r = dev(&[command, "--kit", &p], Some(&rt.0), &fake.0, &[]);
            assert_eq!(r.code, 2, "{command} {n}: {}", r.err);
            assert_eq!(
                r.err.trim_end(),
                format!(
                    "mr-sitting: kit payload plan {p} line 1: refugium-kit-payload version {n} is not one this release reads (it reads 1)"
                ),
                "{command} {n}"
            );
        }
    }
}
