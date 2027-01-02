//! The kits of each release, as printed then, followed with the `mr` of today:
//! a kit is read years after the program that printed it is gone.
//!
//! One file for each release under `tests/release_kits/`, what `mr create`
//! printed on stdout for [`made`], and never changed after. For a new release
//! run `MR_WRITE_RELEASE_KIT=<version> cargo nextest run release_kit` once and
//! add the file and its row to [`KITS`]. The seeds are the published test
//! seeds, on testnet.

use crate::fj1_common as f;
use crate::m11_common::*;
use crate::m13a_common::{self as c13, Cr};

/// Two of three keys now, bob's key alone after a year.
const TEMPLATE: &str = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(52560))))";

/// Each release's version, its kit and its card's first address.
const KITS: [(&str, &str, &str); 4] = [
    (
        "after 0.1.0-alpha.8",
        include_str!("release_kits/after-0.1.0-alpha.8.txt"),
        "tb1q4j9jmvtlr2eq4kpyvfjdllvrv9n2jahkalfrku60v537l9w67x9sqqgpwm",
    ),
    (
        "0.1.0-alpha.9",
        include_str!("release_kits/0.1.0-alpha.9.txt"),
        "tb1q4j9jmvtlr2eq4kpyvfjdllvrv9n2jahkalfrku60v537l9w67x9sqqgpwm",
    ),
    (
        "0.1.0-alpha.10",
        include_str!("release_kits/0.1.0-alpha.10.txt"),
        "tb1q4j9jmvtlr2eq4kpyvfjdllvrv9n2jahkalfrku60v537l9w67x9sqqgpwm",
    ),
    (
        "0.1.0-alpha.11",
        include_str!("release_kits/0.1.0-alpha.11.txt"),
        "tb1q4j9jmvtlr2eq4kpyvfjdllvrv9n2jahkalfrku60v537l9w67x9sqqgpwm",
    ),
];

/// The wallet of every kit: seeds A to D at seats @0 to @3.
fn made() -> Cr {
    Cr::new(TEMPLATE).roles(&["alice=creator:A,B", "carol=cosigner:C", "bob=heir:D"])
}

/// The commands that `text` prints with the lead `lead`, each once.
fn printed(text: &str, lead: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for x in text.split('`').skip(1).step_by(2) {
        if x.starts_with(lead) && !v.iter().any(|y| y == x) {
            v.push(x.to_owned());
        }
    }
    v
}

/// The lines of kit `name` in `text`.
fn kit(text: &str, name: &str) -> String {
    let at = text
        .find(&format!("\nkit {name} ("))
        .unwrap_or_else(|| panic!("no kit {name}"));
    let rest = &text[at + 1..];
    let end = rest.find("\nkit ").unwrap_or(rest.len());
    rest[..end].to_owned()
}

/// The value after `head` on its line.
fn field(text: &str, head: &str) -> String {
    text.lines()
        .find_map(|l| l.strip_prefix(head))
        .unwrap_or_else(|| panic!("no line {head:?}"))
        .to_owned()
}

/// The strings of the card in `text`.
fn card(text: &str) -> Vec<String> {
    let v: Vec<String> = text
        .lines()
        .map(|l| l.replace([' ', '-'], ""))
        .filter(|l| l.starts_with("mr1") && l.len() > 40)
        .collect();
    assert!(!v.is_empty(), "no card");
    v
}

/// `line`'s arguments, the printed placeholders filled in.
fn filled(line: &str, fill: &[(&str, &[String])]) -> Vec<String> {
    let mut v = Vec::new();
    for w in f::shell_words(line).into_iter().skip(1) {
        match fill.iter().find(|(name, _)| *name == w) {
            Some((_, with)) => v.extend(with.iter().cloned()),
            None => v.push(w),
        }
    }
    for w in &v {
        assert!(
            w.len() < 4 || w.chars().any(|c| !(c.is_ascii_uppercase() || c == '_')),
            "{w} is not filled in: {line}"
        );
    }
    v
}

#[test]
fn release_kit_lines_run() {
    let c = made();
    if let Ok(version) = std::env::var("MR_WRITE_RELEASE_KIT") {
        let o = c.run();
        code(&o, 0);
        let to = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/release_kits")
            .join(format!("{version}.txt"));
        std::fs::write(&to, out(&o)).expect("the kit is written");
        return;
    }
    for (version, text, first) in KITS {
        let text = &text.replace("\r\n", "\n");
        let card = card(text);
        let digest = field(text, "card digest: ");
        let plate = |seat: u8| {
            let l = text
                .lines()
                .find(|l| l.starts_with(&format!("kit mk1 plate for seat @{seat}")))
                .unwrap_or_else(|| panic!("no plate for seat @{seat}"));
            f::plate_of(l.split('`').nth(1).expect("a command"))
        };

        // The check of a card against the digest in the kit notes.
        let bob = kit(text, "bob");
        let checks: Vec<String> = printed(text, "mr verify MR1_CARD")
            .into_iter()
            .filter(|l| l.ends_with(&digest))
            .collect();
        assert!(!checks.is_empty(), "{version}: no check line");
        for l in checks {
            let o = mr(&filled(&l, &[("MR1_CARD", &card)]));
            code(&o, 0);
        }

        // Each holder's check with the seed and the kit of that holder alone.
        let holder = printed(text, "mr verify MR1_CARD")
            .into_iter()
            .find(|l| l.contains("THEIR_KIT_MK1_PLATES"))
            .expect("the holder's check line");
        let plates: Vec<String> = [0, 1, 2].map(plate).to_vec();
        let values: Vec<String> = printed(&bob, "--seat-check ")
            .iter()
            .flat_map(|x| f::shell_words(x))
            .collect();
        let o = c13::run_with_stdin(
            &filled(
                &holder,
                &[
                    ("MR1_CARD", &card),
                    ("THEIR_KIT_MK1_PLATES", &plates),
                    ("THEIR_KIT_SEAT_CHECKS", &values),
                ],
            ),
            &format!("{}\n\n", seeds_arg(&[&c.owners[3]])),
        );
        code(&o, 0);

        // The heir's wallet, and its address by miniscript over the seeds'
        // own records.
        let keys: Vec<(u8, String)> = (0..4u8).map(|i| (i, c.record(u32::from(i)))).collect();
        assert_eq!(f::derive_receive0(TEMPLATE, &keys, 0), first, "{version}");
        let mut a = args("export", &card, &["--network", "testnet", "--seeds", "-"]);
        a.push("--keys".to_owned());
        a.extend(plates.iter().cloned());
        a.extend(tip_args());
        let seed = format!("{}\n\n", seeds_arg(&[&c.owners[3]]));
        let o = c13::run_with_stdin(&a, &seed);
        code(&o, 0);
        a[0] = "address".to_owned();
        a.extend(f::s(&["--epoch", "0", "--slot", "0", "--index", "0"]));
        a.extend(values.iter().cloned());
        let o = c13::run_with_stdin(&a, &seed);
        code(&o, 0);
        assert_eq!(f::address_of(&o), first, "{version}");

        // The card again from the sheet, at the tip the sheet gives.
        let sheet = bob
            .lines()
            .find(|l| l.contains("to re-mint this card if it is lost"))
            .expect("the sheet");
        let inputs = &sheet[sheet.find("and these: ").expect("the inputs")..];
        let template = inputs
            .split("the template (`")
            .nth(1)
            .and_then(|t| t.split('`').next())
            .expect("the template");
        let mut a = f::s(&["create", template]);
        for x in printed(inputs, "--") {
            // The seat map's and the roles' values, the tip and the flags; not
            // the names of flags that the holder answers for.
            if x.contains(' ') || x == "--no-other-cards-on-these-paths" {
                a.extend(f::shell_words(&x));
            }
        }
        a.push("--keys".to_owned());
        a.extend((0..4u8).map(|i| format!("@{i}={}", plate(i))));
        let o = mr(&a);
        code(&o, 0);
        assert_eq!(c13::card_strings(&o), card, "{version}");
    }
}
