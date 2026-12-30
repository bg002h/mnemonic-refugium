//! E-SIT-96: the passphrase questions: none on the owner-heir route for a seed whose switch is off,
//! and the seed's name in the question that comes again.

use super::*;
use std::collections::VecDeque;

/// A line-mode `Ui` with a script of answers.
struct Say(Vec<String>, VecDeque<String>);

impl crate::net::Ui for Say {
    fn say(&mut self, text: &str) {
        self.0.push(text.to_owned());
    }
    fn ask(&mut self) -> Option<String> {
        self.1.pop_front()
    }
}

fn say(answers: &[&str]) -> Say {
    Say(
        Vec::new(),
        answers.iter().map(|a| (*a).to_owned()).collect(),
    )
}

fn fixture_plan(name: &str) -> &'static Plan {
    let bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
    .expect("a fixture plan");
    Box::leak(Box::new(
        mr_codec::sitting::plan::parse(&bytes).expect("parse"),
    ))
}

fn session<'a>(ui: &'a mut Say, plan: &'static Plan) -> Session<'static, 'a> {
    Session::new(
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
        },
        ui,
    )
}

/// An owner-heir approval; `switch` is the passphrase switch of the heir's seed.
fn owner_heir(switch: bool) -> crate::offline::Offline {
    crate::offline::Offline::for_test(
        serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet",
            "policy":"preset owner-heir",
            "configuration":{"sitting":{"make":[
                {"seed":{"person":0,"kind":"creator"},"make":"grown","passphrase":false},
                {"seed":{"person":1,"kind":"heir"},"make":"draws","passphrase":switch}]}}}),
        PathBuf::from("/nonexistent/mr-finalize-sitting"),
    )
}

/// The seeds as the sitting itself makes them: at the check of a backup none is asked for its
/// passphrase but the heir's, and that one only with its switch on.
#[test]
fn moh_no_passphrase_asked_where_none_is_set() {
    let plan = fixture_plan("plan-moh.txt");
    for switch in [false, true] {
        let flips: String = "HTTHTTTHTHTHTHTHHHTHHTHHHHHTHTHHHTHTHHTT".repeat(6)[..237].to_owned();
        let mut ui = say(&["3", &flips, "", "", "", "", ""]);
        let mut s = session(&mut ui, plan);
        s.offline = Some(owner_heir(switch));
        let Ok(root) = s.make_root(&plan.roots[0]) else {
            drop(s);
            panic!("{:#?}", ui.0);
        };
        assert!(!root.asks, "root 1 is asked for a passphrase");
        assert!(root.pass.is_empty());
        let mut made = vec![root];
        for (ix, letter, fill) in [(0usize, 'B', 0x22u8), (1, 'C', 0x33)] {
            let m = s.finish_key(
                ix,
                false,
                letter,
                format!("Seed {letter}"),
                Zeroizing::new(vec![fill; 32]),
                Zeroizing::new(String::new()),
            );
            made.push(m);
        }
        assert_eq!(
            made.iter().map(|m| m.asks).collect::<Vec<_>>(),
            [false, false, switch]
        );
        s.made = made;
        s.build_plates();
        for i in 0..s.plates.len() {
            let heir = s.made[s.plates[i].key].letter == 'C';
            let next = s.next_asked(i);
            let want = if heir && switch {
                "Then mr-sitting asks the passphrase of seed C"
            } else {
                "No passphrase is asked for this plate"
            };
            assert_eq!(next, want);
        }
        // The labels of the three readers of a sheet.
        for (label, none) in [
            ("root 1", true),
            ("key B", true),
            ("key C", !switch),
            ("scanned MS1 1 (letter A)", true),
            ("scanned MS1 2 (letter C)", !switch),
            ("root-grown key B", true),
            ("key D", false),
            ("scanned MS1 3 (letter P)", false),
        ] {
            assert_eq!(s.no_passphrase(label), none, "{label}, switch {switch}");
        }
        s.offline = None;
        assert!(!s.no_passphrase("root 1"), "another route asks");
    }
}

/// Line mode: after two passphrases that differ the question names the seed again, for every kind
/// of seed.
#[test]
fn ms_passphrase_question_names_the_seed_again() {
    use crate::steps::Id;
    let plan = fixture_plan("plan-c.txt");
    for (name, kind, row) in [
        ("Root 1 (alice, creator)", PassKind::Root(1), Id::RPass(1)),
        ("Seed C (bob, cosigner)", PassKind::Own, Id::KPass(0)),
        ("Seed C (bob, cosigner)", PassKind::Brought, Id::BPass(0)),
        (
            "Seed B (alice, creator), grown from root 1",
            PassKind::Grown(1),
            Id::KPass(0),
        ),
    ] {
        let mut ui = say(&["one", "two", "words", "words"]);
        let mut s = session(&mut ui, plan);
        let pass = s.ask_pass(name, "bob", 'C', kind, row).ok().expect("asked");
        drop(s);
        assert_eq!(&*pass, "words");
        let differ =
            ui.0.iter()
                .position(|l| l == ST_PP_04)
                .expect("the two differ");
        let next = &ui.0[differ + 1];
        assert!(
            next.starts_with(&format!("{name}: passphrase. ")) && next.ends_with("not shown:"),
            "{next}"
        );
    }
}
