//! Journeys round 4 fix log (phase JF4, errata E54): the rows of the
//! journeys round 4 fix list (`/mnt/project-files/journeys/FIXLIST-r4.md`).
//! Each batch appends its rows.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m12_common::*;
use m13a_common as c13;
use mr_codec::Network;

// ---- R4-1: `export` says how a scan hit becomes a spend --------------------

/// Mainnet tip (as `m11_address.rs`'s).
const MAIN_TIP: (i64, i64) = (900_000, 1_749_571_767);

/// The library texts the block prints.
const HIT_TO_MEMBER: &str = mr_codec::export::HIT_TO_MEMBER;
const SPEND_LINE_HOW: &str = mr_codec::export::SPEND_LINE_HOW;
const READ_RESULTS: &str = mr_codec::export::READ_RESULTS;
const FUNDS_NOT_ALL: &str = mr_codec::export::FUNDS_NOT_ALL;

/// A heir file's path under the test target's scratch folder.
fn heir_path(name: &str) -> String {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("jf4-heir");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    let _ = std::fs::remove_file(&p);
    p.to_string_lossy().into_owned()
}

/// The file's text, CRLF folded, the file removed.
fn read_heir(path: &str) -> String {
    let t = std::fs::read_to_string(path)
        .expect("the heir file")
        .replace("\r\n", "\n");
    let _ = std::fs::remove_file(path);
    t
}

/// The 8-hex-digit digest prefix the run's tags carry.
fn d8(fx: &Fx) -> String {
    fx.card().digest().to_hex()[..8].to_owned()
}

/// The card strings as a spend line gives them: canonical, lower-case.
fn canon(fx: &Fx) -> String {
    fx.strings()
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The heir's run: the plate of seat 0 and the seed of seat 1 (OH).
fn heir_args(fx: &Fx) -> Vec<String> {
    vec![
        "--seeds".into(),
        fx.ms1(1),
        "--keys".into(),
        fx.plate(0),
        "--no-child-discovery".into(),
    ]
}

/// `export` with the tip of the fixture's network and `rest`.
fn export_at(fx: &Fx, rest: &[String]) -> std::process::Output {
    let (h, t) = if fx.network == Network::Main {
        MAIN_TIP
    } else {
        TIP
    };
    let mut a = args("export", &fx.strings(), &[]);
    a.extend([
        "--network".to_owned(),
        fx.network.to_string(),
        "--height".to_owned(),
        h.to_string(),
        "--time".to_owned(),
        t.to_string(),
    ]);
    a.extend(rest.iter().cloned());
    mr(&a)
}

/// The spend lines of `text`: (tag, command). A spend line is a header
/// `spend line of TAG: …` and, on the next line, the command itself, which
/// starts `mr member ` (review JF4-importants-r1 M1: nothing before the
/// command is part of it).
fn spend_lines(text: &str) -> Vec<(String, String)> {
    let t = text.replace("\r\n", "\n");
    let lines: Vec<&str> = t.lines().collect();
    let mut v = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if let Some(h) = l.strip_prefix("spend line of ") {
            let tag = h.split_once(": ").map_or(h, |(t, _)| t);
            let cmd = lines.get(i + 1).copied().unwrap_or("");
            assert!(cmd.starts_with("mr member "), "no command after {l}: {cmd}");
            // The line takes `--seeds -` (errata E92); its header names the
            // seeds, which the view puts back (`GIVEN_SEED_n`).
            v.push((tag.to_owned(), crate::seeds_stdin::restore_given(cmd, l)));
        }
    }
    v
}

/// The header lines of `text`'s spend lines.
fn spend_headers(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n")
        .lines()
        .filter(|l| l.starts_with("spend line of "))
        .map(str::to_owned)
        .collect()
}

/// A printed line's words as a POSIX shell (or fish) reads them: split at
/// spaces outside double quotes, the quotes removed. Panics on anything a
/// shell would read otherwise.
fn shell_words(line: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut any = false;
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            ' ' if !quoted => {
                if any {
                    v.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    assert!(!quoted, "unbalanced quotes: {line}");
    if any {
        v.push(cur);
    }
    v
}

/// Runs a spend line with its placeholders filled: EPOCH, SLOT, the tip
/// and each GIVEN_SEED_n as the n-th of `given`.
fn run_spend(
    cmd: &str,
    e: u64,
    s: usize,
    tip: (i64, i64),
    given: &[String],
) -> std::process::Output {
    let w = shell_words(cmd);
    assert_eq!(w[0], "mr", "{cmd}");
    let filled: Vec<String> = w[1..]
        .iter()
        .map(|x| match x.as_str() {
            "EPOCH" => e.to_string(),
            "SLOT" => s.to_string(),
            "HEIGHT" => tip.0.to_string(),
            "TIME" => tip.1.to_string(),
            x if x.contains("GIVEN_SEED_") => x
                .split(',')
                .map(|p| {
                    let n: usize = p
                        .strip_prefix("GIVEN_SEED_")
                        .expect("a seed placeholder")
                        .parse()
                        .unwrap();
                    given[n - 1].clone()
                })
                .collect::<Vec<_>>()
                .join(","),
            x => x.to_owned(),
        })
        .collect();
    mr(&filled)
}

/// The receive descriptor listed under member (e, s) of the run's stdout.
fn member_desc(text: &str, e: u64, s: usize) -> String {
    let t = text.replace("\r\n", "\n");
    let head = format!("member ({e}, {s}) [");
    let mut it = t.lines().skip_while(|l| !l.starts_with(&head));
    it.next().unwrap_or_else(|| panic!("no {head} in:\n{t}"));
    it.next().expect("its descriptor").trim().to_owned()
}

#[test]
fn jf4_1_member_lines_name_chains() {
    // J3 I1: a scan hit's `desc` reads `…/34/5`, but the member lines did
    // not say which member chain 34 is. Each member line names its receive
    // chain c = 2·(S·e + s) and its change chain c + 1.
    let fx = Fx::new(OH);
    let o = export_at(&fx, &heir_args(&fx));
    code(&o, 0);
    let d = d8(&fx);
    has(
        &o,
        &format!(
            "member (0, 0) [card {d}]: chain 0, change chain 1; @0 any time; @1 from height 1,260,000"
        ),
    );
    has(
        &o,
        &format!(
            "member (1, 0) [card {d}]: chain 2, change chain 3; @0 any time; @1 from height 1,312,560"
        ),
    );
    // The chain the line names is the one its descriptors carry.
    let t = out(&o);
    assert!(member_desc(&t, 1, 0).contains("/2/*"), "{t}");
}

#[test]
fn jf4_1_chain_explanation_after_read_results() {
    // How to read a hit's `/C/I` back to its member follows READ_RESULTS,
    // in capitals, with no `<…>` a shell would read as a redirection.
    let fx = Fx::new(OH);
    let o = export_at(&fx, &heir_args(&fx));
    code(&o, 0);
    let t = out(&o).replace("\r\n", "\n");
    let lines: Vec<&str> = t.lines().collect();
    let at = lines
        .iter()
        .position(|l| *l == FUNDS_NOT_ALL)
        .expect("FUNDS_NOT_ALL");
    // After the cautions (review JF4-importants-r1 N6), the block.
    let read = lines.iter().position(|l| *l == READ_RESULTS).expect("read");
    assert!(read < at, "{t}");
    assert_eq!(lines[at + 1], HIT_TO_MEMBER);
    assert_eq!(lines[at + 2], SPEND_LINE_HOW);
    for l in [HIT_TO_MEMBER, SPEND_LINE_HOW] {
        assert!(!l.contains('<') && !l.contains('>'), "{l}");
    }
    assert!(HIT_TO_MEMBER.contains("/C/I"), "{HIT_TO_MEMBER}");
    assert!(
        HIT_TO_MEMBER.contains("chain C is the member (E, S)"),
        "{HIT_TO_MEMBER}"
    );
    assert!(
        SPEND_LINE_HOW.contains("EPOCH and SLOT replaced by E and S"),
        "{SPEND_LINE_HOW}"
    );
    // Errata E92: the line takes `--seeds -`; its seeds are typed at the
    // prompt, as its header names them.
    assert!(
        SPEND_LINE_HOW.contains("and type at its seeds prompt the seeds its header names, in the header's order, one seed per line"),
        "{SPEND_LINE_HOW}"
    );
    assert!(!SPEND_LINE_HOW.contains("quotes"), "{SPEND_LINE_HOW}");
}

#[test]
fn jf4_1_spend_line_on_stdout() {
    // A ready `mr member … --for-spend` line on stdout: the card's
    // canonical strings, the run's network, EPOCH and SLOT, the tip as
    // HEIGHT and TIME, the seed seated as GIVEN_SEED_1 and the plate bound
    // to its seat, every value a shell would split in double quotes.
    let fx = Fx::new(OH);
    let o = export_at(&fx, &heir_args(&fx));
    code(&o, 0);
    let v = spend_lines(&out(&o));
    assert_eq!(v.len(), 1, "{}", out(&o));
    assert_eq!(v[0].0, format!("[card {}]", d8(&fx)));
    assert_eq!(
        v[0].1,
        format!(
            "mr member {} --network testnet --for-spend --epoch EPOCH --slot SLOT --height HEIGHT --time TIME --seeds \"GIVEN_SEED_1\" --keys \"@0={}\"",
            canon(&fx),
            fx.plate(0)
        )
    );
}

#[test]
fn jf4_1_spend_line_in_heir_file() {
    // The heir file, the fallback an heir holds, carries the explanation
    // and the same spend line.
    let fx = Fx::new(OH);
    let path = heir_path("spend.txt");
    let mut a = heir_args(&fx);
    a.extend(["--heir-file".to_owned(), path.clone()]);
    let o = export_at(&fx, &a);
    code(&o, 0);
    let f = read_heir(&path);
    let lines: Vec<&str> = f.lines().collect();
    let at = lines
        .iter()
        .position(|l| *l == FUNDS_NOT_ALL)
        .expect("FUNDS_NOT_ALL");
    assert_eq!(lines[at + 1], HIT_TO_MEMBER);
    assert_eq!(lines[at + 2], SPEND_LINE_HOW);
    assert_eq!(spend_lines(&f), spend_lines(&out(&o)));
    assert_eq!(spend_lines(&f).len(), 1, "{f}");
    assert!(f.contains("chain 2, change chain 3;"), "{f}");
}

#[test]
fn jf4_1_spend_line_runs() {
    // The printed line, its placeholders filled, runs: `member
    // --for-spend` succeeds for member (1, 0) and gives the descriptor
    // `export` listed under it (chain 2).
    let fx = Fx::new(OH);
    let o = export_at(&fx, &heir_args(&fx));
    code(&o, 0);
    let (_, cmd) = spend_lines(&out(&o)).remove(0);
    let m = run_spend(&cmd, 1, 0, TIP, &[fx.ms1(1)]);
    code(&m, 0);
    let want = member_desc(&out(&o), 1, 0);
    let got = out(&m);
    let key = want
        .split("]")
        .nth(1)
        .and_then(|x| x.split("/2/*").next())
        .expect("the descriptor's first key");
    assert!(
        got.contains(key) && got.contains("/2"),
        "{got}\nwant {want}"
    );
    // The heir's recipe follows on stderr.
    has(&m, "(3) ");
}

#[test]
fn jf4_1_spend_line_second_slot() {
    // A card of two slots: member (1, 1) is chain 2·(2·1 + 1) = 6; its
    // line names it, and the same spend line run with SLOT 1 succeeds.
    let fx = Fx::new(OH).rows(&["keep shift:+1"]);
    let o = export_at(&fx, &heir_args(&fx));
    code(&o, 0);
    let d = d8(&fx);
    has(
        &o,
        &format!("member (1, 1) [card {d}]: chain 6, change chain 7; "),
    );
    let t = out(&o);
    assert!(member_desc(&t, 1, 1).contains("/6/*"), "{t}");
    let (_, cmd) = spend_lines(&t).remove(0);
    let m = run_spend(&cmd, 1, 1, TIP, &[fx.ms1(1)]);
    code(&m, 0);
    assert!(out(&m).contains("/6"), "{}", out(&m));
}

#[test]
fn jf4_1_spend_line_seeds_in_order() {
    // Two seeds given, both seated: the line names both, in `--seeds`
    // order (review JF4-importants-r1 M7: the renumbering has its own rows), and needs no `--keys`; it runs with the two seeds.
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[0, 1]);
    let o = export_at(&fx, &["--seeds".into(), s, "--no-child-discovery".into()]);
    code(&o, 0);
    let (_, cmd) = spend_lines(&out(&o)).remove(0);
    assert!(
        cmd.ends_with("--seeds \"GIVEN_SEED_1,GIVEN_SEED_2\""),
        "{cmd}"
    );
    let m = run_spend(&cmd, 0, 0, TIP, &[fx.ms1(0), fx.ms1(1)]);
    code(&m, 0);
}

#[test]
fn jf4_1_spend_line_per_seating() {
    // `--try-seatings` with two seatings: one spend line per seating,
    // tagged as its members are; each binds the plates its seating seats,
    // and seating 2's line gives seating 2's descriptor.
    let mut fx = Fx::new(OLDER).no_fingerprints();
    fx.shared_path = true;
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--try-seatings"]);
    code(&o, 0);
    let d = d8(&fx);
    let v = spend_lines(&out(&o));
    let tags: Vec<&str> = v.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(
        tags,
        [
            format!("[card {d}, seating 1]"),
            format!("[card {d}, seating 2]")
        ]
    );
    assert!(
        v[0].1
            .ends_with(&format!("--keys \"@0={}\" \"@1={}\"", p[0], p[1])),
        "{}",
        v[0].1
    );
    assert!(
        v[1].1
            .ends_with(&format!("--keys \"@0={}\" \"@1={}\"", p[1], p[0])),
        "{}",
        v[1].1
    );
    // The plates name the wallet of seating 1: the other one is refused as
    // printed, and given when the holder says so.
    let m = run_spend(&v[1].1, 0, 0, TIP, &[]);
    code(&m, 1);
    assert!(
        err(&m).contains("mr: key plates of another wallet may be among these: "),
        "{}",
        err(&m)
    );
    let m = run_spend(&format!("{} --accept-tie-mismatch", v[1].1), 0, 0, TIP, &[]);
    code(&m, 0);
    let t = out(&o).replace("\r\n", "\n");
    let want = t
        .lines()
        .skip_while(|l| !l.contains(", seating 2]: chain 0"))
        .nth(1)
        .expect("seating 2's descriptor")
        .trim()
        .to_owned();
    let first_key = want
        .split("pk(")
        .nth(1)
        .and_then(|x| x.split('/').next())
        .expect("its first key");
    assert!(out(&m).contains(first_key), "{}\nwant {want}", out(&m));
}

#[test]
fn jf4_1_spend_line_mainnet() {
    // On mainnet the line names `--network main` and runs at a mainnet
    // tip.
    let fx = Fx::new(OH).network(Network::Main);
    let o = export_at(&fx, &heir_args(&fx));
    code(&o, 0);
    let (_, cmd) = spend_lines(&out(&o)).remove(0);
    assert!(cmd.contains(" --network main --for-spend "), "{cmd}");
    let m = run_spend(&cmd, 0, 0, MAIN_TIP, &[fx.ms1(1)]);
    code(&m, 0);
}

#[test]
fn jf4_1_spend_line_fish_safe() {
    // The line pastes into fish as into bash, zsh and dash: no `$`, no
    // `(…)`, no heredoc, no redirection, no glob, one line; every word
    // outside the quotes plain; and no seed's text anywhere (errata E47).
    let fx = Fx::new(OH);
    let path = heir_path("fish.txt");
    let mut a = heir_args(&fx);
    a.extend(["--heir-file".to_owned(), path.clone()]);
    let o = export_at(&fx, &a);
    code(&o, 0);
    let f = read_heir(&path);
    let (_, cmd) = spend_lines(&out(&o)).remove(0);
    for bad in [
        '$', '(', ')', '<', '>', '|', ';', '&', '`', '*', '?', '{', '}', '#', '~', '\\', '\'',
    ] {
        assert!(!cmd.contains(bad), "{bad:?} in {cmd}");
    }
    // Every word outside quotes: letters, digits, `-`, `_` and the `mr1`
    // separator-free card strings.
    let mut quoted = false;
    for w in cmd.split(' ') {
        if !quoted {
            assert!(
                w.starts_with('"')
                    || w.chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
                "{w} in {cmd}"
            );
        }
        if w.matches('"').count() % 2 == 1 {
            quoted = !quoted;
        }
    }
    for text in [out(&o), err(&o), f] {
        assert!(!text.contains(&fx.ms1(1)), "a seed's text printed");
    }
}

#[test]
fn jf4_1_spend_line_hot_child_runs() {
    // The r21 card: its hot seat filled by seed A's BIP-85 child. The line
    // names the parent seed as given (GIVEN_SEED_1) and runs: `member`
    // seats the child from it as `export` did.
    let fx = r21_fx(true);
    let s = seeds_of(&[&fx.owners[0], &fx.owners[2]]);
    let o = export_tip(&fx, &["--seeds", &s, "--no-child-discovery"]);
    code(&o, 0);
    let (_, cmd) = spend_lines(&out(&o)).remove(0);
    assert!(
        cmd.ends_with("--seeds \"GIVEN_SEED_1,GIVEN_SEED_2\""),
        "{cmd}"
    );
    let given = [seed_item(&fx.owners[0]), seed_item(&fx.owners[2])];
    let m = run_spend(&cmd, 1, 0, TIP, &given);
    code(&m, 0);
    let want = member_desc(&out(&o), 1, 0);
    let first_key = want
        .split(']')
        .nth(1)
        .and_then(|x| x.split('/').next())
        .expect("its first key");
    assert!(out(&m).contains(first_key), "{}\nwant {want}", out(&m));
}

// ---- R4-1 minors (review JF4-importants-r1, batch P1) -------------------

#[test]
fn jf4_1m1_spend_command_starts_its_line() {
    // M1: the tag that is no part of the command is on a header line of
    // its own; the command is the next line, and no line of the output
    // starts `spend from `.
    let fx = Fx::new(OH);
    let o = export_at(&fx, &heir_args(&fx));
    code(&o, 0);
    let t = out(&o).replace("\r\n", "\n");
    assert!(!t.lines().any(|l| l.starts_with("spend from ")), "{t}");
    let h = spend_headers(&t);
    assert_eq!(h.len(), 1, "{t}");
    assert!(
        h[0].starts_with(&format!("spend line of [card {}]: ", d8(&fx))),
        "{}",
        h[0]
    );
    assert!(h[0].contains("the command is the next line"), "{}", h[0]);
    // The explanation names the header, not a prefix of the command.
    assert!(!SPEND_LINE_HOW.contains("spend from"), "{SPEND_LINE_HOW}");
    assert!(
        SPEND_LINE_HOW.contains("line after each `spend line of`"),
        "{SPEND_LINE_HOW}"
    );
}

#[test]
fn jf4_1m2_hit_text_names_shared_chains() {
    // M2: chains 0 and 1 are also a bundle or discovery account's, and
    // several cards or seatings list the same chain: the text says how to
    // tell them apart.
    for need in [
        "a bundle or discovery account",
        "several cards or seatings",
        "carry a seat's origin",
    ] {
        assert!(
            HIT_TO_MEMBER.contains(need),
            "{need} not in {HIT_TO_MEMBER}"
        );
    }
    // N3: nothing has described an import in a quick run; a taproot
    // internal key of bare hex has no path.
    assert!(
        !HIT_TO_MEMBER.contains("after the import"),
        "{HIT_TO_MEMBER}"
    );
    assert!(HIT_TO_MEMBER.contains("bare hex"), "{HIT_TO_MEMBER}");
}

#[test]
fn jf4_1m3_privacy_names_card_and_plates() {
    // M3: the heir file holds the card's strings and the plates in its
    // spend lines, so "it covers only the epochs above" is no longer true.
    let p = mr_codec::export::PRIVACY;
    assert!(!p.contains("covers only the epochs above"), "{p}");
    assert!(p.contains("the card's strings"), "{p}");
    assert!(p.contains("every epoch"), "{p}");
    let fx = Fx::new(OH);
    let path = heir_path("privacy.txt");
    let mut a = heir_args(&fx);
    a.extend(["--heir-file".to_owned(), path.clone()]);
    let o = export_at(&fx, &a);
    code(&o, 0);
    has(&o, p);
    let _ = read_heir(&path);
}

#[test]
fn jf4_1m4_given_seeds_named_by_letter_and_fingerprint() {
    // M4: a heir file read later cannot resolve GIVEN_SEED_1; its header
    // names the seed's letter and master fingerprint (public, E47).
    let fx = Fx::new(OH);
    let o = export_at(&fx, &heir_args(&fx));
    code(&o, 0);
    let fp = fx.owners[1].seed().expect("seed").master_fingerprint();
    let h = spend_headers(&out(&o));
    assert_eq!(h.len(), 1);
    assert!(
        h[0].contains(&format!("GIVEN_SEED_1 is seed 1 (letter B, fp {fp})")),
        "{}",
        h[0]
    );
    // The heir file carries the same header.
    let path = heir_path("given.txt");
    let mut a = heir_args(&fx);
    a.extend(["--heir-file".to_owned(), path.clone()]);
    code(&export_at(&fx, &a), 0);
    let f = read_heir(&path);
    assert!(spend_headers(&f).iter().any(|x| *x == h[0]), "{f}");
}

#[test]
fn jf4_1m5_declared_child_line_is_flagged() {
    // M5: `member` takes no `--child`: a line whose seating uses a seed
    // `--child` declared says so, and what to do if `member` refuses.
    let fx = r21_fx(false);
    let s = seeds_of(&[&fx.owners[2], &fx.owners[1]]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(0),
            "--child",
            "2=A/24/0",
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, W6);
    let h = spend_headers(&out(&o));
    assert_eq!(h.len(), 1, "{}", out(&o));
    assert!(h[0].contains("`mr member` takes no `--child`"), "{}", h[0]);
    assert!(h[0].contains("drop the seed it names"), "{}", h[0]);
    // A line with no declared child carries no such note.
    let fx = Fx::new(OH);
    let o = export_at(&fx, &heir_args(&fx));
    assert!(!spend_headers(&out(&o))[0].contains("--child"));
}

#[test]
fn jf4_1m6_long_spend_line_says_not_to_paste() {
    // M6: a command over 4,095 bytes (dash cuts a pasted line there) is
    // headed by the call lines' advice; a short one is not.
    let short = mr_codec::export::spend_header("[card 01a0adbd]", "", 1_000, false);
    assert!(!short.contains("4,095"), "{short}");
    let long = mr_codec::export::spend_header("[card 01a0adbd]", "", 4_096, false);
    assert!(long.contains("4,096 bytes"), "{long}");
    assert!(long.contains("do not paste it"), "{long}");
    assert!(long.contains("copy this one command line"), "{long}");
    let edge = mr_codec::export::spend_header("[card 01a0adbd]", "", 4_095, false);
    assert!(!edge.contains("do not paste"), "{edge}");
}

/// The member-line descriptor of (e, s) equals one line of the spend
/// line's `member --for-spend` output (M7: the descriptor, not a key
/// fragment).
fn assert_runs_to_listed_descriptor(
    o: &std::process::Output,
    cmd: &str,
    e: u64,
    s: usize,
    given: &[String],
) {
    let m = run_spend(cmd, e, s, TIP, given);
    code(&m, 0);
    let want = member_desc(&out(o), e, s);
    // The `--for-spend` JSON lists the descriptor whole (checksum
    // included), as `export` listed it.
    assert!(
        out(&m).contains(&want),
        "descriptor {want} not in:\n{}",
        out(&m)
    );
}

#[test]
fn jf4_1m7_spend_line_prints_the_listed_descriptor() {
    let fx = Fx::new(OH);
    let o = export_at(&fx, &heir_args(&fx));
    code(&o, 0);
    let (_, cmd) = spend_lines(&out(&o)).remove(0);
    assert_runs_to_listed_descriptor(&o, &cmd, 1, 0, &[fx.ms1(1)]);
}

/// An OH fixture's `--seeds` with an unseated seed (letter F) first and
/// seed B second.
fn unseated_first(fx: &Fx) -> (String, Vec<String>) {
    let extra = mr_codec::corpus_m10a::SeedSpec::tag(5, "jf4p1");
    let given = vec![seed_item(&extra), fx.ms1(1)];
    (given.join(","), given)
}

#[test]
fn jf4_1m7_unseated_seed_dropped_and_language_renumbered() {
    // M7: an unseated seed given first is left out of the line, the seat's
    // seed keeps its `--seeds` position in its name (GIVEN_SEED_2), and
    // the language flag follows the seed to its place in the line (1).
    let fx = Fx::new(OH);
    let (s, given) = unseated_first(&fx);
    let mut a = vec!["--seeds".to_owned(), s, "--keys".into(), fx.plate(0)];
    a.extend([
        "--seed-language".into(),
        "2=english".into(),
        "--no-child-discovery".into(),
    ]);
    let o = export_at(&fx, &a);
    code(&o, 0);
    let (_, cmd) = spend_lines(&out(&o)).remove(0);
    assert!(cmd.contains("--seeds \"GIVEN_SEED_2\""), "{cmd}");
    assert!(!cmd.contains("GIVEN_SEED_1"), "{cmd}");
    assert!(cmd.contains(" --seed-language 1=english"), "{cmd}");
    assert!(!cmd.contains("--seed-language 2"), "{cmd}");
    // A language flag of the unseated seed is dropped with it.
    let mut b = a.clone();
    b[4] = "--seed-language".into();
    b[5] = "1=english".into();
    let o2 = export_at(&fx, &b);
    code(&o2, 0);
    let (_, cmd2) = spend_lines(&out(&o2)).remove(0);
    assert!(!cmd2.contains("--seed-language"), "{cmd2}");
    // Both lines run.
    assert_runs_to_listed_descriptor(&o, &cmd, 1, 0, &[given[0].clone(), given[1].clone()]);
}

#[test]
fn jf4_1m7_plate_forms_give_one_key_text() {
    // M7: a plate typed in capitals, in groups, bound with `@0=` or read
    // from a `--keys-file` gives the same `@0=` binding in the line.
    let fx = Fx::new(OH);
    let plate = fx.plate(0);
    let want = format!("--keys \"@0={plate}\"");
    let grouped: String = plate
        .split(' ')
        .map(|s| {
            s.as_bytes()
                .chunks(5)
                .map(|c| std::str::from_utf8(c).unwrap())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join(" ");
    let file = scratch("jf4-keys-file.txt", &format!("{plate}\n"));
    let forms: Vec<Vec<String>> = vec![
        vec!["--keys".into(), plate.to_ascii_uppercase()],
        vec!["--keys".into(), grouped],
        vec!["--keys".into(), format!("@0={plate}")],
        vec!["--keys-file".into(), file],
    ];
    for f in forms {
        let mut a = f.clone();
        a.extend(["--seeds".into(), fx.ms1(1), "--no-child-discovery".into()]);
        let o = export_at(&fx, &a);
        code(&o, 0);
        let (_, cmd) = spend_lines(&out(&o)).remove(0);
        assert!(cmd.ends_with(&want), "{f:?}: {cmd}");
    }
}

#[test]
fn jf4_1n1_accept_seed_language_printed_once() {
    // N1: `--accept-seed-language 1` beside a seed `language_fold` reads in
    // another list printed the flag twice.
    let fx = Fx::new(OH);
    let o = export_at(
        &fx,
        &[
            "--seeds".into(),
            fx.ms1(1),
            "--keys".into(),
            fx.plate(0),
            "--seed-language".into(),
            "1=english".into(),
            "--accept-seed-language".into(),
            "1".into(),
            "--no-child-discovery".into(),
        ],
    );
    code(&o, 0);
    let (_, cmd) = spend_lines(&out(&o)).remove(0);
    assert_eq!(cmd.matches("--accept-seed-language 1").count(), 1, "{cmd}");
    assert_eq!(cmd.matches("--seed-language 1=english").count(), 1, "{cmd}");
}

#[test]
fn jf4_1n7_names_of_given_seeds_do_not_prefix_each_other() {
    // N7: replacing GIVEN_SEED_1 text-wise must not hit GIVEN_SEED_10: with
    // ten or more seeds the number is zero-padded.
    use mr_codec::export::given_seed_name;
    assert_eq!(given_seed_name(1, 9), "GIVEN_SEED_1");
    assert_eq!(given_seed_name(1, 10), "GIVEN_SEED_01");
    assert_eq!(given_seed_name(10, 16), "GIVEN_SEED_10");
}

#[test]
fn jf4_1n4_heir_file_texts_say_the_spend_needs_mr() {
    // N4: the heir file's title and the `--heir-file` help said the file
    // "needs no `mr` tool"; the scan needs none, the spend lines do.
    let fx = Fx::new(OH);
    let path = heir_path("title.txt");
    let mut a = heir_args(&fx);
    a.extend(["--heir-file".to_owned(), path.clone()]);
    code(&export_at(&fx, &a), 0);
    let f = read_heir(&path);
    let first = f.lines().next().unwrap_or("");
    assert_eq!(
        first,
        "mr export heir file: a pre-exported fallback: the scan calls need no `mr` tool, the spend lines run `mr member`"
    );
    let h = mr(&["export".to_owned(), "--help".to_owned()]);
    let t = out(&h).split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(!t.contains("needs no `mr`"), "{t}");
    assert!(t.contains("spend lines run `mr member`"), "{t}");
}

// ---- R4-2 (a), (b), (c): the kit's re-mint note -------------------------

/// The kit's re-mint note of a `create` run.
fn remint_note(o: &std::process::Output) -> String {
    all(o)
        .replace("\r\n", "\n")
        .lines()
        .find(|l| l.contains("to re-mint this card if it is lost"))
        .unwrap_or_else(|| panic!("no re-mint note in:\n{}", all(o)))
        .to_owned()
}

#[test]
fn jf4_2a_remint_note_keys_are_plates_or_records() {
    // J1 M-d, J3 M5, J7 M-2: the note said a seat's key may be "`--keys`,
    // or the seeds"; `create` refuses seeds as keys. Superseded by spec PR
    // 34 (R4-2): the expectation is the spec's keys clause (§7 kit notes,
    // `kits::REMINT_CREATE_KEYS`).
    let o = c13::Cr::preset("owner-heir").run();
    code(&o, 0);
    let note = remint_note(&o);
    assert!(!note.contains("or the seeds"), "{note}");
    assert!(
        note.contains("the key of every cold seat (`--keys`: its mk1 plate where one was minted, else its key record; a seed never supplies a cold seat's key"),
        "{note}"
    );
}

#[test]
fn jf4_2b_remint_note_names_roles_and_seat_map() {
    // J7 M-2: a re-mint from the note alone hit "--role per participant",
    // "no role is the creator" and the seat letters. Superseded by spec PR
    // 34 (R4-2): the note names each `--role` and the `--seat-map` the run
    // was given, as given.
    let c = c13::Cr::preset("owner-heir");
    let o = c.run();
    code(&o, 0);
    let note = remint_note(&o);
    let a = c.args();
    let after = |flag: &str| -> Vec<String> {
        a.windows(2)
            .filter(|w| w[0] == flag)
            .map(|w| w[1].clone())
            .collect()
    };
    let roles: Vec<String> = after("--role")
        .iter()
        .map(|r| format!("`--role {r}`"))
        .collect();
    assert!(!roles.is_empty());
    assert!(
        note.contains(&format!("the roles ({})", roles.join(", "))),
        "{note}"
    );
    let map = after("--seat-map");
    assert_eq!(map.len(), 1, "{a:?}");
    assert!(
        note.contains(&format!("the seat map (`--seat-map {}`)", map[0])),
        "{note}"
    );
}

#[test]
fn jf4_2c_remint_note_names_the_preset() {
    // J3 M5, J5 M1: a card made with `--preset classic` listed 16 explicit
    // rows (or "the `--slots` file … as it was given"); the note names the
    // preset that was typed (spec PR 34, R4-2: "`--preset classic`").
    let classic = c13::Cr::preset("owner-heir")
        .table(&["--preset", "classic"])
        .with(&[
            "--reorder-slot",
            "--lockup-slot",
            "--lockup-no-window",
            "--far-slot",
            "--accept-deadline",
            "--accept-set-end",
        ])
        .run();
    code(&classic, 0);
    let note = remint_note(&classic);
    assert!(note.contains("`--preset classic`"), "{note}");
    assert!(!note.contains("the `--slots`"), "{note}");
    assert!(!note.contains("row 1:"), "{note}");
    // `--preset none`: the card of slot 0 alone, as before.
    let none = c13::Cr::preset("owner-heir").run();
    code(&none, 0);
    assert!(
        remint_note(&none).contains("a card of slot 0 alone (`create` takes `--preset none`;"),
        "{}",
        remint_note(&none)
    );
}

// ---- helpers of the read-verb rows (R4-3 …) ------------------------------

/// The `member`/`address`/`verify` rest-arguments (after the card) for
/// `verb`, with the tip, `--epoch 0 --slot 0` and `--index 0` as it needs.
fn read_rest(verb: &str, tail: &[&str]) -> Vec<String> {
    let mut v = vec!["--network".to_owned(), "testnet".to_owned()];
    if verb != "verify" {
        v.extend(["--epoch", "0", "--slot", "0"].map(str::to_owned));
        v.extend(tip_args());
    }
    if verb == "address" {
        v.extend(["--index", "0"].map(str::to_owned));
    }
    v.extend(tail.iter().map(|s| (*s).to_owned()));
    v
}

/// `mr <verb> <card> <rest>`.
fn run_read(verb: &str, card: &[String], tail: &[&str]) -> std::process::Output {
    let rest = read_rest(verb, tail);
    let r: Vec<&str> = rest.iter().map(String::as_str).collect();
    mr(&args(verb, card, &r))
}

/// A plate of seat `i` of `c` at `path`, untied, with `fp`.
fn plate_at(_card: &[String], c: &c13::Cr, i: u32, path: &str, fp: &str) -> String {
    use std::str::FromStr;
    let seed = c.owners[i as usize].seed().expect("seed");
    let path: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let xpub = seed
        .xpub_at(&path, mr_codec::Network::Testnet)
        .expect("xpub");
    let fp = bitcoin::bip32::Fingerprint::from_str(fp).expect("fp");
    let kc = mk_codec::KeyCard::new(Vec::new(), Some(fp), path, xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

/// The owner-heir card, another card (a 2-of-3 whose stub differs) and
/// the plates of the owner-heir seats on each.
struct TwoCards {
    c: c13::Cr,
    card: Vec<String>,
    other: Vec<String>,
}

fn two_cards() -> TwoCards {
    let c = c13::Cr::preset("owner-heir");
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let o2 = c13::Cr::new("wsh(multi(2,@0,@1,@2))").run();
    code(&o2, 0);
    TwoCards {
        c,
        card,
        other: c13::card_strings(&o2),
    }
}

// ---- R4-3: plates of another set of the same seed ------------------------

#[test]
fn jf4_3_other_set_plates_set_aside_in_every_verb() {
    // J1 M-a, J4 M3: plates of the owner's other set (round-1 paths, another
    // card's stub) made `verify` fail ("re-mint that plate") and `member`
    // and `address` ask for `--accept-tie-mismatch`, which led nowhere.
    // §4: a key whose origin path is no seat's is set aside and printed;
    // it never makes the rule fail.
    let t = two_cards();
    let fp1 = &t.c.record(1)[1..9];
    let fp0 = &t.c.record(0)[1..9];
    let good = plate_at(&t.card, &t.c, 1, &t.c.path(1), fp1);
    let p = mr_codec::layout::PURPOSE_NUMBER;
    let old0 = plate_at(&t.other, &t.c, 0, &format!("m/{p}'/1'/32'"), fp0);
    let old1 = plate_at(&t.other, &t.c, 1, &format!("m/{p}'/1'/33'"), fp1);
    let s = ms1_of(&t.c.owners[0]);
    // Errata E57: seat @1's plate alone fills it: its kit-note value, over
    // every seat's key (journeys r7 R7-2).
    let keys = [record_xpub(&t.c.record(0)), record_xpub(&t.c.record(1))];
    let v1 = format!("@1={}", sc_at(&card_set_id(&t.card), 1, &keys));
    for verb in ["verify", "member", "address"] {
        let o = run_read(
            verb,
            &t.card,
            &[
                "--seeds",
                &s,
                "--keys",
                &good,
                &old0,
                &old1,
                "--seat-check",
                &v1,
            ],
        );
        code(&o, 0);
        let all = all(&o);
        assert!(
            all.contains(&format!("plate at m/{p}'/1'/32': no seat of this card")),
            "{verb}: {all}"
        );
        assert!(
            all.contains(&format!("plate at m/{p}'/1'/33': no seat of this card")),
            "{verb}: {all}"
        );
        assert!(!all.contains("another wallet"), "{verb}: {all}");
        assert!(!all.contains("re-mint"), "{verb}: {all}");
    }
}

// ---- R4-4: the for-spend recipe's --keys, several plates in one value -----

/// `member --for-spend` of `fx`, the tip and `given`.
fn for_spend(fx: &Fx, given: &[&str]) -> std::process::Output {
    let mut rest: Vec<&str> = vec!["--network", "testnet", "--epoch", "0", "--slot", "0"];
    let tip = tip_args();
    rest.extend(tip.iter().map(String::as_str));
    rest.extend_from_slice(given);
    rest.push("--for-spend");
    mr(&args("member", &fx.strings(), &rest))
}

#[test]
fn jf4_4_recipe_keys_collapse_a_newline() {
    // J1 M-b, J7 M-4: plates as `mk encode` prints them (a newline between
    // a plate's strings) made the recipe print `--keys
    // "MK1_PLATES_OR_RECORDS"`. Whitespace is collapsed first.
    let fx = Fx::new(OH);
    let (s, p1) = (fx.ms1(0), fx.plate(1));
    let printed = p1.replace(' ', "\n");
    let o = for_spend(&fx, &["--seeds", &s, "--keys", &printed]);
    code(&o, 0);
    let e = err(&o).replace("\r\n", "\n");
    assert!(e.contains(&format!("--keys \"{p1}\" --seeds -")), "{e}");
    assert!(!e.contains("MK1_PLATES_OR_RECORDS"), "{e}");
}

#[test]
fn jf4_4_several_plates_in_one_value_are_refused_by_name() {
    // J1 M-b: two plates in one quoted value gave mk-codec's raw "chunked
    // header malformed" or "chunk_set_id mismatch across chunks".
    let fx = Fx::new(OH);
    let both = format!("{} {}", fx.plate(0), fx.plate(1));
    let s = fx.ms1(0);
    for verb in ["verify", "member"] {
        let o = run_read(verb, &fx.strings(), &["--seeds", &s, "--keys", &both]);
        code(&o, 2);
        has(
            &o,
            "its strings belong to 2 plates: give each plate as its own quoted value",
        );
        lacks(&o, "chunked-header malformed");
        lacks(&o, "chunk_set_id mismatch");
    }
}

// ---- R4-5: a plate of an earlier round, in every verb --------------------

/// A new card with seat @1 at round 1, and the first round's plate of that
/// seat untied.
fn replaced_seat() -> (c13::Cr, Vec<String>, String) {
    let old = c13::Cr::preset("owner-heir");
    let mut new = c13::Cr::preset("owner-heir");
    new.rounds.insert(1, 1);
    let o = new.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let stale = plate_at(&card, &old, 1, &old.path(1), &old.record(1)[1..9]);
    (new, card, stale)
}

#[test]
fn jf4_5_earlier_round_plate_named_in_for_spend_and_export() {
    // J7 M-1 (rest): `verify`, `member` and `address` named a plate of an
    // earlier round; `member --for-spend` and `export` still said "no seed
    // and no plate given".
    let (c, card, stale) = replaced_seat();
    let s = ms1_of(&c.owners[0]);
    let p = mr_codec::layout::PURPOSE_NUMBER;
    let note = format!(
        "plate 1 is a plate of an earlier set: its path m/{p}'/1'/1' is seat @1's in round 0, and this card's seat @1 is at round 1 (m/{p}'/1'/33')"
    );
    let o = run_read(
        "member",
        &card,
        &["--for-spend", "--seeds", &s, "--keys", &stale],
    );
    code(&o, 2);
    has(
        &o,
        "seat @1, letter B: no seed and no plate of this set given",
    );
    has(&o, &note);
    let mut a = args("export", &card, &[]);
    a.extend(
        ["--network", "testnet", "--seeds", &s, "--keys", &stale]
            .iter()
            .map(|x| (*x).to_owned()),
    );
    a.extend(tip_args());
    let o = mr(&a);
    has(&o, &note);
}

// ---- R4-6: mk1 input forms ------------------------------------------------

/// `s` in groups of `n` characters joined by `sep`.
fn groups_of(s: &str, n: usize, sep: &str) -> String {
    s.as_bytes()
        .chunks(n)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect::<Vec<_>>()
        .join(sep)
}

/// `verify` of the OH card with these `--keys` values.
fn verify_keys(keys: &[String]) -> std::process::Output {
    let fx = Fx::new(OH);
    let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
    a.extend(keys.iter().cloned());
    mr(&a)
}

/// `verify` of the OH card with this `--keys-file` text.
fn verify_file(name: &str, text: &str) -> std::process::Output {
    let fx = Fx::new(OH);
    let file = scratch(name, text);
    mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--keys-file", &file],
    ))
}

#[test]
fn jf4_6a_group_size_two_and_one_plates_are_read() {
    // J3 M4, J1 N-b: `mk encode --group-size 2` prints `mk-1q-pl-5y-…` and
    // `--group-size 1` `m k 1 q p …`; mk reads them, mr refused them
    // ("neither an mk1 plate nor a record", "no string given").
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    code(&verify_keys(&[format!("@0={p0}"), format!("@1={p1}")]), 0);
    let strings: Vec<String> = [p0.as_str(), p1.as_str()]
        .iter()
        .flat_map(|p| p.split(' ').map(str::to_owned))
        .collect();
    for (name, v) in [
        (
            "size 2, hyphen",
            strings
                .iter()
                .map(|s| groups_of(s, 2, "-"))
                .collect::<Vec<_>>(),
        ),
        (
            "size 1, spaces",
            strings
                .iter()
                .map(|s| groups_of(s, 1, " "))
                .collect::<Vec<_>>(),
        ),
        (
            "size 2, comma",
            strings
                .iter()
                .map(|s| groups_of(s, 2, ","))
                .collect::<Vec<_>>(),
        ),
    ] {
        let o = verify_keys(&v);
        assert_eq!(o.status.code(), Some(0), "{name}: {}", err(&o));
    }
    // A keys file, one string per line, at size 2.
    let text: String = strings
        .iter()
        .map(|s| groups_of(s, 2, "-") + "\n")
        .collect();
    let o = verify_file("jf4_6a.keys", &text);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
}

#[test]
fn jf4_6b_keys_file_string_two_before_string_one() {
    // J3 M6: `--keys-file` with a plate's string 2 on the line before its
    // string 1 was refused with "on the lines that follow it"; `--keys`
    // takes either order.
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let s0: Vec<&str> = p0.split(' ').collect();
    let s1: Vec<&str> = p1.split(' ').collect();
    for (name, text) in [
        (
            "reversed",
            format!("{}\n{}\n{}\n{}\n", s0[1], s0[0], s1[0], s1[1]),
        ),
        (
            "bound",
            format!("@0={}\n{}\n@1={}\n{}\n", s0[1], s0[0], s1[1], s1[0]),
        ),
        (
            "both reversed",
            format!("{}\n{}\n{}\n{}\n", s0[1], s0[0], s1[1], s1[0]),
        ),
    ] {
        let o = verify_file(&format!("jf4_6b_{}.keys", name.replace(' ', "_")), &text);
        assert_eq!(o.status.code(), Some(0), "{name}: {}", err(&o));
    }
}

#[test]
fn jf4_6c_damaged_string_two_is_named_by_its_checksum() {
    // J7 M-5: a damaged string 2 given as the next `--keys` value was
    // "given without the plate's other strings" (8 of 72 trials). It is
    // the plate's string 2, and does not verify.
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let s0: Vec<&str> = p0.split(' ').collect();
    let hdr_hit = format!("{}zzzzz{}", &s0[1][..3], &s0[1][8..]);
    let short = s0[1][..50].to_owned();
    for (name, bad) in [("header", hdr_hit), ("short", short)] {
        let o = verify_keys(&[s0[0].to_owned(), bad, p1.clone()]);
        code(&o, 2);
        lacks(&o, "given without the plate's other strings");
        has(&o, "checksum");
        let _ = name;
    }
}

#[test]
fn jf4_6d_strings_joined_by_a_separator_are_split() {
    // J3 M4 (d): a plate's strings joined by `-` or `,` ("mk1…-mk1…") gave
    // "invalid HRP".
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let s0: Vec<&str> = p0.split(' ').collect();
    for sep in ["-", ",", "-mk-", ",m-k,"] {
        let joined = if sep.len() > 1 {
            // Group-size-2 strings (`mk-1q-…`) joined by a hyphen.
            format!("{}-{}", groups_of(s0[0], 2, "-"), groups_of(s0[1], 2, "-"))
        } else {
            format!("{}{sep}{}", s0[0], s0[1])
        };
        let o = verify_keys(&[joined, p1.clone()]);
        assert_eq!(o.status.code(), Some(0), "{sep:?}: {}", err(&o));
    }
}

// ---- R4-7: chunked strings in flags other than --keys ---------------------

/// The OH upgrade with the keyed md1 witness; the witness value of its
/// arguments, split into one value per string, and the arguments.
fn upgrade_with_split_witness() -> (Vec<String>, Vec<String>) {
    let mut u = m13b_common::Up::new(OH);
    u.witness = m13b_common::W::Md1;
    let a = u.args();
    let k = a.iter().position(|x| x == "--witness-md1").unwrap();
    let strings: Vec<String> = a[k + 1].split(' ').map(str::to_owned).collect();
    (a, strings)
}

#[test]
fn jf4_7a_witness_md1_given_as_separate_strings_is_named() {
    // J5 M2: `--witness-md1 $(cat w.keyed)` unquoted: the flag takes the
    // first string and the rest land among the positional md1 strings,
    // which were blamed ("several strings that are not one chunk set").
    let (a, strings) = upgrade_with_split_witness();
    assert!(strings.len() > 1, "the keyed md1 is chunked");
    let k = a.iter().position(|x| x == "--witness-md1").unwrap();
    let mut b: Vec<String> = a[..=k].to_vec();
    b.extend(strings.iter().cloned());
    b.extend(a[k + 2..].iter().cloned());
    let o = mr(&b);
    code(&o, 2);
    has(&o, "the md1 card argument holds strings of 2 md1 cards");
    has(&o, "give every string of a flag's card in one quoted value");
    lacks(&o, "several strings that are not one chunk set");
}

/// One key is one key, whatever parent fingerprint the witness md1 states.
#[test]
fn witness_md1_of_unknown_parents_shows_the_same_wallet() {
    let (mut a, strings) = upgrade_with_split_witness();
    let strings: Vec<&str> = strings.iter().map(String::as_str).collect();
    let mut d = md_codec::chunk::reassemble(&strings).unwrap();
    for (_, key) in d.tlv.pubkeys.as_mut().unwrap() {
        assert_ne!(key.parent_fingerprint, [0; 4]);
        key.parent_fingerprint = [0; 4];
    }
    let made = mr(&a);
    code(&made, 0);
    let k = a.iter().position(|x| x == "--witness-md1").unwrap();
    a[k + 1] = m13b_common::md1_strings(&d).join(" ");
    let o = mr(&a);
    code(&o, 0);
    let card = |o: &std::process::Output| -> Vec<String> {
        let mr1 = |l: &&str| l.trim_start().starts_with("mr1");
        out(o).lines().filter(mr1).map(str::to_owned).collect()
    };
    assert!(!card(&made).is_empty());
    assert_eq!(card(&o), card(&made));
}

#[test]
fn jf4_7a_partial_witness_md1_says_how_many_strings() {
    // J5 M2: a lone chunk was "not a witness `upgrade` can read".
    let (a, strings) = upgrade_with_split_witness();
    let k = a.iter().position(|x| x == "--witness-md1").unwrap();
    let mut b = a.clone();
    b[k + 1] = strings[0].clone();
    let o = mr(&b);
    code(&o, 2);
    let n = strings.len();
    has(
        &o,
        &format!(
            "`--witness-md1` (string 1 of a {n}-string md1 card: give every string of the card, in one quoted value) is not a witness"
        ),
    );
}

#[test]
fn jf4_7a_sibling_given_as_separate_strings_is_named() {
    // J5 M2: a chunked card after `--sibling` as separate values: the
    // second string was blamed on the positional md1.
    let (a, _) = upgrade_with_split_witness();
    let fx = Fx::new(OH);
    let mut b = a.clone();
    b.extend([
        "--sibling".to_owned(),
        fx.strings()[0].clone(),
        fx.strings()[0].clone(),
    ]);
    let o = mr(&b);
    code(&o, 2);
    has(
        &o,
        "if it is a string of a card given to `--sibling`, give every string of that card in one quoted value, after the flag",
    );
}

#[test]
fn jf4_7b_repair_takes_a_chunked_card_in_one_quoted_value() {
    // J2 F3: `mr repair "mr1… mr1…"` was "not in the codex32 alphabet"
    // (exit 2); every other verb splits such a value.
    let o = c13::Cr::preset("3of5-2heirs").run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    assert!(card.len() > 1, "the 3of5 card is chunked");
    let as_values = mr(&{
        let mut a = vec!["repair".to_owned()];
        a.extend(card.iter().cloned());
        a
    });
    code(&as_values, 0);
    let one = mr(&["repair".to_owned(), card.join(" ")]);
    code(&one, 0);
    assert_eq!(out(&one), out(&as_values));
}

// ---- R4-8: a wrong value under --seeds or --keys --------------------------

#[test]
fn jf4_8a_card_under_seeds_or_keys_is_named() {
    // J7 M-3: `verify CARD --seeds CARD` gave clap's "a value is required
    // for '--seeds' but none was supplied": the hoisting of cards out of
    // the variadic flags took the flag's only value.
    let fx = Fx::new(OH);
    let card = fx.strings();
    for flag in ["--seeds", "--keys"] {
        let mut a = args("verify", &card, &["--network", "testnet", flag]);
        a.extend(card.iter().cloned());
        if flag == "--seeds" {
            // Errata E92: seeds on the command line are refused first.
            let o = crate::seeds_stdin::run_raw(&a, "");
            assert_eq!(o.status.code(), Some(8), "{}", err(&o));
            assert!(err(&o).contains("type the seeds at their prompt, never on the command line"));
            continue;
        }
        let o = mr(&a);
        let e = err(&o);
        assert!(!e.contains("a value is required"), "{flag}: {e}");
        assert!(
            e.contains(&format!(
                "this value is an mr1 or md1 card string: a card is given as the verb's card, not in `{flag}`"
            )),
            "{flag}: {e}"
        );
        assert_eq!(o.status.code(), Some(2), "{flag}: {e}");
    }
    // No positional card either: the same text, not a missing value.
    let o = crate::seeds_stdin::run_raw(
        &{
            let mut a = vec![
                "verify".to_owned(),
                "--network".to_owned(),
                "testnet".to_owned(),
                "--seeds".to_owned(),
            ];
            a.extend(card.iter().cloned());
            a
        },
        "",
    );
    assert!(!err(&o).contains("a value is required"), "{}", err(&o));
    // Review r1 M4: and not clap's "required arguments were not provided"
    // either (exit 2, the parser's).
    assert!(
        err(&o).contains("no card was given: the value of `--seeds` is an mr1 or md1 card string"),
        "{}",
        err(&o)
    );
    assert_eq!(o.status.code(), Some(64), "{}", err(&o));
}

#[test]
fn jf4_8b_card_or_plate_after_a_seed_is_not_glued_to_it() {
    // J7 M-3: `--seeds "MS1,MR1…"` glued the card onto the seed as a
    // "group" ("string length 142"); a `1` is no group character once the
    // plate has its own.
    let fx = Fx::new(OH);
    let card = fx.strings();
    let seed = fx.ms1(0);
    for (name, extra) in [("card", card.join(" ")), ("plate", fx.plate(1))] {
        let first = extra.split(' ').next().unwrap().to_owned();
        let mut a = args("verify", &card, &["--network", "testnet", "--seeds"]);
        a.push(format!("{seed},{first}"));
        let o = mr(&a);
        let e = err(&o);
        assert!(!e.contains("string length"), "{name}: {e}");
        assert!(e.contains("seed 2"), "{name}: {e}");
    }
}

// ---- R4-9: a mistyped card fingerprint ------------------------------------

/// `fp` with its last hex digit changed (a mistyped fingerprint).
fn mistyped(fp: &str) -> String {
    let last = if fp.ends_with('0') { '1' } else { '0' };
    format!("{}{last}", &fp[..7])
}

/// The owner-heir `create` run whose record for typed `@0` carries a
/// mistyped fingerprint: its card declares the mistyped fingerprint for
/// seat @0. Returns the run, its card and the mistyped and true
/// fingerprints.
fn badfp_card() -> (c13::Cr, Vec<String>, String, String) {
    let mut c = c13::Cr::preset("owner-heir");
    let good = c.record(0);
    let fp = good[1..9].to_owned();
    let bad = mistyped(&fp);
    c.record_over.insert(0, good.replacen(&fp, &bad, 1));
    let o = c.run();
    code(&o, 0);
    (c.clone(), c13::card_strings(&o), bad, fp)
}

/// Seat `i`'s plate on `card`, carrying fingerprint `fp`.
fn plate_on(_card: &[String], c: &c13::Cr, i: u32, fp: Option<&str>) -> String {
    use std::str::FromStr;
    let seed = c.owners[i as usize].seed().expect("seed");
    let path: bitcoin::bip32::DerivationPath = c.path(i).parse().expect("path");
    let xpub = seed
        .xpub_at(&path, mr_codec::Network::Testnet)
        .expect("xpub");
    let fp = fp.map(|f| bitcoin::bip32::Fingerprint::from_str(f).expect("fp"));
    let kc = mk_codec::KeyCard::new(Vec::new(), fp, path, xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

fn mistyped_text(seat: u8, n: usize, seed_fp: &str, declared: &str) -> String {
    format!(
        "seat @{seat}: seed {n} derives its key, but its master fingerprint is {seed_fp}, not the {declared} declared for it: the fingerprint was mistyped"
    )
}

#[test]
fn jf4_9a_seed_beside_a_mistyped_card_names_the_card() {
    // J4 M1: the co-signer's run (his seed, his kit's other plates) said
    // "a wrong seed or a wrong passphrase" for a seed one hex digit off the
    // card's declared fingerprint, and the plates-only run it suggested
    // passed the bad card. The text also names the card's fingerprint.
    let (c, card, bad, fp) = badfp_card();
    let s = ms1_of(&c.owners[0]);
    let p1 = plate_on(&card, &c, 1, Some(&c.record(1)[1..9]));
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &s, "--keys", &p1],
    ));
    code(&o, 1);
    has(
        &o,
        &format!("has this letter but fp {fp}, not the card's {bad}"),
    );
    has(
        &o,
        "the two are 1 digit apart, so the card's fingerprint for seat @0 may be mistyped: give seat @0's mk1 plate beside this seed to tell",
    );
}

#[test]
fn jf4_9b_right_plate_beside_the_seed_is_not_told_to_remint() {
    // J4 M2: a plate with the fingerprint the seed derives, beside a card
    // that mistyped it, was told to re-mint the plate with the typo. The
    // seed disproves the card's fingerprint: the mistyped-fingerprint text.
    let (c, card, bad, fp) = badfp_card();
    let s = ms1_of(&c.owners[0]);
    let p0 = plate_on(&card, &c, 0, Some(&fp));
    let p1 = plate_on(&card, &c, 1, Some(&c.record(1)[1..9]));
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &s, "--keys", &p0, &p1],
    ));
    code(&o, 1);
    has(&o, &mistyped_text(0, 1, &fp, &bad));
    lacks(
        &o,
        &format!("re-mint it with `mk encode --origin-fingerprint {bad}`"),
    );
}

#[test]
fn jf4_9b_for_spend_warnings_do_not_contradict() {
    // J4 M2: `--for-spend` warned "the card's fingerprint is used" and then
    // "<the seed's> is used in the descriptors". The seed's is used; the
    // first line goes.
    let (c, card, bad, fp) = badfp_card();
    let s = ms1_of(&c.owners[0]);
    let p0 = plate_on(&card, &c, 0, Some(&fp));
    let p1 = plate_on(&card, &c, 1, Some(&c.record(1)[1..9]));
    let o = run_read(
        "member",
        &card,
        &["--for-spend", "--seeds", &s, "--keys", &p0, &p1],
    );
    let e = err(&o);
    assert!(!e.contains("the card's fingerprint is used"), "{e}");
    assert!(e.contains(&format!("{fp} (the seed's) is used")), "{e}");
    let _ = bad;
}

// ---- R4-10: fingerprint-less plates for a card with fingerprints ----------

#[test]
fn jf4_10_fingerprintless_plates_agree_across_verbs() {
    // J2 F2: `verify` said "re-mint it with its origin fingerprint";
    // `member` and `address` called the same plates "surplus" and pointed
    // at `export --try-seatings`. Every verb names the fingerprint. Spec
    // fold "Seat advice simplified" (§4, review r275 I-2): each prints the
    // plate's seat check at the seat, as data, and the seat-key pointer;
    // here the plates are the seats' own keys, so the value is the one the
    // kit notes give.
    let c = c13::Cr::preset("owner-heir");
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let p0 = plate_on(&card, &c, 0, None);
    let p1 = plate_on(&card, &c, 1, None);
    let fp0 = &c.record(0)[1..9];
    let x = |i: usize| -> bitcoin::bip32::Xpub {
        c.record(i as u32)
            .split(']')
            .nth(1)
            .unwrap()
            .parse()
            .unwrap()
    };
    let sc0 = sc_at(&card_set_id(&card), 0, &[x(0), x(1)]);
    for verb in ["verify", "member", "address"] {
        let o = run_read(verb, &card, &["--keys", &p0, &p1]);
        code(&o, 1);
        has(&o, "carries no origin fingerprint");
        has(
            &o,
            &format!(
                "md cannot seat it, and it may be another wallet's plate; its seat check at seat @0 is {sc0}; {POINTER}"
            ),
        );
        lacks(&o, "re-mint it with");
        lacks(&o, "surplus plate");
        lacks(&o, "--try-seatings");
        lacks(&o, "ask the seat's holder");
    }
    // `member` and `address` name the declared fingerprint (spec §4).
    let o = run_read("member", &card, &["--keys", &p0, &p1]);
    has(
        &o,
        &format!(
            "plate 1 at seat @0's path m/270028'/1'/0' carries no origin fingerprint, and the card declares {fp0} for seat @0: md cannot seat it, and it may be another wallet's plate; its seat check at seat @0 is {sc0}; {POINTER}"
        ),
    );
}

// ---- R4-11: a key bound to the wrong seat names the right one -------------

/// A 2-of-3 whose seats share one origin path (so a key's path does not
/// tell its seat), plates of seats 0 and 1.
fn shared_fx() -> Fx {
    let mut fx = Fx::new(MULTI);
    fx.shared_path = true;
    fx
}

#[test]
fn jf4_11a_fingerprint_binding_names_the_declared_seat() {
    // J5 M3: a key bound to the seat of another's fingerprint was refused
    // with "the card declares fingerprint X for it" and no word of the seat
    // that does declare the key's (`upgrade`, seats sharing one path).
    // Spec fold "Seat advice simplified" (§5c, ruled "Simplify first"): the
    // label hint keeps the seat and drops "bind it `@<j>=`", and the
    // refusal ends with the seat-key pointer.
    let mut u = m13b_common::Up::new(OH);
    u.paths = m13b_common::Paths::Shared;
    let (r0, r1) = (u.record(0), u.record(1));
    u.record_over.insert(0, r1);
    u.record_over.insert(1, r0);
    let fp1 = u.seed(1).master_fingerprint();
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        &format!(
            "record 1 carries fingerprint {fp1}, which the card declares for seat @1): {POINTER}"
        ),
    );
    lacks(&o, "bind it");
}

#[test]
fn jf4_11b_keyed_card_binding_names_the_keyed_seat() {
    // J5 M3: on a keyed card `verify` called a plate that is exactly seat
    // @1's key "a wrong plate, a wrong seed or a wrong passphrase".
    let fx = shared_fx().keyed(&[0, 1, 2]);
    let p1 = fx.plate(1);
    let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
    a.push(format!("@0={p1}"));
    let o = mr(&a);
    code(&o, 1);
    has(
        &o,
        "seat 0: the card carries its xpub, and plate 1 is not it: plate 1 is exactly seat @1's key (the card's xpub there): bind it `@1=`",
    );
    lacks(&o, "a wrong plate, a wrong seed");
}

// ---- R4-12: a --no-fingerprints card with a wrong letter ------------------

#[test]
fn jf4_12_kit_only_check_names_a_wrong_letter_on_the_card() {
    // J4 M4: on a card without fingerprints whose letter for seat @1 is
    // wrong, the right seed was "another card's seed". The warning also
    // names the seat nothing fills and the card's letter for it.
    let mut c = c13::Cr::preset("owner-heir").with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
    ]);
    c.letter_over.insert(1, 'E');
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let p0 = plate_on(&card, &c, 0, None);
    let s1 = ms1_of(&c.owners[1]);
    let o = run_read("verify", &card, &["--seeds", &s1, "--keys", &p0]);
    code(&o, 1);
    has(
        &o,
        "or the card's letter for seat @1 (E) is wrong: give that seat's device record beside the seed",
    );
}

// ======================================================================
// Batch P2: R4-13, R4-15, R4-16, R4-18 .. R4-20, R4-22, R4-23, R4-26 and
// the Nits of the journeys round 4 (errata E54 "Minors batch P2").
// ======================================================================

// ---- R4-13: a missing seat's remedy ----------------------------------------

#[test]
fn jf4_13a_hot_seat_missing_says_no_kit_holds_its_plate() {
    // J3 M3: the hot seat missing was told "kits that do not hold seat @3's
    // seed hold its mk1 plate: ask for a copy", the text of a cold seat.
    // (The row's name is historical: spec PR 69 (17) names the hot seat's
    // mk1 plate, which §5c's kit rule puts in every kit that lists neither
    // its parent nor `hot`.)
    let fx = hot_fx();
    let (p0, p1, p2) = (fx.plate(0), fx.plate(1), fx.plate(2));
    let o = for_spend(&fx, &["--keys", &p0, &p1, &p2]);
    code(&o, 2);
    has(
        &o,
        // Re-pinned by JF8 Part E (spec PR 69 (17)): the hot seat's mk1
        // plate, which a kit that lists neither seed A nor `hot` holds.
        "the hot seat is child 24/0 of seed A: give the hot child's own words, or its parent seed (with `--passphrase-stdin N` if it has a passphrase), with `--seeds`, or the hot seat's mk1 plate with `--keys`, which a kit that lists neither seed A nor `hot` holds",
    );
    lacks(
        &o,
        "kits that do not hold seat @3's seed hold its mk1 plate",
    );
}

#[test]
fn jf4_13b_missing_seat_names_the_extra_plate_of_a_set_without_kits() {
    // J7 M-6: a set made without kits keeps an extra mk1 plate for a seat,
    // stored with another seed's ms1 plate; the remedy named kits only.
    let fx = Fx::new(OH);
    let s0 = fx.ms1(0);
    let o = for_spend(&fx, &["--seeds", &s0]);
    code(&o, 2);
    has(
        &o,
        "a set made without kits has an extra mk1 plate for seat @1, stored with another seed's ms1 plate (§1a)",
    );
}

// ---- R4-15, R4-16: the recipe's steps (3) and (4) --------------------------

/// The heir's `--for-spend` run on the owner-heir card: seed of seat 1, the
/// plate of seat 0.
fn heir_recipe() -> String {
    let fx = Fx::new(OH);
    let (s1, p0) = (fx.ms1(1), fx.plate(0));
    let o = for_spend(&fx, &["--seeds", &s1, "--keys", &p0]);
    code(&o, 0);
    err(&o).replace("\r\n", "\n")
}

#[test]
fn jf4_15_recipe_puts_the_signable_path_first_and_marks_each() {
    // J3 M2: step (3) printed a `sendall` for every path, the first one
    // ("no lock: the defaults work") a path the heir cannot sign; only a
    // block fifteen lines earlier said which path was the heir's.
    let e = heir_recipe();
    let paths: Vec<&str> = e
        .lines()
        .filter(|l| l.starts_with("  the @") && l.contains(" path"))
        .collect();
    assert_eq!(paths.len(), 2, "{e}");
    assert!(
        paths[0].starts_with("  the @1 path: ") && paths[0].ends_with("(your seeds sign it)"),
        "{e}"
    );
    assert!(
        paths[1].starts_with("  the @0 path: ")
            && paths[1].contains("(nothing you gave signs it:")
            && paths[1].contains("skip it"),
        "{e}"
    );
}

#[test]
fn jf4_16_recipe_step_four_says_how_an_ms1_seed_reaches_a_signer() {
    // J3 M7: step (4) never said how an heir holding only an ms1 plate gets
    // the seed onto a signer.
    let e = heir_recipe();
    let four = e.lines().find(|l| l.starts_with("(4) ")).expect("step (4)");
    assert!(
        four.contains(
            "restore it from its words on a new or empty signer, and on no other unless its own seed is backed up: on the offline computer, in a shell started with history off, `ms decode -`, type the plate's string and end with Ctrl-D, never the string on the command line"
        ),
        "{four}"
    );
    // A run given no seed has none to restore.
    let fx = Fx::new(OH);
    let o = for_spend(&fx, &["--keys", &fx.plate(0), &fx.plate(1)]);
    code(&o, 0);
    assert!(!err(&o).contains("ms decode"), "{}", err(&o));
}

// ---- R4-18: after a lost device, the cheap hot wallet ----------------------

/// The owner-heir hot card of `jf_items` (seat @0 the hot child of seed A).
fn oh_hot_run(r: u32) -> c13::Cr {
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    for j in 0..2 {
        c.rounds.insert(j, r);
    }
    c
}

#[test]
fn jf4_18_create_compromised_names_the_cheap_hot_wallet() {
    // J6 N2: `create --compromised` said "deadline: its hot path's opening"
    // (meaningless when the hot path is open at the tip) and never named the
    // cheap hot wallet the thief can drain at once (spec §7a step (2)).
    let dev = "Alice's phone\n";
    let o = oh_hot_run(0).with(&["--first-hot-child", "A"]).run_in(dev);
    c13::ok(&o);
    let id = c13::line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    let s1 = c13::card_strings(&o).join(" ");
    let o = oh_hot_run(1)
        .with(&["--sibling", &s1, "--compromised", &id])
        .run_in(dev);
    c13::ok(&o);
    let l = c13::line_starting(
        &o,
        &format!("set {id} is compromised: move every funded member"),
    );
    assert!(
        l.contains("(deadline: its hot path's opening, or now when that path is open already)"),
        "{l}"
    );
    assert!(
        l.contains("the thief can drain the cheap hot wallet A/24/0:86:0 at once"),
        "{l}"
    );
    // Spec PR 43 (journeys r5 R5-6): the scan takes the lost child's own
    // words with `--child`, the run's network and tip filled in.
    assert!(
        l.contains(" --network testnet --seeds - --child 1=A/24/0 --height 1000000 --time 1900000000 --next 0:A/24/0:86:0` (at its seeds prompt, HOT_CHILD_WORDS), MR1_CARD being the strings of compromised set "),
        "{l}"
    );
    assert!(
        l.ends_with("(§7a), and sweep it first (§7a step (2))"),
        "{l}"
    );
}

#[test]
fn jf4_18_for_spend_compromised_runbook_names_the_cheap_hot_wallet() {
    // J6 N2: the `--for-spend --compromised` runbook covered the members and
    // the destination rule only.
    let fx = hot_fx();
    let s = seeds(&fx, &[0, 1, 2]);
    let o = for_spend(&fx, &["--seeds", &s, "--compromised"]);
    code(&o, 0);
    // Spec PR 43 (journeys r5 review r164 M-3): `create`'s `--child` scan,
    // this run's network and tip filled in, with its glosses.
    let id = fx.card().set_id().to_hex();
    has(
        &o,
        &format!(
            "the cheap hot wallet A/24/0:86:0: the thief can drain it at once (see what it holds with `mr export MR1_CARD --network testnet --seeds - --child 1=A/24/0 --height 1000000 --time 1900000000 --next 0:A/24/0:86:0` (at its seeds prompt, HOT_CHILD_WORDS), MR1_CARD being the strings of compromised set {id}'s card and HOT_CHILD_WORDS the lost child's own words, re-derived from seed A with its passphrase, if it has one, by BIP 85 at m/83696968'/39'/0'/24'/0' on a clean signer, never taken from the lost device's backup (§7a)); sweep what it holds first, if you can race the thief, to (a) or (c) above, and count it as lost (§7a step (2))"
        ),
    );
}

// ---- R4-19: guardrail refusals name the --slots line -----------------------

#[test]
fn jf4_19_guardrail_refusal_names_the_slots_line() {
    // J2 F1: a guardrail refusal began "slot 1: …" with no file line, though
    // the manual promises "every refusal that begins `slot S` names its file
    // line". The file has a comment and a blank line, so slot 1 is line 3.
    let f = scratch(
        &format!("jf4-19-{}.rows", std::process::id()),
        "# a comment\n\nadd-wait:7000 keep\n",
    );
    let o = c13::Cr::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1010000))))")
        .with(&[
            "--delta-blocks",
            "52560",
            "--lockup-slot",
            "--lockup-no-window",
        ])
        .table(&["--slots", &f])
        .run();
    code(&o, 8);
    has(&o, "`--slots` line 3 (slot 1): the order of paths changes");
    lacks(&o, "mr: slot 1: the order of paths changes");
}

// ---- R4-20: one scan estimate in one create output -------------------------

#[test]
fn jf4_20_small_delta_override_estimate_agrees_with_the_scan_lines() {
    // J1 M-c: the `--small-delta` override printed "≈ 50 seconds / ≈ 12
    // hours" and six lines later the same output "about 82 s / about 13
    // hours" for the same scans.
    let o = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "4096", "--small-delta"])
        .run();
    code(&o, 0);
    let t = all(&o);
    let first = t
        .lines()
        .find(|l| l.contains("the heir's default scan: ") && l.contains("descriptors,"))
        .expect("the override's estimate");
    assert!(!first.contains('≈'), "{first}");
    assert!(first.contains("descriptors, about "), "{first}");
    let second = t
        .lines()
        .find(|l| l.starts_with("the heir's default scan (horizon"))
        .expect("the scan line");
    // The same default scan, the same time.
    let time = |l: &str| l.rsplit(", ").next().unwrap_or("").to_owned();
    let a = first.split("descriptors, ").nth(1).unwrap();
    let a = a.split(';').next().unwrap();
    assert_eq!(a, time(second), "{first}\n{second}");
}

// ---- R4-22: the deadline refusal names `mr current` ------------------------

#[test]
fn jf4_22_deadline_refusal_names_mr_current() {
    // J5 M4: an `address` deadline refusal offered `--for-spend` and
    // `--accept-deadline` but never said how to find the epoch to hand out.
    let fx = Fx::new(OH);
    let seeds = format!("{},{}", fx.ms1(0), fx.ms1(1));
    let o = run_read(
        "address",
        &fx.strings(),
        &["--seeds", &seeds, "--min-lead", "2000"],
    );
    code(&o, 8);
    let query = crate::advice_runs::printed_current(&o, "2000d", None);
    has(&query, "slot 0: epoch 2");
    has(
        &o,
        &format!(
            "to hand out a member of this slot, take its epoch from `mr current {} --network testnet --height {} --time {} --lead L --slot 0 --min-lead 2000`",
            canon(&fx),
            TIP.0,
            TIP.1
        ),
    );
    // `member` without `--for-spend` is refused the same way.
    let o = run_read(
        "member",
        &fx.strings(),
        &["--seeds", &seeds, "--min-lead", "2000"],
    );
    code(&o, 8);
    let query = crate::advice_runs::printed_current(&o, "2000d", None);
    has(&query, "slot 0: epoch 2");
    has(&o, "take its epoch from `mr current ");
}

// ---- R4-23: a keyless md1 sibling ------------------------------------------

#[test]
fn jf4_23_keyless_md1_sibling_is_named_and_scanned_as_an_md1() {
    // J5 M5: an md1 sibling was "set md1 a235ee75" and told to be kept
    // "until `mr export` on it finds nothing", but `mr export` refuses an
    // md1 (exit 2), and an md1 has no digest.
    let mut a = m13b_common::Up::new(OH);
    a.paths = m13b_common::Paths::Shared;
    let mut c = c13::Cr::new(OH).with(&["--delta-blocks", "52560"]);
    c.sibling = vec!["--sibling".into(), a.md1().join(" ")];
    let o = c.run();
    code(&o, 0);
    let t = all(&o).replace("\r\n", "\n");
    let line = t
        .lines()
        .find(|l| l.contains(" given on other origin paths"))
        .expect("the history print");
    assert!(line.starts_with("md1 "), "{line}");
    assert!(!line.contains("set md1"), "{line}");
    assert!(!line.contains("`mr export` on it finds nothing"), "{line}");
    assert!(
        line.contains("until a scan of its descriptor finds nothing (`mr export` reads an mr1 card, not an md1)"),
        "{line}"
    );
    assert!(!line.contains("verify --digest"), "{line}");
}

// ---- R4-26: `--next` with a seed of the entry's letter ---------------------

#[test]
fn jf4_26_next_names_a_given_seed_of_the_entry_letter() {
    // J6 N4: `--next 0:A/24/0:86:0` with a seed of letter A that derives
    // another child said "seed A is not among the given seeds".
    let mut fx = Fx::new(c13::OH);
    fx.owners = vec![
        mr_codec::corpus_m10a::SeedSpec::child(0, "A13", 24, 0),
        mr_codec::corpus_m10a::SeedSpec::tag(7, TAG),
    ];
    fx.bundle = Some(vec![child_entry(
        0,
        mr_codec::header::ChildLength::Words24,
        0,
        10,
        mr_codec::header::Purpose::Bip86,
    )]);
    let other = stranger(0, "jf426", false);
    let s = format!("{},{}", seed_item(&fx.owners[1]), seed_item(&other));
    let p0 = fx.plate(0);
    let o = export_tip(
        &fx,
        &["--seeds", &s, "--keys", &p0, "--next", "0:A/24/0:86:0"],
    );
    code(&o, 1);
    let e = err(&o);
    assert!(
        e.contains("no given seed derives it: seed 2 (letter A) is given, but its child 24/0 is not this entry's (a wrong seed or a wrong passphrase? check the seed words and its passphrase (no passphrase was given)): give the child's own words with `--seeds` and `--child N=A/24/0`"),
        "{e}"
    );
    assert!(!e.contains("is not among the given seeds"), "{e}");
}

// ---- Nits: epoch-walk cap -------------------------------------------------

#[test]
fn jf4_nit_epoch_cap_refusal_names_the_bound_and_a_delta() {
    // J1 N-i, J5 N5: "the guardrails would test 121,993 epochs, more than
    // this release walks for one row; use a larger delta" named neither the
    // bound nor how much larger.
    let o = c13::Cr::preset("owner-heir")
        .table(&["--preset", "classic"])
        .with(&["--delta-blocks", "4096", "--small-delta"])
        .run();
    code(&o, 2);
    let e = err(&o);
    let at = e.find("would test ").expect("the refusal");
    let n: u64 = e[at + 11..]
        .split(' ')
        .next()
        .unwrap()
        .replace(',', "")
        .parse()
        .unwrap();
    let hundredths = (n * 100).div_ceil(100_000);
    assert!(
        e.contains(&format!(
            "more than this release walks for one row (at most 100,000); use a delta at least {}.{:02} times the one given",
            hundredths / 100,
            hundredths % 100
        )),
        "{e}"
    );
}

// ---- Nits: J1 -------------------------------------------------------------

#[test]
fn jf4_nit_j1a_bare_xpub_under_keys_is_named() {
    // J1 N-a: a bare xpub under `--keys` was "neither an mk1 plate nor a
    // record".
    let fx = Fx::new(OH);
    let x = fx.xpub(0).to_string();
    let o = verify_keys(&[format!("@0={x}")]);
    code(&o, 2);
    has(
        &o,
        "an xpub without its `[fingerprint/path]` origin: give the device's full record, or its mk1 plate",
    );
    lacks(&o, "neither an mk1 plate nor");
}

#[test]
fn jf4_nit_j1c_empty_seed_from_a_stray_comma_is_named() {
    // J1 N-c: `--seeds "WORDS,"` was "seed 2: … 0 words, and a BIP-39
    // phrase has 12, 15, 18, 21 or 24".
    let fx = Fx::new(OH);
    let words = fx.owners[0].words().expect("words").to_string();
    let seeds = format!("{words},");
    let o = run_read("verify", &fx.strings(), &["--seeds", &seeds]);
    code(&o, 2);
    has(
        &o,
        "seed 2 is empty: a stray comma? remove it, or give the seed's words",
    );
    lacks(&o, "0 words");
}

#[test]
fn jf4_nit_j1d_single_key_line_says_seat_on_a_tr_policy() {
    // J1 N-d: "key @0 alone spends now" printed beside "policy key @0 =
    // UNSPENDABLE" on a tr policy run: it means seat @0.
    let fx = Fx::new(LIANA);
    let s = seeds(&fx, &[0, 1]);
    let o = run_read("member", &fx.strings(), &["--seeds", &s]);
    code(&o, 0);
    has(
        &o,
        "key @0 alone spends now (seat @0 of the card; the policy's key numbers differ: `mr member --as policy` prints the map of policy keys)",
    );
    // A wsh card has no such map: the line is as it was.
    let wsh = Fx::new(OH);
    let s = seeds(&wsh, &[0, 1]);
    let o = run_read("member", &wsh.strings(), &["--seeds", &s]);
    code(&o, 0);
    has(&o, "key @0 alone spends now\n");
}

#[test]
fn jf4_nit_j1e_two_positional_cards_get_a_verb_neutral_next_step() {
    // J1 N-e: `export CARD1 CARD2` / `verify CARD1 CARD2` were told "decode
    // each on its own".
    let a = c13::Cr::new("wsh(pk(@0))").run();
    let b = c13::Cr::new("wsh(multi(2,@0,@1))").run();
    code(&a, 0);
    code(&b, 0);
    let mut card = c13::card_strings(&a);
    card.extend(c13::card_strings(&b));
    let o = run_read("verify", &card, &[]);
    code(&o, 2);
    has(
        &o,
        "give one card per run (`export` takes the others with `--card`)",
    );
    lacks(&o, "decode each on its own");
}

#[test]
fn jf4_nit_j1f_decode_prints_seat_origin_paths_and_rounds() {
    // J1 N-f: `decode` of a round-1 card printed no seat path or round.
    let mut c = c13::Cr::preset("owner-heir");
    c.rounds.insert(0, 1);
    c.rounds.insert(1, 1);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let o = mr(&args("decode", &card, &["--network", "testnet"]));
    code(&o, 0);
    has(
        &o,
        "seat origin paths: @0 m/270028'/1'/32' (round 1), @1 m/270028'/1'/33' (round 1)",
    );
}

#[test]
fn jf4_nit_j1g_checklist_placeholders_are_quoted() {
    // J1 N-g: the closing checklist printed `--keys RECORDS_OR_PLATES_…` and
    // `--keys THEIR_KIT_…` unquoted, while the recipe quotes its own. Spec PR
    // 41 (3): the kit's plates stay bare, the device record is quoted.
    //
    // Re-pinned for journeys r8 J4 §5 (errata E58 Part C): the record is
    // printed only where the card declares no fingerprint for a seat a
    // co-signer's or an open heir's seed fills and that holder's kit notes
    // give no value, so this run is a `--no-fingerprints` card whose
    // co-signer holds both seeds (no seat for the kit notes to give a value
    // for).
    let o = c13::Cr::preset("owner-heir")
        .roles(&["alice=creator:A,B", "bob=cosigner:A,B"])
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ])
        .run();
    code(&o, 0);
    let t = all(&o);
    assert!(t.contains("--keys \"KEY_1\" \"KEY_2\""), "{t}");
    assert!(
        t.contains("--keys THEIR_KIT_MK1_PLATES \"THEIR_DEVICE_RECORD\" THEIR_KIT_SEAT_CHECKS`"),
        "{t}"
    );
    assert!(!t.contains("--keys RECORDS_OR_PLATES"), "{t}");
    assert!(!t.contains("--keys EVERY_EXTRA_PLATE"), "{t}");
    assert!(!t.contains("THEIR_KIT_MK1_PLATES_AND_DEVICE_RECORD"), "{t}");
}

#[test]
fn jf4_nit_j1h_kits_print_an_ms_encode_line_for_the_ms1_plates() {
    // J1 N-h: kits gave `mk encode` lines for the mk1 plates and none for the
    // ms1 plates.
    let o = c13::Cr::preset("owner-heir").run();
    code(&o, 0);
    has(
        &o,
        "to mint it, run `ms encode --phrase -`, type seed A's words on its standard input and end with Ctrl-D on a line of its own (end of input, not an empty line; they are not printed here)",
    );
}

// ---- Nits: J2 -------------------------------------------------------------

#[test]
fn jf4_nit_j2f4_same_key_in_two_seats_is_named() {
    // J2 F4: `@0=` and `@1=` the same plate: "it is the path of typed @0:
    // bind it `@0=`", but @0 holds it already.
    let mut c = c13::Cr::preset("owner-heir");
    c.record_over.insert(1, c.record(0));
    let o = c.run();
    code(&o, 2);
    has(
        &o,
        "it is the same key as typed @0's: one key fills one seat; give each seat its own key",
    );
    lacks(&o, "bind it `@0=`");
}

#[test]
fn jf4_nit_j2f5_lead_is_printed_with_its_unit() {
    // J2 F5: "before your lead of 30" for `--lead 30` (days).
    let fx = Fx::new(OLDER);
    let o = run_cur(&fx, &["--lead", "400"]);
    code(&o, 0);
    has(&o, "before your lead of 400 days: use a to-deadline row");
}

/// `mr current` of `fx` at the test tip.
fn run_cur(fx: &Fx, tail: &[&str]) -> std::process::Output {
    let mut rest = vec!["--network", "testnet"];
    let tip = tip_args();
    rest.extend(tip.iter().map(String::as_str));
    rest.extend_from_slice(tail);
    mr(&args("current", &fx.strings(), &rest))
}

#[test]
fn jf4_nit_j2f6_unlisted_seed_suggests_both_roles() {
    // J2 F6: "add it … as `--role NAME=heir:E`" for a co-signer's seed.
    let e = mr_codec::Error::SeatUnlisted("E".to_owned()).to_string();
    assert!(
        e.contains(
            "as `--role NAME=heir:E` for an heir's seed, `--role NAME=cosigner:E` for a co-signer's, or `creator:E` for the creator's kit"
        ),
        "{e}"
    );
}

#[test]
fn jf4_nit_j2f7_round_hint_names_typed_and_stored() {
    // J2 F7: "a round-0 key: typed @0 is at round 1" with the template typed
    // out of order, where typed and stored seats differ.
    let mut c = c13::Cr::new(c13::OH_SWAPPED).with(&["--delta-blocks", "52560"]);
    let p0 = c.path(0);
    c.rounds.insert(0, 1);
    c.key_path.insert(0, p0);
    let o = c.run();
    code(&o, 2);
    has(
        &o,
        "a round-0 key: typed @0 (stored @1) is at round 1, whose path is",
    );
}

// ---- Nits: J3 -------------------------------------------------------------

#[test]
fn jf4_nit_j3n1_unquoted_grouped_plate_is_one_value_in_the_recipe() {
    // J3 N1: an unquoted grouped plate came back in the rerun line as 46
    // quoted pieces.
    let fx = Fx::new(OH);
    let (s0, p1) = (fx.ms1(0), fx.plate(1));
    let pieces: Vec<String> = p1.split(' ').map(|s| groups_of(s, 4, " ")).collect();
    let flat: Vec<String> = pieces
        .iter()
        .flat_map(|s| s.split(' ').map(str::to_owned))
        .collect();
    assert!(flat.len() > 10);
    let mut a = args(
        "member",
        &fx.strings(),
        &["--network", "testnet", "--epoch", "0", "--slot", "0"],
    );
    a.extend(tip_args());
    a.extend(["--seeds".to_owned(), s0, "--keys".to_owned()]);
    a.extend(flat.iter().cloned());
    a.push("--for-spend".to_owned());
    let o = mr(&a);
    code(&o, 0);
    let e = err(&o).replace("\r\n", "\n");
    let want = format!("--keys \"{}\"", flat.join(" "));
    assert!(e.contains(&want), "{e}");
}

#[test]
fn jf4_nit_j3n2_keys_file_help_is_not_a_card_placeholder() {
    // J3 N2: the `--keys-file` help read "one `@i=<card>` per line".
    let o = mr(&["verify", "--help"]);
    code(&o, 0);
    let t = out(&o);
    assert!(!t.contains("@i=<card>"), "{t}");
    assert!(t.contains("one key per line"), "{t}");
}

#[test]
fn jf4_nit_j3n3_bad_string_is_named_by_its_own_value() {
    // J3 N3: a bad string 2 typed as `--keys` value 2 was reported as
    // "`--keys` value 1: key 1, string 2 of 2".
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let s0: Vec<&str> = p0.split(' ').collect();
    let short = s0[1][..50].to_owned();
    let o = verify_keys(&[s0[0].to_owned(), short, p1]);
    code(&o, 2);
    has(&o, "`--keys` value 2: key 1, string 2 of 2");
}

// ---- Nits: J4 -------------------------------------------------------------

#[test]
fn jf4_nit_j4n1_the_seeds_seating_stem_says_what_it_means() {
    // J4 N1: "the seed's seating is `@0=seed 1`" is a dead end: no verb
    // takes it.
    let fx = Fx::new(OH).no_fingerprints();
    let wrong = seeds_arg(&[&other(0, "jf4-j4n1-wrong")]);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let o = run_read(
        "member",
        &fx.strings(),
        &["--for-spend", "--seeds", &wrong, "--keys", &p0, &p1],
    );
    has(&o, "seat 0: the seed's seating is `@0=seed 1`");
    has(
        &o,
        "(`export --try-seatings` scans it as a candidate; to sign with seed 1 here, drop plate 1)",
    );
}

#[test]
fn jf4_nit_j4n2_the_stripped_quote_hint_is_printed_once() {
    // J4 N2: a record whose path lost its `'`s got the shell hint twice.
    let fx = Fx::new(OH);
    let r = fx.record(0);
    let (fp, rest) = r.split_once('/').unwrap();
    let (path, xpub) = rest.split_once(']').unwrap();
    let bare = format!("{fp}/{}]{xpub}", path.replace('\'', ""));
    let o = verify_keys(&[bare]);
    code(&o, 2);
    let e = err(&o);
    assert_eq!(e.matches("quote each record").count(), 1, "{e}");
}

#[test]
fn jf4_nit_j4n3_a_wrong_seed_language_is_a_candidate_cause() {
    // J4 N3: a wrong `--seed-language` was diagnosed as a wrong seed or a
    // wrong passphrase only.
    let fx = Fx::new(OH);
    // Seed 1 is given in a language it is not (the card's seed, its words
    // read as Spanish): same letter, another fingerprint.
    let wrong = seeds_arg(&[&other(0, "jf4-j4n3-wrong")]);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let o = run_read(
        "verify",
        &fx.strings(),
        &[
            "--seeds",
            &wrong,
            "--seed-language",
            "1=spanish",
            "--accept-seed-language",
            "1",
            "--keys",
            &p1,
        ],
    );
    let _ = p0;
    code(&o, 1);
    has(&o, "or the wrong `--seed-language 1=…`");
}

#[test]
fn jf4_nit_j4n4_unneeded_consent_flags_are_said_to_change_nothing() {
    // J4 N4: consent flags no seat needs were accepted in silence.
    let o = c13::Cr::preset("owner-heir")
        .seeds_of(&[0, 1])
        .with(&["--accept-typed-letter", "@0", "--hot-cold-seed"])
        .run();
    code(&o, 0);
    has(
        &o,
        // Spec PR 49 (7): the warning names the reason that holds, here
        // the given seed.
        "warning: `--accept-typed-letter @0`: seat @0's letter is checked by given seed 1; the flag changes nothing",
    );
    has(
        &o,
        "warning: `--hot-cold-seed`: no seed sits both at a seat that alone spends within the short-delay threshold and in a multi-key quorum; the flag changes nothing",
    );
}

// ---- Nits: J7 -------------------------------------------------------------

const THREE_OF_FIVE_HEIRS: &str =
    "wsh(or_d(multi(3,@0,@1,@2,@3,@4),and_v(v:multi(2,@5,@6),after(1260000))))";

#[test]
fn jf4_nit_j7n1_a_duplicate_chunk_has_a_next_step() {
    // J7 N-1: "chunk index 1 appears twice in the set", with no next step.
    let fx = Fx::new(THREE_OF_FIVE_HEIRS);
    let s = fx.strings();
    assert!(s.len() >= 2, "{s:?}");
    let last = s.len() - 1;
    let mut a = vec![
        "decode".to_owned(),
        "--network".to_owned(),
        "testnet".to_owned(),
    ];
    a.extend(s.iter().cloned());
    a.push(s[last].clone());
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        &format!(
            "chunk {last} is given twice: give each of the card's chunks once (chunks are numbered from 0)"
        ),
    );
    lacks(&o, "appears twice in the set");
}

#[test]
fn jf4_nit_j7n2_a_history_run_does_not_advise_history() {
    // J7 N-2: "run `--history` as well" on a `--history` run.
    let fx = Fx::new(OH);
    let mut a = heir_args(&fx);
    let plain = export_at(&fx, &a);
    code(&plain, 0);
    has(&plain, "run `--history` as well for: ");
    a.push("--history".to_owned());
    let o = export_at(&fx, &a);
    code(&o, 0);
    lacks(&o, "run `--history` as well");
}

#[test]
fn jf4_nit_j7n3_export_candidate_warning_has_a_next_step() {
    // J7 N-3: export's candidate warning for a seed of the seat's letter with
    // another fingerprint ended "(`export` takes no passphrase)".
    let fx = Fx::new(MULTI);
    let p = plates(&fx);
    let c1 = mr_codec::corpus_m10a::SeedSpec::tag(2, "c1");
    let s = seeds_of(&[&c1]);
    let o = export(
        &fx,
        &[
            "--epochs",
            "0..0",
            "--seeds",
            &s,
            "--keys",
            &p[0],
            &p[1],
            "--no-child-discovery",
        ],
    );
    // Spec section 18 item 5 (architect P3 ruling): the card declares seat
    // @2's fingerprint, so `export` refuses with item 4's text, whose next
    // step is the plate with `--keys`.
    code(&o, 1);
    has(
        &o,
        "or give seat @2's mk1 plate with `--keys` (kits that do not hold seat @2's seed hold its mk1 plate;",
    );
    lacks(&o, "(`export` takes no passphrase)");
}

#[test]
fn jf4_nit_j7n4_an_ms1_with_a_character_missing_is_named() {
    // J7 N-4: an ms1 plate with a character left out gave ms-codec's raw
    // "string length 74 outside v0.1 set [50, 56, 62, 69, 75]" (ms-codec 0.12.1
    // words it "outside allowed lengths").
    let fx = Fx::new(OH);
    let ms = fx.ms1(0);
    let bad = format!("{}{}", &ms[..40], &ms[41..]);
    let o = run_read("verify", &fx.strings(), &["--seeds", &bad]);
    code(&o, 2);
    // Item T: the `ms repair` line, run as printed, refuses this plate (a
    // character left out: ms-cli exit 2, nothing on stdout) and corrects a
    // substituted character of the same plate (exit 20).
    let e = err(&o);
    let mut sub: Vec<char> = ms.chars().collect();
    sub[20] = if sub[20] == 'q' { 'p' } else { 'q' };
    let sub: String = sub.into_iter().collect();
    for (plate, want) in [(bad.as_str(), 2), (sub.as_str(), 20)] {
        let (cmd, run) = crate::jf8_pr64::ms_repair_as_printed(&e, plate);
        if let Some((rc, out, se)) = run {
            assert_eq!(rc, want, "`{cmd}` as printed: {se}");
            assert_eq!(out.lines().any(|l| l == ms), want == 20, "{out}");
        }
        assert_eq!(cmd, "ms repair --ms1 -");
    }
    has(
        &o,
        &format!(
            "the ms1 plate has {} characters, and no ms1 plate has that many: a character is left out or added; count its characters against the engraving (`ms repair --ms1 -` corrects substituted characters only; after entering the ms1 string press Enter, then ctrl+d, or ctrl+z then Enter on Windows)",
            bad.len()
        ),
    );
    lacks(&o, "outside allowed lengths");
}

#[test]
fn jf4_nit_j7n5_an_mk1_card_argument_reads_in_order() {
    // J7 N-5: "a card argument is an mk1 string: keys go in --keys (not
    // echoed), not an mr1 string; a card is its mr1 strings" read garbled.
    let fx = Fx::new(OH);
    let p = fx.plate(0);
    let first = p.split(' ').next().unwrap().to_owned();
    let s = fx.ms1(1);
    let o = mr(&[
        "verify",
        "--network",
        "testnet",
        first.as_str(),
        "--seeds",
        &s,
    ]);
    code(&o, 2);
    has(
        &o,
        "a card argument is an mk1 string (not echoed), not an mr1 string: keys go in --keys; a card is its mr1 strings",
    );
}

// ---- Minors review fold r1 (agent-reports/whole-diff-mr-JF4-minors-r1.md) ---

/// The command a printed line offers after `marker`: the text up to the
/// next backtick.
fn command_after(line: &str, marker: &str) -> String {
    let line = crate::seeds_stdin::old_form(line);
    let rest = line
        .split(marker)
        .nth(1)
        .unwrap_or_else(|| panic!("no {marker:?} in {line}"));
    rest.split('`').next().unwrap().to_owned()
}

/// A printed command with its capital placeholders replaced: each word
/// (after the shell reads it) that is a key of `fill` becomes the values,
/// one argument each.
fn fill_words(cmd: &str, fill: &[(&str, Vec<String>)]) -> Vec<String> {
    let mut out = Vec::new();
    for w in shell_words(cmd) {
        match fill.iter().find(|(k, _)| *k == w) {
            Some((_, v)) => out.extend(v.iter().cloned()),
            None => out.push(w),
        }
    }
    out.remove(0); // the program name
    out
}

#[test]
fn jf4_r1_m1_damaged_chunk_of_a_positional_card_reports_the_checksum() {
    // Review M1: a damaged string among the strings of a positional chunked
    // md1 card was reported as "holds strings of 2 md1 cards ...
    // --witness-md1" (md1_card_count counted the string that does not
    // decode as a card of its own); it is the reader's checksum error.
    let (a, strings) = upgrade_with_split_witness();
    assert!(strings.len() > 1, "the keyed md1 is chunked");
    let mut bad: Vec<char> = strings[1].chars().collect();
    let n = bad.len() - 3;
    bad[n] = if bad[n] == 'q' { 'p' } else { 'q' };
    let bad: String = bad.into_iter().collect();
    let k = a.iter().position(|x| x == "--network").unwrap();
    let mut b = vec!["upgrade".to_owned(), strings[0].clone(), bad];
    b.extend(a[k..].iter().cloned());
    let o = mr(&b);
    code(&o, 2);
    lacks(&o, "holds strings of");
    lacks(&o, "--witness-md1");
    has(&o, "checksum");
}

/// Replaces the placeholders of a printed `mr export` command of a compromised
/// card's cheap hot wallet and runs it.
fn run_printed_cheap_hot_export(line: &str, card: &[String], child: &str) -> std::process::Output {
    let cmd = command_after(line, "see what it holds with `");
    assert!(cmd.starts_with("mr export MR1_CARD "), "{cmd}");
    // Spec PR 43 (journeys r5 R5-6): the network and tip are filled in;
    // the lost child's own words stand for HOT_CHILD_WORDS.
    let fill = [
        ("MR1_CARD", card.to_vec()),
        ("HOT_CHILD_WORDS", vec![child.to_owned()]),
    ];
    let words = fill_words(&cmd, &fill);
    for w in &words {
        assert!(
            !w.chars().any(|c| c.is_ascii_uppercase())
                || w.starts_with("0:")
                || w.starts_with("1="),
            "unreplaced capitals {w:?} in {cmd}"
        );
    }
    mr(&words)
}

#[test]
fn jf4_r1_m2_create_compromised_cheap_hot_command_runs_as_printed() {
    // Review M2 (R4-18): `mr export MR1_CARD --next 0:A/24/0:86:0` failed
    // ("export needs the keys"): the command names the network, the seed
    // and the tip too.
    let dev = "Alice's phone\n";
    let o = oh_hot_run(0).with(&["--first-hot-child", "A"]).run_in(dev);
    c13::ok(&o);
    let id = c13::line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    let card = c13::card_strings(&o);
    let o = oh_hot_run(1)
        .with(&["--sibling", &card.join(" "), "--compromised", &id])
        .run_in(dev);
    c13::ok(&o);
    let l = c13::line_starting(
        &o,
        &format!("set {id} is compromised: move every funded member"),
    );
    let cmd = command_after(&l, "see what it holds with `");
    assert!(cmd.contains(" --network testnet "), "{cmd}");
    assert!(
        cmd.contains(" --seeds \"HOT_CHILD_WORDS\" --child 1=A/24/0 "),
        "{cmd}"
    );
    assert!(cmd.ends_with(" --next 0:A/24/0:86:0"), "{cmd}");
    let child = mr_codec::corpus_m10a::SeedSpec::child(0, c13::TAG, 24, 0)
        .words()
        .unwrap();
    let r = run_printed_cheap_hot_export(&l, &card, &child);
    code(&r, 0);
    has(&r, "entry A/24/0:86:0");
}

#[test]
fn jf4_r1_m2_for_spend_compromised_cheap_hot_command_runs_as_printed() {
    // Review M2: the runbook's cheap hot wallet line names the same
    // runnable command.
    let fx = hot_fx();
    let s = seeds(&fx, &[0, 1, 2]);
    let o = for_spend(&fx, &["--seeds", &s, "--compromised"]);
    code(&o, 0);
    let l = err_or_out_line(
        &o,
        "the cheap hot wallet A/24/0:86:0: the thief can drain it at once",
    );
    let child = fx.owners[3].words().unwrap();
    let r = run_printed_cheap_hot_export(&l, &fx.strings(), &child);
    code(&r, 0);
    has(&r, "entry A/24/0:86:0");
}

/// The line of the run's output that holds `needle`.
fn err_or_out_line(o: &std::process::Output, needle: &str) -> String {
    all(o)
        .replace("\r\n", "\n")
        .lines()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no line with {needle:?}:\n{}", all(o)))
        .to_owned()
}

#[test]
fn jf4_r1_m3_checklist_keys_placeholders_stand_for_one_value_each() {
    // Review M3: the checklist's `--keys "RECORDS_OR_PLATES_FOR_EVERY_SEAT"`
    // asked for several keys inside one pair of quotes, which R4-4 refuses;
    // `EVERY_EXTRA_PLATE` was left unquoted. Each key is one quoted value,
    // and the printed command runs once they are filled in.
    let c = c13::Cr::preset("owner-heir");
    let o = c.run();
    code(&o, 0);
    let t = all(&o);
    assert!(!t.contains("RECORDS_OR_PLATES_FOR_EVERY_SEAT"), "{t}");
    let l = err_or_out_line(
        &o,
        "this set is unrecoverable until this card is engraved and",
    );
    assert!(
        l.contains("--keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, SEEDS_YOU_HOLD) passes, MR1_CARD being this card's strings, SEEDS_YOU_HOLD every seed your role lists, one seed per line (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds), and KEY_1, KEY_2 and so on the record or plate of each seat, one quoted value each"),
        "{l}"
    );
    let cmd = command_after(&l, "engraved and `");
    let id = c13::line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    assert!(cmd.contains(&format!("--set-id {id} ")), "{cmd}");
    let seeds = seeds_arg(&[&c.owners[0], &c.owners[1]]);
    let fill = [
        ("MR1_CARD", c13::card_strings(&o)),
        ("SEEDS_YOU_HOLD", vec![seeds]),
        ("KEY_1", vec![c.record(0)]),
        ("KEY_2", vec![c.record(1)]),
    ];
    let words = fill_words(&cmd, &fill);
    let r = mr(&words);
    code(&r, 0);
}

#[test]
fn jf4_r1_m3_extra_plate_placeholder_is_quoted_one_value_each() {
    // Review M3: `--keys EVERY_EXTRA_PLATE` is quoted like the others, one
    // value per extra plate.
    let u = mr_codec::guard::Unengraved {
        set_id: "a1b2c3d4".into(),
        digest: "d1d2d3d4".into(),
        extra_plate_seeds: vec!['A'],
        non_english: Vec::new(),
        replaces_set: false,
        network: Network::Testnet,
        passphrase_seeds: Vec::new(),
        closed_heirs: false,
        sealed_heir: false,
        executor_heir: false,
        untied_possible: false,
        device_record: true,
        keys_may_be_empty: false,
        zero_seats: Vec::new(),
        root: false,
        new_roles: false,
        seedless_creator: false,
        // A one-seed card (W-14 stage 2, MD-3 (b)): the item leaves `--seeds`
        // and its value out.
        one_seed_card: true,
    };
    let l = mr_codec::guard::unengraved_lines(&u).join("\n");
    assert!(!l.contains("--keys EVERY_EXTRA_PLATE"), "{l}");
    assert!(
        l.contains("run `mr verify MR1_CARD --network testnet --keys \"EXTRA_PLATE_1\" \"EXTRA_PLATE_2\"` before storing them (EXTRA_PLATE_1, EXTRA_PLATE_2 and so on: one quoted value for each extra plate)"),
        "{l}"
    );
}

#[test]
fn jf4_r1_m4_card_as_the_only_seeds_value_with_no_card_is_named() {
    // Review M4 (R4-8a): `mr verify --network testnet --seeds MR1CARD` with no
    // other card was clap's "the following required arguments were not
    // provided: <mr1>"; the card is named as a card given in a flag. The exit
    // code is the parser's (2).
    let fx = Fx::new(OH);
    let card = fx.strings();
    for flag in ["--seeds", "--keys"] {
        let mut a = vec![
            "verify".to_owned(),
            "--network".to_owned(),
            "testnet".to_owned(),
            flag.to_owned(),
        ];
        a.extend(card.iter().cloned());
        let o = mr(&a);
        let e = err(&o);
        assert_eq!(o.status.code(), Some(64), "{flag}: {e}");
        assert!(
            e.contains(&format!(
                "no card was given: the value of `{flag}` is an mr1 or md1 card string (not echoed), and a card is the verb's own argument, not a value of a flag: give it before the flags, or after them with another value"
            )),
            "{flag}: {e}"
        );
        assert!(
            !e.contains("required arguments were not provided"),
            "{flag}: {e}"
        );
    }
}

#[test]
fn jf4_r1_m5_hot_child_ms1_plate_line_names_the_child() {
    // Review M5: "type seed K's words" on the hot child's ms1 plate: K is
    // the child's own letter, and no seed K is among the user's seeds.
    let o = c13::Cr::new(
        "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1300000)),and_v(v:pk(@2),after(1260000))}})",
    )
    .with(&["--delta-blocks", "52560"])
    .roles(&["alice=creator:A", "bob=heir:C,hot", "carol=helper"])
    .hot_seat(1)
    .seeds_of(&[0, 2])
    .with(&["--hot", "@1", "--hot-child", "A:24", "--first-hot-child", "A"])
    .run_in("Alice's phone\n");
    c13::ok(&o);
    let t = all(&o);
    let label = err_or_out_line(&o, "ms1 plate of hot child ");
    let child = label
        .split("ms1 plate of hot child ")
        .nth(1)
        .and_then(|r| r.split(" of seed A").next())
        .unwrap()
        .to_owned();
    let k = label
        .split("engrave letter ")
        .nth(1)
        .and_then(|r| r.chars().next())
        .unwrap();
    let want = format!(
        "kit bob, ms1 plate of hot child {child} of seed A: to mint it, run `ms encode --phrase -`, type the hot child's words (child {child} of seed A, letter {k}) on its standard input and end with Ctrl-D on a line of its own (end of input, not an empty line; they are printed on stderr with the hot-child line, not here)"
    );
    assert!(t.contains(&want), "{t}");
    assert!(!t.contains(&format!("type seed {k}'s words")), "{t}");
    // A plate of a seed keeps the seed's line.
    assert!(
        t.contains("ms1 plate of seed A: to mint it, run `ms encode --phrase -`, type seed A's words on its standard input and end with Ctrl-D on a line of its own (end of input, not an empty line; they are not printed here)"),
        "{t}"
    );
}

#[test]
fn jf4_r1_m6_comma_inside_a_space_grouped_plate_splits() {
    // Review M6 (R4-6d): `mk1q pef8 ... xxxx,mk1q pef8 ...` (strings in
    // groups, joined by a separator inside the last group) was "invalid HRP".
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let s0: Vec<&str> = p0.split(' ').collect();
    let (g0, g1) = (groups_of(s0[0], 5, " "), groups_of(s0[1], 5, " "));
    for sep in [",", "-", ", ", " ,", " - "] {
        let joined = format!("{g0}{sep}{g1}");
        let o = verify_keys(&[joined.clone(), p1.clone()]);
        assert_eq!(o.status.code(), Some(0), "{sep:?}: {}", err(&o));
    }
}

#[test]
fn jf4_r1_n1_long_spend_line_advice_cannot_be_run_blindly() {
    // Review N1: `grep '^mr member ' FILE > spend.sh` collected every spend
    // line, capitals unreplaced, into one script.
    let long = mr_codec::export::spend_header("[card 01a0adbd]", "", 4_096, false);
    assert!(!long.contains("grep"), "{long}");
    assert!(!long.contains("> spend.sh"), "{long}");
    assert!(
        long.contains("do not paste it (dash cuts a pasted line at 4,095 bytes): copy this one command line, not the whole file, into a script file with an editor, fill in its capitals, and only then run `sh spend.sh` or `fish spend.sh`"),
        "{long}"
    );
}

#[test]
fn jf4_r1_n2_surplus_fingerprintless_plate_is_surplus_not_remint() {
    // Review N2 (R4-10): a plate with no origin fingerprint beside plates
    // that already seat every seat at its path is surplus; "re-mint it with
    // `mk encode --origin-fingerprint`" is wrong there.
    let fx = shared_fx();
    let extra = fx.plate_of(0, &other(9, "zz"), false, None);
    for verb in ["verify", "member", "address"] {
        let o = run_read(
            verb,
            &fx.strings(),
            &["--keys", &fx.plate(0), &fx.plate(1), &fx.plate(2), &extra],
        );
        code(&o, 1);
        has(&o, "surplus plate");
        lacks(&o, "re-mint it");
    }
}

// ---- Minors review fold r2 (agent-reports/whole-diff-mr-JF4-minors-r2.md) ----

#[test]
fn jf4_r2_ma_card_as_the_only_value_in_equals_spelling_is_named() {
    // Review M-a: `--seeds=MR1CARD` / `--keys=MR1CARD` (the `=` spelling of
    // M4's case) was clap's "required arguments were not provided"; it gets
    // the same by-name refusal as the space form, for every verb that takes
    // a card, exit 2, the card never echoed.
    let fx = Fx::new(OH);
    let card = fx.strings();
    for verb in ["verify", "member", "address", "export"] {
        for flag in ["--seeds", "--keys"] {
            let mut a = vec![
                verb.to_owned(),
                "--network".to_owned(),
                "testnet".to_owned(),
                format!("{flag}={}", card[0]),
            ];
            a.extend(card[1..].iter().cloned());
            // Run as typed (no `--seeds -` conversion): the card check
            // comes before the seeds' own refusal (errata E92).
            let o = crate::seeds_stdin::run_raw(&a, "");
            let e = err(&o);
            assert_eq!(o.status.code(), Some(64), "{verb} {flag}=: {e}");
            assert!(
                e.contains(&format!(
                    "no card was given: the value of `{flag}` is an mr1 or md1 card string (not echoed), and a card is the verb's own argument, not a value of a flag: give it before the flags, or after them with another value"
                )),
                "{verb} {flag}=: {e}"
            );
            assert!(
                !e.contains("required arguments were not provided"),
                "{verb} {flag}=: {e}"
            );
            for s in &card {
                assert!(!e.contains(s.as_str()), "{verb} {flag}=: card echoed: {e}");
            }
        }
    }
}

#[test]
fn jf4_r2_mb_damaged_string_after_a_single_string_md1_reports_the_checksum() {
    // Review M-b: a damaged string after a single-string md1 card counted
    // for nothing (M1) and `read_md1` then said "several strings that are
    // not one chunk set", hiding the checksum error.
    let u = m13b_common::Up::new(OH);
    let md1 = u.md1();
    assert_eq!(md1.len(), 1, "the OH md1 card is one string");
    let mut bad: Vec<char> = md1[0].chars().collect();
    let n = bad.len() - 3;
    bad[n] = if bad[n] == 'q' { 'p' } else { 'q' };
    let bad: String = bad.into_iter().collect();
    let a = u.args();
    let k = a.iter().position(|x| x == "--network").unwrap();
    let mut b = vec!["upgrade".to_owned(), md1[0].clone(), bad];
    b.extend(a[k..].iter().cloned());
    let o = mr(&b);
    code(&o, 2);
    lacks(&o, "several strings that are not one chunk set");
    has(&o, "checksum");
}

#[test]
fn jf4_r2_nb_ms1_piece_inside_an_mk1_string_is_named_not_appended() {
    // Review N-b: `ms1abc,mk1def` after an mk1 string appended `ms1abc` to
    // the plate before it (a confusing decode error); the ms1 piece stands
    // on its own, as it does when separated by a space, and is named.
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let s0: Vec<&str> = p0.split(' ').collect();
    let apart = verify_keys(&[format!("{} ms1qqqqqqqq {}", s0[0], s0[1]), p1.clone()]);
    let joined = verify_keys(&[format!("{} ms1qqqqqqqq,{}", s0[0], s0[1]), p1.clone()]);
    let (ea, ej) = (err(&apart), err(&joined));
    assert_eq!(apart.status.code(), joined.status.code(), "{ea} / {ej}");
    assert_eq!(ea, ej, "the ms1 piece reads the same joined or apart");
    assert!(!ej.contains("ms1qqqqqqqq"), "{ej}");
}

/// Spec section 18 item 6's warning (architect P3 ruling).
const W6: &str = "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each";

#[test]
fn jf4_3_tie_mismatch_lists_every_plate() {
    // Plates AT a seat's path that name another wallet: `verify` refuses,
    // names each of them, and advises no new plate.
    let t = two_cards();
    let odd = |i: usize| {
        let (fp, x) = (
            t.c.record(i as u32)[1..9].to_owned(),
            record_xpub(&t.c.record(i as u32)),
        );
        let path: bitcoin::bip32::DerivationPath = t.c.path(i as u32).parse().expect("path");
        let kc = mk_codec::KeyCard::new(
            vec![[1, 2, 3, i as u8]],
            Some(fp.parse().expect("fp")),
            path,
            x,
        );
        mk_codec::encode(&kc).expect("mk1").join(" ")
    };
    let o = run_read("verify", &t.card, &["--keys", &odd(0), &odd(1)]);
    code(&o, 1);
    has(
        &o,
        "no plate names it: plate 1 names 01020300; plate 2 names 01020301. Do not make a plate again",
    );
    lacks(&o, "re-mint");
}
