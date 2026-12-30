//! `export`'s scan plan (spec §7 `export` and "Recovery"; plan M12): the
//! frozen index windows, scan and import objects, batches of at most
//! 1,000,000 scripts, the `--next` grammar, the accounts of bundle-list
//! entries and of the child discovery scan, member labels, and the texts
//! `export` prints. The `mr` CLI assembles the run from these; the Go port
//! reads the same pieces.

use std::str::FromStr;

use bitcoin::bip32::{ChildNumber, DerivationPath, Fingerprint, Xpub};
use miniscript::descriptor::{Descriptor, DescriptorPublicKey};

use crate::eval::{Evaluator, Tip};
use crate::header::{ChildLength, Purpose, letter_char};
use crate::paths::{LockKind, LockOrigin};
use crate::seeds::Seed;
use crate::tip::fmt_int;
use crate::{Error, Network};

// ---- the frozen windows (spec §3 "frozen", §7) -------------------------------

/// The quick scan's window size (spec §7: "windows of 1000 indexes").
pub const QUICK_WINDOW: u64 = 1_000;
/// The probe call's span, the top of each window (spec §7: "the top 100 of
/// the window").
pub const PROBE_SPAN: u64 = 100;
/// `--history`'s address-index window (spec §7: "the first **20**
/// addresses").
pub const HISTORY_WINDOW: u64 = 20;
/// The Core rescan's explicit range (spec §7: `"range": [0, 999]`).
pub const CORE_RANGE: [u64; 2] = [0, 999];
/// At most this many scripts per call or import (spec §7 "Batches by script
/// count").
pub const MAX_BATCH_SCRIPTS: u64 = 1_000_000;
/// Bitcoin Core's RPC request cap (`MAX_SIZE`, 32 MiB).
pub const CORE_BODY_CAP: usize = 32 << 20;
/// The child discovery scan's BIP-85 indexes per length (0 … 15).
pub const DISCOVERY_CHILDREN: u32 = 16;

/// The last window `--next` admits: k·1000 + 999 stays below 2³¹, the end
/// of BIP 32's unhardened indexes (review M12 m-1).
pub const MAX_WINDOW: u64 = 2_147_482;

/// Window k of the quick scan: indexes k·1000 … k·1000 + 999.
pub fn quick_range(k: u64) -> [u64; 2] {
    let lo = k.saturating_mul(QUICK_WINDOW);
    [lo, lo.saturating_add(QUICK_WINDOW - 1)]
}

/// The most indexes one entry of Bitcoin Core's `importdescriptors` takes.
pub const IMPORT_SPAN_MAX: u64 = 1_000_000;

/// The range `mr member --for-spend --next k` imports: every index from 0 to
/// window k's end, so that a coin of an earlier window is in the wallet too;
/// past [`IMPORT_SPAN_MAX`] indexes, the last that many.
pub fn spend_range(k: u64) -> [u64; 2] {
    let [_, hi] = quick_range(k);
    [(hi + 1).saturating_sub(IMPORT_SPAN_MAX), hi]
}

/// The `--next` of an `export` run's `mr member --for-spend` lines: the
/// window of 1,000 that holds the run's indexes (window `k` of the quick
/// scan, or of the address-index output of a `--history` run); empty in
/// window 0, `member`'s default.
pub fn spend_next(k: u64, history: bool) -> String {
    let w = if history {
        history_range(k)[1] / QUICK_WINDOW
    } else {
        k
    };
    if w == 0 {
        String::new()
    } else {
        format!(" --next {w}")
    }
}

/// `mr member --next <k>`: a window number, no target.
pub fn parse_member_window(s: &str) -> Result<u64, Error> {
    if s.contains(':') {
        return Err(Error::Export(format!(
            "`--next {s}`: `member` takes a window number alone (1, 2, …): `--epoch`, `--slot` and `--shape` name the member"
        )));
    }
    parse_next(s).map(|n| n.k)
}

/// Window k's probe: k·1000 + 900 … k·1000 + 999.
pub fn probe_range(k: u64) -> [u64; 2] {
    let [_, hi] = quick_range(k);
    [hi - (PROBE_SPAN - 1), hi]
}

/// `--history`'s address-index window k: k·20 … k·20 + 19.
pub fn history_range(k: u64) -> [u64; 2] {
    let lo = k.saturating_mul(HISTORY_WINDOW);
    [lo, lo.saturating_add(HISTORY_WINDOW - 1)]
}

// ---- objects, calls and batches -------------------------------------------------

/// `desc` with every hardened step written `h` and its checksum recomputed,
/// so a printed call needs no shell quoting of it (Core reads `h` and `'` alike).
pub fn h_form(desc: &str) -> String {
    let body = desc.split('#').next().unwrap_or(desc).replace('\'', "h");
    let mut e = miniscript::descriptor::checksum::Engine::new();
    match e.input(&body) {
        Ok(()) => format!("{body}#{}", e.checksum()),
        Err(_) => body,
    }
}

fn json_string(s: &str) -> String {
    serde_json::to_string(s).expect("a string serialises")
}

/// A `scantxoutset` scan object with its explicit range (spec §7: "Every
/// object carries `"range"` explicitly").
pub fn scan_object(desc: &str, range: [u64; 2]) -> String {
    format!(
        "{{\"desc\": {}, \"range\": [{}, {}]}}",
        json_string(desc),
        range[0],
        range[1]
    )
}

/// An `importdescriptors` entry of the Core rescan (spec §7: `{"desc":
/// "<descriptor>", "range": [0, 999], "active": false, "timestamp": 0}`, no
/// label).
pub fn import_object(desc: &str) -> String {
    format!(
        "{{\"desc\": {}, \"range\": [{}, {}], \"active\": false, \"timestamp\": 0}}",
        json_string(desc),
        CORE_RANGE[0],
        CORE_RANGE[1]
    )
}

/// A call's JSON array of objects.
pub fn call_array(objects: &[String]) -> String {
    format!("[{}]", objects.join(", "))
}

/// Splits `count` objects of `scripts_each` scripts into calls of at most
/// [`MAX_BATCH_SCRIPTS`] scripts (spec §7 "Batches by script count").
pub fn batches(count: usize, scripts_each: u64) -> Vec<std::ops::Range<usize>> {
    let per = usize::try_from((MAX_BATCH_SCRIPTS / scripts_each.max(1)).max(1)).unwrap_or(1);
    (0..count)
        .step_by(per)
        .map(|i| i..(i + per).min(count))
        .collect()
}

/// The most bytes one call's JSON may take: Core's request cap
/// ([`CORE_BODY_CAP`], 32 MiB, `MAX_SIZE`) less 4,096 for the JSON-RPC
/// request around it (spec §7 L10857-10858: each call "well under the
/// 32 MiB request cap"). `bitcoin-cli` reparses the JSON and sends it
/// compact, so the request is shorter than the printed line plus that room.
/// No shell-argument limit applies: the printed calls read their JSON from
/// stdin ([`stdin_call`], errata E51 item 4, owner ruling 2026-10-01).
/// Only probe calls of long descriptors meet it (10,000 objects of about
/// 4.5 kB at 32 seats).
pub const MAX_CALL_JSON_BYTES: usize = CORE_BODY_CAP - 4_096;

/// Splits a call's `objects`, each of `scripts_each` scripts, into calls of
/// at most [`MAX_BATCH_SCRIPTS`] scripts (spec §7 "Batches by script
/// count") whose [`call_array`] is at most [`MAX_CALL_JSON_BYTES`] bytes:
/// in order, each call as full as both bounds let it be. An object whose
/// call alone is longer than the byte bound is refused
/// ([`Error::CallObjectTooLarge`]): its call could not run (review r1-N-1).
pub fn call_batches(
    objects: &[String],
    scripts_each: u64,
) -> Result<Vec<std::ops::Range<usize>>, Error> {
    let per = usize::try_from((MAX_BATCH_SCRIPTS / scripts_each.max(1)).max(1)).unwrap_or(1);
    let mut out = Vec::new();
    let mut start = 0;
    // The array's bytes so far: "[" + the objects joined by ", " + "]".
    let mut bytes = 2;
    for (i, o) in objects.iter().enumerate() {
        if 2 + o.len() > MAX_CALL_JSON_BYTES {
            return Err(Error::CallObjectTooLarge { bytes: 2 + o.len() });
        }
        let n = i - start;
        let grown = bytes + o.len() + if n == 0 { 0 } else { 2 };
        if n > 0 && (n == per || grown > MAX_CALL_JSON_BYTES) {
            out.push(start..i);
            start = i;
            bytes = 2 + o.len();
        } else {
            bytes = grown;
        }
    }
    if start < objects.len() {
        out.push(start..objects.len());
    }
    Ok(out)
}

/// `bitcoin-cli`'s chain option for `network` (errata E52 R2-1; Core
/// `src/chainparamsbase.cpp`, `SetupChainParamsBaseOptions`): none on
/// mainnet, `-testnet` (testnet3: `mr`'s testnet keys and addresses are
/// testnet4's too, and [`TESTNET4_NOTE`] names `-testnet4`), `-signet`,
/// `-regtest`. Every `bitcoin-cli` command `export` prints carries it
/// first, so a call run as printed reaches the run's `--network`.
pub fn chain_option(network: Network) -> &'static str {
    match network {
        Network::Main => "",
        Network::Testnet => "-testnet",
        Network::Signet => "-signet",
        Network::Regtest => "-regtest",
    }
}

/// The options of a printed call before `-stdin`: `network`'s chain
/// option ([`chain_option`]), then `options` (errata E52 R2-1), joined by
/// a space, either part possibly empty. The chain option is no part of the
/// JSON, so [`MAX_CALL_JSON_BYTES`] is unchanged by it.
pub fn call_options(network: Network, options: &str) -> String {
    [chain_option(network), options]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `bitcoin-cli` with `network`'s chain option, as the printed texts name
/// a command (`createwallet`, `rescanblockchain`, `getwalletinfo`; errata
/// E52 R2-1).
pub fn bitcoin_cli(network: Network) -> String {
    match chain_option(network) {
        "" => "bitcoin-cli".to_owned(),
        o => format!("bitcoin-cli {o}"),
    }
}

/// `network: <n>, coin type <c>`, in `member --for-spend`'s words (spec
/// §7 L8546-8547): the second line of the heir file and a line of
/// `export`'s stdout (errata E52 R2-1).
pub fn network_line(network: Network) -> String {
    format!("network: {network}, coin type {}", network.coin_type())
}

/// Printed after [`network_line`] on testnet when calls follow (errata E52
/// R2-1, owner choice; review r1 fold N-1): `mr`'s `--network testnet`
/// cannot tell testnet3 from testnet4, whose keys, paths and addresses are
/// the same, and Core's `-testnet` is testnet3; `-testnet4` came with Core
/// v28.0. A bitcoin.conf that selects the network takes [`conf_note_lines`]'s
/// remedy instead (review r1 fold I-1).
pub const TESTNET4_NOTE: &str = "network testnet: each `bitcoin-cli` call here carries `-testnet`, testnet3's option; on a testnet4 node write `-testnet4` in its place (Core v28 or later), unless your bitcoin.conf selects the network (next line)";

/// Printed after [`network_line`] (and [`TESTNET4_NOTE`]) when calls
/// follow, on every network whose calls carry a chain option (errata E52
/// review r1 fold I-1, review r2 fold M-1). `bitcoin-cli` reads its config
/// files (`src/bitcoin-cli.cpp` v31.0 L182, `ArgsManager::ReadConfigFiles`),
/// which evaluates the chain once the main file is parsed
/// (`src/common/config.cpp` v31.0 L162, `GetChainTypeString`);
/// `ArgsManager::GetChainArg` (`src/common/args.cpp` v31.0 L822-852) counts
/// `-chain` with each of `-regtest`, `-signet`, `-testnet` and `-testnet4`
/// that is set, from the command line or the file, and throws past one:
/// a `chain=` line, or another network's line, beside the printed option
/// refuses every call. Dropping the option is the remedy only when the
/// file selects the run's network (on testnet, testnet4 too: a testnet4
/// node shares its keys and addresses, owner ruling); a file that selects
/// another network means the node is on another chain, and a scan there
/// would read it. Three lines, each headed `bitcoin.conf:` and none
/// starting `printf ` (review r3 N-1: one line was ~700 characters); none
/// on main, which prints no option.
pub fn conf_note_lines(network: Network) -> Vec<String> {
    let flag = chain_option(network);
    let (net, selects, other) = match network {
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
            "bitcoin.conf: if yours selects {net} ({selects}), Core refuses a second choice: \"Invalid combination of -regtest, -signet, -testnet, -testnet4 and -chain. Can use at most one.\""
        ),
        format!(
            "bitcoin.conf: then drop `{flag}` from each call here, and the file's choice applies"
        ),
        format!(
            "bitcoin.conf: if yours selects another network (another `chain=` line, or a line such as `{other}`), do not drop `{flag}`: that node is on another network than this run, and a scan there would read the wrong chain"
        ),
    ]
}

/// A call as `export` prints it (errata E51 item 4, owner ruling
/// 2026-10-01, in place of spec §7 L10585's `bitcoin-cli scantxoutset start
/// '<objects>'`; review r3-I-1): one line,
/// `printf '%s\n' '<json>' | bitcoin-cli [<options> ]-stdin <command>`, with
/// `-stdin` before the command and after any other option (such as
/// `-rpcwallet=WALLET_NAME`). Core's `-stdin` reads "extra arguments from
/// standard input, one per line until EOF" and appends them after the
/// command line's (`src/bitcoin-cli.cpp`, `CommandLineRPC`), so the JSON is
/// the call's last argument. `printf` is a builtin in bash, zsh, dash and
/// fish, so no `execve` argument limit bounds the JSON and a call keeps up
/// to 1,000 descriptors; fish has no here-documents, which the first form
/// of this ruling used. Inside single quotes a POSIX shell takes every
/// character literally and fish every one but `\'` and `\\` (fish docs,
/// "Quotes"), so a JSON text holding a `'` or a `\`, or a line break (two
/// stdin lines), is refused ([`Error::CallNotShellSafe`]): the objects
/// `export` builds hold none (descriptors in [`h_form`], no `"` in them).
/// `options` are the options before `-stdin` (empty: none),
/// `command` the RPC and its leading arguments.
pub fn stdin_call(options: &str, command: &str, objects: &[String]) -> Result<String, Error> {
    let opts = if options.is_empty() {
        String::new()
    } else {
        format!("{options} ")
    };
    let json = call_array(objects);
    if json.contains(['\'', '\\', '\n', '\r']) {
        return Err(Error::CallNotShellSafe);
    }
    Ok(format!(
        "printf '%s\\n' '{json}' | bitcoin-cli {opts}-stdin {command}"
    ))
}

/// Printed once before a run's calls, on stdout and in the heir file
/// (review r3-M-1): a call line is hundreds of kB, and an interactive
/// shell without a line editor keeps a pasted line to the terminal's
/// canonical-mode limit (dash: 4,095 bytes; bash's readline usually takes
/// a 387 kB line whole). Saving a line by pasting it into a file is cut
/// the same way, so the note names a `grep` that copies the call lines
/// (each starts `printf `, and no other line does) out of the heir file or
/// saved stdout, and says not to run the heir file, whose prose is no
/// script (review r4-M-1). The `grep` pattern is single-quoted, so it is
/// one literal word in every shell, fish included.
pub const CALLS_AS_SCRIPT: &str = "each call below is one line, for bash, zsh, sh or fish; an interactive shell can cut a long pasted line short (dash cuts it at 4,095 bytes), so do not paste it: `grep '^printf ' FILE > calls.sh` copies the call lines from FILE, the heir file or this output saved with `> FILE`; delete the lines you do not want run, and run `sh calls.sh` or `fish calls.sh`; do not run the heir file itself, which is not a script";

/// [`CALLS_AS_SCRIPT`] where the calls hold the `WALLET_NAME` placeholder
/// (`--history`'s import calls; errata E52 R2-33).
pub const CALLS_AS_SCRIPT_WALLET: &str = "each call below is one line, for bash, zsh, sh or fish; an interactive shell can cut a long pasted line short (dash cuts it at 4,095 bytes), so do not paste it: `grep '^printf ' FILE > calls.sh` copies the call lines from FILE, the heir file or this output saved with `> FILE`; delete the lines you do not want run, replace WALLET_NAME, and run `sh calls.sh` or `fish calls.sh`; do not run the heir file itself, which is not a script";

/// The number of calls `descriptors` objects of `scripts_each` scripts take.
pub fn batch_count(descriptors: u64, scripts_each: u64) -> u64 {
    let per = (MAX_BATCH_SCRIPTS / scripts_each.max(1)).max(1);
    descriptors.div_ceil(per)
}

/// Estimated scan time (spec §7: "about 145 µs per script … plus about 30 s
/// per pass").
pub fn scan_seconds(scripts: u64, calls: u64) -> u64 {
    let s = u128::from(scripts) * 145;
    let t = s.div_ceil(1_000_000) + u128::from(calls) * 30;
    u64::try_from(t).unwrap_or(u64::MAX)
}

/// The estimated time of the heir's default or exhaustive scan over
/// `descriptors` descriptors, as `export` runs it: each descriptor's quick
/// window of [`QUICK_WINDOW`] scripts and its probe span of [`PROBE_SPAN`],
/// in as many calls as [`batch_count`] gives (errata E52 R2-32: `create`
/// and `export` used two estimators).
pub fn descriptors_scan_seconds(descriptors: u64) -> u64 {
    scan_seconds(
        descriptors.saturating_mul(QUICK_WINDOW + PROBE_SPAN),
        batch_count(descriptors, QUICK_WINDOW) + batch_count(descriptors, PROBE_SPAN),
    )
}

/// A duration in words: "about 40 s", "about 7 minutes", "about 3 hours",
/// "about 4 days".
pub fn duration_text(seconds: u64) -> String {
    let round = |v: u64, unit: u64| (v + unit / 2) / unit;
    let n = |v: u64| fmt_int(i128::from(v));
    if seconds < 90 {
        format!("about {} s", n(seconds))
    } else if seconds < 90 * 60 {
        format!("about {} minutes", n(round(seconds, 60)))
    } else if seconds < 48 * 3600 {
        format!("about {} hours", n(round(seconds, 3600)))
    } else {
        format!("about {} days", n(round(seconds, 86_400)))
    }
}

// ---- texts ------------------------------------------------------------------------

/// Beside the quick-scan calls, the Core rescan and in the heir file (spec
/// §7 "Core versions").
pub const CORE_VERSIONS: &str =
    "needs Core v24 or later for `wsh()` miniscript, v26 or later for `tr()` miniscript leaves";

/// How to read a call's result (spec §7).
pub const READ_RESULTS: &str = "run each call on its own and read its `success` and `unspents`: a main call with \"success\": true lists the funds found in `unspents` (with `total_amount`); a probe call with \"success\": true and an empty `unspents` array means this window was the last needed, unless the window is empty (below)";

/// After [`READ_RESULTS`] and the cautions, before the spend lines (errata
/// E54 R4-1; review JF4-importants-r1 M2, N3): how an output a call finds
/// maps to its member (e, s). Placeholders in capitals (errata E51: `<…>`
/// is a redirection in every shell).
pub const HIT_TO_MEMBER: &str = "to spend what a call finds: each output it finds (an entry of `unspents`, or of `listunspent` in a wallet that imported these descriptors) has a `desc` whose keys read [FINGERPRINT/…/C/I] (a taproot internal key of bare hex has no path: read a leaf key): the last two steps of a key's path, /C/I, after a seat's origin path, are chain C and index I, and chain C is the member (E, S) listed above whose line reads \"chain C\" (its receive chain) or \"change chain C\" (its change chain); only keys that carry a seat's origin count, since a bundle or discovery account listed below also uses chains 0 and 1, and several cards or seatings can list the same chain: then try each of their spend lines in turn (a wrong one shows nothing)";

/// The line after [`HIT_TO_MEMBER`]: how to run a spend line (errata E54
/// R4-1; review JF4-importants-r1 M1, N2).
pub const SPEND_LINE_HOW: &str = "then run the command on the line after each `spend line of` header of that member's card (and seating), as one line, with EPOCH and SLOT replaced by E and S, HEIGHT and TIME by the current tip (`blocks` and `mediantime` in your node's `getblockchaininfo`) and a PLATE_N by the Nth plate given to `--keys`, and type at its seeds prompt the seeds its header names, in the header's order, one seed per line (GIVEN_SEED_N is the Nth seed given to `--seeds` in this export): `mr member --for-spend` prints the spend's recipe (for a member of an open slot it asks for `--open-slot`: add that to the line); a bundle or discovery account's funds are restored as its line above says";

/// The name of the `n`th seed given to `--seeds` in a spend line
/// (`GIVEN_SEED_n`; review JF4-importants-r1 N7): zero-padded to two digits
/// when the run gives `total` >= 10 seeds, so that replacing `GIVEN_SEED_1`
/// text-wise never hits `GIVEN_SEED_10`.
pub fn given_seed_name(n: usize, total: usize) -> String {
    if total >= 10 {
        format!("GIVEN_SEED_{n:02}")
    } else {
        format!("GIVEN_SEED_{n}")
    }
}

/// The longest command a pasted line may be, in bytes (dash cuts a pasted
/// line at 4,095, [`CALLS_AS_SCRIPT`]).
const PASTE_MAX: usize = 4_095;

/// The header line of a spend line (errata E54 R4-1, review
/// JF4-importants-r1 M1, M4, M5, M6): `tag` names the members' card (and
/// seating), `notes` what its GIVEN_SEED placeholders stand for, `len` the
/// command's length in bytes, `child` whether the seating uses a seed
/// `--child` declared. The command is the next line: nothing on the header
/// is part of it. A line that gives no seed (`notes` empty) says so
/// (journeys r5 R5-1): the heir who spends adds their own (not one with a
/// passphrase, which `export` cannot take; PR 43 review r1 M-1), else the
/// recipe counts every plate as a signer.
pub fn spend_header(tag: &str, notes: &str, len: usize, child: bool) -> String {
    spend_header_for(tag, notes, len, child, true)
}

/// [`spend_header`] for a line that gives a plate (`plates`) or none: a
/// line with no seed says so, naming plates only when it gives some
/// (journeys r5 R5-1, review r1 I-1).
pub fn spend_header_for(tag: &str, notes: &str, len: usize, child: bool, plates: bool) -> String {
    spend_header_with(tag, notes, len, child, plates, &[])
}

/// [`spend_header_for`] for a line that carries `--passphrase-stdin` for the
/// seeds named in `passphrased` (their GIVEN_SEED names, in the line's
/// order): the header adds, before "the command is the next line", "type,
/// after the empty line that ends the seeds, the passphrase of `<names>`, one
/// line each, in that order" (spec section 18 item 7 (i)).
pub fn spend_header_with(
    tag: &str,
    notes: &str,
    len: usize,
    child: bool,
    plates: bool,
    passphrased: &[String],
) -> String {
    let mut s = format!("spend line of {tag}: ");
    if notes.is_empty() {
        s.push_str(if plates {
            NO_SEED_ON_LINE
        } else {
            NO_SEED_NO_PLATE_ON_LINE
        });
        s.push_str("; ");
    } else {
        s.push_str(notes);
        s.push_str("; ");
    }
    if child {
        s.push_str("`mr member` takes no `--child`: if it refuses a seed this export took as a declared child, drop the seed it names; ");
    }
    if len > PASTE_MAX {
        s.push_str(&format!(
            "the command is {} bytes long: do not paste it (dash cuts a pasted line at 4,095 bytes): copy this one command line, not the whole file, into a script file with an editor, fill in its capitals, and only then run `sh spend.sh` or `fish spend.sh`; ",
            fmt_int(len as i128)
        ));
    }
    if !passphrased.is_empty() {
        s.push_str(&format!(
            "type, after the empty line that ends the seeds, the passphrase of {}, one line each, in that order; ",
            passphrased.join(" and of ")
        ));
    }
    s.push_str("the command is the next line");
    s
}

/// The spend-line header's clause for a line that gives no seed and no
/// plate, every seat being keyed by the card (journeys r5 R5-1, review r1
/// I-1, *default*).
pub const NO_SEED_NO_PLATE_ON_LINE: &str = "this line gives no seed: an heir who spends adds their own with `--seeds -` (at its seeds prompt, THEIR_OWN_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position, and its passphrase on the line after the empty line that ends the seeds), or the recipe says of every path that nothing you gave signs it";

/// The spend-line header's clause for a line that gives no seed (journeys
/// r5 R5-1, *default*: the fix list's "a spend line with no seed should say
/// to add --seeds").
pub const NO_SEED_ON_LINE: &str = "this line gives no seed: an heir who spends adds their own with `--seeds -` (at its seeds prompt, THEIR_OWN_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position, and its passphrase on the line after the empty line that ends the seeds), or the recipe counts every plate as a signer";

/// A member line's chains (errata E54 R4-1): "chain c, change chain c+1".
pub fn chain_text(chain: u32) -> String {
    format!("chain {chain}, change chain {}", u64::from(chain) + 1)
}

/// Spec §7: an incomplete call.
pub const SUCCESS_FALSE: &str = "a call with \"success\": false, or one that returns an error (such as a scan already in progress), did not complete: rerun it, and never read it as empty";

/// Spec §7 L10598-10600: a descriptor parse error, naming first a node on
/// another network than the card (errata E52 R2-1, erratum): a test card's
/// descriptors fail to parse on a mainnet node, where upgrading cannot help.
pub fn parse_error(network: Network) -> String {
    let net = if network == Network::Main {
        "mainnet".to_owned()
    } else {
        network.to_string()
    };
    format!(
        "a descriptor parse error means the node is on another network than the card ({net}: run the calls as printed, against a {net} node) or too old for the descriptor: rerunning cannot help, so check the node's network (`getblockchaininfo`'s `chain`), then upgrade the node"
    )
}

/// Spec §7: "funds found are not all funds", on every quick run.
pub const FUNDS_NOT_ALL: &str = "a quick scan cannot see spent outputs: funds past index 999 of a member whose outputs at 900 … 999 are all spent are missed; run `--history` for every member this scan finds funded";

/// Spec §7: a quick scan sees only confirmed outputs.
pub const CONFIRMED_ONLY: &str =
    "a quick scan sees only confirmed unspent outputs: a payment still unconfirmed is not absent";

/// Spec §7 `--history`: beside the address-index output.
pub const GAP20_NOTE: &str =
    "for a wallet known to keep a gap of at most 20; otherwise use the Core rescan below";

/// Spec §7 `--heir-file`: printed on every heir-file run.
pub const PRIVACY: &str = "privacy: this file holds every descriptor, and so every address, of these sets, and the card's strings and the plates in its spend lines, from which every epoch can be rebuilt, not only those above; whoever reads it can watch all these funds forever";

/// The heir file's privacy line (spec §7 `--heir-file`): [`PRIVACY`], or,
/// when the run skips a slot for the row check, its variant, "every
/// descriptor but the skipped members' (named in the file)" and "and so
/// every address of those descriptors" (spec PR 44 (2), review r171 N-5,
/// r172 N-4).
pub fn privacy(skipped: bool) -> String {
    if skipped {
        PRIVACY.replacen(
            "every descriptor, and so every address,",
            "every descriptor but the skipped members' (named in the file), and so every address of those descriptors,",
            1,
        )
    } else {
        PRIVACY.to_owned()
    }
}

/// The per-card, per-slot line for members the row check refuses (spec §7
/// `export` *Members the row check refuses*; spec PR 44 (2)): &lt;d8&gt; the
/// card digest's first 8 hex digits, &lt;runs&gt; the epochs in runs, &lt;cause&gt;
/// the row check's text for the first such member. `short` ends it at
/// "may hold funds" (the heir file, and a run whose `--next` targets
/// include every skipped member of that slot in the run). `shape` is the
/// shape's label on a card of two or more shapes (errata E117).
pub fn row_check_skip_line(
    s: usize,
    d8: &str,
    shape: Option<&str>,
    runs: &str,
    cause: &str,
    short: bool,
) -> String {
    let of_shape = shape.map_or(String::new(), |l| format!(", {l},"));
    let mut line = format!(
        "skipped: slot {s} of card {d8}{of_shape} at epochs {runs} (owner policy, which `create` refuses: {cause}): no call here takes them; keep this card: its skipped members may hold funds"
    );
    if !short {
        line.push_str(&format!(
            "; for a member's descriptor, run `mr export SAME_ARGUMENTS --next 0:{d8}:EPOCH/{s}`, EPOCH one of those epochs"
        ));
    }
    line
}

/// What follows a skipped `--next` member target's head (spec §7 `export`
/// *Members the row check refuses*; spec PR 44 (2)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetHead {
    /// Its descriptors follow ("  receive: …", "  change: …").
    Descriptors,
    /// No descriptor: the fixed reason, once per target.
    Reason(&'static str),
    /// No descriptor under this seating: its missing seats.
    Missing(Vec<u8>),
    /// No seating fills it: every seat some seating lacks (`missing`), and,
    /// with no seating enumerated (undecided seats and no
    /// `--try-seatings`), the undecided seats, named as undecided, their
    /// plates being given (spec PR 48 (9), review r187 N-1).
    NoSeating {
        /// The seats missing.
        missing: Vec<u8>,
        /// The seats undecided.
        undecided: Vec<u8>,
    },
}

/// "seat @1" / "seats @0, @2".
fn seats_text(seats: &[u8]) -> String {
    let list: Vec<String> = seats.iter().map(|i| format!("@{i}")).collect();
    if seats.len() == 1 {
        format!("seat {}", list[0])
    } else {
        format!("seats {}", list.join(", "))
    }
}

/// A skipped `--next` member target's head (spec §7 `export` *Members the
/// row check refuses*): &lt;tag&gt; "[card &lt;d8&gt;, seating &lt;k&gt;]" or "[card &lt;d8&gt;]",
/// &lt;cause&gt; the row check's text for the member.
pub fn skipped_target_head(e: u64, s: usize, tag: &str, cause: &str, head: &TargetHead) -> String {
    let lead = format!(
        "member ({e}, {s}) {tag} is skipped (owner policy, which `create` refuses: {cause})"
    );
    match head {
        TargetHead::Descriptors => {
            format!("{lead}; its descriptors, for a recovery by hand with other tools:")
        }
        TargetHead::Reason(r) => format!("{lead}; no descriptor can be written for it ({r})"),
        TargetHead::Missing(seats) => format!(
            "{lead}; no descriptor can be written for it: {} missing",
            seats_text(seats)
        ),
        TargetHead::NoSeating { missing, undecided } => {
            let mut parts = Vec::new();
            if !missing.is_empty() {
                parts.push(format!("{} missing", seats_text(missing)));
            }
            if !undecided.is_empty() {
                parts.push(format!("{} undecided", seats_text(undecided)));
            }
            format!(
                "{lead}; no descriptor can be written for it: no seating fills it ({})",
                parts.join("; ")
            )
        }
    }
}

/// Printed in place of the next command after window [`MAX_WINDOW`], the
/// last `--next` takes (review M12 r2 m-r2-3).
pub const LAST_WINDOW: &str = "this is the last window `--next` takes (2,147,482, the last whose indexes stay below 2³¹, BIP 32's unhardened range): there is no next window";

/// The line printed beside every probe call: the ready `--next` command
/// (window `k`), or [`LAST_WINDOW`] past the last window.
pub fn next_line(k: u64, targets: &[Target]) -> String {
    if k > MAX_WINDOW {
        return LAST_WINDOW.to_owned();
    }
    format!(
        "if any unspent output: mr export SAME_ARGUMENTS {}",
        next_args(k, targets)
    )
}

/// `--next k`, or `--next k:<t1> --next k:<t2> …` for the run's targets.
pub fn next_args(k: u64, targets: &[Target]) -> String {
    if targets.is_empty() {
        return format!("--next {k}");
    }
    targets
        .iter()
        .map(|t| format!("--next {k}:{}", t.text()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A discovery hit's `--history` command for that one child account alone
/// (spec §7 "on a hit, `export` prints the `--history` command for that
/// one child account alone").
pub fn next_line_history(entry: &EntryRef) -> String {
    format!(
        "mr export SAME_ARGUMENTS --history --next 0:{}",
        entry.text()
    )
}

/// The heir file's window rule, in a form that needs no tool (spec §7
/// `--heir-file`).
pub fn window_rule(history: bool) -> String {
    let mut s = "if a probe call returns any unspent output, or the window is empty (no main or probe call returns one: higher indexes may still hold funds), search the next window k, and stop after two empty windows in a row (past them, run `--history`): copy window 0's main and probe calls for window k: in the main calls replace every `[0, 999]` by [k·1000, k·1000 + 999]; in the probe calls replace every `[900, 999]` by [k·1000 + 900, k·1000 + 999]; the descriptors are ranged, so nothing else changes; to spend what window k finds, add `--next k` to the spend line".to_owned();
    if history {
        s.push_str("; for the address-index output, check indexes [k·20, k·20 + 19] of each descriptor while any of the last 20 has history; the Core rescan needs no edit, only the repeated rescans");
    }
    s
}

/// What an heir file cannot hold (spec §7 `--heir-file`).
pub const HEIR_FILE_LIMITS: &str = "this file holds only the cards and the epochs named at its top. Coins on a card made later, or received in a later epoch, are in none of its calls, and finding nothing here does not show that there are none. Before you rely on this file, run `mr export` again with every mr1 card of this set that you can find, at today's height and time (`--heir-file` then writes a new file)";

/// The "nothing found" lines (spec §7 "Recovery", §3, §5c), printed on every
/// run: the exhaustive range, the known causes, the digest line and the
/// newer-card line. `hot_entry` adds §5c's parent cause; `row_check`, on a
/// card with a row the row check refuses (§4's warning, whatever the run's
/// `--epochs`) or a slot whose written form fails (§5a's note), the
/// empty-scan cause line (spec PR 44 (2), review r171 M-6, r172 M-5, r173
/// M-2; spec PR 48 (10), review r188 I-2).
pub fn nothing_found_lines(
    last_epoch: u64,
    digest: &str,
    hot_entry: bool,
    row_check: bool,
) -> Vec<String> {
    let mut v = vec![
        format!(
            "a scan that finds nothing is not proof of absence: the exhaustive range is epochs 0 … {last_epoch} (`--exhaustive`); known causes:"
        ),
        "  the owner passed `--beyond-horizon`, gave a tip well ahead of the real one, funded a seating not tried, or funded under a card whose horizon field is longer than this one's".to_owned(),
        "  a card whose horizon field is shorter than the one the owner funded under".to_owned(),
        format!(
            "  if this kit's recorded card digest differs from this card's ({digest}), this is not the engraving the owner last recorded"
        ),
        "  a plate of another wallet among `--keys`, which a scan of its descriptors finds nothing for: give the `--seat-check` values your kit notes or bag sheet give, which refuse such a plate".to_owned(),
        "  a BIP-39 passphrase, a wrong seed with the right letter, the wrong network, or an ms1 card that holds an account-level key which cannot derive the declared origin".to_owned(),
    ];
    if hot_entry {
        v.push("  a seed of the parent's letter that is not the parent, or the parent with a wrong passphrase".to_owned());
    }
    v.push("  plates, if held, can still be tried with `--keys`".to_owned());
    v.push("  an empty or shrinking result can mean the owner moved these funds to a new set on new origin paths (§4): look for a newer card".to_owned());
    if row_check {
        v.push("  a row the row check refuses (§4's 'owner policy' warning above; a 'skipped: …' line where the run reaches its slot), or a slot whose written form fails (its 'note: … internal error' line above), is not scanned: do not take this run as empty, and keep this card".to_owned());
    }
    v
}

/// The `--history` advice of "Index windows" (spec §7), beside the quick-scan
/// calls on every run: `epochless` for an epoch-less card, `marked` the
/// marked rows.
pub fn history_advice(epochless: bool, epochless_shape: bool, marked: &[usize]) -> String {
    let mut parts = Vec::new();
    if epochless {
        parts.push("every member of this epoch-less card".to_owned());
    }
    if epochless_shape {
        parts.push("every member of a shape with no epoch axis".to_owned());
    }
    parts.push(if marked.is_empty() {
        "slot 0 and every marked row (this card marks none)".to_owned()
    } else {
        format!(
            "slot 0 and every marked row (slots {})",
            marked
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        )
    });
    parts.push(
        "member (0, 0) of a set upgraded from an md1 wallet, whose history may be long".to_owned(),
    );
    parts.push("every bundle-list account, the cheap hot wallet included".to_owned());
    format!("run `--history` as well for: {}", parts.join("; "))
}

/// The heir file's line before the window rule (spec §7 `--heir-file`,
/// errata E114; review heir-window s1 I1, I2): [`history_advice`], then
/// where the file's reader finds what `--history` gives.
pub fn heir_history_advice(
    history: bool,
    epochless: bool,
    epochless_shape: bool,
    marked: &[usize],
) -> String {
    let route = if history {
        "this file's `--history` outputs are above (the address-index window, or the Bitcoin Core rescan): follow them as well whatever the windows find, and wherever this file says to run `--history`"
    } else {
        "this file was written without `--history` and holds none of its outputs: for them, and wherever this file says to run `--history`, use an heir file written with `--history`, or an `mr export` run of these cards with `--history`"
    };
    format!(
        "{}; {route}",
        history_advice(epochless, epochless_shape, marked)
    )
}

// ---- the `--next` grammar (spec §7, r24 N3) -------------------------------------

/// Whose account a bundle-list target names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntrySeed {
    /// `held`.
    Held,
    /// A letter (0 … 15).
    Letter(u8),
    /// A child: its parent's letter, length and index.
    Child(u8, ChildLength, u32),
}

/// A bundle-list entry as the checklist prints it (`A/24/0:86:0`,
/// `held:84:0`, `C:84:0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryRef {
    /// Whose account.
    pub seed: EntrySeed,
    /// The purpose.
    pub purpose: Purpose,
    /// The account number.
    pub account: u32,
}

impl EntryRef {
    /// Its text.
    pub fn text(&self) -> String {
        let who = match self.seed {
            EntrySeed::Held => "held".to_owned(),
            EntrySeed::Letter(l) => letter_char(l).to_string(),
            EntrySeed::Child(l, len, i) => format!("{}/{}/{i}", letter_char(l), len.words()),
        };
        format!("{who}:{}:{}", self.purpose.number(), self.account)
    }
}

/// A `--next` target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A bundle-list entry (or a discovery account, which has the child
    /// form), for every seed it covers.
    Entry(EntryRef),
    /// Member (e, s) of the card whose digest starts with `prefix`.
    Member {
        /// The digest prefix (lower-case hex, 8 to 16 digits).
        prefix: Option<String>,
        /// e.
        epoch: u64,
        /// s.
        slot: usize,
    },
}

impl Target {
    /// Its text, as `--next` reads it.
    pub fn text(&self) -> String {
        match self {
            Target::Entry(e) => e.text(),
            Target::Member {
                prefix: Some(p),
                epoch,
                slot,
            } => format!("{p}:{epoch}/{slot}"),
            Target::Member {
                prefix: None,
                epoch,
                slot,
            } => format!("{epoch}/{slot}"),
        }
    }
}

/// `--next <k>[:<target>]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Next {
    /// The window k.
    pub k: u64,
    /// The target.
    pub target: Option<Target>,
}

fn digits(s: &str) -> Option<u64> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

fn purpose_of(s: &str) -> Option<Purpose> {
    match s {
        "44" => Some(Purpose::Bip44),
        "49" => Some(Purpose::Bip49),
        "84" => Some(Purpose::Bip84),
        "86" => Some(Purpose::Bip86),
        _ => None,
    }
}

fn letter_of(s: &str) -> Option<u8> {
    match s.as_bytes() {
        [c @ b'A'..=b'P'] => Some(c - b'A'),
        _ => None,
    }
}

/// An entry target: `held:<p>:<n>`, `<L>:<p>:<n>` or
/// `<L>/<12|24>/<i>:<p>:<n>` (L one of A … P, p one of 44, 49, 84, 86).
pub fn parse_entry(s: &str) -> Option<EntryRef> {
    let mut parts = s.split(':');
    let (who, p, n) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let purpose = purpose_of(p)?;
    let account = u32::try_from(digits(n)?).ok()?;
    let seed = if who == "held" {
        EntrySeed::Held
    } else if let Some(l) = letter_of(who) {
        EntrySeed::Letter(l)
    } else {
        let mut c = who.split('/');
        let (l, len, i) = (c.next()?, c.next()?, c.next()?);
        if c.next().is_some() {
            return None;
        }
        let len = match len {
            "12" => ChildLength::Words12,
            "24" => ChildLength::Words24,
            _ => return None,
        };
        let i = u32::try_from(digits(i)?).ok()?;
        EntrySeed::Child(letter_of(l)?, len, i)
    };
    Some(EntryRef {
        seed,
        purpose,
        account,
    })
}

/// The fewest hex digits of a member target's digest prefix (spec §7).
pub const PREFIX_MIN: usize = 8;

/// The hex digits of a card digest (spec §3; `card digest: 01a0adbdf3d19c6e`):
/// the most a digest prefix has (errata E47, review M13a r6 r6-i-1).
pub const DIGEST_HEX: usize = 16;

/// A member target `[<prefix>:]<e>/<s>`, the prefix 8 to 16 lower-case hex
/// digits: a card digest has 16, so a longer run is no prefix of one and
/// is refused by the grammar, never quoted (errata E47).
fn parse_member(s: &str) -> Option<Target> {
    let (prefix, es) = match s.split_once(':') {
        Some((p, rest)) => {
            let hex = (PREFIX_MIN..=DIGEST_HEX).contains(&p.len())
                && p.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
            if !hex {
                return None;
            }
            (Some(p.to_owned()), rest)
        }
        None => (None, s),
    };
    let (e, sl) = es.split_once('/')?;
    Some(Target::Member {
        prefix,
        epoch: digits(e)?,
        slot: usize::try_from(digits(sl)?).ok()?,
    })
}

/// Parses `--next <k>[:<target>]` (spec §7, r24 N3): a target is tried first
/// as an entry, then as a member. k ≥ 1; k = 0 is admitted only with a
/// target (window 0 of that target alone: a discovery hit's `--history`
/// command, errata E46).
pub fn parse_next(s: &str) -> Result<Next, Error> {
    let bad = |why: &str| Error::Export(format!("`--next {s}`: {why}"));
    let (k, rest) = match s.split_once(':') {
        Some((k, rest)) => (k, Some(rest)),
        None => (s, None),
    };
    let k = digits(k).ok_or_else(|| bad("k is a window number (1, 2, …)"))?;
    let target = match rest {
        None => None,
        Some(t) => Some(match parse_entry(t) {
            Some(e) => Target::Entry(e),
            None => parse_member(t).ok_or_else(|| {
                bad("a target is an entry (`held:PURPOSE:N`, `L:PURPOSE:N`, `L/WORDS/I:PURPOSE:N`; L one of A … P, WORDS 12 or 24, I the child's index, PURPOSE one of 44, 49, 84, 86) or a member (`[PREFIX:]E/S`, the prefix 8 to 16 lower-case hex digits, a card digest having 16)")
            })?,
        }),
    };
    if k > MAX_WINDOW {
        return Err(bad(
            "k is at most 2,147,482, the last window whose indexes stay below 2³¹ (BIP 32's unhardened range)",
        ));
    }
    if k == 0 && target.is_none() {
        return Err(bad("k is at least 1 (window 0 is the run without --next)"));
    }
    Ok(Next { k, target })
}

/// The card a member target's digest prefix names, among `digests` (the
/// given cards, in order): required when more than one card is given, and
/// refused when it matches two, naming both. A prefix is quoted only when
/// it has at most 16 digits (errata E47).
pub fn resolve_prefix(prefix: Option<&str>, digests: &[String]) -> Result<usize, Error> {
    match prefix {
        None if digests.len() == 1 => Ok(0),
        None => Err(Error::Export(
            "a member target needs the card's digest prefix when more than one card is given: `--next K:PREFIX:E/S`".into(),
        )),
        Some(p) => {
            let hits: Vec<usize> = (0..digests.len())
                .filter(|&i| digests[i].starts_with(p))
                .collect();
            match hits[..] {
                [one] => Ok(one),
                [] if p.len() > DIGEST_HEX => Err(Error::Export(format!(
                    "the digest prefix given ({} hex digits; a card digest has {DIGEST_HEX}) is the start of no given card's digest",
                    p.len()
                ))),
                [] => Err(Error::Export(format!(
                    "`{p}` is the start of no given card's digest"
                ))),
                _ => Err(Error::Export(format!(
                    "`{p}` starts the digests of two given cards, {} and {}: give more digits",
                    digests[hits[0]], digests[hits[1]]
                ))),
            }
        }
    }
}

// ---- member labels ------------------------------------------------------------------

/// Member (e, s)'s paths and when each unlocks (spec §7: "Each descriptor is
/// labelled with (e, s), its per-path unlock heights or dates"): `@0 any
/// time; @1 from height 1,312,560 (≈ 2029-05-03)`. Heights are dated from
/// `reference` when given. Every seat is a card seat: each path and key set
/// the evaluator gives in the shape's own `@j` is mapped by `map`, the
/// shape's [`crate::card::CardShape::card_seat_map`] (J3 Build impact (14);
/// FOLLOWUPS `mr-fold-j3-cross-verb-local-seat-audit`).
pub fn member_unlocks(
    ev: &Evaluator,
    e: u64,
    s: usize,
    reference: Option<Tip>,
    map: &crate::paths::CardSeatMap,
) -> Result<String, Error> {
    let mut parts = Vec::new();
    for (p, q) in map.key_sets_to_card(&ev.member_key_sets(e, s)?) {
        let when: Vec<String> = p
            .locks
            .iter()
            .map(|l| match l.kind {
                LockKind::Height => {
                    let v = fmt_int(i128::from(l.value));
                    match reference {
                        Some(r) => {
                            format!(
                                "from height {v} ({})",
                                crate::tip::height_when(l.value, r, l.origin == LockOrigin::Open)
                            )
                        }
                        None => format!("from height {v}"),
                    }
                }
                LockKind::Time => format!("from {}", crate::tip::format_date(l.value)),
                LockKind::Blocks => format!(
                    "each UTXO's confirmation + {}",
                    crate::hot::blocks_wait_text(i128::from(l.value))
                ),
                LockKind::Seconds => format!(
                    "each UTXO's confirmation + {}",
                    crate::tip::count_noun(i128::from(l.value) * 512, "second")
                ),
            })
            .collect();
        let when = if when.is_empty() {
            "any time".to_owned()
        } else {
            when.join(" and ")
        };
        // The quorum the role table shows ("3 of @0, …"), else the keys
        // (errata E52 R2-23).
        parts.push(format!("{} {when}", q.path_text(&p)));
    }
    Ok(parts.join("; "))
}

// ---- accounts ------------------------------------------------------------------------

/// The four purposes, in their order.
pub const PURPOSES: [Purpose; 4] = [
    Purpose::Bip44,
    Purpose::Bip49,
    Purpose::Bip84,
    Purpose::Bip86,
];

/// A child entry's purposes (spec §3: "at all four purposes … The written
/// purpose … is printed first").
pub fn child_purposes(written: Purpose) -> Vec<Purpose> {
    let mut v = vec![written];
    v.extend(PURPOSES.into_iter().filter(|p| *p != written));
    v
}

/// One standard account of a seed (a bundle-list entry's, or a discovery
/// account): split-chain, checksummed descriptors with the seed's master
/// fingerprint, and its first receive address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// The purpose.
    pub purpose: Purpose,
    /// The account number.
    pub account: u32,
    /// The seed's master fingerprint.
    pub fingerprint: Fingerprint,
    /// Receive (`/0/*`) then change (`/1/*`).
    pub descriptors: [String; 2],
    /// Its first receive address.
    pub first_address: String,
}

/// The account `m/<p>'/<coin>'/<account>'` of `seed`: `pkh` (44), `sh(wpkh)`
/// (49), `wpkh` (84) or `tr` (86).
pub fn account(
    seed: &Seed,
    purpose: Purpose,
    account: u32,
    network: Network,
) -> Result<Account, Error> {
    let hard =
        |i: u32| ChildNumber::from_hardened_idx(i).map_err(|e| Error::Derivation(e.to_string()));
    let path = DerivationPath::from(vec![
        hard(purpose.number())?,
        hard(network.coin_type())?,
        hard(account)?,
    ]);
    let xpub = seed.xpub_at(&path, network)?;
    account_of(seed.master_fingerprint(), &xpub, purpose, account, network)
}

/// [`account`] from the account's xpub and its seed's master fingerprint
/// (spec §9 Q43: a hot child's public record gives its accounts' xpubs,
/// not its words). The xpub is read on `network`.
pub fn account_of(
    fp: Fingerprint,
    xpub: &Xpub,
    purpose: Purpose,
    account: u32,
    network: Network,
) -> Result<Account, Error> {
    let mut xpub = *xpub;
    xpub.network = network.to_bitcoin().into();
    let key = |chain: u32| {
        format!(
            "[{fp}/{}h/{}h/{account}h]{xpub}/{chain}/*",
            purpose.number(),
            network.coin_type()
        )
    };
    let wrap = |k: String| match purpose {
        Purpose::Bip44 => format!("pkh({k})"),
        Purpose::Bip49 => format!("sh(wpkh({k}))"),
        Purpose::Bip84 => format!("wpkh({k})"),
        Purpose::Bip86 => format!("tr({k})"),
    };
    let parse = |s: String| {
        Descriptor::<DescriptorPublicKey>::from_str(&s)
            .map_err(|e| Error::Derivation(e.to_string()))
    };
    let receive = parse(wrap(key(0)))?;
    let change = parse(wrap(key(1)))?;
    let first_address = receive
        .derive_at_index(0)
        .map_err(|e| Error::Derivation(e.to_string()))?
        .address(network.to_bitcoin())
        .map_err(|e| Error::Derivation(e.to_string()))?
        .to_string();
    Ok(Account {
        purpose,
        account,
        fingerprint: fp,
        descriptors: [h_form(&receive.to_string()), h_form(&change.to_string())],
        first_address,
    })
}

/// A discovery account's label (spec §7 "Child discovery scan").
pub fn discovery_label(length: ChildLength, index: u32, letter: u8, purpose: Purpose) -> String {
    format!(
        "discovery: child {}/{index} of seed {}, BIP {} account 0",
        length.words(),
        letter_char(letter),
        purpose.number()
    )
}

/// What a discovery hit means (spec §7).
pub fn discovery_hit(length: ChildLength, index: u32, letter: u8, purpose: Purpose) -> String {
    let l = letter_char(letter);
    format!(
        "funds on child {}/{index} of seed {l}, which no bundle entry names: restore it from seed {l} with its passphrase, if any, at that child, in any BIP {} wallet",
        length.words(),
        purpose.number()
    )
}

/// The restore line of a kind-2 entry's account at `purpose` and `account`
/// (spec §7 "Restoring the cheap hot wallet", as spec PR 24, master
/// `3c2331b`, words it): one line per purpose printed, `<p>` and `<a>`
/// that purpose and account.
///
/// A child entry's account is the child's own (errata E53 R3-6; journeys r3
/// J6 N2): restored from the child's words, or from the parent's words at
/// the child's BIP-85 path (`m/83696968'/39'/0'/<len>'/<i>'`, spec §1a),
/// never "from seed L's words", which restore L's own account.
pub fn restore_text(
    purpose: Purpose,
    account: u32,
    letter: u8,
    child: Option<(ChildLength, u32)>,
) -> String {
    let l = letter_char(letter);
    let p = purpose.number();
    let tail = "it needs no card, no registration and no migration";
    match child {
        Some((length, i)) => {
            let len = length.words();
            format!(
                "restore this wallet in any BIP {p} wallet, account {account}, from its BIP-85 child's words (the words of child {len}/{i} of seed {l}; they have no passphrase of their own), or derive that child from seed {l}'s words, with its passphrase if it has one, at m/{}'/{}'/{}'/{len}'/{i}'; {tail}",
                crate::bip85::BIP85_PURPOSE,
                crate::bip85::APP_BIP39,
                crate::bip85::LANGUAGE_ENGLISH,
            )
        }
        None => format!(
            "restore this wallet in any BIP {p} wallet, account {account}, from seed {l}'s words with its passphrase if it has one; {tail}"
        ),
    }
}

// ---- `--history` (spec §7) -----------------------------------------------------

/// The addresses at indexes `range[0]` … `range[1]` of a ranged descriptor
/// (the address-index output's window).
pub fn addresses(desc: &str, range: [u64; 2], network: Network) -> Result<Vec<String>, Error> {
    let d = Descriptor::<DescriptorPublicKey>::from_str(desc)
        .map_err(|e| Error::Derivation(e.to_string()))?;
    (range[0]..=range[1])
        .map(|i| {
            let i = u32::try_from(i).map_err(|e| Error::Derivation(e.to_string()))?;
            Ok(d.derive_at_index(i)
                .map_err(|e| Error::Derivation(e.to_string()))?
                .address(network.to_bitcoin())
                .map_err(|e| Error::Derivation(e.to_string()))?
                .to_string())
        })
        .collect()
}

/// The address-index output's head line for window k (spec §7: the gap
/// rule).
pub fn gap_rule_line(k: u64, targets: &[Target]) -> String {
    let [lo, hi] = history_range(k);
    format!(
        "address-index window {k}: indexes {lo} … {hi} of each descriptor, for an address-index backend (an Electrum or Esplora server): the gap rule checks the first 20 addresses of each descriptor and extends by the next 20 while any address of the last 20 checked has history{}; a backend that applies a gap limit of at least 20 itself may be given the descriptors directly",
        gap_continuation(k, targets)
    )
}

/// The gap rule line's continuation after window `k`: " (`mr export
/// SAME_ARGUMENTS --history --next k+1…`)", or, after the last window,
/// " (" [`LAST_WINDOW`] ")" (review M12 r2 m-r2-3).
pub fn gap_continuation(k: u64, targets: &[Target]) -> String {
    if k >= MAX_WINDOW {
        return format!(" ({LAST_WINDOW})");
    }
    format!(
        " (`mr export SAME_ARGUMENTS --history {}`)",
        next_args(k + 1, targets)
    )
}

/// The Core rescan's prerequisites (spec §7, r24 N2, r25 N1), the
/// `createwallet` call with `network`'s chain option (errata E52 R2-1).
pub fn rescan_prerequisites(network: Network) -> [String; 4] {
    let cli = bitcoin_cli(network);
    [
        "Bitcoin Core rescan, the complete `--history` path (Core's own lookahead is 1000, not 20): prerequisites:".to_owned(),
        format!("  a watch-only descriptor wallet: `{cli} -named createwallet wallet_name=WALLET_NAME disable_private_keys=true blank=true descriptors=true` (`descriptors` defaults to true only from Core v23, `importdescriptors` fails on a legacy wallet, and Core refuses descriptors without private keys on a wallet with private keys enabled); a `wsh()` miniscript template needs Core v24 or later for this watch-only wallet (v25 or later to spend from it, and for the fast block-filter rescan the repeated passes rely on), and a `tr()` template's miniscript leaves v26 or later"),
        "  an unpruned node (a timestamp-0 rescan over pruned blocks fails, \"Rescan failed for descriptor with timestamp 0 … could be caused by pruning\", and a pruned node cannot see funds confirmed before its prune height)".to_owned(),
        "  `-keypool` left at 1000 or more".to_owned(),
    ]
}

/// The wallet placeholder of each printed import call: a plain word, so a
/// call pasted unedited fails in Core ("Requested wallet does not exist")
/// rather than reading a file `name` as `-rpcwallet=<name>` did in every
/// shell (errata E51, the export fold's carry-over).
pub const WALLET_PLACEHOLDER: &str = "WALLET_NAME";

/// The line before the import calls that names the placeholder.
pub const WALLET_PLACEHOLDER_NOTE: &str = "in each `bitcoin-cli` call, replace WALLET_NAME with the name of the watch-only wallet created for this scan (`createwallet wallet_name=WALLET_NAME`, above)";

/// The option of every printed call that scans or rescans: `bitcoin-cli`
/// stops waiting for an answer after 900 seconds unless told otherwise
/// (`-rpcclienttimeout`, 0 for no limit) and then says that the node is not
/// running, while a rescan takes hours and goes on in the node.
pub const NO_CLIENT_TIMEOUT: &str = "-rpcclienttimeout=0";

/// The rescan-repeat rule (spec §7, r24 M3, r25 N1, N2); its calls name the
/// wallet as the import calls do, since Core refuses a call without
/// `-rpcwallet` while more than one wallet is loaded (review r1-N-5), each
/// with `network`'s chain option (errata E52 R2-1), the rescan with
/// [`NO_CLIENT_TIMEOUT`].
pub fn rescan_rule(network: Network) -> [String; 3] {
    let cli = bitcoin_cli(network);
    [
        format!("after the import, rerun `{cli} {NO_CLIENT_TIMEOUT} -rpcwallet=WALLET_NAME rescanblockchain` while `{cli} -rpcwallet=WALLET_NAME getwalletinfo`'s `txcount` rose during the last pass: any pass that finds something needs another, the first included (a pass widens a descriptor's range only when it sees a newly used index, that is a new transaction)"),
        "a node with `-blockfilterindex=1` (Core v25 or later) makes the repeated passes cheap; building that index on an existing node itself takes hours, and each rescan takes hours without it".to_owned(),
        "read the entries' `success` fields, then `listunspent` and `getbalances` on that wallet"
            .to_owned(),
    ]
}

/// Hours one whole-chain rescan is estimated at, for `--exhaustive`'s import
/// count.
pub const RESCAN_HOURS: u64 = 2;

/// `--exhaustive --history`'s lines (spec §7, r24 M4): the number of
/// imports, the total time, a fresh wallet per import, and the pointer to
/// the quick scan.
pub fn exhaustive_import_lines(imports: u64) -> Vec<String> {
    vec![
        format!(
            "the Core rescan here is {} import{}, each at least one rescan of the whole chain (hours each, about {} hours assumed): {} in all",
            fmt_int(i128::from(imports)),
            if imports == 1 { "" } else { "s" },
            RESCAN_HOURS,
            duration_text(imports.saturating_mul(RESCAN_HOURS * 3600))
        ),
        "use a fresh watch-only wallet per import: no one wallet can hold them all".to_owned(),
        "for an `--exhaustive` run prefer the quick scan (passes over the UTXO set), or a Core rescan of a small `--epochs a..b`".to_owned(),
    ]
}
