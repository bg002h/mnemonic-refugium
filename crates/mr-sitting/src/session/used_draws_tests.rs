//! Draws typed twice in one sitting (E-SIT-88, ST-D-18, ST-D-19): another
//! owner's rolls, flips or pills are refused, the owner's own may be typed
//! again.

use super::*;
use crate::draws::{DrawKind, repeats, symbols};
use mr_codec::app::root::NEW_DRAWS;
use std::collections::VecDeque;

/// A `Ui` that answers from a script and notes what it was told; its live
/// dice screen gives the next answer and notes the status it was drawn with.
struct Script {
    said: Vec<String>,
    answers: VecDeque<String>,
    statuses: Vec<String>,
    tui: bool,
}

impl Script {
    fn new(answers: &[&str]) -> Script {
        Script {
            said: Vec::new(),
            answers: answers.iter().map(|a| (*a).to_owned()).collect(),
            statuses: Vec::new(),
            tui: false,
        }
    }
    fn count(&self, line: &str) -> usize {
        self.said.iter().filter(|l| l.as_str() == line).count()
    }
}

impl crate::net::Ui for Script {
    fn say(&mut self, text: &str) {
        self.said.push(text.to_owned());
    }
    fn result_banner(&mut self, _positive: bool, heading: &str) {
        self.said.push(heading.to_owned());
    }
    fn ask(&mut self) -> Option<String> {
        self.answers.pop_front()
    }
    fn is_tui(&self) -> bool {
        self.tui
    }
    fn hold(&mut self) -> Option<()> {
        Some(())
    }
    fn dice_live(&mut self, _: &str, _: &str, _: usize, status: &str) -> Option<Zeroizing<String>> {
        self.statuses.push(status.to_owned());
        self.answers.pop_front().map(Zeroizing::new)
    }
}

fn session(ui: &mut Script) -> Session<'static, '_> {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plan-c.txt"),
    )
    .expect("plan-c.txt");
    let plan: &'static Plan = Box::leak(Box::new(
        mr_codec::sitting::plan::parse(&bytes).expect("parse"),
    ));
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

/// `n` characters of `set`, picked by SHA-256 of `tag`: the same for the
/// same tag, unlike for another.
fn drawn(tag: &str, set: &str, n: usize) -> String {
    use sha2::{Digest, Sha256};
    let set: Vec<char> = set.chars().collect();
    (0..n)
        .map(|i| {
            let h = Sha256::digest(format!("{tag} {i}").as_bytes());
            set[usize::from(h[0]) % set.len()]
        })
        .collect()
}

/// The rolls of `tag` up to the one that reaches a seed's 252 bits by hand:
/// 1 to 4 give two bits, 5 and 6 one.
fn live_rolls(tag: &str) -> String {
    let mut bits = 0;
    drawn(tag, "123456", 252)
        .chars()
        .take_while(|c| {
            let more = bits < 252;
            bits += if *c <= '4' { 2 } else { 1 };
            more
        })
        .collect()
}

/// `n` pill words of `tag`.
fn pills(tag: &str, n: usize) -> String {
    use sha2::{Digest, Sha256};
    (0..n)
        .map(|i| {
            let h = Sha256::digest(format!("{tag} {i}").as_bytes());
            let x = ((usize::from(h[0]) << 8) | usize::from(h[1])) % 2048;
            mr_codec::seeds::SeedLanguage::English.words()[x]
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// ST-D-19 (§15).
fn used(n: usize, what: &str, owner: &str) -> String {
    format!(
        "{n} of these {what} in a row were already used for {owner}: whoever finds one of the two could work out the other. Make new {what}"
    )
}

#[test]
fn ms_used_draws_another_seeds_flips_refused() {
    let (a, b) = (drawn("a", "HT", 252), drawn("b", "HT", 252));
    let mut ui = Script::new(&[&a, "", &a, "", &b, ""]);
    let mut s = session(&mut ui);
    s.cur_label = "key C".into();
    let c = s.draw(Method::Coins, 2).ok().expect("seed C");
    s.cur_label = "key D".into();
    let d = s.draw(Method::Coins, 3).ok().expect("seed D");
    drop(s);
    assert_ne!(c[1..], d[1..], "the refused flips made seed D");
    assert_eq!(ui.count(&used(252, "flips", "seed C")), 1, "{:?}", ui.said);
    assert_eq!(ui.count(NEW_DRAWS), 2, "once for each seed: {:?}", ui.said);
    assert!(ui.answers.is_empty(), "the prompt came again");
}

#[test]
fn ms_used_draws_a_roots_flips_inside_a_seeds_refused() {
    // Seed C's 252 flips hold root 1's 237 after 15 new ones.
    let root = drawn("root", "HT", 237);
    let mixed = format!("{}{root}", drawn("new", "HT", 15));
    let fresh = drawn("fresh", "HT", 252);
    let mut ui = Script::new(&[&root, "", &mixed, "", &fresh, ""]);
    let mut s = session(&mut ui);
    assert!(s.draw_root(Method::Coins, 0, 1).is_ok());
    s.cur_label = "key C".into();
    assert!(s.draw(Method::Coins, 2).is_ok());
    drop(s);
    let n = ui
        .said
        .iter()
        .find_map(|l| l.strip_suffix(used(0, "flips", "root 1").strip_prefix('0').unwrap()))
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or_else(|| panic!("not refused: {:?}", ui.said));
    assert!(n >= 237, "{n}");
    assert!(ui.answers.is_empty());
}

#[test]
fn ms_used_draws_own_draws_typed_again_taken() {
    // A holder who goes back types the seed's own flips once more.
    let a = drawn("a", "HT", 252);
    let mut ui = Script::new(&[&a, "", &a, ""]);
    let mut s = session(&mut ui);
    s.cur_label = "key C".into();
    let one = s.draw(Method::Coins, 2).ok().expect("seed C");
    let two = s.draw(Method::Coins, 2).ok().expect("seed C again");
    assert_eq!(one, two);
    drop(s);
    assert!(
        !ui.said.iter().any(|l| l.contains("already used")),
        "{:?}",
        ui.said
    );
}

#[test]
fn ms_used_draws_plates_password_refused() {
    // The plates password's 66 flips (6 words) are seed C's first 66.
    let a = drawn("a", "HT", 252);
    let fresh = drawn("fresh", "HT", 66);
    let mut ui = Script::new(&[&a, "", "3", &a[..66], "", &fresh, ""]);
    let mut s = session(&mut ui);
    s.cur_label = "key C".into();
    assert!(s.draw(Method::Coins, 2).is_ok());
    assert!(s.pw_draw(6).is_ok());
    drop(s);
    assert_eq!(ui.count(&used(66, "flips", "seed C")), 1, "{:?}", ui.said);
    assert!(ui.answers.is_empty());
}

#[test]
fn ms_used_draws_then_a_seed_from_the_passwords_refused() {
    // The other way round: the password first, then seed C's pills.
    let pw = pills("pw", 9);
    let mixed = format!("{pw} {}", pills("rest", 13));
    let fresh = pills("fresh", 22);
    let (first, last) = ("HTHTTHH", "HTT");
    let mut ui = Script::new(&["4", &pw, "", first, "", &mixed, "", &fresh, "", last, ""]);
    let mut s = session(&mut ui);
    assert!(s.pw_draw(9).is_ok());
    s.cur_label = "key C".into();
    assert!(s.draw(Method::Pills, 2).is_ok());
    drop(s);
    assert_eq!(
        ui.count(&used(9, "pills", "the plates password")),
        1,
        "{:?}",
        ui.said
    );
    assert!(ui.answers.is_empty());
}

#[test]
fn ms_used_draws_live_dice_screen_says_so() {
    // The full-screen form: the reason is on the dice screen that comes
    // again, and the rolls of both dice methods count as one kind.
    let a = drawn("a", "123456", 200);
    let b = drawn("b", "123456", 200);
    let mut ui = Script::new(&[&a, "", &a, &b]);
    let mut s = session(&mut ui);
    s.cur_label = "key D".into();
    assert!(s.draw(Method::DiceHashed, 3).is_ok());
    drop(s);
    let used_before = std::mem::take(&mut ui.said);
    assert_eq!(
        used_before
            .iter()
            .filter(|l| l.as_str() == NEW_DRAWS)
            .count(),
        1
    );
    // The live screen stops at the roll that reaches 252 bits.
    let (a, b) = (live_rolls("a"), live_rolls("b"));
    let n = a.len();
    ui.answers = [a.clone(), b].into();
    ui.tui = true;
    let mut s = session(&mut ui);
    s.used_draws.push(crate::draws::UsedDraws {
        owner: "seed D".into(),
        kind: DrawKind::Dice,
        symbols: symbols(DrawKind::Dice, &a),
    });
    s.cur_label = "key C".into();
    assert!(s.draw(Method::DiceHand, 2).is_ok());
    drop(s);
    assert_eq!(
        ui.statuses,
        [String::new(), used(n, "rolls", "seed D")],
        "{:?}",
        ui.statuses
    );
}

#[test]
fn ms_used_draws_how_many_in_a_row() {
    let run = |kind, a: &str, b: &str| repeats(kind, &symbols(kind, a), &symbols(kind, b));
    let d = |tag: &str, n| drawn(tag, "123456", n);
    // 30 rolls in a row, at any place in each; 29 are not refused.
    let shared = d("shared", 30);
    let at = |x: &str, l: &str, r: &str| format!("{l}{x}{r}");
    let (l1, r1, l2, r2) = (d("l1", 70), d("r1", 60), d("l2", 11), d("r2", 90));
    let a = at(&shared, &l1, &r1);
    let b = at(&shared, &l2, &r2);
    assert!(run(DrawKind::Dice, &a, &b).is_some_and(|n| n >= 30));
    // The rolls beside the shared 29 differ, so the run is 29 long.
    let other = |c: char| if c == '1' { '2' } else { '1' };
    let l = other(l1.chars().last().unwrap());
    let r = other(r1.chars().next().unwrap());
    let b = at(&shared[..29], &format!("{l2}{l}"), &{
        let next = other(shared.chars().nth(29).unwrap());
        format!("{next}{r}{r2}")
    });
    assert_eq!(run(DrawKind::Dice, &a, &b), None);
    // A draw shorter than that: all of it.
    assert_eq!(run(DrawKind::Dice, &a, &a[40..66]), Some(26));
    assert_eq!(run(DrawKind::Dice, &a, ""), None);
    // Flips typed in small letters, as digits or with spaces are the same.
    let f = drawn("f", "HT", 252);
    let g: String = f
        .chars()
        .map(|c| if c == 'H' { "1 " } else { "t " })
        .collect();
    assert_eq!(run(DrawKind::Coins, &f, &g), Some(252));
    let g = drawn("g", "HT", 252);
    assert_eq!(run(DrawKind::Coins, &f, &g), None);
    // 64 flips in a row; 63 are not refused. The flips beside the shared ones
    // are the other side of the coin's.
    let flip = |i: usize| if &f[i..=i] == "H" { "T" } else { "H" };
    let b = |n: usize| {
        let (before, after) = (flip(89), flip(90 + n));
        format!(
            "{}{before}{}{after}{}",
            &g[..60],
            &f[90..90 + n],
            &g[60..180]
        )
    };
    assert_eq!(run(DrawKind::Coins, &f, &b(64)), Some(64));
    assert_eq!(run(DrawKind::Coins, &f, &b(63)), None);
    // Pills: 8 words.
    let p = pills("p", 22);
    let w: Vec<&str> = p.split(' ').collect();
    let q = |n: usize| format!("{} {}", w[3..3 + n].join(" "), pills("q", 22 - n));
    assert_eq!(run(DrawKind::Pills, &p, &q(8)), Some(8));
    assert_eq!(run(DrawKind::Pills, &p, &q(7)), None);
}

/// ST-D-20 (§15).
const PRACTISED: &str = "these are draws that a practice fills in: they are published, so anyone can make what is made from them. Make new draws, for this sitting only";

/// E-SIT-93: a sitting that is no practice refuses a practice's own draws, of every kind.
#[test]
fn ms_practice_draws_refused() {
    use crate::practice::values::{coins, dice_hand, dice_hashed, pill_line};
    let fresh = |tag: &str, set: &str, n| Zeroizing::new(drawn(tag, set, n));
    let rows = [
        (Method::Coins, coins("key C", 252), fresh("b", "HT", 252)),
        // Another seed's, and inside a longer draw.
        (
            Method::DiceHashed,
            Zeroizing::new(format!(
                "{}{}",
                drawn("c", "123456", 60),
                &dice_hashed("root 1", 99)[20..60]
            )),
            fresh("b", "123456", 100),
        ),
    ];
    for (method, practised, own) in rows {
        let mut ui = Script::new(&[&practised, "", &own, ""]);
        let mut s = session(&mut ui);
        s.cur_label = "key C".into();
        assert!(s.draw(method, 2).is_ok());
        drop(s);
        assert_eq!(ui.count(PRACTISED), 1, "{:?}", ui.said);
        assert!(ui.answers.is_empty(), "the prompt came again");
    }
    let pill = pill_line("key C", 7, 22);
    let own = pills("fresh", 22);
    let mut ui = Script::new(&["HTHTTHH", "", &pill, "", &own, "", "HTT", ""]);
    let mut s = session(&mut ui);
    s.cur_label = "key C".into();
    assert!(s.draw(Method::Pills, 2).is_ok());
    drop(s);
    assert_eq!(ui.count(PRACTISED), 1, "{:?}", ui.said);
    // The live dice screen gives the reason as its status.
    let (practised, own) = (dice_hand("key C", 252), live_rolls("b"));
    let mut ui = Script::new(&[&practised, &own]);
    ui.tui = true;
    let mut s = session(&mut ui);
    s.cur_label = "key C".into();
    assert!(s.draw(Method::DiceHand, 2).is_ok());
    drop(s);
    assert_eq!(ui.statuses, ["", PRACTISED]);
}

/// E-SIT-93, the plates password.
#[test]
fn ms_practice_draws_refused_for_the_plates_password() {
    let practised = crate::practice::values::coins("plates", 66);
    let fresh = drawn("fresh", "HT", 66);
    let mut ui = Script::new(&["3", &practised, "", &fresh, ""]);
    let mut s = session(&mut ui);
    assert!(s.pw_draw(6).is_ok());
    drop(s);
    assert_eq!(ui.count(PRACTISED), 1, "{:?}", ui.said);
    assert!(ui.answers.is_empty());
}
