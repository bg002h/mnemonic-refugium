//! Spec fold "Seat advice simplified" (spec PR 72, merge `aed8ff0e`; §4
//! status entry and its Build impact (1) to (7); §5c *If a seat's key is in
//! doubt*): the build's rows. Each test is one TRACE row; the function name
//! is the row's name.
//!
//! Every printed command a row's text gives is run: <the md route> of the
//! two kept texts (Build impact (5a), (5b)) through a shell (`sh -c`, and
//! bash, zsh and fish where present) with md-cli 0.20.3 when one is found
//! (`MR_TEST_MD_BIN`, else `/scratch/cache/ci-tools/bin/md`), and always in
//! process ([`md_encode_in_process`]); the procedure `mr --help` prints is
//! followed with the holders' exports, its `md` commands run the same way.
//! Every seed is a public test seed; no test prints a seed word.

use crate::jf8_e_pr69;
use crate::jf8_f_pr70;
use crate::jf8_pr64;
use crate::m11_common;
use crate::m12_common;
use crate::m13b_common;

use std::process::Output;
use std::str::FromStr;

use bitcoin::bip32::{Fingerprint, Xpub};
use jf8_e_pr69::{args_with_md1, full, text};
use m11_common::*;
use m13b_common::{Paths, Up};
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

/// `deadbeef`.
const DEAD: [u8; 4] = [0xde, 0xad, 0xbe, 0xef];

/// The md-cli binary, when one is present.
fn md_bin() -> Option<std::path::PathBuf> {
    jf8_pr64::tool_bin("MR_TEST_MD_BIN", "/scratch/cache/ci-tools/bin/md", "md-cli")
}

/// The shells a printed command is run under where md-cli is present: `sh`
/// and, where installed, bash, zsh and fish, each with its flags (no rc
/// files; spec §7 *Input and output*: printed commands run in each).
/// `MR_REQUIRE_SHELLS` (comma-separated, as `jf_items.rs` reads it) names
/// shells that must be installed: a missing one fails the row, never a
/// silent skip.
fn shells() -> Vec<(&'static str, &'static [&'static str])> {
    const ALL: [(&str, &[&str]); 4] = [
        ("sh", &[]),
        ("bash", &["--norc", "--noprofile"]),
        ("zsh", &["-f"]),
        ("fish", &["--no-config"]),
    ];
    let installed = |sh: &str| {
        ["/usr/bin", "/bin"]
            .iter()
            .any(|d| std::path::Path::new(&format!("{d}/{sh}")).is_file())
    };
    let required = std::env::var("MR_REQUIRE_SHELLS").unwrap_or_default();
    for r in required.split(',').map(str::trim).filter(|r| !r.is_empty()) {
        assert!(
            ALL.iter().any(|(sh, _)| *sh == r) && installed(r),
            "MR_REQUIRE_SHELLS names {r:?}, which is not installed or no shell of the row"
        );
    }
    let v: Vec<_> = ALL.into_iter().filter(|(sh, _)| installed(sh)).collect();
    assert_eq!(v.first().map(|s| s.0), Some("sh"), "sh is installed");
    v
}

/// Runs `cmd` under `shell flags -c` with `bin`'s folder first on PATH.
fn run_in_shell(
    shell: &str,
    flags: &[&str],
    bin: &std::path::Path,
    cmd: &str,
) -> (i32, String, String) {
    let dir = bin.parent().expect("dir").to_owned();
    let path = format!(
        "{}:{}",
        dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let o = std::process::Command::new(shell)
        .args(flags)
        .args(["-c", cmd])
        .env("PATH", path)
        .output()
        .expect("run the shell");
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// md's network word for `n`.
fn md_net(n: Network) -> &'static str {
    match n {
        Network::Main => "mainnet",
        Network::Testnet => "testnet",
        Network::Signet => "signet",
        Network::Regtest => "regtest",
    }
}

/// What md-cli 0.20.3's `md inspect <strings>` prints for the two lines the
/// md route reads, computed in-process: the `template:` line's value and
/// each seat's `origins:` entry as printed (`m/48'/1'/0'/2'` or
/// `[bb5fc9ca/48'/1'/1'/2']`). Where md-cli is present it is run too, and
/// the two must agree.
pub fn md_inspect_in_process(strings: &[String]) -> (String, Vec<String>) {
    let refs: Vec<&str> = strings.iter().map(String::as_str).collect();
    let d = if refs.len() == 1 {
        md_codec::decode_md1_string(refs[0])
    } else {
        md_codec::reassemble(&refs)
    }
    .expect("md1");
    let template = md_codec::render::descriptor_to_template(&d).expect("template");
    let origins: Vec<String> = md_codec::canonicalize::expand_per_at_n(&d)
        .expect("origins")
        .iter()
        .map(|e| {
            let mut path = String::new();
            for c in &e.origin_path.components {
                path.push('/');
                path.push_str(&c.value.to_string());
                if c.hardened {
                    path.push('\'');
                }
            }
            match e.fingerprint {
                Some(fp) => format!("[{}{path}]", Fingerprint::from(fp)),
                None => format!("m{path}"),
            }
        })
        .collect();
    if let Some(bin) = md_bin() {
        let cmd = format!("md inspect {}", strings.join(" "));
        let (rc, stdout, stderr) = jf8_pr64::run_tool(&bin, &cmd);
        assert_eq!(rc, 0, "md inspect: {stderr}");
        let t = stdout.replace("\r\n", "\n");
        let line = t
            .lines()
            .find_map(|l| l.strip_prefix("template: "))
            .expect("template line");
        assert_eq!(line, template, "md-cli and md-codec differ on the template");
        let got: Vec<String> = t
            .lines()
            .skip_while(|l| *l != "origins:")
            .skip(1)
            .take_while(|l| l.starts_with("  @"))
            .map(|l| l.split_once(": ").expect("entry").1.to_owned())
            .collect();
        assert_eq!(got, origins, "md-cli and md-codec differ on the origins");
    }
    (template, origins)
}

/// The md route's TEMPLATE from `md inspect`'s print, as the refusal says:
/// each `@i` followed by seat @i's origin path as its `origins:` line
/// prints it, without the `m/` and without a bracketed fingerprint.
pub fn route_template(template: &str, origins: &[String]) -> String {
    let mut t = template.to_owned();
    for (i, o) in origins.iter().enumerate().rev() {
        let path = match o.strip_prefix('[') {
            Some(r) => {
                let r = r.strip_suffix(']').expect("]");
                r.split_once('/')
                    .map(|(_, p)| p.to_owned())
                    .unwrap_or_default()
            }
            None => o.trim_start_matches("m/").to_owned(),
        };
        t = t.replace(&format!("@{i}/<0;1>/*"), &format!("@{i}/{path}/<0;1>/*"));
    }
    t
}

/// What md-cli 0.20.3 prints on stdout for a printed `md encode "TEMPLATE"
/// --key @i=XPUB … --fingerprint @i=FP … --network N` command, computed
/// in-process (BRIEF 15 item 1): the md1 strings. The whole line is split
/// as `sh` splits it ([`jf8_pr64::sh_words`], which refuses an unquoted
/// `<`, `;`, `*` or `'`), and every word parsed as md's clap parser takes
/// it: one TEMPLATE, `--key @i=X` and `--fingerprint @i=H` (repeatable, one
/// per seat), `--network` once. TEMPLATE's every `@i` must carry its origin
/// path and `/<0;1>/*`; a key must be of the network's kind (`xpub` for
/// mainnet, `tpub` otherwise), and an origin path of the other network's coin
/// type is refused, as md-cli 0.27.0 refuses it, unless the line gives
/// `--accept-coin-type-mismatch`. Any other word is an error, never ignored.
/// Not modelled: md's other flags and template forms.
pub fn md_encode_in_process(cmd: &str) -> Result<Vec<String>, String> {
    use md_codec::{OriginPath, PathComponent, PathDecl, PathDeclPaths};
    let w = jf8_pr64::sh_words(cmd)?;
    let [md, verb, rest @ ..] = w.as_slice() else {
        return Err(format!("not an md command: {cmd}"));
    };
    if md != "md" || verb != "encode" {
        return Err(format!("only `md encode` is modelled: {cmd}"));
    }
    let mut template: Option<String> = None;
    let mut keys: Vec<(u8, String)> = Vec::new();
    let mut fps: Vec<(u8, String)> = Vec::new();
    let mut network: Option<Network> = None;
    let mut accept_coin = false;
    let mut it = rest.iter();
    let slot = |v: &str, flag: &str| -> Result<(u8, String), String> {
        let (l, r) = v
            .split_once('=')
            .ok_or_else(|| format!("{flag} {v}: no `=`: {cmd}"))?;
        let i: u8 = l
            .strip_prefix('@')
            .ok_or_else(|| format!("{flag} {v}: no `@`: {cmd}"))?
            .parse()
            .map_err(|_| format!("{flag} {v}: slot: {cmd}"))?;
        Ok((i, r.to_owned()))
    };
    while let Some(t) = it.next() {
        let mut value = || -> Result<String, String> {
            it.next()
                .filter(|v| !v.starts_with("--"))
                .cloned()
                .ok_or_else(|| format!("{t} takes a value: {cmd}"))
        };
        match t.as_str() {
            "--key" => keys.push(slot(&value()?, t)?),
            "--fingerprint" => fps.push(slot(&value()?, t)?),
            "--network" => {
                if network.is_some() {
                    return Err(format!("--network given twice: {cmd}"));
                }
                network = Some(match value()?.as_str() {
                    "mainnet" => Network::Main,
                    "testnet" => Network::Testnet,
                    "signet" => Network::Signet,
                    "regtest" => Network::Regtest,
                    n => return Err(format!("--network {n} is not md's: {cmd}")),
                });
            }
            "--accept-coin-type-mismatch" => accept_coin = true,
            f if f.starts_with('-') => return Err(format!("`{f}` is not modelled: {cmd}")),
            p => {
                if template.is_some() {
                    return Err(format!("a second TEMPLATE `{p}`: {cmd}"));
                }
                template = Some(p.to_owned());
            }
        }
    }
    let network = network.unwrap_or(Network::Main);
    let template = template.ok_or_else(|| format!("no TEMPLATE: {cmd}"))?;
    // Each `@i/<origin>/<0;1>/*`, its origin read and the key written bare.
    let mut bare = String::new();
    let mut origins: Vec<(u8, OriginPath)> = Vec::new();
    let mut rest_t = template.as_str();
    while let Some(at) = rest_t.find('@') {
        bare.push_str(&rest_t[..=at]);
        let after = &rest_t[at + 1..];
        let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
        let i: u8 = digits
            .parse()
            .map_err(|_| format!("`@` with no index: {cmd}"))?;
        bare.push_str(&digits);
        let tail = &after[digits.len()..];
        let tail = tail
            .strip_prefix('/')
            .ok_or_else(|| format!("@{i} carries no origin path: {cmd}"))?;
        let end = tail
            .find("/<0;1>/*")
            .ok_or_else(|| format!("@{i} has no `/<0;1>/*`: {cmd}"))?;
        let path = &tail[..end];
        let components = path
            .split('/')
            .map(|c| {
                let (v, h) = match c.strip_suffix('\'').or_else(|| c.strip_suffix('h')) {
                    Some(v) => (v, true),
                    None => (c, false),
                };
                v.parse::<u32>()
                    .map(|value| PathComponent { hardened: h, value })
                    .map_err(|_| format!("@{i}: origin `{path}`: {cmd}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(c) = components.get(1) {
            if c.hardened && c.value <= 1 && c.value != network.coin_type() && !accept_coin {
                return Err(format!(
                    "@{i}'s path {path} carries the other network's coin type, which md refuses without --accept-coin-type-mismatch: {cmd}"
                ));
            }
        }
        origins.push((i, OriginPath { components }));
        rest_t = &tail[end + "/<0;1>/*".len()..];
    }
    bare.push_str(rest_t);
    if bare.contains('[') || bare.contains("m/") {
        return Err(format!(
            "a bracketed or `m/` origin is not md's template form: {cmd}"
        ));
    }
    let raw = std::panic::catch_unwind(|| mr_codec::corpus_m6::raw_keyless(&bare))
        .map_err(|_| format!("TEMPLATE does not parse: {cmd}"))?;
    let n = raw.n;
    origins.sort_by_key(|(i, _)| *i);
    if origins.len() != usize::from(n)
        || origins
            .iter()
            .enumerate()
            .any(|(k, (i, _))| usize::from(*i) != k)
    {
        return Err(format!(
            "TEMPLATE's placeholders are not @0 … @{}: {cmd}",
            n - 1
        ));
    }
    let paths: Vec<OriginPath> = origins.into_iter().map(|(_, p)| p).collect();
    let decl = if paths.iter().all(|p| *p == paths[0]) {
        PathDecl {
            n,
            paths: PathDeclPaths::Shared(paths[0].clone()),
        }
    } else {
        PathDecl {
            n,
            paths: PathDeclPaths::Divergent(paths),
        }
    };
    let mut d = mr_codec::corpus_m6::with_decl(&raw, decl);
    let mut tlv_fps: Vec<(u8, [u8; 4])> = Vec::new();
    for (i, h) in &fps {
        if *i >= n {
            return Err(format!("--fingerprint @{i}: no such placeholder: {cmd}"));
        }
        if tlv_fps.iter().any(|(j, _)| j == i) {
            return Err(format!("--fingerprint @{i} given twice: {cmd}"));
        }
        let f = Fingerprint::from_str(h).map_err(|_| format!("--fingerprint @{i}={h}: {cmd}"))?;
        tlv_fps.push((*i, f.to_bytes()));
    }
    tlv_fps.sort_by_key(|(i, _)| *i);
    if !tlv_fps.is_empty() {
        d.tlv.fingerprints = Some(tlv_fps);
    }
    let mut pks: Vec<(u8, [u8; 65])> = Vec::new();
    for (i, x) in &keys {
        if *i >= n {
            return Err(format!("--key @{i}: no such placeholder: {cmd}"));
        }
        if pks.iter().any(|(j, _)| j == i) {
            return Err(format!("--key @{i} given twice: {cmd}"));
        }
        let want = if network == Network::Main {
            "xpub"
        } else {
            "tpub"
        };
        if !x.starts_with(want) {
            return Err(format!("--key @{i}: not a {want} for {network}: {cmd}"));
        }
        let x = Xpub::from_str(x).map_err(|e| format!("--key @{i}: {e}: {cmd}"))?;
        let mut b = [0u8; 65];
        b[..32].copy_from_slice(x.chain_code.as_ref());
        b[32..].copy_from_slice(&x.public_key.serialize());
        pks.push((*i, b));
    }
    pks.sort_by_key(|(i, _)| *i);
    if !pks.is_empty() {
        d.tlv.pubkeys = Some(pks);
    }
    Ok(mr_codec::card::md1_card(&d)
        .map_err(|e| e.to_string())?
        .strings)
}

/// Runs a printed `md encode` line as printed (filled in): under md-cli
/// through every shell of [`shells`] when md-cli is present, and always
/// in-process ([`md_encode_in_process`]); where both run their md1 strings
/// must agree, and a line either refuses fails the row. The md1 strings.
pub fn run_md_encode(cmd: &str) -> Vec<String> {
    let ours = md_encode_in_process(cmd);
    if let Some(bin) = md_bin() {
        for (sh, flags) in shells() {
            let (rc, stdout, stderr) = run_in_shell(sh, flags, &bin, cmd);
            match &ours {
                Ok(s) => {
                    assert_eq!(rc, 0, "{sh}: md-cli refuses {cmd}: {stderr}");
                    let got: Vec<String> = stdout
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(str::to_owned)
                        .collect();
                    assert_eq!(&got, s, "{sh}: md-cli and md-codec differ on {cmd}");
                }
                Err(e) => assert_ne!(
                    rc, 0,
                    "{sh}: md-cli runs what the in-process run refuses ({e}): {cmd}"
                ),
            }
        }
    }
    ours.unwrap_or_else(|e| panic!("{e}"))
}

/// The `md encode` command a refusal prints (its backticked span), with
/// TEMPLATE filled in from `md inspect` of `md1` and each `FP_i` from
/// `fill`.
pub fn filled_route(t: &str, md1: &[String], fill: &[(u8, Fingerprint)]) -> String {
    let at = t
        .find("`md encode ")
        .unwrap_or_else(|| panic!("no md route: {t}"))
        + 1;
    let cmd = &t[at..at + t[at..].find('`').expect("`")];
    assert!(t.contains("`md inspect MD1_STRINGS`"), "{t}");
    let (template, origins) = md_inspect_in_process(md1);
    let mut c = cmd.replacen("TEMPLATE", &route_template(&template, &origins), 1);
    for (i, f) in fill {
        c = c.replace(&format!("@{i}=FP_{i}"), &format!("@{i}={f}"));
    }
    assert!(!c.contains("FP_"), "a placeholder left: {c}");
    c
}

/// Every shell of [`shells`] runs `cmd` with md-cli first on PATH, and they
/// agree; the result of `sh`.
fn sh_md(cmd: &str) -> (i32, String, String) {
    let bin = md_bin().expect("md-cli");
    let mut first: Option<(i32, String, String)> = None;
    for (s, f) in shells() {
        let r = run_in_shell(s, f, &bin, cmd);
        if let Some(a) = &first {
            assert_eq!(
                (r.0, &r.1),
                (a.0, &a.1),
                "{s} and sh differ on {cmd}: {}",
                r.2
            );
        } else {
            first = Some(r);
        }
    }
    first.expect("sh")
}

/// md's strings on stdout, one per line.
fn strings_of(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `md inspect --json`'s `pubkeys` (the JSON's `descriptor.tlv.pubkeys`)
/// of an md1, through every shell; `None` without md-cli.
fn pubkeys(md1: &[String]) -> Option<serde_json::Value> {
    md_bin()?;
    let (rc, j, e) = sh_md(&format!("md inspect --json {}", md1.join(" ")));
    assert_eq!(rc, 0, "{e}");
    let v: serde_json::Value = serde_json::from_str(&j).expect("json");
    Some(v["descriptor"]["tlv"]["pubkeys"].clone())
}

/// Seat `i`'s xpub as the md1 carries it (parent fingerprint 0).
fn md1_xpub(u: &Up, i: u8) -> Xpub {
    let mut x = u.xpub(i);
    x.parent_fingerprint = Fingerprint::default();
    x
}

/// ` --accept-coin-type-mismatch` where a path of `u` carries the other
/// network's coin type: `md` refuses the line without it (exit 8).
fn coin_flag(u: &Up) -> &'static str {
    let other = (0..u.n())
        .any(|i| mr_codec::plates::coin_of(&u.path(i)).is_some_and(|c| c != u.network.coin_type()));
    if other {
        " --accept-coin-type-mismatch"
    } else {
        ""
    }
}

/// <the md route> as §5c *If a seat's key is in doubt* states it, filled in
/// with `u`'s keyed xpubs and `fps`.
fn spec_route(u: &Up, fps: &[Fingerprint]) -> String {
    let mut args = String::new();
    for (i, f) in fps.iter().enumerate() {
        let i8 = i as u8;
        if u.keyed.contains(&i8) {
            args.push_str(&format!(" --key @{i}={}", md1_xpub(u, i8)));
        }
        args.push_str(&format!(" --fingerprint @{i}={f}"));
    }
    format!(
        "`md inspect MD1_STRINGS` prints its template and each seat's origin path, and `md encode \"TEMPLATE\"{args} --network {}{}` re-encodes it, MD1_STRINGS the md1's strings, TEMPLATE the template `md inspect` prints with each `@i` followed by seat @i's origin path as its `origins:` line prints it, without the `m/` and without a bracketed fingerprint (`@0/48'/0'/0'/2'/<0;1>/*`), in double quotes, since a `'` ends a single-quoted word, XPUB_i the xpub the md1 carries for seat @i, filled in by `mr` for the run's network (no `--key` for a seat the md1 does not key), and FP_i that seat's master fingerprint, filled in by `mr`; re-encoding changes no script and moves no funds",
        md_net(u.network),
        coin_flag(u)
    )
}

/// The minted card's declared fingerprint of seat `i` on `n`.
fn card_fp_on(o: &Output, i: u8, n: Network) -> Option<Fingerprint> {
    let c = m13b_common::minted_card(o, n);
    c.descriptor().tlv.fingerprints.as_ref().and_then(|v| {
        v.iter()
            .find(|(j, _)| *j == i)
            .map(|(_, f)| Fingerprint::from(*f))
    })
}

/// The md1's declared fingerprints, every seat's.
fn declared(u: &Up) -> Vec<Fingerprint> {
    let d = u.descriptor();
    let v = d.tlv.fingerprints.clone().expect("TLV");
    (0..u.n())
        .map(|i| Fingerprint::from(v.iter().find(|(j, _)| *j == i).expect("fp").1))
        .collect()
}

/// `u` on `n` (`--accept-tip` for the fixture's test-chain tip on main).
fn on(mut u: Up, n: Network) -> Up {
    u.network = n;
    if n == Network::Main {
        u.extra.push("--accept-tip".into());
    }
    u
}

/// Asserts exit 1 and that `t` ends its refusal with the seat-key pointer.
#[track_caller]
fn pointer_refusal(o: &Output) -> String {
    pointer_refusal_code(o, 1)
}

/// [`pointer_refusal`] for an invalid input (exit 2, errata E105): the md1
/// card's own declarations, not a key that fails its seat.
#[track_caller]
fn pointer_refusal_invalid(o: &Output) -> String {
    pointer_refusal_code(o, 2)
}

#[track_caller]
fn pointer_refusal_code(o: &Output, c: i32) -> String {
    code(o, c);
    let t = text(o);
    assert!(t.contains(&format!("{POINTER}\n")), "no pointer: {t}");
    t
}

// ---- (1) `mr --help` prints the procedure ------------------------------------

#[test]
fn fh_1_help_prints_the_procedure_word_for_word() {
    // Build impact (1): `mr --help` prints §5c *If a seat's key is in
    // doubt*'s procedure after its list of verbs, word for word, as the spec
    // writes it (its indentation removed), and every refusal's pointer names
    // it.
    let spec = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design/SPEC_refugium_mr1.md"),
    )
    .expect("spec");
    let lines: Vec<&str> = spec.lines().collect();
    let s = lines
        .iter()
        .position(|l| *l == "  If a seat's key is in doubt")
        .expect("the procedure's heading");
    let e = (s..lines.len())
        .find(|&k| lines[k].starts_with("  The texts that end with <the seat-key pointer>"))
        .expect("the procedure's end");
    let mut block: Vec<String> = lines[s..e]
        .iter()
        .map(|l| l.strip_prefix("  ").unwrap_or(l).to_owned())
        .collect();
    while block.last().is_some_and(|l| l.trim().is_empty()) {
        block.pop();
    }
    // ST-C-09 ... ST-C-19 (`SPEC_mr_sitting.md` §14.10, B49): the sections
    // their spans touch in their phase-0 form.
    let block = crate::w1p0_stop7_texts::c8_block(&block);
    let want = block.join("\n");
    let o = mr(&["--help"]);
    code(&o, 0);
    let help = out(&o).replace("\r\n", "\n");
    let at = help.find(&want).expect("the procedure in `mr --help`");
    let verbs = help.find("Commands:").expect("the verbs");
    assert!(verbs < at, "after the list of verbs: {help}");
    // Fold J, slice J1 (spec §5d): the three fold J pages follow the
    // thirteenth section and end the help.
    let fold_j: Vec<String> = mr_codec::error::FOLD_J_PAGES
        .iter()
        .map(|(t, b)| format!("{t}\n\n{b}"))
        .collect();
    // Errata E105 (R11): the exit-status legend ends the help, after the pages.
    let help = help
        .trim_end()
        .strip_suffix(mr_cli::exit_codes::LEGEND)
        .expect("the legend ends `mr --help` (errata E105)")
        .to_owned();
    assert!(
        help.trim_end()
            .ends_with(&format!("{}\n\n{}", want.trim_end(), fold_j.join("\n\n"))),
        "{help}"
    );
    // The pointer names the procedure's heading.
    assert!(POINTER.contains(&format!("\"{}\"", block[0])));
    // Fold I (FI-10, item (12)): fold H's block is followed immediately by
    // the first of the thirteen sections' headings, and the thirteenth
    // section ends the help.
    let first = block
        .iter()
        .position(|l| l == "The offline computer")
        .expect("the first section's heading");
    assert_eq!(
        block[first - 1],
        "",
        "a blank line before the first section"
    );
    assert!(
        block[first - 2].ends_with("own plan in its role table."),
        "fold H's block ends at its step 5: {:?}",
        block[first - 2]
    );
    assert!(
        block.iter().any(|l| l == "An heir spending"),
        "the thirteenth section's heading"
    );
}

// ---- (2), (6b) the plate texts --------------------------------------------------

/// `mr verify <fx's card> --network testnet <rest>`.
fn verify_fx(fx: &Fx, rest: &[&str]) -> Vec<String> {
    let mut v = vec!["--network", "testnet"];
    v.extend_from_slice(rest);
    args("verify", &fx.strings(), &v)
}

/// `mr member <fx's card>` at epoch 0, slot 0, with `rest`.
fn member_fx(fx: &Fx, rest: &[&str]) -> Vec<String> {
    let mut v = vec![
        "--network",
        "testnet",
        "--height",
        "1000000",
        "--time",
        "1900000000",
        "--epoch",
        "0",
        "--slot",
        "0",
    ];
    v.extend_from_slice(rest);
    args("member", &fx.strings(), &v)
}

/// A plate of seat `i`'s own key with origin fingerprint `fp` (none:
/// privacy-preserving).
fn own_plate(fx: &Fx, i: u8, fp: Option<Fingerprint>) -> String {
    let kc = mk_codec::KeyCard::new(vec![fx.stub()], fp, fx.path(i), fx.xpub(i));
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

#[test]
fn fh_2_plates_of_the_seats_key_print_the_kit_notes_value() {
    // Build impact (6b): in `verify --keys` and in a verb that seats
    // (`member`), a fingerprint-less plate and a mistyped-fingerprint plate
    // of the seat's own key are refused at the same input with the same exit
    // code, each printing the seat check the kit notes' `--seat-check` value
    // gives for the seat, then the seat-key pointer.
    let fx = Fx::new(m12_common::MULTI);
    let kit = fx.sc(1);
    let bare = own_plate(&fx, 1, None);
    let typo = own_plate(&fx, 1, Some(Fingerprint::from(DEAD)));
    let (p0, p2) = (fx.plate(0), fx.plate(2));
    for p in [&bare, &typo] {
        for a in [
            verify_fx(&fx, &["--keys", &p0, p, &p2]),
            member_fx(&fx, &["--keys", &p0, p, &p2]),
        ] {
            let o = mr(&a);
            let t = pointer_refusal(&o);
            assert!(
                t.contains(&format!("its seat check at seat @1 is {kit}; {POINTER}")),
                "{t}"
            );
            for gone in ["re-mint", "ask the", "compare", "never copy"] {
                assert!(!t.contains(gone), "{gone}: {t}");
            }
        }
    }
}

#[test]
fn fh_2_another_wallets_plate_prints_a_value_whose_key_half_differs() {
    // Build impact (6b): another wallet's plate at the seat's path prints a
    // seat check whose key half (its first 16 hex digits) differs from the
    // kit notes' value, so the procedure's step 2 tells it apart.
    let fx = Fx::new(m12_common::MULTI);
    let kit = fx.sc(1);
    let st = SeedSpec::tag(1, "fh-other-wallet").seed().expect("seed");
    let x = st.xpub_at(&fx.path(1), fx.network).expect("xpub");
    let kc = mk_codec::KeyCard::new(
        vec![fx.stub()],
        Some(st.master_fingerprint()),
        fx.path(1),
        x,
    );
    let foreign = mk_codec::encode(&kc).expect("mk1").join(" ");
    let o = mr(&verify_fx(
        &fx,
        &["--keys", &fx.plate(0), &foreign, &fx.plate(2)],
    ));
    let t = pointer_refusal(&o);
    let v = fx.sc_with(1, &[(1, x)]);
    assert!(
        t.contains(&format!("its seat check at seat @1 is {v}; {POINTER}")),
        "{t}"
    );
    let half = |s: &str| s.replace('-', "")["sc:".len()..16 + "sc:".len()].to_owned();
    assert_ne!(half(&v), half(&kit), "{v} {kit}");
}

#[test]
fn fh_2_shared_path_plates_print_one_value_per_seat() {
    // Build impact (6b): where several seats share the plate's path, the
    // plate's seat check at each of them, then the pointer: a foreign
    // plate (its fingerprint no seat's) beside every seat's plate, and a
    // fingerprint-less plate where two seats are still open.
    let mut fx = Fx::new(m12_common::MULTI);
    fx.shared_path = true;
    let st = SeedSpec::tag(3, "fh-other-wallet").seed().expect("seed");
    let x = st.xpub_at(&fx.path(0), fx.network).expect("xpub");
    let kc = mk_codec::KeyCard::new(
        vec![fx.stub()],
        Some(st.master_fingerprint()),
        fx.path(0),
        x,
    );
    let foreign = mk_codec::encode(&kc).expect("mk1").join(" ");
    let (p0, p1, p2) = (fx.plate(0), fx.plate(1), fx.plate(2));
    let o = mr(&member_fx(&fx, &["--keys", &p0, &p1, &p2, &foreign]));
    let t = pointer_refusal(&o);
    let each: Vec<String> = (0..3u8)
        .map(|i| {
            format!(
                "its seat check at seat @{i} is {}",
                fx.sc_with(i, &[(i, x)])
            )
        })
        .collect();
    assert!(
        t.contains(&format!("{}; {POINTER}", each.join("; "))),
        "{t}"
    );
    // Fingerprint-less, seats @1 and @2 open: one value per open seat, each
    // needing the other's key.
    let bare = fx.plate_of(1, &fx.owners[1].clone(), false, None);
    for a in [
        verify_fx(&fx, &["--keys", &p0, &bare]),
        member_fx(&fx, &["--keys", &p0, &bare]),
    ] {
        let o = mr(&a);
        let t = pointer_refusal(&o);
        assert!(
            t.contains(&format!("its seat check at seat @1 needs every seat's key: rerun with seat @2's plate or seed; its seat check at seat @2 needs every seat's key: rerun with seat @1's plate or seed; {POINTER}")),
            "{t}"
        );
    }
}

#[test]
fn fh_2_label_hint_and_shared_path_hint_end_with_the_pointer() {
    // Build impact (2): the binding check's label hint keeps "<key> carries
    // fingerprint <F>, which the card declares for seat @<j>" and drops
    // "bind it `@<j>=`", ending with the pointer; `bind_hint`'s shared-path
    // arm ends with the pointer, its one-seat arm kept.
    use mr_codec::plates;
    let p: bitcoin::bip32::DerivationPath = "m/48'/1'/0'/2'".parse().expect("path");
    let q: bitcoin::bip32::DerivationPath = "m/48'/1'/1'/2'".parse().expect("path");
    let paths = [p.clone(), q.clone(), q.clone()];
    assert_eq!(
        plates::bind_hint(&q, 0, &paths),
        format!("; it is the path of seats @1 and @2: {POINTER}")
    );
    assert_eq!(plates::bind_hint(&q, 1, &[p.clone(), q.clone()]), "");
    assert_eq!(
        plates::bind_hint(&p, 1, &[p.clone(), q.clone()]),
        "; it is seat @0's path: bind it `@0=`"
    );
    // The label hint (the binding check, `plates::check_bindings`, as
    // `verify` and the vectors run it): a key bound `@0=` at a path seat @1
    // shares, carrying seat @1's declared fingerprint.
    use mr_codec::plates::{KeyInput, KeySource, SeatVerb, Slot};
    let (fa, fb) = (Fingerprint::from([1u8; 4]), Fingerprint::from([2u8; 4]));
    let x = SeedSpec::tag(0, TAG)
        .seed()
        .expect("seed")
        .xpub_at(&p, Network::Testnet)
        .expect("xpub");
    let key = KeyInput {
        position: 1,
        source: KeySource::Record,
        fingerprint: Some(fb),
        path: p.clone(),
        xpub: x,
    };
    let slots = [
        Slot {
            seat: 0,
            path: p.clone(),
            fingerprint: Some(fa),
        },
        Slot {
            seat: 1,
            path: p.clone(),
            fingerprint: Some(fb),
        },
    ];
    let bindings = std::collections::BTreeMap::from([(0u8, 0usize)]);
    let e = plates::check_bindings(
        &slots,
        &[&key],
        &bindings,
        &[],
        Network::Testnet,
        SeatVerb::Verify,
    )
    .unwrap_err();
    assert_eq!(
        e.to_string(),
        format!(
            "`@0=record 1`: its key does not satisfy seat @0 (the card declares fingerprint {fa} for it; record 1 carries fingerprint {fb}, which the card declares for seat @1): {POINTER}"
        )
    );
}

// ---- (5a) a seed that disproves a declared fingerprint: the md route --------

/// Runs (5a)'s route from `u`'s refusal `t` with `fps` and reruns `u` with
/// the md1 that comes back, `rerun` editing its arguments: the run's
/// output.
fn follow_route(u: &Up, t: &str, fps: &[Fingerprint], rerun: &dyn Fn(&mut Vec<String>)) -> Output {
    let route = spec_route(u, fps);
    assert!(t.contains(&route), "the route as §5c states it: {t}");
    let cmd = filled_route(t, &u.md1(), &[]);
    let new = run_md_encode(&cmd);
    let mut a = args_with_md1(u, &new);
    rerun(&mut a);
    mr(&a)
}

fn fh_5a(net: Network) {
    // §4 *A seed that disproves a declared fingerprint* in `upgrade` (kept
    // with its route, Build impact (5a)): FULL with `deadbeef` declared at
    // keyed seat @0 and seed A given, refused, exit 2 (ruling 4, errata E105), with the text and
    // <the md route> filled in (seed A's 472e815c at @0, the md1's own at
    // @1); the route run through every shell gives an md1 the rerun with
    // the same seed issues, declaring 472e815c.
    let mut u = on(full(), net);
    u.fp_over.insert(0, Some(DEAD));
    let a = seeds_arg(&[&u.owners[0]]);
    let u = u.with(&["--seeds", &a]);
    let o = u.run();
    code(&o, 2);
    let t = text(&o);
    let fa = u.seed(0).master_fingerprint();
    let mut fps = declared(&u);
    fps[0] = fa;
    assert!(
        t.contains(&format!(
            "mr: seat @0: seed 1, which derives its key, has master fingerprint {fa}, but the md1 card declares deadbeef for it: the md1 was encoded with a wrong one, and signers match keys by master fingerprint, so a card declaring deadbeef would fail at every signer: re-encode it, giving {fa} for seat @0 and every other seat its declared fingerprint: {}\n",
            spec_route(&u, &fps)
        )),
        "{t}"
    );
    assert!(!t.contains("card:"), "{t}");
    let o = follow_route(&u, &t, &fps, &|_| {});
    code(&o, 0);
    assert_eq!(card_fp_on(&o, 0, net), Some(fa));
}

#[test]
fn fh_5a_seed_route_runs_on_testnet() {
    fh_5a(Network::Testnet);
}

#[test]
fn fh_5a_seed_route_runs_on_mainnet() {
    fh_5a(Network::Main);
}

fn fh_5a_tail(net: Network) {
    // (5a)'s binding tail: an unkeyed seat @1 bound to its record rewritten
    // with the md1's `deadbeef`, beside seed B: the text ends "; then give
    // seat @1's key as the record its signer exports, which carries
    // bb5fc9ca, in place of `@1=record 2`"; the route run and the record
    // its signer exports given in place issue a card declaring bb5fc9ca.
    let mut u = on(
        Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=cosigner:B"]),
        net,
    );
    u.keyed = vec![0];
    u.fp_over.insert(1, Some(DEAD));
    let r = u.record(1);
    u.record_over.insert(1, format!("[deadbeef{}", &r[9..]));
    let b = seeds_arg(&[&u.owners[1]]);
    let u = u.with(&["--seeds", &b]);
    let o = u.run();
    code(&o, 2);
    let t = text(&o);
    let fb = u.seed(1).master_fingerprint();
    assert!(
        t.contains(&format!("; then give seat @1's key as the record its signer exports, which carries {fb}, in place of `@1=record 1`\n")),
        "{t}"
    );
    let mut fps = declared(&u);
    fps[1] = fb;
    let mut fixed = u.clone();
    fixed.record_over.remove(&1);
    let exported = fixed.record(1);
    let o = follow_route(&u, &t, &fps, &|a| {
        for w in a.iter_mut() {
            if *w == format!("@1=[deadbeef{}", &r[9..]) {
                *w = format!("@1={exported}");
            }
        }
    });
    code(&o, 0);
    assert_eq!(card_fp_on(&o, 1, net), Some(fb));
}

#[test]
fn fh_5a_binding_tail_followed_issues_on_testnet() {
    fh_5a_tail(Network::Testnet);
}

#[test]
fn fh_5a_binding_tail_followed_issues_on_mainnet() {
    fh_5a_tail(Network::Main);
}

#[test]
fn fh_5a_two_seats_route_gives_each_seeds_fingerprint() {
    // (5a), one seed in two seats both declared `deadbeef`: refused at the
    // lowest, "giving 472e815c for seat @0, 472e815c for seat @1 and every
    // other seat …", and the route run issues.
    let mut u = full();
    u.seed_over.insert(
        1,
        m13b_common::Recipe::of(0, mr_codec::seeds::SeedLanguage::English, ""),
    );
    u.roles = Some(vec!["alice=creator:A".into()]);
    u.fp_over.insert(0, Some(DEAD));
    u.fp_over.insert(1, Some(DEAD));
    let a = seeds_arg(&[&u.owners[0]]);
    let u = u.with(&["--seeds", &a]);
    let o = u.run();
    code(&o, 2);
    let t = text(&o);
    let fa = u.seed(0).master_fingerprint();
    assert!(
        t.contains(&format!("giving {fa} for seat @0, {fa} for seat @1 and every other seat its declared fingerprint: ")),
        "{t}"
    );
    let o = follow_route(&u, &t, &[fa, fa], &|_| {});
    code(&o, 0);
}

// ---- (5b) the derived hot child's form ------------------------------------------

/// The owner-heir md1 whose hot seat @0 is child 24/0 of seed A, keyed by
/// the md1 with the child's key, `fp` declared there.
fn hot_keyed(net: Network, fp: [u8; 4]) -> Up {
    let mut u = on(
        Up::new(m13b_common::OH)
            .hot(0, SeedSpec::tag(0, m13b_common::TAG))
            .roles(&["alice=creator:A", "bob=heir:B"])
            .fully_keyed(),
        net,
    );
    u.fp_over.insert(0, Some(fp));
    u
}

fn fh_5b(net: Network) {
    // §7 `upgrade` *The hot seat against the md1* (kept with its route,
    // Build impact (5b)): at a hot seat the md1 keys with the derived
    // child's key and declares `deadbeef`, not the child's G, the §5c text
    // with <the md route> (G at @0) in place of "check `--hot-child`" (a
    // dead end there, review r265 I-2); the route run gives an md1 the rerun
    // issues, declaring G.
    let u = hot_keyed(net, DEAD);
    let o = u.run_in(jf8_f_pr70::DEV);
    code(&o, 2);
    let t = text(&o);
    let g = u.seed(0).master_fingerprint();
    let mut fps = declared(&u);
    fps[0] = g;
    assert!(
        t.contains(&format!(
            "mr: seat @0, the hot seat: hot child 24/0 of seed A, which derives its key, has master fingerprint {g}, but the md1 card declares deadbeef for it: the md1 was encoded with a wrong one, and signers match keys by master fingerprint, so a card declaring deadbeef would fail at every signer: re-encode it, giving {g} for seat @0 and every other seat its declared fingerprint: {}\n",
            spec_route(&u, &fps)
        )),
        "{t}"
    );
    assert!(!t.contains("check `--hot-child`"), "{t}");
    let cmd = filled_route(&t, &u.md1(), &[]);
    let new = run_md_encode(&cmd);
    let o = crate::m13a_common::run_with_stdin(&args_with_md1(&u, &new), jf8_f_pr70::DEV);
    code(&o, 0);
    assert_eq!(card_fp_on(&o, 0, net), Some(g));
}

#[test]
fn fh_5b_derived_child_route_runs_on_testnet() {
    fh_5b(Network::Testnet);
}

#[test]
fn fh_5b_derived_child_route_runs_on_mainnet() {
    fh_5b(Network::Main);
}

#[test]
fn fh_5b_record_and_unkeyed_forms_end_with_the_pointer() {
    // Build impact (5b): the record form at a keyed hot seat ("the records
    // of hot child … whose key is the md1's, carry master fingerprint G, but
    // the md1 card declares F for it: <the seat-key pointer>"), and, where
    // the md1 does not key the hot seat, the "check `--hot-child`" advice
    // ending "; <the seat-key pointer>"; each exit 2 (ruling 4, errata E105).
    let g = jf8_f_pr70::fp_g();
    let mut u = jf8_f_pr70::oh_record();
    u.keyed = vec![0, 1];
    u.fp_over.insert(0, Some(DEAD));
    let mut a = u.args();
    a.extend(jf8_f_pr70::record_flags(&u, 0, None));
    let o = jf8_f_pr70::run(&a);
    let t = pointer_refusal_invalid(&o);
    assert!(
        t.contains(&format!("seat @0, the hot seat: the records of hot child 24/0 of seed A, whose key is the md1's, carry master fingerprint {g}, but the md1 card declares deadbeef for it: {POINTER}\n")),
        "{t}"
    );
    // The md1 does not key the hot seat: derived.
    let mut u = hot_keyed(Network::Testnet, DEAD);
    u.keyed = vec![1];
    let o = u.run_in(jf8_f_pr70::DEV);
    let t = pointer_refusal_invalid(&o);
    assert!(
        t.contains(&format!("`@0`, the hot seat: the md1 card declares master fingerprint deadbeef, and hot child 24/0 of seed A has {g}: `upgrade` keeps the md1's keys, so the hot child must be the one the md1's wallet holds (check `--hot-child`, the history inputs and seed A's passphrase); {POINTER}\n")),
        "{t}"
    );
}

// ---- (4), (6) `upgrade`'s seat and key refusals ---------------------------------

#[test]
fn fh_6_seed_key_other_path_derives_another_seats_key() {
    // Build impact (6), §7 `upgrade` *Keys* (review r266 I-1): two keyed
    // seats' fingerprints swapped and seed A given, which derives seat @0's
    // key and has the fingerprint the md1 declares at @1: "… has seat @1's
    // fingerprint, but it derives seat @0's key, not seat @1's: the md1's
    // fingerprint for seat @1 may be the wrong one; <the seat-key pointer>",
    // exit 2 (ruling 4, errata E105), before any card.
    let mut u = full();
    let (fa, fb) = (
        u.seed(0).master_fingerprint(),
        u.seed(1).master_fingerprint(),
    );
    u.fp_over.insert(0, Some(fb.to_bytes()));
    u.fp_over.insert(1, Some(fa.to_bytes()));
    let a = seeds_arg(&[&u.owners[0]]);
    let o = u.with(&["--seeds", &a]).run();
    let t = pointer_refusal_invalid(&o);
    assert!(
        t.contains(&format!("mr: seed 1 (letter A, fp {fa}) has seat @1's fingerprint, but it derives seat @0's key, not seat @1's: the md1's fingerprint for seat @1 may be the wrong one; {POINTER}\n")),
        "{t}"
    );
    assert!(!t.contains("card:"), "{t}");
}

#[test]
fn fh_4_letter_refusal_upgrade_form() {
    // Build impact (4), §5c (review r268 I-1): the md1 declares seat @0's
    // fingerprint at @1 too, no seed fills either, the seat map gives two
    // letters: "seats @0 and @1: the md1 card declares master fingerprint
    // <F> for both, so they hold one seed and need one letter, not A and B:
    // <the seat-key pointer>", exit 1.
    let mut u = full();
    let fa = u.seed(0).master_fingerprint();
    u.fp_over.insert(1, Some(fa.to_bytes()));
    let o = u.run();
    let t = pointer_refusal_invalid(&o);
    assert!(
        t.contains(&format!("mr: seats @0 and @1: the md1 card declares master fingerprint {fa} for both, so they hold one seed and need one letter, not A and B: {POINTER}\n")),
        "{t}"
    );
}

#[test]
fn fh_6_binding_refusals_end_with_the_pointer() {
    // Build impact (6), §7 `upgrade`: the keyed seat's binding refusal (a
    // binding that is the md1's key and carries another fingerprint), the
    // unkeyed seat's ("(the md1 card declares fingerprint <C> for it, and
    // this key carries <F>)") and its swap form (<F> the md1's for a keyed
    // seat at that path whose xpub this key is not), each ": <the seat-key
    // pointer>", exit 2; and *Keys*' xpub check, "… is another key:
    // `upgrade` keeps the md1's keys; <the seat-key pointer>".
    let o = jf8_e_pr69::dead().run();
    let t = pointer_refusal_invalid(&o);
    assert!(
        t.contains(&format!("mr: `@0=record 1`: its key does not satisfy seat @0 (the md1 card declares fingerprint deadbeef for it, and this key carries 472e815c): {POINTER}\n")),
        "{t}"
    );
    // Unkeyed seat @1, its record carrying another fingerprint.
    let mut u = Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=cosigner:B"]);
    u.keyed = vec![0];
    let r = u.record(1);
    u.record_over.insert(1, format!("[deadbeef{}", &r[9..]));
    let fb = u.seed(1).master_fingerprint();
    let o = u.run();
    let t = pointer_refusal_invalid(&o);
    assert!(
        t.contains(&format!("mr: `@1=record 1`: its key does not satisfy seat @1 (the md1 card declares fingerprint {fb} for it, and this key carries deadbeef): {POINTER}\n")),
        "{t}"
    );
    // The swap form: one shared path, @0 keyed, @1's record carrying @0's
    // fingerprint with @1's own xpub.
    let mut u = Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=cosigner:B"]);
    u.paths = Paths::Shared;
    u.keyed = vec![0];
    let fa = u.seed(0).master_fingerprint();
    let r = u.record(1);
    u.record_over.insert(1, format!("[{fa}{}", &r[9..]));
    let o = u.run();
    let t = pointer_refusal_invalid(&o);
    assert!(
        t.contains(&format!("(the md1 card declares fingerprint {fb} for it, and this key carries {fa}, which the md1 declares for seat @0, whose xpub the md1 carries and this key is not): {POINTER}\n")),
        "{t}"
    );
    // *Keys*: another key at a keyed seat.
    let mut u = full();
    let other = SeedSpec::tag(0, "fh-other-wallet").seed().expect("seed");
    u.record_over.insert(
        0,
        crate::m13a_common::record_of(&other, &u.path(0).to_string(), Network::Testnet),
    );
    u.keys_for_keyed.push(0);
    let o = u.run();
    let t = pointer_refusal_invalid(&o);
    assert!(
        t.contains(&format!("mr: `@0`: the md1 card carries this seat's xpub, and record 1 is another key: `upgrade` keeps the md1's keys; {POINTER}\n")),
        "{t}"
    );
}

#[test]
fn fh_6_check_f_md1_forms_end_with_the_pointer() {
    // Build impact (6), §7 `create` check (f) (reviews r268 I-2, r269 I-2,
    // r270 I-1): the records of the hot child carry the fingerprint the md1
    // declares for cold seat @1, whose key the records do not show to be the
    // md1's. Where the md1 keys the hot seat with the records' key: "seat
    // @1: the md1 card declares master fingerprint G for it, which the
    // records of hot child 24/0 of seed A carry, and their key is the md1's
    // at the hot seat: <the seat-key pointer>"; where it does not, the text
    // above with "; if these records were exported with the child loaded and
    // they still carry G, <the seat-key pointer>". Each exit 1.
    let g = jf8_f_pr70::fp_g();
    let mut u = jf8_f_pr70::oh_record();
    u.keyed = vec![0, 1];
    u.fp_over.insert(1, Some(g.to_bytes()));
    let mut a = u.args();
    a.extend(jf8_f_pr70::record_flags(&u, 0, None));
    let o = jf8_f_pr70::run(&a);
    let t = pointer_refusal_invalid(&o);
    assert!(
        t.contains(&format!("seat @1: the md1 card declares master fingerprint {g} for it, which the records of hot child 24/0 of seed A carry, and their key is the md1's at the hot seat: {POINTER}\n")),
        "{t}"
    );
    let mut u = jf8_f_pr70::oh_record();
    u.keyed = vec![1];
    u.fp_over.insert(1, Some(g.to_bytes()));
    let mut a = u.args();
    a.extend(jf8_f_pr70::record_flags(&u, 0, None));
    let o = jf8_f_pr70::run(&a);
    let t = pointer_refusal_invalid(&o);
    assert!(
        t.contains(&format!("; if these records were exported with the child loaded and they still carry {g}, {POINTER}\n")),
        "{t}"
    );
}

// ---- (6c) the procedure with no export -----------------------------------------

fn fh_6c(net: Network) {
    // Build impact (6c): `upgrade` of a mixed md1 that keys every seat,
    // refused; the procedure followed with no export for the seat it names
    // (its holder's seed lost): each xpub as `md descriptor` prints it, no
    // `--fingerprint`, `md inspect --json`'s `pubkeys` equal; `upgrade` of
    // the md1 that comes back issues, with the kit texts' own
    // `--no-fingerprints` and `--accept-typed-letter`, its card declaring no
    // fingerprints.
    let mut u = on(full(), net);
    u.fp_over.insert(0, None);
    let t = pointer_refusal_invalid(&u.run());
    assert!(t.contains("declares no fingerprint for seat @0"), "{t}");
    let md1 = u.md1();
    let new = if md_bin().is_some() {
        let (rc, d, e) = sh_md(&format!(
            "md descriptor {} --network {}{}",
            md1.join(" "),
            md_net(net),
            coin_flag(&u)
        ));
        assert_eq!(rc, 0, "{e}");
        let xs: Vec<String> = d
            .split(['(', ']', ','])
            .filter(|p| p.starts_with("xpub") || p.starts_with("tpub"))
            .map(|p| p.split('/').next().expect("key").to_owned())
            .collect();
        assert_eq!(
            xs,
            vec![md1_xpub(&u, 0).to_string(), md1_xpub(&u, 1).to_string()]
        );
        let (template, origins) = md_inspect_in_process(&md1);
        let cmd = format!(
            "md encode \"{}\" --key @0={} --key @1={} --network {}{}",
            route_template(&template, &origins),
            xs[0],
            xs[1],
            md_net(net),
            coin_flag(&u)
        );
        let (rc, s, e) = sh_md(&cmd);
        assert_eq!(rc, 0, "{e}");
        let new = strings_of(&s);
        assert_eq!(pubkeys(&md1), pubkeys(&new));
        new
    } else {
        let (template, origins) = md_inspect_in_process(&md1);
        md_encode_in_process(&format!(
            "md encode \"{}\" --key @0={} --key @1={} --network {}{}",
            route_template(&template, &origins),
            md1_xpub(&u, 0),
            md1_xpub(&u, 1),
            md_net(net),
            coin_flag(&u)
        ))
        .expect("encode")
    };
    let mut a = args_with_md1(&u, &new);
    a.push("--no-fingerprints".into());
    a.extend(["--accept-typed-letter", "@0", "--accept-typed-letter", "@1"].map(String::from));
    let o = mr(&a);
    code(&o, 0);
    assert_eq!(card_fp_on(&o, 0, net), None);
    assert_eq!(card_fp_on(&o, 1, net), None);
}

#[test]
fn fh_6c_mixed_fully_keyed_md1_procedure_without_export_issues_on_testnet() {
    fh_6c(Network::Testnet);
}

#[test]
fn fh_6c_mixed_fully_keyed_md1_procedure_without_export_issues_on_mainnet() {
    fh_6c(Network::Main);
}

// ---- (7) one wrong-card case of each superseded PR, followed by the procedure

/// The procedure's step 3 for an md1, every seat's FP_i from `fps`: `md
/// encode` with `xpubs` at the seats, through every shell; then the
/// `pubkeys` check against `md1`. The new md1, or `None` when the check
/// discards it.
fn reencode(u: &Up, md1: &[String], xpubs: &[Xpub], fps: &[Fingerprint]) -> Option<Vec<String>> {
    let (template, origins) = md_inspect_in_process(md1);
    let mut cmd = format!("md encode \"{}\"", route_template(&template, &origins));
    for (i, x) in xpubs.iter().enumerate() {
        let mut x = *x;
        x.parent_fingerprint = Fingerprint::default();
        cmd.push_str(&format!(" --key @{i}={x}"));
    }
    for (i, f) in fps.iter().enumerate() {
        cmd.push_str(&format!(" --fingerprint @{i}={f}"));
    }
    cmd.push_str(&format!(" --network {}{}", md_net(u.network), coin_flag(u)));
    let new = run_md_encode(&cmd);
    let same = match (pubkeys(md1), pubkeys(&new)) {
        (Some(a), Some(b)) => a == b,
        _ => {
            let pk = |m: &[String]| {
                let r: Vec<&str> = m.iter().map(String::as_str).collect();
                md_codec::reassemble(&r)
                    .or_else(|_| md_codec::decode_md1_string(r[0]))
                    .expect("md1")
                    .tlv
                    .pubkeys
            };
            pk(md1) == pk(&new)
        }
    };
    same.then_some(new)
}

#[test]
fn fh_7_pr67_mixed_md1_followed_by_the_exports_issues() {
    // Spec PR 67 (the mixed-md1 remedy): MIXED, refused with the pointer.
    // The procedure: each holder exports their seat's key (alice seed A,
    // bob seed B); the md1 is encoded again with each export's xpub and
    // fingerprint; the `pubkeys` match; `upgrade` of it issues a card
    // declaring 472e815c and bb5fc9ca.
    let mut u = full();
    u.fp_over.insert(0, None);
    pointer_refusal_invalid(&u.run());
    let md1 = u.md1();
    let xs = [u.xpub(0), u.xpub(1)];
    let fps = [
        u.seed(0).master_fingerprint(),
        u.seed(1).master_fingerprint(),
    ];
    let new = reencode(&u, &md1, &xs, &fps).expect("the md1's own keys");
    let o = mr(&args_with_md1(&u, &new));
    code(&o, 0);
    assert_eq!(card_fp_on(&o, 0, Network::Testnet), Some(fps[0]));
    assert_eq!(card_fp_on(&o, 1, Network::Testnet), Some(fps[1]));
}

#[test]
fn fh_7_pr69_keyed_binding_followed_by_the_export_issues() {
    // Spec PR 69 (the keyed binding's re-encode): DEAD (`deadbeef` declared
    // at keyed @0, alice's record bound), refused with the pointer. The
    // procedure: alice's export is the md1's key there (`pubkeys` equal)
    // with 472e815c; the md1 encoded again with it, the rerun with her
    // record issues a card declaring 472e815c.
    let u = jf8_e_pr69::dead();
    pointer_refusal_invalid(&u.run());
    let md1 = u.md1();
    let fa = u.seed(0).master_fingerprint();
    let fps = [fa, u.seed(1).master_fingerprint()];
    let new = reencode(&u, &md1, &[u.xpub(0), u.xpub(1)], &fps).expect("alice's key");
    let o = mr(&args_with_md1(&u, &new));
    code(&o, 0);
    assert_eq!(card_fp_on(&o, 0, Network::Testnet), Some(fa));
}

#[test]
fn fh_7_pr70_copied_fingerprint_followed_by_the_export_issues() {
    // Spec PR 70 (the letter refusal's two branches): the md1 declares
    // alice's 472e815c at bob's seat @1 too, refused with the pointer
    // (`fh_4_letter_refusal_upgrade_form`). The procedure: bob's export at
    // @1 is the md1's key there (`pubkeys` equal) and carries bb5fc9ca; the
    // md1 encoded again with it issues a card declaring bb5fc9ca at @1,
    // never one declaring alice's fingerprint for bob's key.
    let mut u = full();
    let fa = u.seed(0).master_fingerprint();
    u.fp_over.insert(1, Some(fa.to_bytes()));
    pointer_refusal_invalid(&u.run());
    let md1 = u.md1();
    let fb = u.seed(1).master_fingerprint();
    let new = reencode(&u, &md1, &[u.xpub(0), u.xpub(1)], &[fa, fb]).expect("bob's key");
    let o = mr(&args_with_md1(&u, &new));
    code(&o, 0);
    assert_eq!(card_fp_on(&o, 1, Network::Testnet), Some(fb));
}

#[test]
fn fh_7_pr71_c2_followed_by_the_exports_finds_the_seats_holder() {
    // Spec PR 71 (C-2, the binding sentences): FULL whose @1 key is seed A's
    // at `m/48'/1'/1'/2'` and which declares bob's bb5fc9ca there, bob's
    // record bound `@1=`: refused, exit 1, with the pointer. The procedure:
    // bob's export at @1, encoded at that seat, changes the `pubkeys`, so
    // that md1 is discarded; alice's export there matches, so seed A holds
    // that seat too (one letter): encoded with her export and 472e815c, the
    // md1 issues a card declaring 472e815c at both seats, never the C-2 card
    // declaring bb5fc9ca for seed A's key.
    let mut u = full();
    u.seed_over.insert(
        1,
        m13b_common::Recipe::of(0, mr_codec::seeds::SeedLanguage::English, ""),
    );
    u.seat_map_off = true;
    let fb = jf8_f_pr70::fp_b();
    let u = u.with(&["--seat-map", "A,B"]);
    let md1 = jf8_f_pr70::md1_with(&u, &[], &[(1, Some(fb))]);
    let bob = jf8_f_pr70::m13b(1);
    let mut a = args_with_md1(&u, &md1);
    a.extend(jf8_f_pr70::keys_arg(&[(
        1,
        jf8_f_pr70::rec(&bob, &u.path(1)),
    )]));
    pointer_refusal_invalid(&mr(&a));
    let alice = jf8_f_pr70::m13b(0);
    let fa = alice.master_fingerprint();
    let bx = bob.xpub_at(&u.path(1), Network::Testnet).expect("xpub");
    assert!(
        reencode(&u, &md1, &[u.xpub(0), bx], &[fa, fb]).is_none(),
        "bob's export is not the md1's key"
    );
    let ax = alice.xpub_at(&u.path(1), Network::Testnet).expect("xpub");
    let new = reencode(&u, &md1, &[u.xpub(0), ax], &[fa, fa]).expect("alice's key");
    let mut u2 = u.clone();
    u2.seat_map_off = true;
    u2.roles = Some(vec!["alice=creator:A".into()]);
    u2.extra.retain(|w| w != "--seat-map" && w != "A,B");
    let mut a = args_with_md1(&u2, &new);
    a.extend(["--seat-map".to_owned(), "A,A".to_owned()]);
    let o = mr(&a);
    code(&o, 0);
    assert_eq!(card_fp_on(&o, 1, Network::Testnet), Some(fa));
}
