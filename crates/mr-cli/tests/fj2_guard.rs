//! Fold J slice J2's rows (the guard row of Build impact (17)): TRACE section "Fold J, slice
//! J2" (plan `design/PLAN_build_fold-j2.md` §4.3). One `#[test]` per row,
//! named as the row; every expected text is a literal copied from TRACE,
//! never built by the code under test.

#![allow(unused_imports)]

use crate::fj1_common::*;
use crate::fj1_guard::{g_later_card_head, g_once, g_root_run_pairs, g_st_c16};
use crate::fj2_common::*;

/// Captures the base outputs of the guard row's runs
/// ([`root_guard_runs`], without `--root-first-card`): run once, at the
/// RED step of `design/PLAN_build_fold-j2.md`, with `FJ2_CAPTURE=1`,
/// before any GREEN step (the RED commit changes no output), and never
/// again.
#[test]
#[ignore = "capture only: the RED step of design/PLAN_build_fold-j2.md, FJ2_CAPTURE=1"]
fn fj2_capture_base() {
    assert_eq!(
        std::env::var("FJ2_CAPTURE").as_deref(),
        Ok("1"),
        "set FJ2_CAPTURE=1 to capture"
    );
    let runs = root_guard_runs();
    let got: Vec<(String, GuardOut)> = std::thread::scope(|sc| {
        let hs: Vec<_> = runs
            .iter()
            .map(|g| sc.spawn(|| (g.name.to_owned(), guard_out(&g.args, &g.stdin))))
            .collect();
        hs.into_iter().map(|h| h.join().expect("a run")).collect()
    });
    let mut m = serde_json::Map::new();
    for (name, o) in got {
        assert_eq!(o.code, 0, "{name}: the base run exits 0:\n{}", o.stderr);
        m.insert(
            name,
            serde_json::json!({"code": o.code, "stdout": o.stdout, "stderr": o.stderr}),
        );
    }
    std::fs::create_dir_all(fj2_base_dir()).expect("tests/fj2_base");
    std::fs::write(
        fj2_base_dir().join("runs.json"),
        serde_json::to_string_pretty(&serde_json::Value::Object(m)).expect("json") + "\n",
    )
    .expect("runs.json");
}

#[test]
fn fj2_root_outputs_gain_only_j2_lines() {
    // Build impact (17): every guard run made at HEAD with
    // `--root-first-card` exits as at the base, prints the base's stderr,
    // and prints the base's stdout but for: AT26 right after each root's
    // "root <n> has now made letters …" line; the later-card line
    // reworded (its <list> every mask letter of the run's roots); AT31
    // right after it; and (J2-PLAN-OPEN Q2 = B, the S1 fold) each heir
    // plate check's `--seeds` and `--keys` (`heir_line_q2`). W-14 stage 1
    // (spec §11.1 items 3 and 5): the later-card line is stage 1's (one
    // value per root and `--grown none`), and each root's T8 (kit note and
    // closing checklist) and root rehearsal line name its `--letters`.
    // Nothing else.
    let text = std::fs::read_to_string(fj2_base_dir().join("runs.json"))
        .expect("tests/fj2_base/runs.json (the RED step captures it)");
    let base: serde_json::Value = serde_json::from_str(&text).expect("json");
    let base = base.as_object().expect("runs.json");
    let runs = root_guard_runs();
    assert_eq!(
        runs.iter().map(|g| g.name).collect::<Vec<_>>(),
        base.keys().map(String::as_str).collect::<Vec<_>>(),
        "the same runs"
    );
    let head: Vec<GuardOut> = std::thread::scope(|sc| {
        let hs: Vec<_> = runs
            .iter()
            .map(|g| sc.spawn(|| guard_out(&root_guard_head(g), &g.stdin)))
            .collect();
        hs.into_iter().map(|h| h.join().expect("a run")).collect()
    });
    for (g, h) in runs.iter().zip(&head) {
        let b = &base[g.name];
        let name = g.name;
        assert_eq!(
            i64::from(h.code),
            b["code"].as_i64().expect("code"),
            "{name}: exit code:\n{}",
            h.stderr
        );
        // Spec §17 (errata E88): the head's block waits put back to their
        // text before E88; the base is not re-captured.
        assert_eq!(
            crate::fj1_guard::g_unstage_e88(&h.stderr),
            crate::fj1_guard::g_drop_questions(b["stderr"].as_str().expect("stderr")),
            "{name}: stderr"
        );
        let head = crate::fj3_kits::g_unstage_e195(&h.stdout);
        let mut hl: Vec<String> =
            crate::fj1_guard::g_unstage_later(&crate::fj1_guard::g_unstage_e88(&head))
                .lines()
                .filter(|l| !crate::fj1_guard::s2_line(l))
                .map(str::to_owned)
                .collect();
        // AT26, once per root, right after its "has now made" line.
        for n in 1..=g.roots.len() {
            let made = format!("root {n} has now made letters ");
            let at: Vec<usize> = (0..hl.len())
                .filter(|&i| hl[i].starts_with(&made))
                .collect();
            assert_eq!(at.len(), 1, "{name}: one line beginning {made:?}");
            assert_eq!(
                hl.get(at[0] + 1).map(String::as_str),
                Some(at26_line(n).as_str()),
                "{name}: AT26 right after {:?}",
                hl[at[0]]
            );
            hl.remove(at[0] + 1);
        }
        assert!(
            !hl.iter()
                .any(|l| l.contains("you attested this is its first card")),
            "{name}: no other AT26 line"
        );
        // The later-card line: the base's one line, reworded at its indent.
        let mut bl: Vec<String> = b["stdout"]
            .as_str()
            .expect("stdout")
            .lines()
            .map(heir_line_q2)
            .collect();
        let old: Vec<usize> = (0..bl.len())
            .filter(|&i| bl[i].trim_start() == OLD_LATER_CARD_LINE)
            .collect();
        assert_eq!(old.len(), 1, "{name}: the base's later-card line, once");
        let indent = bl[old[0]][..bl[old[0]].len() - OLD_LATER_CARD_LINE.len()].to_owned();
        let new = format!(
            "{indent}{}",
            new_later_card_line(&root_letters_list(&g.roots))
        );
        bl[old[0]] = new;
        // W-14 stage 1 (spec §11.1 items 3 and 5): J2's later-card line
        // becomes stage 1's (one value per root, each root's mask letters),
        // and T8 and the root rehearsal line name each root's `--letters`;
        // each base line once in the base, each head line once in the head.
        let lists: Vec<String> = g
            .roots
            .iter()
            .map(|r| {
                let mut ls: Vec<char> = r.letters.chars().collect();
                ls.sort_unstable();
                ls.iter().map(char::to_string).collect::<Vec<_>>().join(",")
            })
            .collect();
        let lists: Vec<&str> = lists.iter().map(String::as_str).collect();
        let new = format!("{indent}{}", g_later_card_head(&lists));
        let mut pairs = g_root_run_pairs("testnet", &lists);
        pairs.push((bl[old[0]].clone(), new.clone()));
        // W-14 stage 1, errata E59 item 8: on j3b, the guard's one run of
        // two roots, the J11 line names one command per root plate.
        if name == "j3b" {
            pairs.push((
                format!("{indent}{G_J11_J3B_BASE}"),
                format!("{indent}{G_J11_J3B_HEAD}"),
            ));
        }
        for (from, to) in pairs {
            let at = g_once(&bl, &from, &format!("{name}: base"));
            g_once(&hl, &to, &format!("{name}: head"));
            bl[at] = to;
        }
        // ST-C-16 (`SPEC_mr_sitting.md` §14.10, B49): the no-`mr` sheet's
        // step 5, a kit note.
        g_st_c16(&mut bl, &hl, "    ", name);
        // AT31 right after it, at its indent, once.
        let at: Vec<usize> = (0..hl.len()).filter(|&i| hl[i] == new).collect();
        assert_eq!(
            at.len(),
            1,
            "{name}: the reworded later-card line, once:\n{new}"
        );
        assert_eq!(
            hl.get(at[0] + 1).map(String::as_str),
            Some(format!("{indent}{AT31_TEXT}").as_str()),
            "{name}: AT31 right after the later-card line"
        );
        hl.remove(at[0] + 1);
        assert!(
            !hl.iter().any(|l| l.trim_start() == AT31_TEXT),
            "{name}: AT31 once"
        );
        // Fold J slice J3 (plan step K, Build impact (9)): AT72, AT52 and
        // AT73 end the kits' notes at HEAD (`fj3_kit_outputs_gain_only_j3_lines`
        // pins where they stand); the base has none.
        hl.retain(|l| !crate::fj3_common::k_j3_kit_line(l));
        let heads: Vec<&str> = hl.iter().map(|l| l.as_ref()).collect();
        crate::seeds_stdin::same_wallet_lines(&mut bl, &heads);
        assert_eq!(
            hl, bl,
            "{name}: stdout differs from the base by more than AT26, the later-card line, AT31, the heir plate check's `--keys`, W-14 stage 1's `--letters` and ST-C-16"
        );
    }
}

/// j3b's J11 line in the base (one command for Alice's letters of both
/// roots; spec §7 `create` *Root mode: kits* before errata E59 item 8).
const G_J11_J3B_BASE: &str = "if every signer of yours is lost or broken: your restore line is `mr child --network testnet --letters B,C,E,F,H MR1_CARD`, on the offline computer, the root plate typed at its prompt; it prints your own letters' words only, never an heir's; see \"Restoring from the root plate\" in `mr --help`";

/// j3b's J11 line at HEAD (errata E59 item 8: one command per root plate).
const G_J11_J3B_HEAD: &str = "if every signer of yours is lost or broken: your restore line has one command per root plate named here, each run on the offline computer with that plate typed at its prompt: with root 1's plate, `mr child --network testnet --letters B,C,H MR1_CARD`; with root 2's plate, `mr child --network testnet --letters E,F MR1_CARD`; each prints your own letters' words only, never an heir's; see \"Restoring from the root plate\" in `mr --help`";
