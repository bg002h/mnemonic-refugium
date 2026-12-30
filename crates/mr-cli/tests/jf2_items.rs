//! Journeys re-run fix log (phase JF2, errata E52): the rows of the
//! journeys re-run's fix list (`/mnt/project-files/journeys/FIXLIST-r2.md`).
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

// ---- R2-1: every printed `bitcoin-cli` call names the run's `--network` ----

/// A fresh path under the test target dir.
fn tmp_path(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("jf2-items");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    let _ = std::fs::remove_file(&p);
    p
}

/// `bitcoin-cli`'s chain option for `network`, with its trailing space
/// (Core `src/chainparamsbase.cpp`: `-testnet` is testnet3, `-signet`,
/// `-regtest`; mainnet takes none).
fn chain_flag(network: Network) -> &'static str {
    match network {
        Network::Main => "",
        Network::Testnet => "-testnet ",
        Network::Signet => "-signet ",
        Network::Regtest => "-regtest ",
    }
}

/// `export` on `network` with every plate, `--history` and an heir file:
/// stdout and the heir file's text.
fn export_both(network: Network, name: &str) -> (std::process::Output, String) {
    let fx = Fx::new(OH).network(network);
    let path = tmp_path(name);
    let ps = path.to_string_lossy().into_owned();
    let o = export_plates(&fx, &["--history", "--heir-file", &ps]);
    code(&o, 0);
    let h = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    (o, h)
}

/// The testnet note (errata E52 R2-1): `mr` cannot tell testnet3 from
/// testnet4, whose keys and addresses are the same.
const TESTNET4_NOTE: &str = "network testnet: each `bitcoin-cli` call here carries `-testnet`, testnet3's option; on a testnet4 node write `-testnet4` in its place (Core v28 or later), unless your bitcoin.conf selects the network (next line)";

/// The bitcoin.conf note (errata E52 R2-1, review r1 fold I-1, review r2
/// fold M-1, review r3 N-1): Core's `ArgsManager::GetChainArg`
/// (`src/common/args.cpp` v31.0 L822-852) refuses a chain option beside a
/// `chain=` line, or beside another network's line, read from the config
/// file. Dropping the option is the remedy only when the file selects the
/// run's network. Three lines (none on main).
fn conf_note(network: Network) -> Vec<String> {
    let flag = chain_flag(network).trim();
    let (net, sel, other) = match network {
        Network::Main => return Vec::new(),
        Network::Signet => ("signet", "a `chain=signet` line", "testnet4=1"),
        Network::Testnet => (
            "testnet or testnet4",
            "a `chain=test` or `chain=testnet4` line, or `testnet4=1`",
            "signet=1",
        ),
        Network::Regtest => ("regtest", "a `chain=regtest` line", "signet=1"),
    };
    vec![
        format!(
            "bitcoin.conf: if yours selects {net} ({sel}), Core refuses a second choice: \"Invalid combination of -regtest, -signet, -testnet, -testnet4 and -chain. Can use at most one.\""
        ),
        format!(
            "bitcoin.conf: then drop `{flag}` from each call here, and the file's choice applies"
        ),
        format!(
            "bitcoin.conf: if yours selects another network (another `chain=` line, or a line such as `{other}`), do not drop `{flag}`: that node is on another network than this run, and a scan there would read the wrong chain"
        ),
    ]
}

#[test]
fn jf2_1_export_calls_name_network() {
    // J1 N1, J4 N2: run as printed, a call went to mainnet's RPC port.
    // Every `bitcoin-cli` command `export` prints, on stdout and in the
    // heir file (scan calls, import calls, and the `createwallet`,
    // `rescanblockchain` and `getwalletinfo` texts), carries the run's
    // chain option before every other option.
    for network in Network::ALL {
        let (o, h) = export_both(network, &format!("calls-{network}.txt"));
        let flag = chain_flag(network);
        // Under `--history` stdout has the import calls, the heir file the
        // quick scan's calls and the import calls.
        let mut kinds = (0, 0);
        for text in [out(&o), h] {
            for (cmd, _) in call_blocks(&text) {
                if cmd.contains("importdescriptors") {
                    assert_eq!(
                        cmd,
                        format!(
                            "bitcoin-cli {flag}-rpcclienttimeout=0 -rpcwallet=WALLET_NAME -stdin importdescriptors"
                        )
                    );
                    kinds.1 += 1;
                } else {
                    assert_eq!(
                        cmd,
                        format!("bitcoin-cli {flag}-rpcclienttimeout=0 -stdin scantxoutset start")
                    );
                    kinds.0 += 1;
                }
            }
            for want in [
                format!("`bitcoin-cli {flag}-named createwallet wallet_name=WALLET_NAME "),
                format!(
                    "`bitcoin-cli {flag}-rpcclienttimeout=0 -rpcwallet=WALLET_NAME rescanblockchain`"
                ),
                format!("`bitcoin-cli {flag}-rpcwallet=WALLET_NAME getwalletinfo`"),
            ] {
                assert!(text.contains(&want), "{network}: {want}");
            }
            // No `bitcoin-cli` command anywhere without the option.
            let all = text.matches("bitcoin-cli ").count();
            let named = text.matches(&format!("bitcoin-cli {flag}")).count();
            assert_eq!(all, named, "{network}: a `bitcoin-cli` without {flag:?}");
        }
        assert!(kinds.0 > 0 && kinds.1 > 1, "{network}: {kinds:?}");
    }
}

#[test]
fn jf2_1_export_network_line() {
    // J1 N1, J3 N2: the heir file (a pre-exported fallback)
    // and stdout name the network, in `member --for-spend`'s words; on
    // testnet one note line says a testnet4 node takes `-testnet4`.
    for network in Network::ALL {
        let (o, h) = export_both(network, &format!("line-{network}.txt"));
        let want = format!("network: {network}, coin type {}", network.coin_type());
        let t = out(&o).replace("\r\n", "\n");
        for text in [&t, &h] {
            let ls: Vec<&str> = text.lines().collect();
            assert_eq!(
                ls.iter().filter(|l| **l == want).count(),
                1,
                "{network}: {want}"
            );
            let notes = ls.iter().filter(|l| **l == TESTNET4_NOTE).count();
            assert_eq!(notes, usize::from(network == Network::Testnet), "{network}");
        }
        // The heir file's head: the title, then the network.
        let hl: Vec<&str> = h.lines().collect();
        assert_eq!(
            hl[0],
            "mr export heir file: a pre-exported fallback: the scan calls need no `mr` tool, the spend lines run `mr member`"
        );
        assert_eq!(hl[1], want);
    }
}

#[test]
fn jf2_1_export_parse_error_names_network() {
    // J1 N1: on a test card run against a mainnet node the descriptors
    // fail to parse, and the footer said only "upgrade the node". It now
    // names a node on another network first.
    // Under `--history` stdout holds no scan call and so no footer: the
    // heir file's quick scan has it, and stdout's without `--history`.
    let (_, h) = export_both(Network::Testnet, "parse.txt");
    let o = export_plates(&Fx::new(OH), &[]);
    code(&o, 0);
    let want = "a descriptor parse error means the node is on another network than the card (testnet: run the calls as printed, against a testnet node) or too old for the descriptor: rerunning cannot help, so check the node's network (`getblockchaininfo`'s `chain`), then upgrade the node";
    let t = out(&o).replace("\r\n", "\n");
    for text in [&t, &h] {
        assert!(text.lines().any(|l| l == want), "{text}");
        lacks_text(text, "a descriptor parse error means the node is too old");
    }
}

#[track_caller]
fn lacks_text(text: &str, needle: &str) {
    assert!(!text.contains(needle), "unexpected {needle:?}");
}

/// The shells a printed line must run in, those installed here: `sh`,
/// `bash`, `dash`, `zsh` and `fish` (the owner's), each without the user's
/// start-up files. A shell not installed is skipped; `sh` must be there.
#[cfg(unix)]
fn shells() -> Vec<(&'static str, &'static [&'static str])> {
    const ALL: [(&str, &[&str]); 5] = [
        ("sh", &[]),
        ("bash", &["--norc", "--noprofile"]),
        ("dash", &[]),
        ("zsh", &["-f"]),
        ("fish", &["--no-config"]),
    ];
    let v: Vec<_> = ALL
        .iter()
        .copied()
        .filter(|(sh, flags)| {
            match std::process::Command::new(sh)
                .args(*flags)
                .args(["-c", "true"])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
            {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    // `MR_REQUIRE_SHELLS` (as `jf_items.rs`): a required
                    // shell that is missing fails the row.
                    let required = std::env::var("MR_REQUIRE_SHELLS").unwrap_or_default();
                    assert!(
                        !required.split(',').any(|r| r.trim() == *sh),
                        "{sh} is required (MR_REQUIRE_SHELLS) but not installed"
                    );
                    false
                }
                Err(e) => panic!("{sh} does not start: {e}"),
                Ok(s) => {
                    assert!(s.success(), "{sh} -c true fails");
                    true
                }
            }
        })
        .collect();
    assert_eq!(v.first().map(|s| s.0), Some("sh"), "sh is installed");
    v
}

/// Runs `script` as `shell` reads a pasted script, from its stdin, with
/// `env` added.
#[cfg(unix)]
fn run_script(
    shell: (&str, &[&str]),
    script: &str,
    env: &[(&str, String)],
) -> std::process::Output {
    use std::io::Write;
    let mut c = std::process::Command::new(shell.0);
    c.args(shell.1)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    for (k, v) in env {
        c.env(k, v);
    }
    let mut c = c.spawn().expect("the shell runs");
    c.stdin
        .take()
        .unwrap()
        .write_all(format!("{script}\n").as_bytes())
        .unwrap();
    c.wait_with_output().unwrap()
}

#[test]
fn jf2_1_export_printed_call_runs_with_network() {
    // What each shell hands `bitcoin-cli` from a printed line: the chain
    // option first, then `-stdin` and the command (a stub records them).
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("jf2-stub");
        std::fs::create_dir_all(&dir).unwrap();
        let stub = dir.join("bitcoin-cli");
        // The folder outlives the build: a stub is taken again only when it
        // is this test's own script, byte for byte.
        let script =
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$STUB_OUT.args\"\ncat > \"$STUB_OUT.stdin\"\n";
        if std::fs::read_to_string(&stub).ok().as_deref() != Some(script) {
            let tmp = dir.join(format!("bitcoin-cli.{}.tmp", std::process::id()));
            std::fs::write(&tmp, script).unwrap();
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).unwrap();
            std::fs::rename(&tmp, &stub).unwrap();
        }
        let path_env = format!(
            "{}:{}",
            dir.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let (o, _) = export_both(Network::Signet, "stub.txt");
        let text = out(&o).replace("\r\n", "\n");
        let line = text
            .lines()
            .find(|l| l.starts_with(CALL_FEED) && l.ends_with("importdescriptors"))
            .expect("an import call")
            .to_owned();
        for shell in shells() {
            let rec = dir.join(format!("rec-{}", shell.0));
            let r = run_script(
                shell,
                &line,
                &[
                    ("PATH", path_env.clone()),
                    ("STUB_OUT", rec.display().to_string()),
                    ("XDG_CONFIG_HOME", dir.display().to_string()),
                ],
            );
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
            let args = std::fs::read_to_string(rec.with_extension("args")).unwrap();
            assert_eq!(
                args,
                "-signet\n-rpcclienttimeout=0\n-rpcwallet=WALLET_NAME\n-stdin\nimportdescriptors\n",
                "{}",
                shell.0
            );
            let _ = std::fs::remove_file(rec.with_extension("args"));
            let _ = std::fs::remove_file(rec.with_extension("stdin"));
        }
    }
}

// ---- R2-2: the records line pastes in every shell ----

/// The `--keys` part of `create`'s closing records line.
#[cfg(unix)]
fn records_part(o: &std::process::Output) -> String {
    let l = c13::line_starting(o, "from now on, in the stored numbering");
    l.split_once("): --keys ")
        .expect("the --keys part")
        .1
        .to_owned()
}

#[test]
fn jf2_2_create_records_line_pastes_in_shells() {
    // J1 N2, J2 N2: each record's `'` opened a shell quote, so two records
    // merged into one argument without their `'`s. Each record is now
    // double-quoted: every shell here hands `mr` each record whole, its
    // `'`s intact.
    #[cfg(unix)]
    {
        let c = c13::Cr::preset("owner-heir");
        let o = c.run();
        c13::ok(&o);
        let part = records_part(&o);
        let want: String = (0..2u32).fold(String::new(), |mut w, j| {
            w.push_str(&format!("<@{j}={}>\n", c.record(j)));
            w
        });
        for shell in shells() {
            let r = run_script(shell, &format!("printf '<%s>\\n' {part}"), &[]);
            assert!(
                r.status.success(),
                "{}: {}",
                shell.0,
                String::from_utf8_lossy(&r.stderr)
            );
            assert_eq!(String::from_utf8_lossy(&r.stdout), want, "{}", shell.0);
        }
        // Pasted after `mr verify CARD`, the line verifies the card.
        let strings = c13::card_strings(&o).join(" ");
        let script = format!(
            "'{}' --network testnet verify {strings} --keys {part}",
            env!("CARGO_BIN_EXE_mr")
        );
        for shell in shells() {
            let r = run_script(shell, &script, &[]);
            assert_eq!(
                r.status.code(),
                Some(0),
                "{}: {}",
                shell.0,
                String::from_utf8_lossy(&r.stderr)
            );
        }
    }
}

#[test]
fn jf2_2_keys_merged_records_hint() {
    // J1 N2: the line pasted unquoted reached `mr` as one value, the
    // records merged and their `'`s gone; the refusal now says how to
    // quote a record.
    let c = c13::Cr::preset("owner-heir");
    let o = c.run();
    c13::ok(&o);
    let merged = format!("@0={} @1={}", c.record(0), c.record(1)).replace('\'', "");
    let mut a = vec![
        "--network".to_owned(),
        "testnet".to_owned(),
        "verify".to_owned(),
    ];
    a.extend(c13::card_strings(&o));
    a.extend(["--keys".to_owned(), merged]);
    let r = mr(&a);
    code(&r, 2);
    let e = err(&r);
    assert!(
        e.contains("`--keys` value 1: key 1: neither an mk1 plate nor a `[fingerprint/path]xpub` record; if a shell merged records, quote each record, or write the path with h: an unquoted `'` opens a shell quote (`--keys \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`)"),
        "{e}"
    );
}

// ---- review r1 fold (errata E52 "review r1 fold") ----

#[test]
fn jf2_1_export_conf_chain_note() {
    // Review r1 I-1: a `chain=` line in bitcoin.conf, beside the printed
    // option, makes Core refuse every call ("Can use at most one"). On
    // every network but main, stdout and the heir file say once to drop
    // the printed option; in the heir file after the network line (and the
    // testnet note). Review r3 N-1: the note is three lines, in order.
    for network in Network::ALL {
        let (o, h) = export_both(network, &format!("conf-{network}.txt"));
        let t = out(&o).replace("\r\n", "\n");
        let note = conf_note(network);
        for text in [&t, &h] {
            for c in &note {
                assert_eq!(
                    text.lines().filter(|l| l == c).count(),
                    1,
                    "{network}: {text}"
                );
            }
            let n = text
                .lines()
                .filter(|l| l.starts_with("bitcoin.conf:"))
                .count();
            assert_eq!(n, note.len(), "{network}: {text}");
        }
        let hl: Vec<&str> = h.lines().collect();
        let at = if network == Network::Testnet { 3 } else { 2 };
        for (k, c) in note.iter().enumerate() {
            assert_eq!(hl[at + k], c.as_str(), "{network}");
        }
    }
}

#[test]
fn jf2_1_export_refused_run_no_call_notes() {
    // Review r1 N-1: a refused run prints no call, so neither the testnet
    // note ("each `bitcoin-cli` call here carries `-testnet`") nor the
    // bitcoin.conf note; the network line still prints.
    let mut fx = Fx::new(OLDER).no_fingerprints();
    fx.shared_path = true;
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--try-seatings", "1"]);
    code(&o, 8);
    let t = out(&o).replace("\r\n", "\n");
    assert!(
        t.lines().any(|l| l == "network: testnet, coin type 1"),
        "{t}"
    );
    lacks_text(&t, "bitcoin-cli");
    lacks_text(&t, "bitcoin.conf");
}

#[test]
fn jf2_2_keys_unhardened_record_warns() {
    // Review r1 M-2: a record whose path has no hardened step parses and
    // draws a warning naming the key by position (errata E47). Since
    // errata E52 R2-3 a record's xpub must sit at its path, so a Refugium
    // record whose `'`s a shell stripped, `[fp/499/1/0]tpub…`, is refused
    // instead, with the shell hint; a key that really sits at an
    // unhardened path still draws the warning.
    let c = c13::Cr::preset("owner-heir");
    let o = c.run();
    c13::ok(&o);
    let verify = |keys: Vec<String>| {
        let mut a = vec![
            "--network".to_owned(),
            "testnet".to_owned(),
            "verify".to_owned(),
        ];
        a.extend(c13::card_strings(&o));
        a.push("--keys".to_owned());
        a.extend(keys);
        mr(&a)
    };
    // One hint, the stripped one (errata E54 J4 N2).
    let hint = mr_codec::plates::STRIPPED_RECORD_HINT;
    let stripped = format!("@0={}", c.record(0)).replace('\'', "");
    let r = verify(vec![stripped, format!("@1={}", c.record(1))]);
    code(&r, 2);
    let e = err(&r);
    assert!(
        e.contains("`--keys` value 1: key 1: the record's path has no hardened step, but its xpub's last step is hardened: if a shell stripped its `'`s"),
        "{e}"
    );
    assert!(e.contains(hint), "{e}");
    // A key at an unhardened path: read, and warned of.
    let seed = c.owners[0].seed().unwrap();
    let dp: bitcoin::bip32::DerivationPath = "m/499/1/0".parse().unwrap();
    let x = seed.xpub_at(&dp, Network::Testnet).unwrap();
    let r = verify(vec![
        format!("@0=[{}/499/1/0]{x}", seed.master_fingerprint()),
        format!("@1={}", c.record(1)),
    ]);
    let e = err(&r);
    assert!(
        e.lines().any(|l| l == "warning: `--keys` value 1: key 1: the record's path has no hardened step, unlike every Refugium path `m/Pr'/coin'/(32·r + i)'` (spec §3); if a shell stripped its `'`s, quote each record, or write the path with h: an unquoted `'` opens a shell quote (`--keys \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`)"),
        "{e}"
    );
    // The quoted records draw no such warning.
    let r2 = verify(vec![
        format!("@0={}", c.record(0)),
        format!("@1={}", c.record(1)),
    ]);
    assert!(!err(&r2).contains("no hardened step"), "{}", err(&r2));
}

// ---- R2-3, R2-5: every verb that reads keys refuses a bad key ----

/// Each verb that reads `--keys` or `--sibling-keys`, with `bad` given for
/// seat 0 as key 1 and seat 1's valid plate or record after it: (the run's
/// name, its arguments). One shared fixture for the rows of R2-3 and R2-5.
fn key_runs(bad: &str) -> Vec<(&'static str, Vec<String>)> {
    let fx = Fx::new(OH);
    let card = fx.strings();
    let s = seeds(&fx, &[1]);
    let p1 = fx.plate(1);
    let k0 = format!("@0={bad}");
    let tip = tip_args();
    let t: Vec<&str> = tip.iter().map(String::as_str).collect();
    let net = ["--network", "testnet"];
    let read = |verb: &str, rest: &[&str]| {
        let mut a = args(verb, &card, &net);
        a.extend(rest.iter().map(|x| (*x).to_owned()));
        a.extend(["--keys".to_owned(), k0.clone(), p1.clone()]);
        a
    };
    // Errata E57: seat @0's plate alone fills it, so `member` and
    // `address` take its kit-note value.
    let v0 = fx.seat_check(0);
    let es = [
        "--epoch",
        "0",
        "--slot",
        "0",
        "--seeds",
        &s,
        "--seat-check",
        &v0,
    ];
    let mut runs = vec![
        ("verify", read("verify", &[])),
        ("member", read("member", &[&t[..], &es[..]].concat())),
        (
            "address",
            read("address", &[&t[..], &es[..], &["--index", "0"]].concat()),
        ),
        ("export", read("export", &t)),
    ];
    // `create` and `upgrade`: key 1 is seat @0's.
    let rebind = |mut a: Vec<String>| {
        let at = a.iter().position(|x| x.starts_with("@0=")).expect("@0=");
        a[at] = k0.clone();
        a
    };
    runs.push(("create", rebind(c13::Cr::preset("owner-heir").args())));
    runs.push((
        "upgrade",
        rebind(m13b_common::Up::new(m13b_common::OH).args()),
    ));
    // `create --sibling <card> --sibling-keys`.
    let mut a: Vec<String> = c13::Cr::preset("owner-heir")
        .args()
        .into_iter()
        .filter(|x| x != "--no-other-cards-on-these-paths")
        .collect();
    a.push("--sibling".to_owned());
    a.extend(card.iter().cloned());
    a.extend(["--sibling-keys".to_owned(), k0.clone()]);
    runs.push(("create --sibling-keys", a));
    runs
}

/// Runs every [`key_runs`] run: each is refused (exit 1) with `want` in
/// its stderr, and prints no card and no call.
fn refused_everywhere(bad: &str, want: &str) {
    for (name, a) in key_runs(bad) {
        let o = mr(&a);
        let e = err(&o);
        assert_eq!(o.status.code(), Some(2), "{name}: {e}");
        assert!(e.contains(want), "{name}: {e}");
        let t = out(&o);
        assert!(!t.contains("mr1"), "{name}: {t}");
        assert!(!t.contains("bitcoin-cli"), "{name}: {t}");
    }
}

/// A record labelled `m/270028'/1'/0'` whose xpub is seat 0's owner's key at
/// m/84'/1'/7' (depth 3, child 7'): the device exported another path (J4
/// N1).
fn record_off_path() -> String {
    let fx = Fx::new(OH);
    let seed = fx.owners[0].seed().unwrap();
    let dp: bitcoin::bip32::DerivationPath = "m/84'/1'/7'".parse().unwrap();
    let x = seed.xpub_at(&dp, Network::Testnet).unwrap();
    format!("[{}/270028'/1'/0']{x}", seed.master_fingerprint())
}

#[test]
fn jf2_3_every_verb_refuses_record_off_path() {
    // J4 N1: `create` took a record whose xpub is not at its path and
    // minted a card whose seat can never sign. Spec §7 `create`
    // L8805-8808: "a key at any other path is refused, naming the path to
    // export it at". Every verb reads `--keys` through `parse_record`.
    refused_everywhere(
        &record_off_path(),
        "key 1: the record's xpub is at depth 3, child 7', not at m/270028'/1'/0' (depth 3, child 0'): the device exported another path; export the key at m/270028'/1'/0'",
    );
}

#[test]
fn jf2_3_create_seed_key_other_path() {
    // J4 N3: seat @1's record carries seed 2's fingerprint, but its xpub is
    // seed 2's key at another path of the same depth and child: `create`
    // said "seat @1 has no letter: give its seed in `--seeds`" (no
    // `--seat-map`) or "a wrong seed or a wrong passphrase?" (with it),
    // though the seed is right. It now names the key.
    let c = c13::Cr::preset("owner-heir");
    let seed = c.owners[1].seed().unwrap();
    let path = c.path(1);
    let other = path.replacen("m/270028'", "m/84'", 1);
    assert_ne!(other, path);
    let dp: bitcoin::bip32::DerivationPath = other.parse().unwrap();
    let x = seed.xpub_at(&dp, Network::Testnet).unwrap();
    let fp = seed.master_fingerprint();
    let mut c = c.seeds_of(&[0, 1]);
    c.record_over
        .insert(1, format!("[{fp}/{}]{x}", path.trim_start_matches("m/")));
    let want = format!(
        "seed 2 (letter B, fp {fp}) has seat @1's fingerprint, but its key at {path} is not the one given for that seat: the key was exported at another path, or with another passphrase; export the key at {path} again and give it with `--keys @1=`"
    );
    for map in [true, false] {
        let mut c = c.clone();
        c.seat_map_off = !map;
        let o = c.run();
        let e = err(&o);
        // Ruling 4 (errata E105): seed and key, both given to the mint, disagree: 2.
        assert_eq!(o.status.code(), Some(2), "--seat-map {map}: {e}");
        assert!(e.contains(&want), "--seat-map {map}: {e}");
        assert!(!out(&o).contains("mr1"), "{}", out(&o));
    }
}

/// Seat 0's plate on the OH card, its string `j` (from 0) changed by `f`.
fn plate_with(j: usize, f: impl Fn(&str) -> String) -> String {
    let p = Fx::new(OH).plate(0);
    let mut v: Vec<String> = p.split(' ').map(str::to_owned).collect();
    assert_eq!(v.len(), 2, "{p}");
    v[j] = f(&v[j]);
    v.join(" ")
}

/// `s` with its data-part character `at` (after `mk1`) substituted.
fn substitute(s: &str, at: usize) -> String {
    let mut c: Vec<char> = s.chars().collect();
    let i = 3 + at;
    c[i] = if c[i] == 'q' { 'p' } else { 'q' };
    c.into_iter().collect()
}

#[test]
fn jf2_5_every_verb_refuses_corrected_plate() {
    // J7 N1: a plate with substitutions was corrected silently, and
    // `verify --keys` passed it. Spec §3 L4011-4016: a reading verb
    // "verifies only … it never corrects silently".
    let bad = plate_with(0, |s| substitute(&substitute(&substitute(s, 4), 11), 30));
    refused_everywhere(
        &bad,
        "key 1, string 1 of 2: the mk1 checksum does not verify: a character was typed or engraved wrong (`mk repair` corrects up to 4 substituted characters and names them)",
    );
    let bad = plate_with(1, |s| substitute(s, 9));
    refused_everywhere(
        &bad,
        "key 1, string 2 of 2: the mk1 checksum does not verify: ",
    );
}

#[test]
fn jf2_5_every_verb_refuses_uncorrectable_plate() {
    // J7 N7: "BCH uncorrectable" named no string and no next step.
    let bad = plate_with(1, |s| {
        let mut t = s.to_owned();
        t.remove(30);
        t
    });
    refused_everywhere(
        &bad,
        "key 1, string 2 of 2: the mk1 checksum does not verify and cannot be corrected: more than 4 substitutions, or a character left out or added (which `mk repair` does not correct): count its characters and check each against the plate; `mk repair` corrects up to 4 substituted characters",
    );
}

#[test]
fn jf2_5_clean_plates_read_by_every_verb() {
    // The check refuses no clean plate: the same runs with seat 0's own
    // plate get past the keys (none says "checksum") and succeed (review
    // r1 N-2), but `upgrade`, whose md1 puts seat 0 at another path than
    // the card the plate was made for: it reads the plate and refuses the
    // key at the seating, after the keys.
    for (name, a) in key_runs(&Fx::new(OH).untied().plate(0)) {
        let o = mr(&a);
        let e = err(&o);
        assert!(!e.contains("checksum"), "{name}: {e}");
        assert!(!e.contains("key 1"), "{name}: {e}");
        if name == "upgrade" {
            // Ruling 4 (errata E105): a key against the md1 it upgrades, 2.
            assert_eq!(o.status.code(), Some(2), "{name}: {e}");
            assert!(
                e.contains("`@0=plate 1`: its key does not satisfy seat @0 (its path is m/270028'/1'/0', the seat's m/48'/1'/0'/2')"),
                "{name}: {e}"
            );
        } else {
            assert_eq!(o.status.code(), Some(0), "{name}: {e}");
        }
    }
}

// ---- R2-3, R2-5 review r1 fold (M-1, N-1, N-3) -----------------------------

#[test]
fn jf2_3_upgrade_md1_key_other_path() {
    // Review r1 M-1: in `upgrade`, a seat the md1 keys takes the md1's
    // xpub. When a given seed has that seat's fingerprint but its key at
    // the seat's path is not the md1's (the md1 was made from a key at
    // another path, or with another passphrase), "export the key again and
    // give it with `--keys @j=`" was a dead end: `upgrade` keeps the md1's
    // keys and refuses another key for that seat. The text names the md1.
    let up = m13b_common::Up::new(m13b_common::OH).fully_keyed();
    let seed = up.seed(1);
    let path = up.path(1);
    let other: bitcoin::bip32::DerivationPath = "m/84'/1'/0'".parse().unwrap();
    assert_ne!(other, path);
    let x = seed.xpub_at(&other, Network::Testnet).unwrap();
    // The md1 with seat 1's Pubkeys entry replaced by seed 2's key at
    // m/84'/1'/0' (its Fingerprints TLV still seed 2's).
    let mut d = up.descriptor();
    let pks = d.tlv.pubkeys.as_mut().expect("pubkeys");
    let e = pks.iter_mut().find(|(i, _)| *i == 1).expect("seat 1");
    e.1 = md_codec::AccountKey::from_xpub(&x);
    let bad = m13b_common::md1_strings(&d);
    let good = up.md1();
    let mut a = up.args();
    let at = a.iter().position(|s| *s == good[0]).expect("md1");
    a.splice(at..at + good.len(), bad);
    a.extend([
        "--seeds".to_owned(),
        seeds_arg(&[&up.owners[0], &up.owners[1]]),
    ]);
    let o = mr(&a);
    let e = err(&o);
    // Ruling 4 (errata E105): the seed disproves the md1's fingerprint, 2.
    assert_eq!(o.status.code(), Some(2), "{e}");
    let fp = seed.master_fingerprint();
    let want = format!(
        "seed 2 (letter B, fp {fp}) has seat @1's fingerprint, but its key at m/{path} is not the md1's key for that seat: the md1 was made from a key at another path, or with another passphrase than the seed was given; `upgrade` keeps the md1's keys, so check the seed and its passphrase, and that this md1 is the wallet the seed belongs to"
    );
    assert!(e.contains(&want), "{e}");
    assert!(!e.contains("--keys @1="), "{e}");
    assert!(!out(&o).contains("mr1"), "{}", out(&o));
}

/// Seat 0's plate on the OH card, its string `j` (from 0) with a character
/// left out: beyond correction.
fn plate_cut(j: usize) -> Vec<String> {
    plate_with(j, |s| {
        let mut t = s.to_owned();
        t.remove(30);
        t
    })
    .split(' ')
    .map(str::to_owned)
    .collect()
}

#[test]
fn jf2_5_keys_file_bad_string_keeps_plate() {
    // Review r1 N-1: a keys file groups bare mk1 lines into plates while
    // the plate does not decode; a plate with a string beyond correction
    // never decodes, so the next plate's lines were glued on and "of n"
    // counted them. A plate is complete at its chunk count, and a first
    // string (chunk 0, or a single string) starts a new plate.
    let fx = Fx::new(OH);
    let next: Vec<String> = fx.plate(1).split(' ').map(str::to_owned).collect();
    assert_eq!(next.len(), 2);
    for j in [1usize, 0] {
        let mut lines = plate_cut(j);
        lines.extend(next.iter().cloned());
        let path = scratch(&format!("jf2_5_keys_file_cut{j}.txt"), &lines.join("\n"));
        let o = mr(&args(
            "verify",
            &fx.strings(),
            &["--network", "testnet", "--keys-file", &path],
        ));
        let e = err(&o);
        assert_eq!(o.status.code(), Some(2), "{e}");
        let want = format!(
            "`--keys-file` line 1: key 1, string {} of 2: the mk1 checksum does not verify and cannot be corrected",
            j + 1
        );
        assert!(e.contains(&want), "string {j}: {e}");
    }
}

#[test]
fn jf2_3_foreign_key_record_names_cause() {
    // Review r1 N-3: `member` and `export` print a card-only seat as a
    // foreign key, `[fp/path]tpub…` at depth 0, parent 0, child 0 (spec §7
    // `member` L10031-10035, md-codec's reconstruction). Given back as a
    // record it is refused (no key sits at its path), but the refusal said
    // "the device exported another path". It now names the real cause.
    let fx = Fx::new(OH);
    let seed = fx.owners[0].seed().unwrap();
    let path = fx.path(0);
    let x = seed.xpub_at(&path, Network::Testnet).unwrap();
    let foreign = bitcoin::bip32::Xpub {
        depth: 0,
        parent_fingerprint: Default::default(),
        child_number: bitcoin::bip32::ChildNumber::Normal { index: 0 },
        ..x
    };
    let rec = format!("[{}/{path}]{foreign}", seed.master_fingerprint());
    refused_everywhere(
        &rec,
        &format!(
            "key 1: the record's xpub is at depth 0 with no parent, not at m/{path}: a key as `mr` prints a seat no seed or plate gave (a foreign key, spec §7 `member`), not a device's export; give the key its device exports at m/{path}, or its plate"
        ),
    );
}

// ---- R2-4: a taproot multi_a with k >= 3 is created and upgraded ----------

/// J2 N1's template: a Liana-style taproot `k`-of-`n` (`kind` `multi_a` or
/// `sortedmulti_a`) beside an heir leaf on seat `@n`. md-codec's mint policy
/// refuses a `sortedmulti_a` leaf under Liana's unspendable key, so that one
/// takes the BIP 341 H point (the same weights: the internal key never
/// signs, and the control block is the same length).
fn tap_multi(kind: &str, k: usize, n: usize) -> String {
    let keys: Vec<String> = (0..n).map(|i| format!("@{i}")).collect();
    let internal = if kind == "sortedmulti_a" {
        "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0"
    } else {
        "UNSPENDABLE(liana)"
    };
    format!(
        "tr({internal},{{{kind}({k},{}),and_v(v:pk(@{n}),after(1260000))}})",
        keys.join(",")
    )
}

#[test]
fn jf2_4_create_tap_multi_a() {
    // J2 N1: refused "spending cost self-check: the largest path weighs 601
    // WU, max_weight_to_satisfy gives 439 WU". The multisig leaf weighs
    // 601 WU (150.25 vB) for 3 of 5, 1,273 WU (318.25 vB) for 8 of 15
    // (hand counts in the library row jf2_4_tap_leaf_signatures_cost_exact;
    // 8 of 15 with a sibling: 1,241 + 32).
    for (kind, k, n, vb) in [
        ("multi_a", 3, 5, "150.25 vB"),
        ("sortedmulti_a", 3, 5, "150.25 vB"),
        ("multi_a", 8, 15, "318.25 vB"),
    ] {
        let o = c13::Cr::new(&tap_multi(kind, k, n))
            .with(&["--delta-blocks", "65536"])
            .run();
        let e = err(&o);
        assert_eq!(o.status.code(), Some(0), "{kind}({k},{n}): {e}");
        assert!(!e.contains("self-check"), "{kind}({k},{n}): {e}");
        assert!(out(&o).contains(vb), "{kind}({k},{n}): {}", out(&o));
    }
}

#[test]
fn jf2_4_upgrade_tap_multi_a() {
    // J2 N1: `upgrade` of a Liana taproot multisig shares the cost check.
    for kind in ["multi_a", "sortedmulti_a"] {
        let o = m13b_common::Up::new(&tap_multi(kind, 3, 5)).run();
        let e = err(&o);
        assert_eq!(o.status.code(), Some(0), "{kind}: {e}");
        assert!(!e.contains("self-check"), "{kind}: {e}");
        assert!(out(&o).contains("150.25 vB"), "{kind}: {}", out(&o));
    }
}

// ---- R2-3, R2-5 review r2 fold (N-2): plates beyond correction ------------

/// Every string of `plate` (its strings joined by a space) with a
/// character left out: beyond correction.
fn cut_all(plate: &str) -> Vec<String> {
    plate
        .split(' ')
        .map(|s| {
            let mut t = s.to_owned();
            t.remove(30);
            t
        })
        .collect()
}

#[test]
fn jf2_5_keys_file_unreadable_plates_grouped() {
    // Review r2 N-2: a plate whose every string is beyond correction has no
    // verified header, so it stayed open and a following plate's damaged
    // chunk 0 was glued on (A0✗ A1✗ B0✗ B1 → one key, "string 1 of 4").
    // An unverified string's header still groups (it is only used to
    // group; the plate is refused when read).
    let fx = Fx::new(OH);
    let mut lines = cut_all(&fx.plate(0));
    let b = fx.plate(1);
    let mut bl: Vec<String> = b.split(' ').map(str::to_owned).collect();
    assert_eq!(bl.len(), 2);
    bl[0] = cut_all(&bl[0])[0].clone();
    lines.extend(bl);
    let path = scratch("jf2_5_keys_file_cut_all.txt", &lines.join("\n"));
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--keys-file", &path],
    ));
    let e = err(&o);
    assert_eq!(o.status.code(), Some(2), "{e}");
    assert!(
        e.contains("`--keys-file` line 1: key 1, string 1 of 2: the mk1 checksum does not verify and cannot be corrected"),
        "{e}"
    );
    assert!(!e.contains(" of 4"), "{e}");
    assert!(!e.contains(" of 3"), "{e}");
}

// ---- R2-6: a wrong seed or passphrase is named ----------------------------

/// The read verbs' passphrase clause (spec section 18 item 4), after `lead`
/// ("; " or " "): the seeds of these tests are given no passphrase.
fn no_pass(lead: &str, tail: &str) -> String {
    format!("{lead}check the seed words and its passphrase (no passphrase was given), or {tail}")
}

fn fp_of(spec: &mr_codec::corpus_m10a::SeedSpec) -> String {
    spec.seed().unwrap().master_fingerprint().to_string()
}

#[test]
fn jf2_6_read_verbs_name_seed_of_letter() {
    // J2 N3, J4 N4: "seat @1, letter B: no given seed has its fingerprint"
    // though seat 1's seed was given, without its passphrase. The seed of
    // the seat's letter is named, with both fingerprints.
    use mr_codec::corpus_m10a::SeedSpec;
    let mut fx = Fx::new(MULTI);
    fx.owners[1] = SeedSpec::with_passphrase(1, TAG, "jf2-pass");
    let plain = other(1, TAG);
    let s = seeds_arg(&[&plain]);
    let want = format!(
        "seat @1, letter B: no given seed has its fingerprint; seed 1 has this letter but fp {}, not the card's {}: a wrong seed or a wrong passphrase?{}",
        fp_of(&plain),
        fp_of(&fx.owners[1]),
        no_pass(
            " ",
            "give seat @1's mk1 plate with `--keys` (kits that do not hold seat @1's seed hold its mk1 plate; a set made without kits has an extra mk1 plate for seat @1, stored with another seed's ms1 plate (§1a): ask for a copy (an executor-mode heir's kit holds none: its executor's kit does))"
        )
    );
    let tip = tip_args();
    let t: Vec<&str> = tip.iter().map(String::as_str).collect();
    for (verb, rest) in [
        ("verify", vec![]),
        (
            "member",
            [&t[..], &["--epoch", "0", "--slot", "0"]].concat(),
        ),
        (
            "address",
            [&t[..], &["--epoch", "0", "--slot", "0", "--index", "0"]].concat(),
        ),
    ] {
        let mut a = args(
            verb,
            &fx.strings(),
            &["--network", "testnet", "--seeds", &s],
        );
        a.extend(rest.iter().map(|x| (*x).to_owned()));
        let o = mr(&a);
        let e = err(&o);
        assert_eq!(o.status.code(), Some(1), "{verb}: {e}");
        assert!(e.contains(&want), "{verb}: {e}");
    }
}

#[test]
fn jf2_6_create_seed_no_letter_named() {
    // J7 F8, J1 N3: without `--seat-map`, seat @0's seed given without its
    // passphrase got "seat @0 has no letter: give its seed in `--seeds`, or
    // `--seat-map`, …": the seed was given, and `--seat-map` mints a letter
    // nothing checked. The seed is named, with its passphrase as the cause.
    use mr_codec::corpus_m10a::SeedSpec;
    let mut c = c13::Cr::new(MULTI);
    c.owners[0] = SeedSpec::with_passphrase(0, "m13a", "jf2-pass");
    c.seat_map_off = true;
    let plain = SeedSpec::tag(0, "m13a");
    let s = seeds_arg(&[&plain, &c.owners[1].clone(), &c.owners[2].clone()]);
    let o = c.clone().with(&["--seeds", &s]).run();
    let e = err(&o);
    assert_eq!(o.status.code(), Some(1), "{e}");
    let want = format!(
        "seed 1 (letter A, fp {}) derives no seat's key, and seat @0 has no letter: if seed 1 is seat @0's seed, its passphrase is missing or wrong (give `--passphrase 1=-`); if not, give seat @0's seed in `--seeds`, or `--word1 @0=WORD`",
        fp_of(&plain)
    );
    assert!(e.contains(&want), "{e}");
    assert!(!e.contains("`--seat-map`"), "{e}");
    assert!(!out(&o).contains("mr1"), "{}", out(&o));
    // With its passphrase the seed fills seat @0.
    let o = c
        .with(&["--seeds", &s, "--passphrase", "1=-"])
        .run_in("jf2-pass\njf2-pass\n");
    c13::ok(&o);
}

// ---- R2-7: the read verbs take no passphrase yet --------------------------

#[test]
fn jf2_7_read_verbs_say_no_passphrase() {
    // J4 N7, J6 N1: the right seed and passphrase were refused "… a wrong
    // passphrase; drop one or fix it", which the user cannot fix: the read
    // verbs take no `--passphrase` (FOLLOWUP `mr-m11-passphrase-prompt`).
    use mr_codec::corpus_m10a::SeedSpec;
    let mut fx = Fx::new(MULTI);
    fx.owners[1] = SeedSpec::with_passphrase(1, TAG, "jf2-pass");
    let s = seeds_arg(&[&other(1, TAG)]);
    let (p0, p2, r1) = (fx.plate(0), fx.plate(2), fx.record(1));
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--seeds",
            &s,
            "--keys",
            &p0,
            &p2,
            &r1,
        ],
    ));
    let e = err(&o);
    assert_eq!(o.status.code(), Some(1), "{e}");
    // The fingerprint parenthesis follows the pinned text (review JF8-D r1
    // M-5), and the no-passphrase note follows it.
    let want = format!(
        "){}",
        no_pass("; ", "leave seed 1 out: record 3 fills the seat")
    );
    assert!(
        e.contains("seat 1: seed 1 and record 3 give different keys: a wrong record, a wrong seed or a wrong passphrase; drop one or fix it (seed 1 has fingerprint "),
        "{e}"
    );
    // The card's fingerprints name the seed's and the card's (journeys r8
    // R8-20).
    assert!(e.contains(" for seat @1; record 3 carries "), "{e}");
    assert!(e.contains(&want), "{e}");
    // Left out, the record fills the seat: `verify` passes.
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--keys", &p0, &p2, &r1],
    ));
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    // The hot parent: a seed of the parent's letter whose child is not the
    // card's (as the right parent without its passphrase gives).
    let mut hot = Fx::new(OH);
    hot.owners[0] = SeedSpec::child(0, "A13", 24, 0);
    hot.bundle = Some(vec![mr_codec::header::BundleEntry::Account {
        seed: mr_codec::header::AccountSeed::Letter {
            letter: 0,
            child: Some(mr_codec::header::Child {
                length: mr_codec::header::ChildLength::Words24,
                index: 0,
                child_letter: 10,
            }),
        },
        purpose: mr_codec::header::Purpose::Bip84,
        account: 0,
    }]);
    let wrong = other(0, "jf2-wrong-parent");
    let s = seeds_arg(&[&wrong, &hot.owners[1]]);
    let o = mr(&args(
        "verify",
        &hot.strings(),
        &["--network", "testnet", "--seeds", &s],
    ));
    let e = err(&o);
    assert_eq!(o.status.code(), Some(1), "{e}");
    let want = format!(
        "verify each card with the seeds of its own seats{}",
        no_pass("; ", "give the hot child's own words in its place")
    );
    assert!(e.contains(&want), "{e}");
}

#[test]
fn jf2_7_create_checklist_passphrase_records_only() {
    // J4 N7: `create` knew seed 1 has a passphrase, yet its checklist said
    // "unrecoverable until … `mr verify … --seeds \"SEEDS_YOU_HOLD\"`", which
    // cannot pass. A records-only step is added for that seed, and that
    // run passes on the minted card.
    use mr_codec::corpus_m10a::SeedSpec;
    let mut c = c13::Cr::new(MULTI);
    c.owners[0] = SeedSpec::with_passphrase(0, "m13a", "jf2-pass");
    let plain = SeedSpec::tag(0, "m13a");
    let s = seeds_arg(&[&plain, &c.owners[1].clone(), &c.owners[2].clone()]);
    let o = c
        .clone()
        .with(&["--seeds", &s, "--passphrase", "1=-"])
        .run_in("jf2-pass\njf2-pass\n");
    c13::ok(&o);
    let t = out(&o).replace("\r\n", "\n");
    let want = "seed 1 (letter A) has a passphrase: each `mr verify` run above that types seed 1, and each run of its holder's at their kit, adds `--passphrase-stdin N`, N its position among the seeds that run types, and takes its passphrase on the line after the empty line that ends the seeds";
    assert!(t.contains(want), "{t}");
    // A set with no passphrase seed has no such step.
    let o = c13::Cr::new(MULTI).seeds_of(&[0, 1, 2]).run();
    c13::ok(&o);
    // (No checklist step: a kit's seed rehearsal line says "has a passphrase
    // of its own" on every card, spec §7 `create` *Root mode: kits*.)
    assert!(
        !out(&o)
            .lines()
            .any(|l| l.starts_with("  - ") && l.contains("has a passphrase")),
        "{}",
        out(&o)
    );
    // The step's run passes on the minted card: seed 1 typed with its
    // passphrase (`--passphrase-stdin 1`, the passphrase on the line after the
    // empty line that ends the seeds, item 10 (c)).
    let o = c
        .clone()
        .with(&["--seeds", &s, "--passphrase", "1=-"])
        .run_in("jf2-pass\njf2-pass\n");
    let card = c13::card_strings(&o);
    let mut a = args("verify", &card, &["--network", "testnet", "--seeds"]);
    a.push(s.clone());
    a.extend(["--passphrase-stdin".to_owned(), "1".to_owned()]);
    let v = c13::run_with_stdin(&a, "jf2-pass\n");
    assert_eq!(v.status.code(), Some(0), "{}", err(&v));
}

// ---- R2-8: `create` and `upgrade` take every key bound --------------------

#[test]
fn jf2_8_create_keys_help_bound() {
    // J1 N4: the shared help said "each optionally `@i=`-bound", but
    // `create` refuses an unbound key (spec §7 synopsis L8780: `--keys
    // @j=… …`).
    for (verb, want) in [
        (
            "create",
            "each bound `@j=`, in the numbering the template was typed in",
        ),
        ("upgrade", "each bound `@i=`, in the md1 card's numbering"),
    ] {
        let o = mr(&[verb, "--help"]);
        let t = out(&o).replace('\n', " ");
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(t.contains(want), "{verb}: {t}");
        assert!(!t.contains("optionally `@i=`-bound"), "{verb}: {t}");
    }
    // The read verbs keep the optional binding.
    let o = mr(&["verify", "--help"]);
    assert!(out(&o).contains("optionally"), "{}", out(&o));
    // The refusal shows the form.
    let mut c = c13::Cr::new(MULTI);
    c.unbound = vec![0];
    let o = c.run();
    let e = err(&o);
    assert_eq!(o.status.code(), Some(2), "{e}");
    assert!(
        e.contains("create takes every key as `@j=KEY`, in the numbering the template was typed in: `--keys @0=KEY @1=KEY @2=KEY`"),
        "{e}"
    );
}

// ---- R2-9: a seed's words are separated by spaces -------------------------

#[test]
fn jf2_9_seeds_help_and_comma_words() {
    // J2 N7: the help said "BIP-39 words, comma-separated", and 24 words
    // joined by commas were read as 24 one-word seeds ("seed 1: … 1 word").
    for verb in ["verify", "member", "address", "export", "create", "upgrade"] {
        let o = mr(&[verb, "--help"]);
        let t = out(&o).split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            t.contains("or BIP-39 words separated by spaces) on its own line"),
            "{verb}: {t}"
        );
    }
    let fx = Fx::new(MULTI);
    let words = fx.owners[0].words().unwrap();
    let all: Vec<&str> = words.split(' ').collect();
    assert_eq!(all.len(), 24);
    // The 24 words, and 12 of them (12 one-word seeds, all list words).
    for k in [24usize, 12] {
        let joined = all[..k].join(",");
        let o = mr(&args(
            "verify",
            &fx.strings(),
            &["--network", "testnet", "--seeds", &joined],
        ));
        let e = err(&o);
        assert_eq!(o.status.code(), Some(2), "{e}");
        let want = format!(
            "seeds 1 to {k} are one word each, every one a BIP-39 list word: these look like one seed's words joined by commas; separate a seed's words with spaces, and seeds with commas"
        );
        assert!(e.contains(&want), "{e}");
        assert!(!e.contains("1 word,"), "{e}");
    }
    // Fewer than 12 one-word seeds keep the per-seed refusal.
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", "abandon,ability"],
    ));
    let e = err(&o);
    assert_eq!(o.status.code(), Some(2), "{e}");
    assert!(!e.contains("joined by commas"), "{e}");
}

// ---- R2-14: `verify --against` compares like with like --------------------

/// `verify --against`'s pass line when the two carry xpubs or fingerprints
/// at different seats (spec §7 `verify`, spec PR 43).
const ACROSS: &str = "(0, 0) matches the md1 card: the same template, and each seat's xpub where both carry one, else its fingerprint, and its origin path (the two carry xpubs or fingerprints at different seats)";

/// One key is one key, whether the md1 card knows its parent fingerprint or
/// not.
#[test]
fn jf2_14_against_an_md1_of_unknown_parents() {
    let fx = Fx::new(OH).fully_keyed();
    let made = fx.card().md1_00().unwrap().strings;
    let strings: Vec<&str> = made.iter().map(String::as_str).collect();
    let mut md1 = md_codec::chunk::reassemble(&strings).unwrap();
    for (_, key) in md1.tlv.pubkeys.as_mut().unwrap() {
        assert_ne!(key.parent_fingerprint, [0; 4]);
        key.parent_fingerprint = [0; 4];
    }
    // Fingerprints for other seats than the card's: the keys are compared one by one.
    md1.tlv.fingerprints.as_mut().unwrap().remove(0);
    let bare = md_codec::chunk::split(&md1).unwrap().join(" ");
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--against", &bare],
    ));
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
}

#[test]
fn jf2_14_against_keyed_and_fingerprint_forms() {
    // J5 M-1: a keyed md1 against a fingerprints-only card of the same
    // wallet failed, comparing a policy id with a template id.
    let fp_only = Fx::new(OH);
    let keyed = Fx::new(OH).fully_keyed();
    let md1 = |fx: &Fx| fx.card().md1_00().unwrap().strings.join(" ");
    let verify = |fx: &Fx, against: &str| {
        mr(&args(
            "verify",
            &fx.strings(),
            &["--network", "testnet", "--against", against],
        ))
    };
    for (card, against) in [(&fp_only, &keyed), (&keyed, &fp_only)] {
        let o = verify(card, &md1(against));
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        // Spec PR 43 (journeys r5 R5-2): the whole across-forms line, its
        // origin-path clause included.
        assert!(out(&o).lines().any(|l| l == ACROSS), "{}", out(&o));
    }
    // Another key at seat 1 (another seed): its fingerprint differs.
    let mut wrong = Fx::new(OH).fully_keyed();
    wrong.owners[1] = other(1, "jf2-other");
    let o = verify(&fp_only, &md1(&wrong));
    let e = err(&o);
    assert_eq!(o.status.code(), Some(1), "{e}");
    assert!(
        e.contains(&format!(
            "member (0, 0) does not match the md1 card at seat @1: its fingerprint is {}, the md1 card's {}",
            fp_of(&fp_only.owners[1]),
            fp_of(&wrong.owners[1])
        )),
        "{e}"
    );
    // A card with neither keys nor fingerprints: nothing to compare.
    let bare = Fx::new(OH).no_fingerprints();
    let o = verify(&bare, &md1(&keyed));
    let e = err(&o);
    assert_eq!(o.status.code(), Some(2), "{e}");
    assert!(
        e.contains("member (0, 0) cannot be compared with the md1 card at seat @0: the md1 card carries its xpub, and this card neither keys it nor declares its fingerprint"),
        "{e}"
    );
}

// ---- R2-15: `--digest` and `--set-id` take the full 16 digits -------------

#[test]
fn jf2_15_digest_prefix_usage_error() {
    // J7 N6: `export` prints `[card 008ee790]`, and that prefix given to
    // `verify --digest` was refused "not that engraving" though it matches.
    let fx = Fx::new(OH);
    let card = fx.card();
    for (flag, full) in [
        ("--digest", card.digest().to_hex()),
        ("--set-id", card.set_id().to_hex()),
    ] {
        let prefix = &full[..8];
        let o = mr(&args(
            "verify",
            &fx.strings(),
            &["--network", "testnet", flag, prefix],
        ));
        let e = err(&o);
        assert_eq!(o.status.code(), Some(2), "{flag}: {e}");
        assert!(e.contains("16 hex digits"), "{flag}: {e}");
        assert!(!e.contains(prefix), "{flag}: {e}");
        let o = mr(&args(
            "verify",
            &fx.strings(),
            &["--network", "testnet", flag, &full],
        ));
        assert_eq!(o.status.code(), Some(0), "{flag}: {}", err(&o));
    }
}

// ---- R2-16: a line for every seed -----------------------------------------

#[test]
fn jf2_16_verify_line_for_every_seed() {
    // J6 N4: the hot child's own words beside its parent, or a seed given
    // twice, got no `seed n → seat` line (manual L134-141: "for each
    // seed").
    use mr_codec::corpus_m10a::SeedSpec;
    let mut hot = Fx::new(OH);
    hot.owners[0] = SeedSpec::child(0, "A13", 24, 0);
    hot.bundle = Some(vec![mr_codec::header::BundleEntry::Account {
        seed: mr_codec::header::AccountSeed::Letter {
            letter: 0,
            child: Some(mr_codec::header::Child {
                length: mr_codec::header::ChildLength::Words24,
                index: 0,
                child_letter: 10,
            }),
        },
        purpose: mr_codec::header::Purpose::Bip84,
        account: 0,
    }]);
    let parent = SeedSpec::tag(0, "A13");
    let child = hot.owners[0].words().unwrap();
    let s = format!("{},{}", seeds_arg(&[&parent, &hot.owners[1]]), *child);
    let o = mr(&args(
        "verify",
        &hot.strings(),
        &["--network", "testnet", "--seeds", &s],
    ));
    let t = out(&o).replace("\r\n", "\n");
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(
        t.contains("\nseed 1 → seat @0 (its child 24/0), sc:"),
        "{t}"
    );
    assert!(
        t.contains("\nseed 3 → seat @0 (agrees with seed 1's child 24/0), sc:"),
        "{t}"
    );
    // A seed given twice.
    let fx = Fx::new(MULTI);
    let s = seeds_arg(&[&fx.owners[0], &fx.owners[1], &fx.owners[1], &fx.owners[2]]);
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &s],
    ));
    let t = out(&o).replace("\r\n", "\n");
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(t.contains("\nseed 2 → seat @1, sc:"), "{t}");
    assert!(
        t.contains("\nseed 3 → seat @1 (agrees with seed 2), sc:"),
        "{t}"
    );
}

// ---- R2-17: another card's plate -------------------------------------------

// ---- Minors M1, review r1 fold (errata E52 "Minors M1: review r1 fold") ----

#[test]
fn jf2_14_against_keys_at_other_seats() {
    // Review r1 M-1: a card keyed at @0 against an md1 keyed at @1, both
    // of one wallet, compared a policy id each (md-codec hashes which
    // seats carry a key): "does not match". Compared seat by seat, they
    // match.
    let md1 = |fx: &Fx| fx.card().md1_00().unwrap().strings.join(" ");
    let verify = |fx: &Fx, against: &str| {
        mr(&args(
            "verify",
            &fx.strings(),
            &["--network", "testnet", "--against", against],
        ))
    };
    let at0 = Fx::new(MULTI).keyed(&[0]);
    let at1 = Fx::new(MULTI).keyed(&[1]);
    for (card, against) in [(&at0, &at1), (&at1, &at0)] {
        let o = verify(card, &md1(against));
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        // Spec PR 43 (journeys r5 R5-2): the whole across-forms line, its
        // origin-path clause included.
        assert!(out(&o).lines().any(|l| l == ACROSS), "{}", out(&o));
    }
    // Another seed at seat 2, keyed on neither: its fingerprint differs.
    let mut wrong = Fx::new(MULTI).keyed(&[1]);
    wrong.owners[2] = other(2, "jf2-other");
    let o = verify(&at0, &md1(&wrong));
    let e = err(&o);
    assert_eq!(o.status.code(), Some(1), "{e}");
    assert!(
        e.contains("member (0, 0) does not match the md1 card at seat @2: its fingerprint is"),
        "{e}"
    );
}

#[test]
fn jf2_14_against_one_without_fingerprints() {
    // Review r1 M-1: two fully keyed descriptors of one wallet, one
    // without fingerprints: compared by policy id, "does not match".
    // Their xpubs are compared.
    let md1 = |fx: &Fx| fx.card().md1_00().unwrap().strings.join(" ");
    let verify = |fx: &Fx, against: &str| {
        mr(&args(
            "verify",
            &fx.strings(),
            &["--network", "testnet", "--against", against],
        ))
    };
    let with = Fx::new(OH).fully_keyed();
    let without = Fx::new(OH).fully_keyed().no_fingerprints();
    for (card, against) in [(&with, &without), (&without, &with)] {
        let o = verify(card, &md1(against));
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        // Spec PR 43 (journeys r5 R5-2): the whole across-forms line, its
        // origin-path clause included.
        assert!(out(&o).lines().any(|l| l == ACROSS), "{}", out(&o));
    }
    // Another key at seat 1: the xpubs differ.
    let mut wrong = Fx::new(OH).fully_keyed().no_fingerprints();
    wrong.owners[1] = other(1, "jf2-other");
    let o = verify(&with, &md1(&wrong));
    let e = err(&o);
    assert_eq!(o.status.code(), Some(1), "{e}");
    assert!(
        e.contains("member (0, 0) does not match the md1 card at seat @1: their xpubs differ"),
        "{e}"
    );
}

#[test]
fn jf2_15_set_id_usage_no_digest_note() {
    // Review r1 N-2: the `--set-id` usage error carried the digest's note
    // about `export`'s 8-digit `[card …]`.
    let fx = Fx::new(OH);
    let card = fx.card();
    let set_id = card.set_id().to_hex();
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--set-id", &set_id[..8]],
    ));
    let e = err(&o);
    assert_eq!(o.status.code(), Some(2), "{e}");
    assert!(e.contains("16 hex digits"), "{e}");
    assert!(!e.contains("[card"), "{e}");
    let digest = card.digest().to_hex();
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--digest", &digest[..8]],
    ));
    let e = err(&o);
    assert_eq!(o.status.code(), Some(2), "{e}");
    assert!(
        e.contains("`export`'s `[card …]` shows only the first 8"),
        "{e}"
    );
}

/// The closing checklist's lines.
fn closing(o: &std::process::Output) -> Vec<String> {
    let t = out(o).replace("\r\n", "\n");
    let at = t.find("closing checklist:\n").expect("checklist");
    t[at..]
        .lines()
        .skip(1)
        .filter_map(|l| l.strip_prefix("  - ").map(str::to_owned))
        .collect()
}

#[test]
fn jf2_7_create_passphrase_step_after_every_verify() {
    // Review r1 N-4: the records-only step said "in these `mr verify`
    // runs" but sat before the extra plates' `mr verify --seeds
    // EVERY_SEED_BUT_L` lines, which fail the same way. It follows every
    // `--seeds` run it covers, and says "above".
    use mr_codec::corpus_m10a::SeedSpec;
    let mut c = c13::Cr::new(MULTI);
    c.owners[0] = SeedSpec::with_passphrase(0, "m13a", "jf2-pass");
    let plain = SeedSpec::tag(0, "m13a");
    let s = seeds_arg(&[&plain, &c.owners[1].clone(), &c.owners[2].clone()]);
    let o = c
        .with(&["--seeds", &s, "--passphrase", "1=-"])
        .run_in("jf2-pass\njf2-pass\n");
    c13::ok(&o);
    let lines = closing(&o);
    let step = lines
        .iter()
        .position(|l| l.starts_with("seed 1 (letter A) has a passphrase"))
        .unwrap_or_else(|| panic!("{lines:#?}"));
    assert!(
        lines[step].contains("each `mr verify` run above that types seed 1, and each run of its holder's at their kit, adds `--passphrase-stdin N`"),
        "{}",
        lines[step]
    );
    let runs: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|&(i, l)| {
            // The seat-check step, which spec PR 59 gives `--seeds` (a
            // seat check covers every seat's key), is a comparison placed
            // just before the signer-screen line (§5c), not a run.
            i != step
                && l.contains("`mr verify")
                && l.contains("--seeds")
                && !l.contains("compare the seat check of every seat")
        })
        .map(|(i, _)| i)
        .collect();
    assert!(
        runs.iter().any(|l| lines[*l].contains("EVERY_SEED_BUT_")),
        "{lines:#?}"
    );
    assert!(runs.iter().all(|&i| i < step), "{lines:#?}");
}

#[test]
fn jf2_8_upgrade_unbound_key_shows_form() {
    // Review r1 N-6: `upgrade`'s refusal of an unbound key shows the
    // form, as `create`'s does: one `@i=KEY` per seat the md1 does not
    // key.
    for (keyed, form) in [
        (Vec::new(), "`--keys @0=KEY @1=KEY @2=KEY`"),
        (vec![0u8], "`--keys @1=KEY @2=KEY`"),
    ] {
        let mut up = m13b_common::Up::new(m13b_common::MULTI);
        up.keyed = keyed;
        let mut a = up.args();
        let at = a.iter().position(|s| s.starts_with("@2=")).expect("@2 key");
        a[at] = a[at]["@2=".len()..].to_owned();
        let o = mr(&a);
        let e = err(&o);
        assert_eq!(o.status.code(), Some(2), "{e}");
        assert!(
            e.contains(&format!(
                "upgrade takes every key as `@i=KEY`, in the md1 card's numbering: {form}"
            )),
            "{e}"
        );
    }
}

// ---- Minors M1, review r2 fold (errata E52 "Minors M1: review r2 fold") ----

#[test]
fn jf2_14_against_fingerprint_seat_compares_path() {
    // Review r2 M-1: a card keyed at @0 against an md1 keyed at @1 whose
    // @0 (compared by fingerprint, the md1 not keying it) sits at another
    // origin path: the same seed, another wallet. It does not match.
    let at0 = Fx::new(MULTI).keyed(&[0]);
    let at1 = Fx::new(MULTI).keyed(&[1]);
    let strings = at1.card().md1_00().unwrap().strings;
    let refs: Vec<&str> = strings.iter().map(String::as_str).collect();
    let mut d = match refs[..] {
        [one] => md_codec::decode_md1_string(one).unwrap(),
        _ => md_codec::chunk::reassemble(&refs).unwrap(),
    };
    let mut path = mr_codec::card::resolved_paths(&d).unwrap()[0].clone();
    let last = path.components.last_mut().unwrap();
    last.value += 1000;
    let mut over = d.tlv.origin_path_overrides.take().unwrap_or_default();
    over.retain(|(k, _)| *k != 0);
    over.insert(0, (0, path));
    d.tlv.origin_path_overrides = Some(over);
    let moved = md_codec::chunk::split_unadmitted(&d).unwrap().join(" ");
    let o = mr(&args(
        "verify",
        &at0.strings(),
        &["--network", "testnet", "--against", &moved],
    ));
    let e = err(&o);
    assert_eq!(o.status.code(), Some(1), "{e}");
    assert!(
        e.contains("member (0, 0) does not match the md1 card at seat @0: its origin path is"),
        "{e}"
    );
    assert!(!out(&o).contains("matches the md1 card"), "{}", out(&o));
}

// ---- Batch M2 (errata E52 R2-10 ... R2-13, R2-18 ... R2-24, M-1/N-2 leftovers) ----

/// A rows file under the test scratch dir.
fn m2_rows(name: &str, text: &str) -> String {
    scratch(&format!("jf2m2-{name}-{}.rows", std::process::id()), text)
}

/// `create` on the owner-heir template with the default delta.
fn m2_oh() -> c13::Cr {
    c13::Cr::new(c13::OH).with(&["--delta-blocks", "52560"])
}

#[test]
fn jf2_10_slots_arity_names_file_line() {
    // J2 N6/F7: the refusal names the `--slots` line (comments and blank
    // lines counted, CRLF too), the slot, and "1 operation".
    for (name, text) in [
        ("lf", "# my rows\nkeep keep\n\nkeep\n"),
        ("crlf", "# my rows\r\nkeep keep\r\n\r\nkeep\r\n"),
    ] {
        let f = m2_rows(name, text);
        let o = m2_oh().table(&["--slots", &f]).run();
        code(&o, 2);
        let e = err(&o);
        assert!(
            e.contains("mr: `--slots` line 4 (slot 2): the row has 1 operation for 2 units (`mr units` lists them)"),
            "{e}"
        );
        assert!(!e.contains("1 operations"), "{e}");
    }
    // Too many operations: plural.
    let f = m2_rows("wide", "keep open\nkeep keep keep\n");
    let o = m2_oh().table(&["--slots", &f]).run();
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("`--slots` line 2 (slot 2): the row has 3 operations for 2 units (`mr units` lists them)"),
        "{e}"
    );
}

/// The J2 N10 template at 15 keys: `thresh(8, 15 keys)` has C(15,8) =
/// 6,435 signing sets, over the 4,096 work limit.
fn m2_thresh15() -> String {
    let keys: Vec<String> = (1..15).map(|i| format!("s:pk(@{i})")).collect();
    format!(
        "wsh(or_d(thresh(8,pk(@0),{}),and_v(v:pkh(@15),after(1260000))))",
        keys.join(",")
    )
}

#[test]
fn jf2_11_path_limit_refused_before_slot_table() {
    // J2 N10: the work-limit refusal comes from slot 0 before the slot
    // table (it took 24 s under `--preset classic`) and names the
    // workaround.
    let t = m2_thresh15();
    for preset in ["none", "classic"] {
        let start = std::time::Instant::now();
        let o = c13::Cr::new(&t)
            .with(&["--delta-blocks", "52560"])
            .table(&["--preset", preset])
            .run();
        code(&o, 2);
        let e = err(&o);
        assert!(e.contains("more than 4,096 spending paths"), "{e}");
        assert!(
            e.contains("write a k-of-n of single keys as `multi(k, …)`"),
            "{e}"
        );
        assert!(
            start.elapsed() < std::time::Duration::from_secs(20),
            "{preset}: {:?}",
            start.elapsed()
        );
    }
}

#[test]
fn jf2_12_classic_without_older_warns_repeats() {
    // J5 M-4: `--preset classic` on a template with no `older()` repeats
    // slot 0 in rows 1-14 and row 15 in row 16 (spec §5b L5220-5232 keeps
    // them): a warning, not a refusal.
    let o = m2_oh().table(&["--preset", "classic"]).run();
    code(&o, 0);
    let e = err(&o);
    let w = e
        .lines()
        .find(|l| l.starts_with("warning: `--preset classic` repeats rows on this template"))
        .unwrap_or_else(|| panic!("no repeat warning in:\n{e}"));
    assert_classic_repeat_warning(w);
    // The same rows in a rows file are not warned of (the file's author
    // wrote them; an all-keep row is refused there).
    let o = m2_oh().table(&["--preset", "none"]).run();
    code(&o, 0);
    lacks(&o, "repeats rows");
}

/// Spec PR 30 (spec §5b): the reason clause, after the ranges, verbatim.
const CLASSIC_REASON: &str = "a repeated slot has, at every epoch, the same spending paths and locks as the slot it repeats at that epoch, on other keys of the same seats, so funds moved to it from that slot within one epoch can be spent by the same seats at the same times, though it looks like a different wallet; the heir scans every repeat like any other slot (the default scan: ";

/// The owner-heir template's classic repeat warning (spec §5b): the
/// ranges, then the reason clause, then the scan and the way out.
fn assert_classic_repeat_warning(w: &str) {
    let head = format!(
        "warning: `--preset classic` repeats rows on this template: slots 1-14 repeat slot 0, slot 16 repeats slot 15; {CLASSIC_REASON}"
    );
    assert!(w.starts_with(&head), "{w}");
    for want in [
        "descriptors for 17 slots",
        "of which 2 slots are distinct rows); spec §5b keeps these rows as they are: `--preset none` gives one slot, and `--slots` a table whose rows differ",
    ] {
        assert!(w.contains(want), "{want}: {w}");
    }
}

#[test]
fn pr30_upgrade_classic_warns_repeats_with_reason() {
    // Spec PR 30 (§5b): `upgrade --preset classic` warns of repeated rows
    // as `create` does, the reason clause included; `--preset none` does
    // not.
    let o = m13b_common::Up::new(m13b_common::OH)
        .table(&["--preset", "classic"])
        .run();
    code(&o, 0);
    let e = err(&o);
    let w = e
        .lines()
        .find(|l| l.starts_with("warning: `--preset classic` repeats rows on this template"))
        .unwrap_or_else(|| panic!("no repeat warning in:\n{e}"));
    assert_classic_repeat_warning(w);
    let o = m13b_common::Up::new(m13b_common::OH).run();
    code(&o, 0);
    lacks(&o, "repeats rows");
}

#[test]
fn jf2_12_classic_distinct_rows_no_warning() {
    // A template whose classic rows all differ draws no warning.
    let o = c13::Cr::preset("3of5-2heirs")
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
    code(&o, 0);
    lacks(&o, "repeats rows");
}

/// A given `mr1` card without fingerprints (r6's fixture): a 2-of-3 on
/// one path, one cold seat of which holds child 24/0 of seed A.
fn m2_sibling_card() -> (Vec<String>, String, m13b_common::Up) {
    use mr_codec::corpus_m10a::SeedSpec;
    let owners = [
        SeedSpec::tag(0, "other"),
        SeedSpec::tag(1, "other"),
        SeedSpec::child(0, c13::TAG, 24, 0),
    ];
    let perms = [
        [0usize, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for p in perms {
        let mut u = m13b_common::Up::new(m13b_common::MULTI);
        u.paths = m13b_common::Paths::Shared;
        u.md1_fps = false;
        u.owners = p.iter().map(|&k| owners[k].clone()).collect();
        let u = u.with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
        ]);
        let o = u.run_in("Alice's phone\n");
        if o.status.code() == Some(0) {
            let id = c13::line_starting(&o, "set id: ")
                .trim_start_matches("set id: ")
                .to_owned();
            return (m13b_common::card_of(&o), id, u);
        }
    }
    panic!("no order of the owners mints");
}

#[test]
fn jf2_13_search_remedy_beside_first_hot_child() {
    // J6 N5: the hot child lands on a given card's cold seat; the remedy
    // is `--retire-child A/24/0`, which `--first-hot-child A` contradicts
    // (E51 owner choice 3: the checks stay after the questions), so the
    // remedy says to pass it in place of `--first-hot-child`.
    let (card, id, u) = m2_sibling_card();
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ]);
    for j in 0..c.owners.len() as u32 {
        c.rounds.insert(j, 1);
    }
    let keys: Vec<String> = (0..3u8).map(|i| format!("@{i}={}", u.record(i))).collect();
    let mut sib = vec!["--sibling".to_owned(), card.join(" ")];
    sib.push("--sibling-keys".into());
    sib.extend(keys);
    c.sibling = sib;
    let o = c.run_in("Alice's phone\n");
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains(&format!("hot child 24/0 of seed A fills set {id}'s seat @")),
        "{e}"
    );
    assert!(
        e.contains("pass `--retire-child A/24/0` in place of `--first-hot-child A`"),
        "{e}"
    );
}

#[test]
fn jf2_18_missing_seat_remedy_mk1_plate() {
    // J3 N3, J4 N6, J6 N3: `export` takes mk1 plates as keys, so the
    // missing-seat remedy offers a plate, never a record.
    let fx = Fx::new(OH);
    let p0 = fx.plate(0);
    let o = export_tip(&fx, &["--keys", &p0, "--no-child-discovery"]);
    code(&o, 2);
    has(
        &o,
        "is missing: give its mk1 plate with `--keys`, or seed B with `--seeds`",
    );
    lacks(&o, "plate or record");
}

#[test]
fn jf2_18_hot_seat_remedy_names_given_parent() {
    // J6 N3: seed A was given (a wrong A: the right one with another
    // passphrase looks the same), so the hot seat's remedy does not tell
    // the user to give it.
    let fx = hot_fx();
    let p: Vec<String> = (0..3).map(|i| fx.plate(i)).collect();
    let wrong = mr_codec::corpus_m10a::SeedSpec::tag(0, "A-wrong");
    let s = seeds_of(&[&wrong]);
    let o = export_tip(
        &fx,
        &[
            "--keys",
            &p[0],
            &p[1],
            &p[2],
            "--seeds",
            &s,
            "--no-child-discovery",
        ],
    );
    code(&o, 2);
    has(
        &o,
        "seed A was given, but its child is not this seat's (a wrong seed or a wrong passphrase? check the seed words and its passphrase (no passphrase was given)): give the child's own words with `--seeds` and `--child N=A/24/0`",
    );
    lacks(&o, "give seed A with `--seeds`");
    // No seed of the parent's letter given: the old remedy.
    let o = export_tip(
        &fx,
        &["--keys", &p[0], &p[1], &p[2], "--no-child-discovery"],
    );
    code(&o, 2);
    has(&o, "give seed A with `--seeds`, or the child's own words");
}

#[test]
fn jf2_18_hot_seat_remedy_names_given_passphrase() {
    // Spec section 18 item 7 (j): the same remedy says "a passphrase was
    // given" when item 1 gave seed A one (here a wrong one).
    let fx = hot_fx();
    let p: Vec<String> = (0..3).map(|i| fx.plate(i)).collect();
    let wrong = mr_codec::corpus_m10a::SeedSpec::with_passphrase(0, "A-wrong", "pw");
    let s = seeds_of(&[&wrong]);
    let dir = std::env::temp_dir().join(format!("jf2_18_pp_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("pp.txt");
    std::fs::write(&f, "pw\n").unwrap();
    let pf = format!("1={}", f.display());
    let o = export_tip(
        &fx,
        &[
            "--keys",
            &p[0],
            &p[1],
            &p[2],
            "--seeds",
            &s,
            "--passphrase-file",
            &pf,
            "--no-child-discovery",
        ],
    );
    let _ = std::fs::remove_dir_all(&dir);
    code(&o, 2);
    has(
        &o,
        "seed A was given, but its child is not this seat's (a wrong seed or a wrong passphrase? check the seed words and its passphrase (a passphrase was given)): give the child's own words with `--seeds` and `--child N=A/24/0`",
    );
}

#[test]
fn jf2_18_hot_seat_remedy_checks_all_parents() {
    // Spec section 18 item 7 (j): the same remedy says "a passphrase was
    // given" when item 1 gave seed A one (here a wrong one).
    let fx = hot_fx();
    let p: Vec<String> = (0..3).map(|i| fx.plate(i)).collect();
    let wrong = mr_codec::corpus_m10a::SeedSpec::with_passphrase(0, "A-wrong", "pw");
    let other = mr_codec::corpus_m10a::SeedSpec::tag(0, "other-A");
    let s = seeds_of(&[&other, &wrong]);
    let dir = std::env::temp_dir().join(format!("jf2_18_all_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("pp.txt");
    std::fs::write(&f, "pw\n").unwrap();
    let pf = format!("2={}", f.display());
    let o = export_tip(
        &fx,
        &[
            "--keys",
            &p[0],
            &p[1],
            &p[2],
            "--seeds",
            &s,
            "--passphrase-file",
            &pf,
            "--no-child-discovery",
        ],
    );
    std::fs::remove_file(f).unwrap();
    std::fs::remove_dir(dir).unwrap();
    code(&o, 2);
    has(
        &o,
        "seed A was given, but its child is not this seat's (a wrong seed or a wrong passphrase? check the seed words and its passphrase (a passphrase was given)): give the child's own words with `--seeds` and `--child N=A/24/0`",
    );
}

#[test]
fn jf2_18_hot_seat_remedy_entry_with_passphrase() {
    // Spec section 18 item 7 (j): the same remedy says "a passphrase was
    // given" when item 1 gave seed A one (here a wrong one).
    let fx = hot_fx();
    let p: Vec<String> = (0..4).map(|i| fx.plate(i)).collect();
    let wrong = mr_codec::corpus_m10a::SeedSpec::with_passphrase(0, "A-wrong", "pw");
    let s = seeds_of(&[&wrong]);
    let dir = std::env::temp_dir().join(format!("jf2_18_entry_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("pp.txt");
    std::fs::write(&f, "pw\n").unwrap();
    let pf = format!("1={}", f.display());
    let mut args = vec!["--keys"];
    args.extend(p.iter().map(String::as_str));
    args.extend([
        "--seeds",
        &s,
        "--passphrase-file",
        &pf,
        "--no-child-discovery",
    ]);
    let o = export_tip(&fx, &args);
    std::fs::remove_file(f).unwrap();
    std::fs::remove_dir(dir).unwrap();
    has(&o, "check the passphrase given for seed 1");
}

#[test]
fn jf2_19_missing_seat_remedy_on_stderr() {
    // J7 N4: with stdout redirected the terminal showed "seat 1 … missing"
    // and a refusal that says "named above". The remedy lines are on
    // stderr too.
    let fx = Fx::new(OH);
    let p0 = fx.plate(0);
    let o = export_tip(&fx, &["--keys", &p0, "--no-child-discovery"]);
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("warning: card 1: seat @1 (letter B, fingerprint "),
        "{e}"
    );
    assert!(
        e.contains("is missing: give its mk1 plate with `--keys`, or seed B with `--seeds`"),
        "{e}"
    );
    // And still on stdout.
    assert!(out(&o).contains("card 1: seat @1 (letter B"), "{}", out(&o));
}

#[test]
fn jf2_20_export_candidate_shows_own_fingerprint() {
    // J4 N5: a seed of the letter whose fingerprint is no seat's is tried
    // there as a candidate (spec L6358: `export` still tries each seed of
    // that letter there, with a loud warning). Its descriptor shows the
    // candidate's own fingerprint, never the card's (a key under another
    // master's fingerprint would claim a signer that is not its own), and
    // the warning says a wrong seed or a wrong passphrase.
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
    // @2's fingerprint, so `export` refuses as the other verbs do, with
    // item 4's text: exit 1, no descriptor, no `candidate:` line.
    code(&o, 1);
    let cand_fp = c1.seed().unwrap().master_fingerprint().to_string();
    let card_fp = fx.owners[2]
        .seed()
        .unwrap()
        .master_fingerprint()
        .to_string();
    let path = format!("/{}", fx.path(2).to_string().replace('\'', "h"));
    let o_out = out(&o);
    assert!(
        !o_out.contains(&format!("[{cand_fp}{path}")),
        "a descriptor on a refusal:\n{o_out}"
    );
    assert!(!o_out.contains("candidate:"), "{o_out}");
    let e = err(&o);
    assert!(
        e.contains(&format!(
            "mr: seat @2, letter C: no given seed has its fingerprint; seed 1 has this letter but fp {cand_fp}, not the card's {card_fp}: a wrong seed or a wrong passphrase? check the seed words and its passphrase (no passphrase was given), or give seat @2's mk1 plate with `--keys` (kits that do not hold seat @2's seed hold its mk1 plate; "
        )),
        "{e}"
    );
}

#[test]
fn jf2_21_export_hot_child_words_fill_entry() {
    // J6 N2: the hot child's own words filled the hot seat by the card's
    // fingerprint; the cheap-wallet entry uses them as its source, and
    // says which seed it used.
    let fx = hot_fx();
    let p: Vec<String> = (0..3).map(|i| fx.plate(i)).collect();
    let s = seeds_of(&[&fx.owners[3]]);
    let o = export_tip(&fx, &["--keys", &p[0], &p[1], &p[2], "--seeds", &s]);
    code(&o, 0);
    let t = out(&o);
    assert!(!t.contains("seed A not given"), "{t}");
    let fp = fx.owners[3]
        .seed()
        .unwrap()
        .master_fingerprint()
        .to_string();
    assert!(
        t.contains(&format!(
            "seed 1 (the hot seat's own words, fp {fp}; it filled hot seat @3 by the card's fingerprint)"
        )),
        "{t}"
    );
    assert!(t.contains(&format!("tr([{fp}/86h/1h/0h]")), "{t}");
}

#[test]
fn jf2_23_quorum_in_for_spend_and_export_labels() {
    // J2 N11: the path list and the export labels show the quorum the
    // role table shows ("3 of @0, …"), a single-key path its key.
    let fx = Fx::new("wsh(or_d(multi(3,@0,@1,@2,@3,@4),and_v(v:pkh(@5),older(52560))))");
    let o = export_plates(&fx, &["--no-child-discovery"]);
    code(&o, 0);
    let t = out(&o);
    assert!(
        t.contains(
            "; 3 of @0, @1, @2, @3, @4 any time; @5 each UTXO's confirmation + 52,560 blocks (328 to 402 days)"
        ),
        "{t}"
    );
    let all: Vec<usize> = (0..6).collect();
    let sd = seeds(&fx, &all);
    let o = mr(&{
        let mut a = args("member", &fx.strings(), &[]);
        a.extend(
            [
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
                "--for-spend",
                "--seeds",
                &sd,
            ]
            .map(String::from),
        );
        a
    });
    code(&o, 0);
    let e = err(&o);
    assert!(
        e.contains("  path 3 of @0, @1, @2, @3, @4: your seeds sign it; open now"),
        "{e}"
    );
    assert!(
        e.contains("  path @5: your seeds sign it; opens 52,560 blocks (328 to 402 days) after each UTXO confirms"),
        "{e}"
    );
}

/// `member --for-spend` of `fx` (every owner's seed) in `form`.
fn m2_for_spend(fx: &Fx, form: &str) -> std::process::Output {
    let all: Vec<usize> = (0..fx.owners.len()).collect();
    let sd = seeds(fx, &all);
    let mut a = args("member", &fx.strings(), &[]);
    a.extend(
        [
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
            "--for-spend",
            "--as",
            form,
            "--seeds",
            &sd,
        ]
        .map(String::from),
    );
    mr(&a)
}

#[test]
fn jf2_22_for_spend_policy_recipe_names_policy() {
    // J3 N1: under `--as policy` stdout is a policy, not JSON; the recipe
    // says so, and step (4) names the runnable `member … --for-spend --as
    // policy` (plain `mr member --as policy` refuses an heir past the
    // deadline).
    let fx = Fx::new(OH);
    let o = m2_for_spend(&fx, "policy");
    code(&o, 0);
    let e = err(&o);
    assert!(!e.contains("import the JSON on stdout"), "{e}");
    // Batch B (R2-S5): the commands are written out; the JSON step says the
    // policy run is not the JSON, and step (4) names the policy run.
    assert!(
        e.contains(
            "save the JSON (this run printed a policy: the JSON is the descriptor form's): `mr member "
        ),
        "{e}"
    );
    assert!(
        e.contains("(4) sign on the signers that registered the member's policy: run `mr member ")
            && e.contains(" --for-spend --as policy --height "),
        "{e}"
    );
    assert!(
        !e.contains("(`mr member --as policy`)") && !e.contains("your own `member --as policy`"),
        "{e}"
    );
    // The descriptor form keeps step (1) and names the same step (4).
    let o = m2_for_spend(&fx, "descriptor");
    code(&o, 0);
    let e = err(&o);
    assert!(
        e.contains("save the JSON (stdout of this run): `mr member "),
        "{e}"
    );
    assert!(
        e.contains("(4) sign on the signers that registered the member's policy: run `mr member ")
            && e.contains(" --for-spend --as policy --height "),
        "{e}"
    );
}

#[test]
fn jf2_24_open_row_refusal_no_accept_deadline() {
    // J1 N5: an open row's lock is lifted by `--open-slot`; the refusal
    // does not also demand `--accept-deadline`.
    let fx = Fx::new(OH).rows(&["keep open"]);
    let all: Vec<usize> = (0..2).collect();
    let sd = seeds(&fx, &all);
    let run = |extra: &[&str]| {
        let mut a = args("address", &fx.strings(), &[]);
        a.extend(
            [
                "--network",
                "testnet",
                "--height",
                "1000000",
                "--time",
                "1900000000",
                "--epoch",
                "0",
                "--slot",
                "1",
                "--index",
                "0",
                "--seeds",
                &sd,
            ]
            .map(String::from),
        );
        a.extend(extra.iter().map(|s| (*s).to_owned()));
        mr(&a)
    };
    let o = run(&[]);
    code(&o, 8);
    let e = err(&o);
    assert!(e.contains("override: --open-slot"), "{e}");
    assert!(
        e.contains("(the open row's lock: `--open-slot` lifts this too)"),
        "{e}"
    );
    assert!(!e.contains("override: --accept-deadline"), "{e}");
    // `--open-slot` alone hands out the address.
    code(&run(&["--open-slot"]), 0);
}

#[test]
fn jf2_6_kids_warning_not_in_other_refusal() {
    // Review r3 N-2: a hot child's parent warning ("… is not this card's
    // parent") explains a refusal about the hot parent; in a refusal about
    // a missing seat it named the card's own right seat-0 seed.
    let mut fx = Fx::new(HOT);
    fx.owners[3] = mr_codec::corpus_m10a::SeedSpec::child(0, "A13", 24, 0);
    fx.bundle = Some(vec![child_entry(
        0,
        mr_codec::header::ChildLength::Words24,
        0,
        10,
        mr_codec::header::Purpose::Bip86,
    )]);
    let parent = mr_codec::corpus_m10a::SeedSpec::tag(0, "A13");
    // Seeds: seat 0's (letter A), seat 1's, the hot parent; seat 2's
    // (letter C) is neither given nor plated.
    let s = seeds_of(&[&fx.owners[0], &fx.owners[1], &parent]);
    let mut a = args("verify", &fx.strings(), &[]);
    a.extend(["--network", "testnet", "--seeds", &s].map(String::from));
    let o = mr(&a);
    code(&o, 2);
    lacks(&o, "is not this card's parent");
}

#[test]
fn jf2_14_against_seat_without_keys_or_fingerprints_compares_path() {
    // Review r3 M-1: a seat with no xpub and (on the md1 side) no
    // fingerprint still has an origin path on both sides: a different
    // path is another wallet.
    let at0 = Fx::new(MULTI).keyed(&[0]);
    let at1 = Fx::new(MULTI).keyed(&[1]);
    let strings = at1.card().md1_00().unwrap().strings;
    let refs: Vec<&str> = strings.iter().map(String::as_str).collect();
    let mut d = match refs[..] {
        [one] => md_codec::decode_md1_string(one).unwrap(),
        _ => md_codec::chunk::reassemble(&refs).unwrap(),
    };
    if let Some(v) = d.tlv.fingerprints.as_mut() {
        v.retain(|(k, _)| *k != 2);
    }
    let same = md_codec::chunk::split_unadmitted(&d).unwrap().join(" ");
    let mut path = mr_codec::card::resolved_paths(&d).unwrap()[2].clone();
    path.components.last_mut().unwrap().value += 1000;
    let mut over = d.tlv.origin_path_overrides.take().unwrap_or_default();
    over.retain(|(k, _)| *k != 2);
    over.insert(0, (2, path));
    d.tlv.origin_path_overrides = Some(over);
    let moved = md_codec::chunk::split_unadmitted(&d).unwrap().join(" ");
    let run = |md1: &str| {
        mr(&args(
            "verify",
            &at0.strings(),
            &["--network", "testnet", "--against", md1],
        ))
    };
    // The same paths pass (the md1 lacking seat 2's fingerprint is fine).
    code(&run(&same), 0);
    let o = run(&moved);
    let e = err(&o);
    assert_eq!(o.status.code(), Some(1), "{e}");
    assert!(
        e.contains("member (0, 0) does not match the md1 card at seat @2: its origin path is"),
        "{e}"
    );
}

// ---- Batch M3 (R2-25 .. R2-29, R2-S1 .. R2-S6, M2 review r1 leftovers) --------------

/// The note a test chain's tip check gives instead of the mainnet text
/// (errata E52 R2-27).
const TEST_CHAIN_NOTE: &str = "test chains do not keep 10-minute blocks: the tip check and the dates are rough; check the tip by hand";

#[test]
fn jf2_25_upgrade_remint_as_own_sibling_set_aside() {
    // J5 M-2: the owner re-mints a lost card and gives the card they have
    // as `--sibling`: it is this very card (same set id, same digest), not
    // another wallet on the same keys.
    let u = m13b_common::Up::new(m13b_common::OH);
    let first = u.run_in("");
    code(&first, 0);
    let card = m13b_common::card_of(&first);
    let id = c13::line_starting(&first, "set id: ");
    let digest = c13::line_starting(&first, "card digest: ");
    let mut again = u.clone();
    again.sibling = vec!["--sibling".into(), card.join(" ")];
    let o = again.run_in("");
    code(&o, 0);
    let t = out(&o);
    assert!(
        t.contains("is this card (same set id and digest): not its own sibling (§7): set aside"),
        "{t}\n{}",
        err(&o)
    );
    assert!(!err(&o).contains("collides"), "{}", err(&o));
    // The re-mint is the same card.
    assert_eq!(c13::line_starting(&o, "set id: "), id);
    assert_eq!(c13::line_starting(&o, "card digest: "), digest);
    assert_eq!(m13b_common::card_of(&o), card);
}

#[test]
fn jf2_25_upgrade_other_card_on_same_keys_still_collides() {
    // A card of another set id on the same keys is another wallet: still a
    // collision (spec §4), and the remedy is unchanged.
    let u = m13b_common::Up::new(m13b_common::OH);
    let first = u.run_in("");
    code(&first, 0);
    // The same keys with a different slot table: another set id.
    let other = u.clone().table(&["--preset", "classic"]);
    let o1 = other.run_in("");
    code(&o1, 0);
    let card = m13b_common::card_of(&o1);
    assert_ne!(
        c13::line_starting(&o1, "set id: "),
        c13::line_starting(&first, "set id: ")
    );
    let mut again = u.clone();
    again.sibling = vec!["--sibling".into(), card.join(" ")];
    let o = again.run_in("");
    code(&o, 2);
    let e = err(&o);
    assert!(e.contains("collides with set "), "{e}");
    assert!(e.contains("`create` on a new account"), "{e}");
}

#[test]
fn jf2_26_upgrade_funded_index_1000_warns() {
    // J5 M-5: `address --index 1500` warns that the heir's quick scan may
    // not reach it; `upgrade --funded-address … --index 1500` was silent.
    let mut u = m13b_common::Up::new(m13b_common::OH);
    u.witness = m13b_common::W::Funded {
        index: 1500,
        change: false,
    };
    let o = u.run_in("");
    code(&o, 0);
    let e = err(&o);
    assert!(
        e.contains("warning: the funded address's `--index` is 1500: the heir's quick scan reaches index 1500 only while"),
        "{e}"
    );
    assert!(
        e.contains("the heir needs `--history` or `--next` to reach it"),
        "{e}"
    );
    // Index 999 and 7 are quiet.
    for i in [7u32, 999] {
        let mut q = u.clone();
        q.witness = m13b_common::W::Funded {
            index: i,
            change: false,
        };
        let o = q.run_in("");
        code(&o, 0);
        assert!(!err(&o).contains("quick scan"), "{i}: {}", err(&o));
    }
}

/// A tip a real testnet3 chain has: height and time far from the genesis
/// anchor at 10 minutes a block.
const TESTNET_TIP: (&str, &str) = ("4800000", "1760000000");

#[test]
fn jf2_27_every_tip_verb_testnet_no_false_alarm() {
    // J1 N6, J3 N5: on testnet3 no verb says "disagree by N days … use a
    // current release or `--accept-tip`"; one line says the dates are
    // rough.
    let fx = Fx::new(OH);
    let all_seats: Vec<usize> = (0..2).collect();
    let sd = seeds(&fx, &all_seats);
    let mut runs: Vec<(&str, std::process::Output)> = Vec::new();
    let tip = ["--height", TESTNET_TIP.0, "--time", TESTNET_TIP.1];
    let cur: Vec<&str> = [&["--network", "testnet", "--lead", "1y"][..], &tip[..]].concat();
    runs.push(("current", mr(&args("current", &fx.strings(), &cur))));
    let mem: Vec<&str> = [
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--seeds",
            &sd,
        ][..],
        &tip[..],
    ]
    .concat();
    runs.push(("member", mr(&args("member", &fx.strings(), &mem))));
    let addr: Vec<&str> = [
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--index",
            "0",
            "--seeds",
            &sd,
        ][..],
        &tip[..],
    ]
    .concat();
    runs.push(("address", mr(&args("address", &fx.strings(), &addr))));
    let exp: Vec<&str> = [&["--network", "testnet", "--seeds", &sd][..], &tip[..]].concat();
    runs.push(("export", mr(&args("export", &fx.strings(), &exp))));
    for (verb, o) in &runs {
        let t = all(o);
        for bad in ["disagree", "current release", "--accept-tip`", "anchor"] {
            assert!(!t.contains(bad), "{verb}: {bad}\n{t}");
        }
        assert!(
            err(o).contains(&format!("warning: {TEST_CHAIN_NOTE}")),
            "{verb}\n{t}"
        );
        assert_eq!(t.matches(TEST_CHAIN_NOTE).count(), 1, "{verb}\n{t}");
    }
}

#[test]
fn jf2_27_signet_still_checked() {
    // Signet keeps 10-minute blocks and the §7a rehearsal is built on its
    // anchor: a tip off it still warns as before.
    let fx = Fx::new(OH).network(Network::Signet);
    let o = mr(&args(
        "current",
        &fx.strings(),
        &[
            "--network",
            "signet",
            "--height",
            "1000000",
            "--time",
            "1700000000",
            "--lead",
            "1y",
        ],
    ));
    has(&o, "disagree by");
    has(&o, "check `--height` and `--time`");
    has(&o, "getblockchaininfo`) or `--accept-tip`");
    lacks(&o, TEST_CHAIN_NOTE);
}

#[test]
fn jf2_28_negative_anchor_age_names_time() {
    // J5 M-3: `--time` before the mainnet anchor.
    let fx = Fx::new(OH).network(Network::Main);
    let o = mr(&args(
        "current",
        &fx.strings(),
        &[
            "--network",
            "main",
            "--height",
            "916000",
            "--time",
            "1700000000",
            "--lead",
            "30",
            "--accept-tip",
        ],
    ));
    let t = all(&o);
    assert!(
        t.contains(
            "the tip's time is 157 days before this release's anchor (2024-04-20): check `--time`"
        ),
        "{t}"
    );
    assert!(!t.contains("-157") && !t.contains("days old"), "{t}");
}

#[test]
fn jf2_29_units_template_preset() {
    // J2 N9, J1 #16: `units --scheme <name>` lists the preset's
    // units; no template to retype from the spec.
    for name in ["owner-heir", "2of3-heir", "owner-heir-tr"] {
        let t = c13::preset_template(name);
        let want = mr(&["units", t, "--network", "testnet"]);
        code(&want, 0);
        let got = mr(&["units", "--scheme", name, "--network", "testnet"]);
        code(&got, 0);
        assert_eq!(out(&got), out(&want), "{name}");
    }
    // An unknown preset names the presets; a template beside it, and
    // neither, are usage errors.
    let o = mr(&["units", "--scheme", "nope"]);
    code(&o, 2);
    has(&o, "`--scheme`: the presets are owner-heir");
    code(&mr(&["units", "wsh(pk(@0))", "--scheme", "owner-heir"]), 64);
    code(&mr(&["units"]), 64);
}

#[test]
fn jf2_s1_decode_prints_network_line() {
    // J1 #12: `member` prints "network: testnet, coin type 1"; `decode`
    // printed no network at all.
    for (net, line) in [
        (Network::Testnet, "network: testnet, coin type 1"),
        (Network::Main, "network: main, coin type 0"),
        (Network::Signet, "network: signet, coin type 1"),
    ] {
        let fx = Fx::new(OH).network(net);
        let o = mr(&args(
            "decode",
            &fx.strings(),
            &["--network", &net.to_string()],
        ));
        code(&o, 0);
        assert!(out(&o).lines().any(|l| l == line), "{net}\n{}", out(&o));
    }
}

#[test]
fn jf2_s1_decode_dates_deadlines_off_mainnet() {
    // J1 #12: off mainnet the deadlines were dated nowhere. Signet keeps
    // 10-minute blocks, so its heights are dated from its anchor; testnet
    // and regtest are not, and say why once (R2-27's reading).
    let dated = |net: Network| {
        let fx = Fx::new(OH).network(net);
        let o = mr(&args(
            "decode",
            &fx.strings(),
            &["--network", &net.to_string()],
        ));
        code(&o, 0);
        out(&o)
    };
    let s = dated(Network::Signet);
    assert!(
        s.lines()
            .any(|l| l.contains("deadline height") && l.contains("(estimated between 20")),
        "{s}"
    );
    for net in [Network::Testnet, Network::Regtest] {
        let t = dated(net);
        assert!(
            !t.lines()
                .any(|l| l.contains("deadline height") && l.contains("(≈ ")),
            "{net}\n{t}"
        );
        assert!(
            t.lines().any(|l| l
                == "heights are not dated on this network: test chains do not keep 10-minute blocks (give a tip to `member` or `address` for a rough date)"),
            "{net}\n{t}"
        );
    }
}

#[test]
fn jf2_s2_member_md1_prints_runnable_md_command() {
    // J1 #14: `md … --seat '@0=413e4'` cannot be run; the line now is the
    // whole command J1 confirmed runs and matches.
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let o = mr(&args(
        "member",
        &fx.strings(),
        &[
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
            "--as",
            "md1",
            "--keys",
            &p0,
            &p1,
            "--seat-check",
            &fx.seat_check(0),
            "--seat-check",
            &fx.seat_check(1),
        ],
    ));
    code(&o, 0);
    let t = out(&o);
    let md1: Vec<String> = t
        .lines()
        .skip_while(|l| *l != "md1 card:")
        .skip(1)
        .take_while(|l| l.starts_with("  md1"))
        .map(|l| l.trim().to_owned())
        .collect();
    assert!(!md1.is_empty(), "{t}");
    let cmd: Vec<&str> = t
        .lines()
        .filter(|l| l.starts_with("md descriptor "))
        .collect();
    assert_eq!(cmd.len(), 1, "{t}");
    let want = format!(
        "md descriptor {} --network testnet --from-mk1 {} {} --seat '@0={}' --seat '@1={}'",
        md1.join(" "),
        p0,
        p1,
        mr_codec::plates::chunk_set_id(p0.split_whitespace().next().unwrap())
            .map(|i| format!("{i:05x}"))
            .unwrap(),
        mr_codec::plates::chunk_set_id(p1.split_whitespace().next().unwrap())
            .map(|i| format!("{i:05x}"))
            .unwrap(),
    );
    assert_eq!(cmd[0], want, "{t}");
    assert!(!t.contains("md … --seat"), "{t}");
    // Fish-safe: no heredoc, no command substitution, single quotes only.
    assert!(
        !cmd[0].contains("<<") && !cmd[0].contains("$("),
        "{}",
        cmd[0]
    );
}

#[test]
fn jf2_s3_current_prints_deadline_and_lead() {
    // J1 #15: `current` printed the epoch only. It prints the answered
    // member's deadline with its date and the lead achieved.
    let fx = Fx::new(OH);
    let o = mr(&args(
        "current",
        &fx.strings(),
        &[
            "--network",
            "signet",
            "--height",
            "1000000",
            "--time",
            "1900000000",
            "--lead",
            "1y",
            "--accept-tip",
        ],
    ));
    code(&o, 0);
    let t = out(&o);
    let l = t
        .lines()
        .find(|l| l.contains("deadline height "))
        .unwrap_or_else(|| panic!("{t}"));
    // "slot 0 at epoch E: deadline height H (≈ DATE); lead achieved D days"
    let rest = l.split("deadline height ").nth(1).unwrap();
    let h: i64 = rest
        .split(' ')
        .next()
        .unwrap()
        .replace(',', "")
        .parse()
        .unwrap();
    let days: i64 = l
        .split("lead achieved ")
        .nth(1)
        .unwrap()
        .split(' ')
        .next()
        .unwrap()
        .replace(',', "")
        .parse()
        .unwrap();
    assert_eq!(days, (h - 1_000_000) * 540 / 86_400, "{l}");
    assert!(l.contains("(estimated between 20"), "{l}");
    assert!(l.starts_with("slot 0 at epoch "), "{l}");
}

#[test]
fn jf2_s3_current_epochless_text_unchanged() {
    // The epoch-0 text is fixed (spec L10298): no deadline line.
    let fx = Fx::new(OLDER);
    let o = mr(&args(
        "current",
        &fx.strings(),
        &[
            "--network",
            "signet",
            "--lead",
            "1y",
            "--accept-tip",
            "--height",
            "1000000",
            "--time",
            "1900000000",
        ],
    ));
    code(&o, 0);
    has(&o, "one epoch (no delta): every slot is at epoch 0");
    lacks(&o, "lead achieved");
}

#[test]
fn jf2_s6_verify_mistyped_ms1_next_step() {
    // J7 F7: the typo message had no next step.
    let fx = Fx::new(OH);
    let good = fx.ms1(0);
    let mut bad: Vec<char> = good.chars().collect();
    let at = bad.len() - 20;
    bad[at] = if bad[at] == 'q' { 'p' } else { 'q' };
    let bad: String = bad.into_iter().collect();
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &bad],
    ));
    code(&o, 2);
    let e = err(&o);
    // Item T: the `ms repair` line it names, run as printed with the
    // mistyped plate on stdin, corrects it (ms-cli exit 20: corrected, verify).
    let (cmd, run) = crate::jf8_pr64::ms_repair_as_printed(&e, &bad);
    if let Some((rc, out, se)) = run {
        assert_eq!(rc, 20, "`{cmd}` as printed: {se}");
        assert!(out.lines().any(|l| l == good), "{out}");
    }
    assert_eq!(cmd, "ms repair --ms1 -");
    assert!(
        e.contains("seed 1: the ms1 plate does not verify: check it character by character against its engraving; `ms repair --ms1 -` corrects substitutions (after entering the ms1 string press Enter, then ctrl+d, or ctrl+z then Enter on Windows)"),
        "{e}"
    );
    assert!(!e.contains(&bad[10..30]), "{e}");
}

#[test]
fn jf2_n1_snapshots_carry_no_assertion_line() {
    // M2 review r1 N-1: insta's `assertion_line:` header is not content.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let mut bad = Vec::new();
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "snap") {
            let t = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
            if t.lines().any(|l| l.starts_with("assertion_line:")) {
                bad.push(p.file_name().unwrap().to_string_lossy().into_owned());
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn jf2_n2_remedy_copy_on_stderr_only_when_stdout_redirected() {
    // M2 review r1 N-2: R2-19's remedy lines are on stderr for a run whose
    // stdout is redirected; on a terminal they print once.
    // (The rule is a unit test beside the code: `export::tests`.)
    let fx = Fx::new(OH);
    let p0 = fx.plate(0);
    let o = export_tip(&fx, &["--keys", &p0, "--no-child-discovery"]);
    code(&o, 2);
    // Both streams are pipes here: the stderr copy is present.
    assert!(err(&o).contains("warning: card 1: seat @1"), "{}", err(&o));
}

#[test]
fn jf2_m1_export_candidate_marked_on_stdout_and_heir_file() {
    // M2 review r1 Minor 1 (residual): the marker of a seed seated as a
    // fingerprint-failing candidate is on stdout and in the heir file too.
    let fx = Fx::new(MULTI);
    let p = plates(&fx);
    let c1 = mr_codec::corpus_m10a::SeedSpec::tag(2, "c1");
    let s = seeds_of(&[&c1]);
    let path = tmp_path("m3-candidate-heir.txt");
    let ps = path.to_string_lossy().into_owned();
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
            "--heir-file",
            &ps,
        ],
    );
    // Spec section 18 item 5 (architect P3 ruling): the card declares seat
    // @2's fingerprint, so `export` refuses with item 4's text: exit 1, no
    // `candidate:` line, no heir file.
    code(&o, 1);
    let cand_fp = c1.seed().unwrap().master_fingerprint().to_string();
    let card_fp = fx.owners[2]
        .seed()
        .unwrap()
        .master_fingerprint()
        .to_string();
    assert!(
        err(&o).contains(&format!(
            "mr: seat @2, letter C: no given seed has its fingerprint; seed 1 has this letter but fp {cand_fp}, not the card's {card_fp}: a wrong seed or a wrong passphrase? check the seed words and its passphrase (no passphrase was given), or give seat @2's mk1 plate with `--keys` (kits that do not hold seat @2's seed hold its mk1 plate; "
        )),
        "{}",
        err(&o)
    );
    assert!(!out(&o).contains("candidate:"), "{}", out(&o));
    assert!(!path.exists(), "an heir file on a refusal");
}

// ---- Nits batch A: R2-30 … R2-42 (errata E52) ----

/// The owner-heir card with an open row (slot 1).
fn na_open() -> Fx {
    Fx::new(OH).rows(&["keep open"])
}

#[test]
fn jf2_30_pre_genesis_height_one_undated() {
    // J1 N7, J2 N12, J3 N6: height 1 was dated "≈ 2013-02-04", a date
    // before the chain existed; it is an open row.
    let o = export_plates(&na_open(), &[]);
    code(&o, 0);
    let t = out(&o);
    assert!(
        !t.contains("2013-02-04")
            && !t.contains("height 1 (≈")
            && !t.contains("height 1 (estimated between"),
        "{t}"
    );
    assert!(
        t.contains("@1 from height 1 (any time, an open row)"),
        "{t}"
    );
}

#[test]
fn jf2_30_height_at_or_below_tip_reached_not_dated() {
    // A height the tip has passed is "reached": its date moved with the
    // tip. `export`'s labels, its epoch-span line and the deadline lines.
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let o = export(
        &fx,
        &[
            "--keys",
            &p[0],
            &p[1],
            "--height",
            "1300000",
            "--time",
            "1900000000",
        ],
    );
    code(&o, 0);
    let t = out(&o);
    assert!(t.contains("@1 from height 1,260,000 (reached)"), "{t}");
    assert!(
        t.contains("deadlines from height 1,260,000 (reached) to"),
        "{t}"
    );
    // `member`: the refused deadline names the height without a date.
    let sd = seeds(&fx, &[0, 1]);
    let o = mr(&args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--height",
            "1300000",
            "--time",
            "1900000000",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--seeds",
            &sd,
        ],
    ));
    code(&o, 8);
    let e = err(&o);
    assert!(
        e.contains("deadline: height 1,260,000 (reached): already past"),
        "{e}"
    );
    // A height still ahead keeps its estimated date.
    let o = export_plates(&fx, &[]);
    assert!(
        out(&o).contains("@1 from height 1,260,000 (estimated between 20"),
        "{}",
        out(&o)
    );
}

#[test]
fn jf2_31_member_prints_each_deadline_once() {
    // J1 N8, J5 N-3: "slot 0 at epoch 0: deadline height …" and
    // "deadline: height …" said the same thing twice.
    let fx = Fx::new(OH);
    let sd = seeds(&fx, &[0, 1]);
    let mut a = args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--seeds",
            &sd,
        ],
    );
    a.extend(tip_args());
    let o = mr(&a);
    code(&o, 0);
    let t = all(&o);
    assert_eq!(
        t.matches("height 1,260,000 (estimated between").count(),
        1,
        "{t}"
    );
}

/// The first number and duration text of `create`'s "heir's default scan"
/// line: descriptors and the text after them.
fn create_scan_line(o: &std::process::Output) -> (u64, String) {
    let l = out(o)
        .lines()
        .find(|l| l.starts_with("the heir's default scan (horizon "))
        .unwrap_or_else(|| panic!("no scan line:\n{}", out(o)))
        .to_owned();
    let (head, time) = l.rsplit_once(", ").expect("time");
    let n = head
        .split(", ")
        .last()
        .and_then(|h| h.split(' ').next())
        .map(|d| d.replace(',', "").parse::<u64>().expect("descriptors"))
        .expect("n");
    (n, time.to_owned())
}

#[test]
fn jf2_32_create_scan_time_is_exports() {
    // J1 N9: `create` said "≈ 60 seconds" where `export` said "about 2
    // minutes" for the same scan. One estimator: `export`'s, over the main
    // and the probe scripts and calls.
    use mr_codec::export::{batch_count, duration_text, scan_seconds};
    let o = m2_oh().run();
    code(&o, 0);
    let (n, time) = create_scan_line(&o);
    let want = duration_text(scan_seconds(
        n * 1_000 + n * 100,
        batch_count(n, 1_000) + batch_count(n, 100),
    ));
    assert_eq!(time, want, "{}", out(&o));
    // And `export` of the card with that many descriptors says the same.
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &[]);
    let t = out(&o);
    let run = t
        .lines()
        .find(|l| l.starts_with("this run: "))
        .expect("run");
    let nd: u64 = run
        .trim_start_matches("this run: ")
        .split(' ')
        .next()
        .unwrap()
        .replace(',', "")
        .parse()
        .unwrap();
    let want = duration_text(scan_seconds(
        nd * 1_100,
        batch_count(nd, 1_000) + batch_count(nd, 100),
    ));
    assert!(run.ends_with(&want), "{run} / {want}");
}

#[test]
fn jf2_33_wallet_name_only_where_a_call_holds_it() {
    // J3 N4: the quick-scan note said "replace WALLET_NAME" with no
    // WALLET_NAME in any call; `--history`'s import calls hold it.
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    assert!(!out(&o).contains("WALLET_NAME"), "{}", out(&o));
    let o = export_plates(&fx, &["--history"]);
    code(&o, 0);
    assert!(
        out(&o).contains("delete the lines you do not want run, replace WALLET_NAME, and run"),
        "{}",
        out(&o)
    );
    // The heir file follows its own content.
    let path = tmp_path("r2-33-heir.txt");
    let ps = path.to_string_lossy().into_owned();
    let o = export_plates(&fx, &["--heir-file", &ps]);
    code(&o, 0);
    let h = std::fs::read_to_string(&path).unwrap();
    assert!(!h.contains("WALLET_NAME"), "{h}");
}

#[test]
fn jf2_34_out_of_range_slot_and_epoch_give_the_range() {
    // J3 N7: "slot 17 does not exist: the card has 17 slots" gave no
    // range, nor did the epoch refusal.
    let fx = na_open();
    let sd = seeds(&fx, &[0, 1]);
    let run = |e: &str, s: &str| {
        let mut a = args(
            "member",
            &fx.strings(),
            &[
                "--network",
                "testnet",
                "--epoch",
                e,
                "--slot",
                s,
                "--seeds",
                &sd,
            ],
        );
        a.extend(tip_args());
        mr(&a)
    };
    let o = run("0", "5");
    code(&o, 2);
    assert!(
        err(&o).contains("slot 5 does not exist: the card has 2 slots; slots are 0 … 1"),
        "{}",
        err(&o)
    );
    let one = Fx::new(OH);
    let sd1 = seeds(&one, &[0, 1]);
    let mut a = args(
        "member",
        &one.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "3",
            "--seeds",
            &sd1,
        ],
    );
    a.extend(tip_args());
    let o = mr(&a);
    assert!(
        err(&o).contains("slot 3 does not exist: the card has 1 slot; its only slot is 0"),
        "{}",
        err(&o)
    );
    let last = fx.card().evaluator().last_existing_epoch().unwrap();
    let o = run("20000", "0");
    code(&o, 2);
    assert!(
        err(&o).contains(&format!(
            "epoch 20000 does not exist on this card: the last valid epoch is {} (spec §5)",
            mr_codec::tip::fmt_int(i128::from(last))
        )),
        "{}",
        err(&o)
    );
}

#[test]
fn jf2_35_exhaustive_says_its_output_size() {
    // J3 N8: `--exhaustive` wrote ~956 MB to stdout with no word first.
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--exhaustive"]);
    code(&o, 0);
    assert!(
        o.stdout.len() >= 1_000_000,
        "fixture too small: {}",
        o.stdout.len()
    );
    let e = err(&o);
    let w = e
        .lines()
        .find(|l| l.starts_with("warning: `--exhaustive` writes about "))
        .unwrap_or_else(|| panic!("no size warning:\n{e}"));
    assert!(w.contains(" MB to stdout"), "{w}");
    // Under test stdout is a pipe, so the not-a-terminal wording (E53).
    assert!(w.contains("keep that output as a file"), "{w}");
    // A default scan is small and draws none.
    let o = export_plates(&fx, &[]);
    assert!(!err(&o).contains("writes about"), "{}", err(&o));
}

#[test]
fn jf2_36_older_only_path_opens_after_confirmation() {
    // J2 N15, J4 N9: "open now, then 409 days after each UTXO confirms"
    // for a path with no absolute lock.
    let fx = Fx::new(OLDER);
    let sd = seeds(&fx, &[0, 1]);
    let mut a = args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--seeds",
            &sd,
        ],
    );
    a.extend(tip_args());
    let o = mr(&a);
    code(&o, 0);
    let t = all(&o);
    assert!(!t.contains("open now, then"), "{t}");
    assert!(
        t.lines().any(|l| l.contains("path @1:")
            && l.contains("; opens ")
            && l.ends_with(" after each UTXO confirms")),
        "{t}"
    );
}

#[test]
fn jf2_37_one_block_is_singular() {
    // J2 N8: "each UTXO's confirmation + 1 blocks".
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(1))))");
    let o = mr(&args("decode", &fx.strings(), &["--network", "testnet"]));
    code(&o, 0);
    let t = out(&o);
    assert!(
        t.contains("confirmation + 1 block (9 to 11 minutes)"),
        "{t}"
    );
    assert!(!t.contains("1 blocks"), "{t}");
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    assert!(
        out(&o).contains("confirmation + 1 block (9 to 11 minutes)"),
        "{}",
        out(&o)
    );
    assert!(!out(&o).contains("1 blocks"), "{}", out(&o));
}

#[test]
fn jf2_38_create_groups_identical_spending_costs() {
    // J2 N13: 17 near-identical "spending cost of member (0, s)" blocks.
    let o = m2_oh().table(&["--preset", "classic"]).run();
    code(&o, 0);
    let t = out(&o);
    let blocks = t
        .lines()
        .filter(|l| l.starts_with("spending cost of member"))
        .count();
    assert_eq!(blocks, 2, "{blocks} blocks:\n{t}");
    assert!(t.contains("spending cost of members (0, 0-14):"), "{t}");
    assert!(t.contains("spending cost of members (0, 15-16):"), "{t}");
    assert!(
        t.contains("  members (0, 0-14): minimum sensible deposit"),
        "{t}"
    );
}

#[test]
fn jf2_39_role_letter_refusal_lists_the_seats_letters() {
    // J2 N14, J1 #8: "role bob lists seed D, which no seat of this card
    // uses" did not say which letters the seats use.
    let o = c13::Cr::new(c13::MULTI)
        .roles(&["alice=creator:A,B,C", "bob=heir:D"])
        .run();
    code(&o, 2);
    assert!(
        err(&o).contains(
            "role bob lists seed D, which no seat of this card uses and no bundle entry names; the seats of this card use letters A, B, C: a seed's letter is the block its word 1 falls in (`letter X: word 1 …`)"
        ),
        "{}",
        err(&o)
    );
}

#[test]
fn jf2_40_verify_unconfirmed_seat_plural_and_remedy() {
    // J4 N10, F11: "seats @1 not confirmed … keep the card's fingerprints"
    // (a `create` option).
    let fx = Fx::new(c13::MULTI).no_fingerprints();
    let s = seeds(&fx, &[0, 1, 2]);
    let mut a = args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &s],
    );
    let o = mr(&a);
    code(&o, 2);
    assert!(
        err(&o).contains(
            "seats @0, @1, @2 are not confirmed: give their device records, exported at m/270028'/1'/0', m/270028'/1'/1' and m/270028'/1'/2', or mk1 plates with `--keys`"
        ),
        "{}",
        err(&o)
    );
    assert!(
        !err(&o).contains("keep the card's fingerprints"),
        "{}",
        err(&o)
    );
    let keyed = Fx::new(c13::MULTI).no_fingerprints().keyed(&[0, 1]);
    a = args(
        "verify",
        &keyed.strings(),
        &[
            "--network",
            "testnet",
            "--seeds",
            &seeds(&keyed, &[0, 1, 2]),
        ],
    );
    let o = mr(&a);
    code(&o, 2);
    assert!(
        err(&o).contains(
            "seat @2 is not confirmed: give its device record, exported at m/270028'/1'/2', or mk1 plate with `--keys`"
        ),
        "{}",
        err(&o)
    );
}

#[test]
fn jf2_41_policy_header_names_your_seed() {
    // J4 F5: the header listed plate-filled seats too, with nothing like
    // "your seed: @1".
    let fx = Fx::new(OH);
    let (p0, sd) = (fx.plate(0), seeds(&fx, &[1]));
    let mut a = args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--as",
            "policy",
            "--seeds",
            &sd,
            "--keys",
            &p0,
            "--seat-check",
            &fx.seat_check(0),
        ],
    );
    a.extend(tip_args());
    let o = mr(&a);
    code(&o, 0);
    assert!(
        out(&o).contains(
            "policy (for registration on a signer holding one of seats @0, @1; your seed: @1):"
        ),
        "{}",
        out(&o)
    );
}

#[test]
fn jf2_42_record_parse_errors_name_the_fault() {
    // J4 N8: "the xpub" / "the path" for a derivation suffix or an `m/`.
    let fx = Fx::new(OH);
    let r = fx.record(0);
    refused_everywhere(
        &format!("{r}/<0;1>/*"),
        "key 1: not a `[fingerprint/path]xpub` record: the xpub is followed by a derivation suffix (such as `/<0;1>/*` or `/0/*`): give the account key alone",
    );
    refused_everywhere(
        &format!("{r}/0/*"),
        "the xpub is followed by a derivation suffix",
    );
    let (fp, rest) = r.split_once('/').unwrap();
    refused_everywhere(
        &format!("{fp}/m/{rest}"),
        "key 1: not a `[fingerprint/path]xpub` record: the path begins with `m/` inside the brackets: write the steps alone, `[fingerprint/84h/0h/0h]`",
    );
}

#[test]
fn jf2_m3r1_m4_partial_md_command_says_so() {
    // Review M3 r1 M-4: a member seated by one plate and one seed prints a
    // command that seats the plate-filled seat only; it says so.
    let fx = Fx::new(OH);
    let (p0, sd) = (fx.plate(0), seeds(&fx, &[1]));
    let mut a = args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--as",
            "md1",
            "--seeds",
            &sd,
            "--keys",
            &p0,
            "--seat-check",
            &fx.seat_check(0),
        ],
    );
    a.extend(tip_args());
    let o = mr(&a);
    code(&o, 0);
    // Re-pinned for journeys r8 R8-12 (spec PR 64 (8), errata E58 Part C):
    // md-cli seats every slot or none, so the partial command is not
    // printed: no command, and a note names the seat a seed fills.
    assert!(
        !out(&o).lines().any(|l| l.starts_with("md descriptor ")),
        "{}",
        out(&o)
    );
    assert!(
        err(&o).contains(
            "no `md descriptor` command: md seats only mk1 plates, and seat @1 is filled by seed 1: give seat @1's mk1 plate to get one (`mr member --as descriptor` prints this member's descriptor)"
        ),
        "{}",
        err(&o)
    );
    // Plates for every seat: no note.
    let (p1, sd0) = (fx.plate(1), seeds(&fx, &[0]));
    let _ = sd0;
    let mut a = args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--as",
            "md1",
            "--keys",
            &p0,
            &p1,
            "--seat-check",
            &fx.seat_check(0),
            "--seat-check",
            &fx.seat_check(1),
        ],
    );
    a.extend(tip_args());
    let o = mr(&a);
    code(&o, 0);
    assert!(!err(&o).contains("stays without its key"), "{}", err(&o));
}

// ---- nits batch B (R2-43 ... R2-55, R2-S5, R2-S7, R2-S8) ----

#[test]
fn jf2_43_decode_lone_chunk_names_missing() {
    // J7 N8: `decode` of one chunk names the missing chunks, in `repair`'s
    // words.
    let big = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    let chunks = big.strings();
    let n = chunks.len();
    assert!(n >= 2);
    let missing = if n == 2 {
        "chunk 1 is missing".to_owned()
    } else {
        format!("chunks 1-{} are missing", n - 1)
    };
    let o = mr(&["decode", "--network", "testnet", &chunks[0]]);
    code(&o, 2);
    has(
        &o,
        &format!(
            "this string is chunk 0 of a {n}-chunk card (chunks are numbered from 0), not a card on its own: {missing}; give all {n} chunks together"
        ),
    );
    lacks(&o, "indexes from 0");
    lacks(&o, "supply all");
}

/// A `create` with the owner-heir preset, seeds A and B given.
fn oh_seeds() -> c13::Cr {
    c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .seeds_of(&[0, 1])
}

#[test]
fn jf2_44_bundle_caveat_once_per_seed() {
    // J7 N9: the "covers seed A only, not its BIP-85 children …" caveat
    // was repeated on each of 15 bundle lines; it is printed once per seed
    // (and once for `held`), the later lines of that seed pointing back.
    let o = oh_seeds()
        .with(&[
            "--bundle-account",
            "A:84:0",
            "--bundle-account",
            "A:84:1",
            "--bundle-account",
            "A:86:0",
            "--bundle-account",
            "B:84:0",
            "--bundle-account",
            "B:84:1",
            "--bundle-account",
            "held:84:0",
            "--bundle-account",
            "held:84:1",
        ])
        .run();
    c13::ok(&o);
    let ls = c13::lines(&o);
    let full = |l: &String| l.contains("needs its own entry by its own letter");
    let covers = |who: &str| -> Vec<&String> {
        ls.iter()
            .filter(|l| l.contains(&format!(": covers {who} only, not ")))
            .collect()
    };
    for (who, n) in [
        ("seed A", 3),
        ("seed B", 2),
        ("every seed you give `export` (at most 16)", 2),
    ] {
        let v = covers(who);
        assert_eq!(v.len(), n, "{who}: every entry still says what it covers");
        assert_eq!(v.iter().filter(|l| full(l)).count(), 1, "{who}: {v:?}");
        assert!(full(v[0]), "{who}: the first line carries it: {v:?}");
        for l in &v[1..] {
            assert!(
                l.ends_with(
                    "BIP-85 children (the caveat is printed at the first such entry above)"
                ),
                "{l}"
            );
        }
    }
}

#[test]
fn jf2_45_export_tip_warning_no_accept_tip() {
    // J6 N6: `export` rejects `--accept-tip` (exit 2), so its tip warning
    // does not suggest it.
    let fx = Fx::new(OH).network(Network::Signet);
    let sd = seeds(&fx, &[0, 1]);
    let o = mr(&args(
        "export",
        &fx.strings(),
        &[
            "--network",
            "signet",
            "--seeds",
            &sd,
            "--height",
            "1000000",
            "--time",
            "1700000000",
        ],
    ));
    code(&o, 0);
    has(&o, "disagree by");
    has(&o, "check `--height` and `--time`");
    lacks(&o, "--accept-tip");
    // The verbs that take the flag keep the suggestion.
    let o = mr(&args(
        "current",
        &fx.strings(),
        &[
            "--network",
            "signet",
            "--lead",
            "1y",
            "--height",
            "1000000",
            "--time",
            "1700000000",
        ],
    ));
    has(&o, "check `--height` and `--time`");
    has(&o, "getblockchaininfo`) or `--accept-tip`");
}

#[test]
fn jf2_47_retired_child_named_once() {
    // J6 N7: two compromised sets with one hot child (a shared device)
    // listed "C/24/0 (… set 21c2…), C/24/0 (… set 5623…)"; one child, one
    // entry.
    let dev = "Alice's phone\n";
    let oh_hot = |round: u32| {
        let mut c = c13::Cr::preset("owner-heir")
            .with(&["--delta-blocks", "52560"])
            .roles(&["alice=creator:A", "bob=heir:B"])
            .hot_seat(0)
            .seeds_of(&[0, 1])
            .with(&["--hot", "@0", "--hot-child", "A:24"]);
        for j in 0..2 {
            c.rounds.insert(j, round);
        }
        c
    };
    let id_of = |o: &std::process::Output| {
        c13::line_starting(o, "set id: ")
            .trim_start_matches("set id: ")
            .to_owned()
    };
    let o = oh_hot(0).with(&["--first-hot-child", "A"]).run_in(dev);
    c13::ok(&o);
    let (s1, id1) = (c13::card_strings(&o).join(" "), id_of(&o));
    let o = oh_hot(1)
        .with(&["--sibling", &s1, "--hot-on", &id1])
        .run_in(dev);
    c13::ok(&o);
    let (s2, id2) = (c13::card_strings(&o).join(" "), id_of(&o));
    let o = oh_hot(2)
        .with(&[
            "--sibling",
            &s1,
            "--sibling",
            &s2,
            "--compromised",
            &id1,
            "--compromised",
            &id2,
        ])
        .run_in(dev);
    c13::ok(&o);
    let l = c13::line_starting(&o, "children of seed A retired by this create's inputs: ");
    assert_eq!(l.matches("A/24/0").count(), 1, "{l}");
    let (lo, hi) = if id1 < id2 {
        (&id1, &id2)
    } else {
        (&id2, &id1)
    };
    let _ = (lo, hi);
    assert!(
        l.contains(&format!(
            "A/24/0 (the hot child of compromised sets {id1}, {id2})"
        )) || l.contains(&format!(
            "A/24/0 (the hot child of compromised sets {id2}, {id1})"
        )),
        "{l}"
    );
}

#[test]
fn jf2_48_export_wrong_parent_once() {
    // J6 N8: a wrong parent (a seed of the parent's letter whose child is
    // not the hot seat's) was diagnosed three times on stderr; once per
    // seed. The stdout entry line stays.
    let fx = hot_fx();
    let typo = stranger(0, "jf48", false);
    let s = seeds_of(&[&typo]);
    let o = export_tip(&fx, &["--seeds", &s, "--no-child-discovery"]);
    code(&o, 1);
    let e = err(&o);
    let diag = e
        .lines()
        .filter(|l| {
            l.starts_with("warning: seed 1 ")
                && (l.contains("wrong parent") || l.contains("passphrase is wrong"))
        })
        .count();
    // Spec section 18 item 5 (architect P3 ruling): the card declares seat
    // @0's fingerprint, so `export` refuses first, with item 4's text, once.
    assert_eq!(diag, 0, "{e}");
    assert_eq!(
        e.matches("mr: seat @0, letter A: no given seed has its fingerprint; seed 1 has this letter but fp ")
            .count(),
        1,
        "{e}"
    );
    // The parent diagnoses are not printed: the refusal replaces them.
    assert!(
        !e.contains("seed 1 has letter A but its child 24/0 has letter"),
        "{e}"
    );
}

#[test]
fn jf2_49_for_spend_wait_in_days() {
    // J5 N-1: a lock six days out was "opens DATE (0.0 years)".
    let fx = Fx::new(OH).network(Network::Signet);
    let sd = seeds(&fx, &[0, 1]);
    let o = mr(&args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "signet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--height",
            "1259000",
            "--time",
            "1900000000",
            "--seeds",
            &sd,
        ],
    ));
    code(&o, 0);
    let l = err(&o)
        .lines()
        .find(|l| l.starts_with("  path @1: "))
        .unwrap_or_else(|| panic!("{}", err(&o)))
        .to_owned();
    assert!(
        l.contains("; is estimated to open between 20")
            && l.ends_with(", 1,000 blocks (6 to 8 days))"),
        "{l}"
    );
    lacks(&o, "0.0 years");
}

#[test]
fn jf2_50_upgrade_at_deadline_says_past() {
    // J5 N-2: at a tip equal to a height deadline the (0, 0) block said
    // "closer than --min-lead" and two lines later "spendable by the heir
    // path now". The deadline at the tip counts as past (E48 (a)).
    let u = m13b_common::Up::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1000000))))");
    let o = u.run();
    code(&o, 0);
    let ls = c13::lines(&o);
    let at = ls
        .iter()
        .position(|l| l == "(0, 0) deadlines:")
        .expect("the deadlines");
    assert!(
        ls[at + 1].starts_with("  deadline: height 1,000,000 (")
            && ls[at + 1].ends_with("): past (spends in the next block)"),
        "{}",
        ls[at + 1]
    );
    has(&o, "spendable by the heir path now");
    lacks(&o, "closer than --min-lead");
    // A deadline one block ahead, under the lead, keeps the lead text.
    let u = m13b_common::Up::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1000001))))");
    let o = u.run();
    code(&o, 0);
    has(&o, "closer than --min-lead to the tip");
}

#[test]
fn jf2_52_upgrade_mr1_after_keys_is_named() {
    // J5 N-5: `upgrade --keys K1 K2 <mr1>` gave clap's "required <md1
    // card> not provided"; the card typed after the keys is hoisted, so
    // the refusal names it.
    let fx = Fx::new(OH);
    let mut a: Vec<String> = vec![
        "upgrade".into(),
        "--network".into(),
        "testnet".into(),
        "--keys".into(),
        format!("@0={}", fx.record(0)),
        format!("@1={}", fx.record(1)),
    ];
    a.extend(fx.strings());
    let o = mr(&a);
    code(&o, 2);
    has(&o, "an md1 card argument is an mr1 string (not echoed)");
    lacks(&o, "required");
}

#[test]
fn jf2_53_upgrade_seed_for_unkeyed_seat_says_key_needed() {
    // J5 N-6: `upgrade --seeds S` for a seat the md1 does not key said
    // "`mr` never generates a seed"; the seed is given, so say why its
    // xpub is still needed.
    let mut u = m13b_common::Up::new(m13b_common::OH);
    u.no_key = vec![1];
    let s = seeds_arg(&[&u.owners[1]]);
    u.extra = vec!["--seeds".into(), s];
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "@1 has no key: the md1 card carries no xpub for it, so give it as `--keys @1=KEY`, KEY its mk1 plate or the `[fingerprint/path]xpub` record its signer exports at m/48'/1'/1'/2'; a seed given in `--seeds` checks a key's letter and supplies no key: `upgrade` keeps the md1's keys",
    );
    lacks(&o, "never generates a seed");
    // Re-pinned by JF8 Part E (spec PR 67 (13), review r1 N-5): KEY is
    // named as `create`'s is; "give seat @1's xpub" asked for a bare xpub,
    // which is refused for want of its origin.
    lacks(&o, "so give seat @1's xpub");
    // No seed given: the older text.
    let mut u = m13b_common::Up::new(m13b_common::OH);
    u.no_key = vec![1];
    let o = u.run();
    code(&o, 2);
    has(&o, "`mr` never generates a seed");
}

#[test]
fn jf2_54_missing_inputs_exit_codes() {
    // J5 N-7, J1 #9: the spec's closed list of usage errors (§7, L8594-8610)
    // does not name these, so they are refusals (exit 1); E51's erratum
    // names a missing tip (exit 2). E52 R2-54 records the owner's choice.
    let strip = |a: &mut Vec<String>, flag: &str, values: usize| {
        let i = a.iter().position(|x| x == flag).expect(flag);
        a.drain(i..=i + values);
    };
    let base = c13::Cr::preset("owner-heir").with(&["--delta-blocks", "52560"]);
    // The tip: usage error.
    let mut a = base.args();
    strip(&mut a, "--height", 1);
    strip(&mut a, "--time", 1);
    code(&mr(&a), 2);
    // The delta (a height after() with no `--delta-blocks`): a refusal.
    let mut c = c13::Cr::new(c13::OH);
    c.table = vec!["--preset".into(), "classic".into()];
    let o = c.run();
    code(&o, 2);
    has(&o, "give `--delta-blocks N`");
    // A participant's role: a refusal.
    let mut a = base.args();
    while a.iter().any(|x| x == "--role") {
        strip(&mut a, "--role", 1);
    }
    let o = mr(&a);
    code(&o, 64);
    has(&o, "needs a --role per participant");
    // The slot table: a refusal.
    let mut a = base.args();
    strip(&mut a, "--preset", 1);
    let o = mr(&a);
    code(&o, 64);
}

#[test]
fn jf2_55_seat_missing_and_word1_name_the_seat() {
    // J7 F14, J5 F18: "seat 3" beside "@3"; `--word1 @i=WORD` in `upgrade`
    // names the seat.
    let fx = Fx::new(MULTI);
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--seeds",
            &seeds(&fx, &[0, 1]),
            "--keys",
            &fx.plate(1),
        ],
    ));
    code(&o, 2);
    has(
        &o,
        "seat @2, letter C: no seed and no plate of seat @2 given",
    );
    lacks(&o, "seat 2, letter");
    let mut u = m13b_common::Up::new(m13b_common::OH);
    u.seat_map_off = true;
    let o = u.run();
    code(&o, 2);
    has(&o, "`--word1 @0=WORD`");
    lacks(&o, "@i=");
}

#[test]
fn jf2_s5_forspend_recipe_runnable_commands() {
    // J3 F9: the §7a recipe was prose; its steps are commands that run in
    // bash, zsh, dash and fish (no here-document, no `$(…)`).
    let fx = Fx::new(OH);
    let sd = seeds(&fx, &[0, 1]);
    let strings = fx.strings().join(" ");
    let tip = tip_args().join(" ");
    let o = mr(&args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--height",
            &TIP.0.to_string(),
            "--time",
            &TIP.1.to_string(),
            "--seeds",
            &sd,
        ],
    ));
    code(&o, 0);
    let e = err(&o).replace("\r\n", "\n");
    let from = e.find("sweep on stock Core (§7a):").expect("the recipe");
    let to = e.find("(5) `finalizepsbt`").expect("step 5");
    let recipe = &e[from..to];
    for want in [
        "bitcoin-cli -testnet -named createwallet wallet_name=WALLET_NAME disable_private_keys=true blank=true descriptors=true",
        &format!(
            "mr member {strings} --network testnet --epoch 0 --slot 0 --for-spend --as descriptor {tip} --seeds - > import.json"
        ),
        "tr -d '\\n' < import.json | bitcoin-cli -testnet -rpcclienttimeout=0 -rpcwallet=WALLET_NAME -stdin importdescriptors",
        "bitcoin-cli -testnet -rpcwallet=WALLET_NAME listunspent",
        "    bitcoin-cli -testnet -rpcwallet=WALLET_NAME -named sendall recipients='[\"DESTINATION\"]' options='{\"inputs\":[{\"txid\":\"TXID\",\"vout\":VOUT}],\"psbt\":true,\"fee_rate\":FEE_RATE}'",
        "    bitcoin-cli -testnet -rpcwallet=WALLET_NAME -named sendall recipients='[\"DESTINATION\"]' options='{\"inputs\":[{\"txid\":\"TXID\",\"vout\":VOUT}],\"locktime\":1260000,\"psbt\":true,\"fee_rate\":FEE_RATE}'",
        &format!(
            "(4) sign on the signers that registered the member's policy: run `mr member {strings} --network testnet --epoch 0 --slot 0 --for-spend --as policy {tip} --seeds -` (at its seeds prompt, GIVEN_SEED_1,GIVEN_SEED_2)"
        ),
    ] {
        assert!(recipe.contains(want), "missing {want:?} in:\n{recipe}");
    }
    // No literal ellipsis placeholder in a command, no shell construct fish
    // lacks.
    assert!(!recipe.contains('…'), "{recipe}");
    assert!(!recipe.contains("$("), "{recipe}");
    assert!(!recipe.contains("<<"), "{recipe}");
    // The path lines the regtest rows read keep their form.
    assert!(
        recipe.contains("\n  the @0 path: no lock: the defaults work")
            && recipe.contains("\n  the @1 path: `locktime` 1260000 (final at the next block"),
        "{recipe}"
    );
    // A relative lock: the input's `sequence` goes in `inputs`.
    let older = Fx::new(OLDER);
    let sd = seeds(&older, &[0, 1]);
    let o = mr(&args(
        "member",
        &older.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--height",
            &TIP.0.to_string(),
            "--time",
            &TIP.1.to_string(),
            "--seeds",
            &sd,
        ],
    ));
    code(&o, 0);
    has(
        &o,
        "    bitcoin-cli -testnet -rpcwallet=WALLET_NAME -named sendall recipients='[\"DESTINATION\"]' options='{\"inputs\":[{\"txid\":\"TXID\",\"vout\":VOUT,\"sequence\":52560}],\"psbt\":true,\"fee_rate\":FEE_RATE}'",
    );
    // `--as policy`: the JSON step says how to get the JSON, and the
    // commands are the same.
    let o = mr(&args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--as",
            "policy",
            "--height",
            &TIP.0.to_string(),
            "--time",
            &TIP.1.to_string(),
            "--seeds",
            &sd_of(&fx),
        ],
    ));
    code(&o, 0);
    has(&o, "--for-spend --as descriptor");
    has(&o, "> import.json");
}

/// `--seeds` of both owners of [`OH`].
fn sd_of(fx: &Fx) -> String {
    seeds(fx, &[0, 1])
}

#[test]
fn jf2_s7_repair_says_positions_count_from_0() {
    // J7 F12: "1 correction at position 7" did not say where 0 is.
    let fx = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    let mut broken = fx.strings();
    broken[1] = {
        let mut c: Vec<char> = broken[1].chars().collect();
        c[10] = if c[10] == 'q' { 'p' } else { 'q' };
        c.into_iter().collect()
    };
    let mut a = vec!["repair".to_owned()];
    a.extend(broken);
    let o = mr(&a);
    code(&o, 16);
    has(
        &o,
        "note: string numbers and positions count from 0; a position is a character after the `mr1`",
    );
    // Nothing corrected: no note.
    let mut a = vec!["repair".to_owned()];
    a.extend(fx.strings());
    let o = mr(&a);
    code(&o, 0);
    lacks(&o, "count from 0");
}

#[test]
fn jf2_s8_decode_names_the_hot_seat() {
    // J6 (secondary): `decode` showed "child 24/0 of seed C (letter F)" and
    // "seat map @0 = F" and never said which seat is the hot one.
    let fx = hot_fx();
    let o = mr(&args("decode", &fx.strings(), &["--network", "testnet"]));
    code(&o, 0);
    has(&o, "@3 is the hot seat (child 24/0 of seed A, letter K)");
    // A card without a hot child says nothing of one.
    let o = mr(&args(
        "decode",
        &Fx::new(OH).strings(),
        &["--network", "testnet"],
    ));
    code(&o, 0);
    lacks(&o, "is the hot seat");
}

// ---- Nits A+B review r1 fold (whole-diff-mr-JF2-nits-AB-r1.md) ----

/// The `member --for-spend` recipe of `template` on testnet, with `extra`
/// flags: stderr text, CRLF-normalised.
fn recipe_text(template: &str, extra: &[&str]) -> String {
    let fx = Fx::new(template);
    let mut a = vec![
        "--network",
        "testnet",
        "--epoch",
        "0",
        "--slot",
        "0",
        "--for-spend",
    ];
    a.extend_from_slice(extra);
    let sd = seeds(&fx, &[0, 1]);
    let h = TIP.0.to_string();
    let t = TIP.1.to_string();
    a.extend_from_slice(&["--height", &h, "--time", &t, "--seeds", &sd]);
    let o = mr(&args("member", &fx.strings(), &a));
    code(&o, 0);
    err(&o).replace("\r\n", "\n")
}

/// The commands of a recipe: its four-space lines and the backticked
/// `bitcoin-cli`, `tr` and `mr` spans of its prose.
fn recipe_commands(recipe: &str) -> Vec<String> {
    let mut v = Vec::new();
    for l in recipe.lines() {
        if let Some(c) = l.strip_prefix("    ") {
            v.push(c.to_owned());
            continue;
        }
        for (i, span) in l.split('`').enumerate() {
            if i % 2 == 1
                && ["bitcoin-cli", "tr ", "mr "]
                    .iter()
                    .any(|p| span.starts_with(p))
            {
                v.push(span.to_owned());
            }
        }
    }
    v
}

#[test]
fn jf2_r1i1_sendall_scoped_to_member_utxos() {
    // r1 I-1: step (1) imports every member into one wallet, so a `sendall`
    // without `inputs` sweeps them all. Every printed line names `inputs`
    // (the member's UTXOs, from step (2)); a relative lock adds `sequence`.
    for (template, seq) in [(OH, false), (OLDER, true)] {
        let r = recipe_text(template, &[]);
        let lines: Vec<_> = r.lines().filter(|l| l.contains("-named sendall")).collect();
        assert!(lines.len() >= 2, "{r}");
        for l in lines {
            let at = l.find("options='").expect("options") + "options='".len();
            let end = l[at..].rfind('\'').expect("closing quote") + at;
            assert_eq!(end + 1, l.len(), "nothing after the options: {l}");
            let j: serde_json::Value =
                serde_json::from_str(&l[at..end].replace("VOUT", "0").replace("FEE_RATE", "2"))
                    .expect("json");
            let ins = j["inputs"]
                .as_array()
                .unwrap_or_else(|| panic!("inputs: {l}"));
            assert_eq!(ins.len(), 1, "{l}");
            assert_eq!(ins[0]["txid"], "TXID", "{l}");
            if l.contains("sequence") {
                assert!(seq, "{l}");
            }
        }
    }
    let r = recipe_text(OH, &[]);
    assert!(
        r.contains("without `inputs`, `sendall` sweeps every UTXO of the wallet"),
        "{r}"
    );
}

#[test]
fn jf2_r1m1_recipe_commands_parse_in_shells() {
    // r1 M-1: every command the recipe prints parses (`-n`: no execution)
    // in each installed shell; prose on a command line broke bash and fish.
    #[cfg(unix)]
    {
        for (n, template) in [OH, OLDER].into_iter().enumerate() {
            let r = recipe_text(template, &[]);
            let cmds = recipe_commands(&r);
            assert!(cmds.len() >= 6, "{cmds:#?}");
            for (i, c) in cmds.iter().enumerate() {
                let f = tmp_path(&format!("recipe-{n}-{i}.sh"));
                std::fs::write(&f, format!("{c}\n")).unwrap();
                for (sh, flags) in shells() {
                    let o = std::process::Command::new(sh)
                        .args(flags)
                        .arg("-n")
                        .arg(&f)
                        .output()
                        .expect("the shell runs");
                    assert!(
                        o.status.success(),
                        "{sh} -n rejects {c:?}: {}",
                        String::from_utf8_lossy(&o.stderr)
                    );
                }
            }
        }
    }
}

#[test]
fn jf2_r1m3_recipe_rerun_carries_consent_flags() {
    // r1 M-3: the printed `mr member` reruns drop the run's consents, so a
    // run that needed them printed a rerun that refuses.
    let r = recipe_text(
        OH,
        &[
            "--open-slot",
            "--accept-tie-mismatch",
            "--accept-unconfirmed-seeds",
        ],
    );
    let flags = "--for-spend --open-slot --accept-tie-mismatch --accept-unconfirmed-seeds";
    let reruns: Vec<_> = recipe_commands(&r)
        .into_iter()
        .filter(|c| c.starts_with("mr member "))
        .collect();
    assert_eq!(reruns.len(), 2, "{reruns:#?}");
    for c in reruns {
        assert!(c.contains(flags), "{c}");
    }
    // Without them, none is printed.
    let r = recipe_text(OH, &[]);
    for c in recipe_commands(&r)
        .iter()
        .filter(|c| c.starts_with("mr member "))
    {
        assert!(
            !c.contains("--open-slot") && !c.contains("--accept-"),
            "{c}"
        );
    }
}

#[test]
fn jf2_r2m1_recipe_rerun_carries_seed_language() {
    // r2 M-1: the printed `mr member` reruns also carry the run's
    // `--seed-language n=lang` and `--accept-seed-language n`, as given.
    let r = recipe_text(
        OH,
        &[
            "--seed-language",
            "1=english",
            "--seed-language",
            "2=english",
            "--accept-seed-language",
            "2",
        ],
    );
    let flags =
        "--for-spend --seed-language 1=english --seed-language 2=english --accept-seed-language 2";
    let reruns: Vec<_> = recipe_commands(&r)
        .into_iter()
        .filter(|c| c.starts_with("mr member "))
        .collect();
    assert_eq!(reruns.len(), 2, "{reruns:#?}");
    for c in reruns {
        assert!(c.contains(flags), "{c}");
    }
    // Without them, none is printed.
    let r = recipe_text(OH, &[]);
    for c in recipe_commands(&r)
        .iter()
        .filter(|c| c.starts_with("mr member "))
    {
        assert!(!c.contains("-language"), "{c}");
    }
}

/// `fx`'s card with `00000000` declared at seat 0, two plates that name another
/// card's wallet, seat 0's with another key and no fingerprint of its own
/// (`00000000`), and what a run on that card with them says.
fn other_cards_plates(fx: &Fx) -> (Vec<String>, Vec<String>, String) {
    let theirs = Fx::new(MULTI).tie();
    let zero = bitcoin::bip32::Fingerprint::from([0u8; 4]);
    let (mut d, letters) = fx.descriptor();
    let fps = d.tlv.fingerprints.as_mut().expect("fingerprints");
    fps.iter_mut().find(|e| e.0 == 0).expect("seat 0").1 = [0u8; 4];
    let h = fx.header(&d, &letters);
    let card = mr_codec::chunked::encode_card_strings(&h, &d, fx.network).expect("encodes");
    let stranger = other(0, "jf2-stranger").seed().unwrap();
    let x = stranger.xpub_at(&fx.path(0), fx.network).unwrap();
    let kc = mk_codec::KeyCard::new(vec![theirs], Some(zero), fx.path(0), x);
    let plates = vec![
        mk_codec::encode(&kc).expect("mk1").join(" "),
        fx.plate_of(1, &fx.owners[1].clone(), true, Some(theirs)),
    ];
    let t = mr_codec::ties::tie_hex(&fx.tie_with(&[(0, x)]));
    let n = mr_codec::ties::tie_hex(&theirs);
    let text = format!(
        "key plates of another wallet may be among these: the keys make {t}, and no plate names it: plate 1 names {n}; plate 2 names {n}. Do not make a plate again with {t}: it is the name of whatever these keys make, right or wrong. Compare each plate with the person who holds its seed. Plate 1 looks like another card's plate (names {n}, fp 00000000): check that you hold this card's kit."
    );
    (card, plates, text)
}

/// Another card's plates at both seats' paths with fingerprints of their own:
/// the card's fingerprint refuses them at the seat, in `verb` as in `verify`,
/// and no new plate is advised.
fn strangers_refused_at_the_seat(fx: &Fx, verb: &str, rest: &[&str]) {
    let theirs = Fx::new(MULTI);
    let plates: Vec<String> = (0u8..2)
        .map(|i| theirs.plate_of(i, &other(i, "jf2-stranger"), true, None))
        .collect();
    let mut a = args(
        verb,
        &fx.strings(),
        &["--network", "testnet", "--keys", &plates[0], &plates[1]],
    );
    a.extend(rest.iter().map(|x| (*x).to_owned()));
    let o = mr(&a);
    let e = err(&o).replace("\r\n", "\n");
    assert_eq!(o.status.code(), Some(1), "{verb}: {e}");
    assert!(
        e.contains(": most likely another wallet's plate, or the seat's seed exported without its passphrase"),
        "{verb}: {e}"
    );
    assert!(!e.contains("re-mint"), "{verb}: {e}");
}

#[test]
fn jf2_17_other_cards_plate_named() {
    // J7 N5: plates of another card at this card's seat paths (their wallet
    // and a fingerprint both differ) are named in `export`'s one warning
    // and in `verify`'s refusal, which advises no new plate.
    let fx = Fx::new(OH);
    let (card, plates, text) = other_cards_plates(&fx);
    let mut a = args("export", &card, &["--network", "testnet"]);
    a.extend(tip_args());
    a.push("--keys".to_owned());
    a.extend(plates.iter().cloned());
    let o = mr(&a);
    let e = err(&o).replace("\r\n", "\n");
    assert_eq!(o.status.code(), Some(0), "{e}");
    assert!(
        e.lines().any(|l| l == format!("warning: {text}")),
        "{text}\n{e}"
    );
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--keys", &plates[0], &plates[1]],
    ));
    let e = err(&o).replace("\r\n", "\n");
    assert_eq!(o.status.code(), Some(1), "{e}");
    assert!(e.lines().any(|l| l == format!("mr: {text}")), "{e}");
    assert!(!e.contains("re-mint"), "{e}");
    strangers_refused_at_the_seat(&fx, "verify", &[]);
}

#[test]
fn jf2_17_member_address_other_cards_plate() {
    // Review r1 N-1: `member` and `address` name another card's plates as
    // `verify` and `export` do.
    let fx = Fx::new(OH);
    let (card, plates, text) = other_cards_plates(&fx);
    let tip = tip_args();
    let t: Vec<&str> = tip.iter().map(String::as_str).collect();
    for (verb, rest) in [
        (
            "member",
            [&t[..], &["--epoch", "0", "--slot", "0"]].concat(),
        ),
        (
            "address",
            [&t[..], &["--epoch", "0", "--slot", "0", "--index", "0"]].concat(),
        ),
    ] {
        strangers_refused_at_the_seat(&fx, verb, &rest);
        let mut a = args(
            verb,
            &card,
            &["--network", "testnet", "--keys", &plates[0], &plates[1]],
        );
        a.extend(rest.iter().map(|x| (*x).to_owned()));
        let o = mr(&a);
        let e = err(&o).replace("\r\n", "\n");
        assert_eq!(o.status.code(), Some(1), "{verb}: {e}");
        assert!(
            e.lines().any(|l| l == format!(
                "mr: {text} If you know that these keys belong together, pass --accept-tie-mismatch to mr {verb}, and compare the first two addresses before you trust it."
            )),
            "{verb}: {e}"
        );
    }
}
