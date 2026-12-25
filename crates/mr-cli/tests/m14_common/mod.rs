//! The M14 harness: a regtest `bitcoind` per test, driven through
//! `bitcoin-cli`, and the §7a steps run against it with the `mr` binary.
//!
//! **Gated on `bitcoind`.** The Core tests are `#[ignore]`d and run by
//! `scripts/regtest-spend/run.sh` (`--run-ignored all`). The binaries are
//! taken from `MR_BITCOIN_BIN` (a directory that must hold `bitcoind` and
//! `bitcoin-cli`), else from `PATH`. When neither has them, a test run
//! anyway prints one `skipped:` line and returns; `MR_REQUIRE_BITCOIND=1`
//! (which the job sets) turns that skip into a failure. A Core older than a
//! test's minimum fails it wherever it was found.
//!
//! Each test's node lives under `CARGO_TARGET_TMPDIR` (inside `target/`,
//! never `/tmp`) and is stopped and removed when the test ends (on
//! success or panic; a test killed outright leaves its node running). Keys are
//! the public test seeds of `m11_common`; a signer is a Core wallet holding
//! the member's descriptor with one seat's account `tprv` in place of its
//! `tpub`, standing in for that seat's device. No test prints a seed.
#![allow(dead_code)]

pub mod weights;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use bitcoin::bip32::{DerivationPath, Xpriv};
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use serde_json::{Value, json};

use crate::m11_common::*;

/// The spec's printed minimum for a `tr()` set's leaves (§7 `export`,
/// §7a): every M14 test but the split-chain row needs at least this Core.
pub const CORE_MIN_TR: u64 = 260_000;

/// Where the Core binaries are: `MR_BITCOIN_BIN` (which must hold
/// `bitcoind` and `bitcoin-cli`, or every test fails), else the first
/// `PATH` directory holding both; `None` when neither is set or found.
fn core_bin() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("MR_BITCOIN_BIN") {
        let p = PathBuf::from(d);
        assert!(
            p.join("bitcoind").is_file() && p.join("bitcoin-cli").is_file(),
            "MR_BITCOIN_BIN={} holds no bitcoind and bitcoin-cli",
            p.display()
        );
        return Some(p);
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .find(|d| d.join("bitcoind").is_file() && d.join("bitcoin-cli").is_file())
}

/// Whether `MR_REQUIRE_BITCOIND=1`: a skip is then a failure.
fn required() -> bool {
    std::env::var("MR_REQUIRE_BITCOIND").is_ok_and(|v| v == "1")
}

/// A free local TCP port (bound, read and released).
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .expect("bind")
        .local_addr()
        .expect("addr")
        .port()
}

/// One regtest node.
pub struct Core {
    bin: PathBuf,
    dir: PathBuf,
    port: u16,
    child: Child,
    /// `getnetworkinfo`'s `version` (e.g. 310100).
    pub version: u64,
    /// The miner wallet's address, which every `generatetoaddress` pays.
    pub mine_to: String,
}

impl Core {
    /// Starts a node for test `name`, or returns `None` (printing the skip
    /// line) when no `bitcoind` is found and `MR_REQUIRE_BITCOIND` is unset.
    /// A Core that is found but older than the test's minimum fails the
    /// test, wherever it was found: a skip passes in nextest, and a host
    /// with an old Core on `PATH` would otherwise report every row as
    /// passing (review M14 I-5).
    pub fn start(name: &str) -> Option<Core> {
        Core::start_min(name, CORE_MIN_TR)
    }

    /// [`Core::start`] with another minimum version (the split-chain row
    /// also runs on Core 25, the minimum for spending `wsh()` miniscript;
    /// the spec prints v24 for a watch-only wallet).
    pub fn start_min(name: &str, min: u64) -> Option<Core> {
        let Some(bin) = core_bin() else {
            assert!(
                !required(),
                "MR_REQUIRE_BITCOIND=1 but no bitcoind/bitcoin-cli in MR_BITCOIN_BIN or PATH"
            );
            eprintln!("skipped: no bitcoind (set MR_BITCOIN_BIN to Core's bin directory)");
            return None;
        };
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("m14")
            .join(name);
        // A port may be taken between `free_port` and the bind; retry, each
        // attempt on a fresh datadir (a failed attempt's `Drop` removes it).
        // A failed start keeps bitcoind's own words (stderr, the end of its
        // debug.log) for the panic: a full disk, say, reads as such.
        let mut why = String::new();
        for _ in 0..5 {
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("datadir");
            let port = free_port();
            let child = Command::new(bin.join("bitcoind"))
                .args([
                    "-regtest",
                    &format!("-datadir={}", dir.display()),
                    &format!("-rpcport={port}"),
                    "-listen=0",
                    "-server=1",
                    "-fallbackfee=0.0002",
                    "-printtoconsole=0",
                    "-rpcthreads=8",
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .expect("spawn bitcoind");
            let mut core = Core {
                bin: bin.clone(),
                dir: dir.clone(),
                port,
                child,
                version: 0,
                mine_to: String::new(),
            };
            if core.wait_ready() {
                let v = core.rpc(&["getnetworkinfo"]);
                core.version = v["version"].as_u64().expect("version");
                assert!(
                    core.version >= min,
                    "Core {} in {} is below this test's minimum {min}: set MR_BITCOIN_BIN to a newer Core's bin directory",
                    core.version,
                    bin.display()
                );
                core.rpc(&["createwallet", "miner"]);
                core.mine_to = core
                    .w("miner", &["getnewaddress"])
                    .as_str()
                    .expect("addr")
                    .into();
                core.mine(101);
                return Some(core);
            }
            let _ = core.child.kill();
            let _ = core.child.wait();
            why = core.start_failure();
        }
        panic!("bitcoind did not start: {why}");
    }

    /// What a node that did not start said: its stderr, then the last
    /// lines of its `debug.log`.
    fn start_failure(&mut self) -> String {
        use std::io::Read;
        let mut err = String::new();
        if let Some(mut e) = self.child.stderr.take() {
            let _ = e.read_to_string(&mut err);
        }
        let log =
            std::fs::read_to_string(self.dir.join("regtest").join("debug.log")).unwrap_or_default();
        let tail: Vec<&str> = log.lines().rev().take(5).collect();
        let tail: Vec<&str> = tail.into_iter().rev().collect();
        format!("stderr: {}; debug.log: {}", err.trim(), tail.join(" | "))
    }

    fn wait_ready(&mut self) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(60) {
            if let Ok(Some(_)) = self.child.try_wait() {
                return false;
            }
            if self.cli_raw(&["getblockcount"]).status.success() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }

    /// This node's `bitcoin-cli` as a POSIX shell command prefix (its path,
    /// datadir and port, single-quoted), with no chain option: a printed
    /// call's own `-regtest` must choose the chain (errata E51 item 4, E52
    /// R2-1). Without one, `bitcoin-cli` looks for mainnet's cookie in the
    /// datadir and fails.
    pub fn cli_shell_no_chain(&self) -> String {
        let q = |s: String| format!("'{}'", s.replace('\'', "'\\''"));
        format!(
            "{} {} {}",
            q(self.bin.join("bitcoin-cli").display().to_string()),
            q(format!("-datadir={}", self.dir.display())),
            q(format!("-rpcport={}", self.port))
        )
    }

    fn cli_raw(&self, args: &[&str]) -> Output {
        Command::new(self.bin.join("bitcoin-cli"))
            .arg("-regtest")
            .arg(format!("-datadir={}", self.dir.display()))
            .arg(format!("-rpcport={}", self.port))
            .args(args)
            .output()
            .expect("run bitcoin-cli")
    }

    /// Runs an RPC whose last arguments (`secret`) are read by `bitcoin-cli
    /// -stdin`, one per line, so a private descriptor never reaches a
    /// command line; returns its result or Core's error text, with any
    /// `tprv` redacted.
    pub fn try_rpc_stdin(&self, args: &[&str], secret: &[&str]) -> Result<Value, String> {
        use std::io::Write;
        let mut child = Command::new(self.bin.join("bitcoin-cli"))
            .arg("-regtest")
            .arg(format!("-datadir={}", self.dir.display()))
            .arg(format!("-rpcport={}", self.port))
            .arg("-stdin")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run bitcoin-cli");
        {
            let mut i = child.stdin.take().expect("stdin");
            for a in secret {
                writeln!(i, "{a}").expect("write stdin");
            }
        }
        let o = child.wait_with_output().expect("wait for bitcoin-cli");
        let s = String::from_utf8_lossy(&o.stdout).trim().to_owned();
        if !o.status.success() {
            return Err(redact(&format!(
                "{}{}",
                s,
                String::from_utf8_lossy(&o.stderr)
            )));
        }
        Ok(serde_json::from_str(&s).unwrap_or(Value::String(s)))
    }

    /// Runs an RPC (named arguments with `-named`), returning its result or
    /// Core's error text.
    pub fn try_rpc(&self, args: &[&str]) -> Result<Value, String> {
        let o = self.cli_raw(args);
        let s = String::from_utf8_lossy(&o.stdout).trim().to_owned();
        if !o.status.success() {
            return Err(format!("{}{}", s, String::from_utf8_lossy(&o.stderr)));
        }
        Ok(serde_json::from_str(&s).unwrap_or(Value::String(s)))
    }

    /// Runs an RPC; panics with Core's error.
    #[track_caller]
    pub fn rpc(&self, args: &[&str]) -> Value {
        self.try_rpc(args)
            .unwrap_or_else(|e| panic!("bitcoin-cli {args:?}: {e}"))
    }

    /// Runs a wallet RPC.
    #[track_caller]
    pub fn w(&self, wallet: &str, args: &[&str]) -> Value {
        let wa = format!("-rpcwallet={wallet}");
        let mut a = vec![wa.as_str()];
        a.extend_from_slice(args);
        self.rpc(&a)
    }

    /// Runs a wallet RPC, returning Core's error text.
    pub fn try_w(&self, wallet: &str, args: &[&str]) -> Result<Value, String> {
        let wa = format!("-rpcwallet={wallet}");
        let mut a = vec![wa.as_str()];
        a.extend_from_slice(args);
        self.try_rpc(&a)
    }

    /// Mines `n` blocks to the miner.
    pub fn mine(&self, n: u64) {
        if n > 0 {
            self.rpc(&["generatetoaddress", &n.to_string(), &self.mine_to]);
        }
    }

    /// Mines until the tip's height is `h` (no-op at or above it).
    pub fn mine_to_height(&self, h: u64) {
        let t = self.height();
        if h > t {
            self.mine_fast(h - t);
        }
    }

    /// The tip's height.
    pub fn height(&self) -> u64 {
        self.rpc(&["getblockcount"]).as_u64().expect("height")
    }

    /// The tip's median time past.
    pub fn mtp(&self) -> u64 {
        self.rpc(&["getblockchaininfo"])["mediantime"]
            .as_u64()
            .expect("mtp")
    }

    /// Moves the node's clock to `t` (unix seconds) and mines 11 blocks, so
    /// the tip's median time past reaches it.
    pub fn set_time(&self, t: u64) {
        self.rpc(&["setmocktime", &t.to_string()]);
        self.mine(11);
    }

    /// Mines `n` blocks to an anyone-can-spend script no wallet watches
    /// (several times faster than to a wallet address).
    pub fn mine_fast(&self, n: u64) {
        if n > 0 {
            let d = self.rpc(&["getdescriptorinfo", "raw(51)"])["descriptor"]
                .as_str()
                .expect("descriptor")
                .to_owned();
            self.rpc(&["generatetodescriptor", &n.to_string(), &d]);
        }
    }

    /// `--height <tip> --time <mtp>`, the tip `mr` is given.
    pub fn tip_args(&self) -> Vec<String> {
        vec![
            "--height".into(),
            self.height().to_string(),
            "--time".into(),
            self.mtp().to_string(),
        ]
    }

    /// Pays `btc` to `addr` from the miner and confirms it; returns the
    /// txid.
    pub fn fund(&self, addr: &str, btc: f64) -> String {
        let txid = self.w("miner", &["sendtoaddress", addr, &format!("{btc:.8}")]);
        self.mine(1);
        txid.as_str().expect("txid").to_owned()
    }

    /// The amount `addr` holds in confirmed UTXOs (scanned from the UTXO
    /// set, no wallet needed).
    pub fn balance_of(&self, addr: &str) -> f64 {
        let r = self.rpc(&[
            "scantxoutset",
            "start",
            &json!([format!("addr({addr})")]).to_string(),
        ]);
        r["total_amount"].as_f64().expect("amount")
    }

    /// Makes a blank descriptor wallet.
    pub fn wallet(&self, name: &str, watch_only: bool) {
        self.rpc(&[
            "-named",
            "createwallet",
            &format!("wallet_name={name}"),
            &format!("disable_private_keys={watch_only}"),
            "blank=true",
        ]);
    }

    /// A fresh address of a plain single-sig wallet `name` (made on first
    /// use): a destination outside every card, such as §7a's waypoint (c).
    pub fn plain_address(&self, name: &str) -> String {
        if self.try_w(name, &["getwalletinfo"]).is_err() {
            self.rpc(&["createwallet", name]);
        }
        self.w(name, &["getnewaddress"])
            .as_str()
            .expect("address")
            .to_owned()
    }

    /// `importdescriptors` of a JSON array, asserting every entry succeeded.
    #[track_caller]
    pub fn import(&self, wallet: &str, requests: &Value) {
        let wa = format!("-rpcwallet={wallet}");
        let r = self
            .try_rpc_stdin(&[&wa, "importdescriptors"], &[&requests.to_string()])
            .unwrap_or_else(|e| panic!("importdescriptors: {e}"));
        for (i, e) in r.as_array().expect("array").iter().enumerate() {
            assert!(
                e["success"].as_bool() == Some(true),
                "importdescriptors entry {i} failed: {e}\nrequest: {}",
                redact(&requests.to_string())
            );
        }
    }

    /// The addresses Core derives from `desc` (checksummed) at `from ..= to`.
    pub fn derive(&self, desc: &str, from: u32, to: u32) -> Vec<String> {
        self.rpc(&["deriveaddresses", desc, &format!("[{from},{to}]")])
            .as_array()
            .expect("array")
            .iter()
            .map(|a| a.as_str().expect("address").to_owned())
            .collect()
    }

    /// `desc` (no checksum) with Core's checksum appended.
    pub fn checksummed(&self, desc: &str) -> String {
        let ck = self.rpc(&["getdescriptorinfo", desc])["checksum"]
            .as_str()
            .expect("checksum")
            .to_owned();
        format!("{desc}#{ck}")
    }

    /// Signs `psbt` with each signer wallet in turn, finalizes it and
    /// returns the raw transaction, or the incomplete PSBT as an error.
    pub fn sign_finalize(&self, psbt: &str, signers: &[&str]) -> Result<String, String> {
        let mut p = psbt.to_owned();
        for s in signers {
            let r = self.w(
                s,
                &["walletprocesspsbt", &p, "true", "ALL", "true", "false"],
            );
            p = r["psbt"].as_str().expect("psbt").to_owned();
        }
        let f = self.rpc(&["finalizepsbt", &p]);
        if f["complete"].as_bool() == Some(true) {
            Ok(f["hex"].as_str().expect("hex").to_owned())
        } else {
            Err(p)
        }
    }

    /// Broadcasts a raw transaction.
    pub fn send(&self, hex: &str) -> Result<String, String> {
        self.try_rpc(&["sendrawtransaction", hex])
            .map(|v| v.as_str().unwrap_or_default().to_owned())
    }

    /// `testmempoolaccept` of one transaction: `Ok(())` or the reject reason.
    pub fn accept(&self, hex: &str) -> Result<(), String> {
        let r = self.rpc(&["testmempoolaccept", &json!([hex]).to_string()]);
        if r[0]["allowed"].as_bool() == Some(true) {
            Ok(())
        } else {
            Err(r[0]["reject-reason"].as_str().unwrap_or("?").to_owned())
        }
    }

    /// The decoded transaction.
    pub fn decode(&self, hex: &str) -> Value {
        self.rpc(&["decoderawtransaction", hex])
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        let _ = self.cli_raw(&["stop"]);
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(30) {
            if let Ok(Some(_)) = self.child.try_wait() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// `text` with every `tprv…` key cut to `tprv…` (panic messages).
pub fn redact(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("tprv") {
        out.push_str(&rest[..at]);
        out.push_str("tprv…");
        let after = &rest[at + 4..];
        let n = after
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(after.len());
        rest = &after[n..];
    }
    out.push_str(rest);
    out
}

/// `seed`'s account `tprv` at `path`, as Core reads it in a descriptor.
pub fn xprv_at(seed: &SeedSpec, path: &DerivationPath, network: Network) -> String {
    let s = seed.seed().expect("seed");
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let master = Xpriv::new_master(network.to_bitcoin(), s.seed_bytes()).expect("master");
    master.derive_priv(&secp, path).expect("derive").to_string()
}

/// `seed`'s account `tpub` at `path`.
pub fn xpub_text(seed: &SeedSpec, path: &DerivationPath, network: Network) -> String {
    seed.seed()
        .expect("seed")
        .xpub_at(path, network)
        .expect("xpub")
        .to_string()
}

/// Whether `key` (an xpub's text) is `seed`'s key at `path`: the same
/// public key and chain code (a card stores only those, so `mr` prints its
/// xpubs with depth and parent fields of its own).
pub fn same_key(seed: &SeedSpec, path: &DerivationPath, key: &str) -> bool {
    let Ok(k) = key.parse::<bitcoin::bip32::Xpub>() else {
        return false;
    };
    let mine = seed
        .seed()
        .expect("seed")
        .xpub_at(path, Network::Regtest)
        .expect("xpub");
    mine.public_key == k.public_key && mine.chain_code == k.chain_code
}

/// A descriptor with its `#checksum` removed.
pub fn strip_checksum(d: &str) -> &str {
    d.split('#').next().expect("desc")
}

/// A descriptor as compared across `mr` and Core: no checksum, and every
/// hardened step written `h` (Core prints `h` where `mr` prints `'`).
pub fn normal(d: &str) -> String {
    strip_checksum(d).replace('\'', "h")
}

/// `mr` with the regtest network appended.
pub fn mr_rt(args: &[String]) -> Output {
    let mut a = args.to_vec();
    a.extend(["--network".to_owned(), "regtest".to_owned()]);
    mr(&a)
}

/// The stdout line `address (receive, index i): <addr>`'s address.
pub fn address_of(o: &Output) -> String {
    out(o)
        .lines()
        .map(str::to_owned)
        .collect::<Vec<_>>()
        .into_iter()
        .find(|l| l.starts_with("address ("))
        .unwrap_or_else(|| panic!("no address in:\n{}", all(o)))
        .rsplit(' ')
        .next()
        .expect("address")
        .to_owned()
}

// ---- cards on regtest ---------------------------------------------------------

/// A card on regtest with the seeds `mr` is given for it.
#[derive(Debug, Clone)]
pub struct RtCard {
    /// The card's strings.
    pub strings: Vec<String>,
    /// The seeds given with `--seeds` (a hot child is derived by `mr`).
    pub seeds: Vec<SeedSpec>,
    /// The owner's `--min-lead` (M), passed to every `address` and
    /// `current`.
    pub min_lead: String,
}

impl RtCard {
    /// A card built by the codec's writer from an `Fx` (on regtest).
    pub fn from_fx(fx: &Fx) -> RtCard {
        assert_eq!(fx.network, Network::Regtest, "M14 cards are regtest cards");
        RtCard {
            strings: fx.strings(),
            seeds: fx.owners.clone(),
            min_lead: MIN_LEAD.into(),
        }
    }

    /// A card `mr create` minted (its strings from the run's `card:`
    /// block), read with `seeds`.
    pub fn minted(o: &Output, seeds: Vec<SeedSpec>) -> RtCard {
        RtCard {
            strings: card_strings_of(o),
            seeds,
            min_lead: MIN_LEAD.into(),
        }
    }

    /// With `--min-lead <m>`.
    pub fn with_min_lead(mut self, m: &str) -> RtCard {
        self.min_lead = m.into();
        self
    }

    /// The card as one argument value (chunks joined by a space).
    pub fn joined(&self) -> String {
        self.strings.join(" ")
    }

    /// `--seeds <ms1,…>`.
    pub fn seeds_args(&self) -> Vec<String> {
        let refs: Vec<&SeedSpec> = self.seeds.iter().collect();
        vec!["--seeds".into(), seeds_arg(&refs)]
    }

    /// Runs `mr <verb> <card> …` on regtest at the node's tip (with the
    /// seeds unless the verb is `current`).
    pub fn run(&self, core: &Core, verb: &str, rest: &[&str]) -> Output {
        let mut a = vec![verb.to_owned()];
        a.extend(self.strings.iter().cloned());
        // `decode` and `verify` take no tip (§7: they never run the tip
        // check).
        if verb != "decode" && verb != "verify" {
            a.extend(core.tip_args());
        }
        if verb != "current" && verb != "decode" {
            a.extend(self.seeds_args());
        }
        a.extend(rest.iter().map(|s| (*s).to_owned()));
        mr_rt(&a)
    }

    /// `mr address --epoch e --slot s --index i --min-lead <M> …`.
    pub fn address(&self, core: &Core, e: u64, s: usize, i: u32, rest: &[&str]) -> Output {
        let (es, ss, is) = (e.to_string(), s.to_string(), i.to_string());
        let mut r = vec![
            "--epoch",
            &es,
            "--slot",
            &ss,
            "--index",
            &is,
            "--min-lead",
            &self.min_lead,
        ];
        r.extend_from_slice(rest);
        self.run(core, "address", &r)
    }

    /// The address `mr address` hands out (asserting it succeeded).
    #[track_caller]
    pub fn addr(&self, core: &Core, e: u64, s: usize, i: u32, rest: &[&str]) -> String {
        let o = self.address(core, e, s, i, rest);
        code(&o, 0);
        address_of(&o)
    }

    /// `mr current --lead <lead> [--slot s] --min-lead <min_lead> …`.
    pub fn current(
        &self,
        core: &Core,
        slot: Option<usize>,
        lead: &str,
        min_lead: &str,
        rest: &[&str],
    ) -> Output {
        let ss = slot.map(|s| s.to_string());
        let mut r = vec!["--lead", lead, "--min-lead", min_lead];
        if let Some(s) = &ss {
            r.extend(["--slot", s.as_str()]);
        }
        r.extend_from_slice(rest);
        self.run(core, "current", &r)
    }

    /// `mr member --epoch e --slot s --for-spend --as descriptor …`: its
    /// importdescriptors JSON and the whole run.
    #[track_caller]
    pub fn for_spend(&self, core: &Core, e: u64, s: usize, rest: &[&str]) -> (Value, Output) {
        let (es, ss) = (e.to_string(), s.to_string());
        let mut r = vec![
            "--epoch",
            &es,
            "--slot",
            &ss,
            "--for-spend",
            "--as",
            "descriptor",
        ];
        r.extend_from_slice(rest);
        let o = self.run(core, "member", &r);
        code(&o, 0);
        let j: Value = serde_json::from_str(&out(&o)).unwrap_or_else(|e| {
            panic!("member --for-spend stdout is not JSON ({e}):\n{}", all(&o))
        });
        (j, o)
    }
}

/// The minted card's strings: the indented `mr1` lines after `card:`.
pub fn card_strings_of(o: &Output) -> Vec<String> {
    let text = out(o);
    let ls: Vec<&str> = text.lines().collect();
    let at = ls
        .iter()
        .position(|l| l.starts_with("card:") || l.starts_with("card ("))
        .unwrap_or_else(|| panic!("no card in:\n{}", all(o)));
    ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  mr1"))
        .map(|l| l.trim().to_owned())
        .collect()
}

/// The minimum lead every M14 hand-out passes (`--min-lead`): one day,
/// 160 blocks at 9 minutes, so a regtest tip a few thousand blocks below a
/// deadline is well clear of it.
pub const MIN_LEAD: &str = "1d";

/// The epoch `current` answers for `slot`: its `slot <s>: epoch <E>` line.
#[track_caller]
pub fn epoch_of(o: &Output, slot: usize) -> u64 {
    let p = format!("slot {slot}: epoch ");
    out(o)
        .lines()
        .find_map(|l| l.strip_prefix(&p))
        .unwrap_or_else(|| panic!("no {p:?} line in:\n{}", all(o)))
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|n| n.parse().ok())
        .expect("epoch number")
}

/// The longest lead a lead-only refusal of `current` prints: its "a lead of
/// at most <N> days" (`None` when the run printed none).
pub fn longest_lead_days(o: &Output) -> Option<u64> {
    let a = all(o);
    let at = a.find("a lead of at most ")? + "a lead of at most ".len();
    let n: String = a[at..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .filter(|c| *c != ',')
        .collect();
    n.parse().ok()
}

// ---- the §7a sweep on stock Core --------------------------------------------

/// Makes watch-only wallet `name` and imports every `member --for-spend`
/// JSON array in `members` with **one** `importdescriptors` call (§7a
/// "Sweep on stock Core" (1)).
pub fn watch(core: &Core, name: &str, members: &[&Value]) {
    core.wallet(name, true);
    let all: Vec<Value> = members
        .iter()
        .flat_map(|m| m.as_array().expect("array").iter().cloned())
        .collect();
    core.import(name, &Value::Array(all));
}

/// Every UTXO of `wallet` (confirmed or not) whose parent descriptor is one
/// of `member`'s descriptors (§7a (2): both chains).
pub fn utxos_of(core: &Core, wallet: &str, member: &Value) -> Vec<Value> {
    let descs: Vec<String> = member
        .as_array()
        .expect("array")
        .iter()
        .map(|d| normal(d["desc"].as_str().expect("desc")))
        .collect();
    core.w(wallet, &["listunspent", "0", "9999999"])
        .as_array()
        .expect("array")
        .iter()
        .filter(|u| {
            u["parent_descs"].as_array().is_some_and(|ps| {
                ps.iter().any(|p| {
                    let p = normal(p.as_str().unwrap_or_default());
                    descs.contains(&p)
                })
            })
        })
        .cloned()
        .collect()
}

/// The lock fields of a spend, passed explicitly (§7a (3)).
#[derive(Debug, Clone, Copy, Default)]
pub struct Locks {
    /// `locktime` (`None`: Core's default, 0).
    pub locktime: Option<u32>,
    /// Every input's `sequence` (`None`: Core's default).
    pub sequence: Option<u32>,
    /// `fee_rate` in sat/vB (`None`: Core's estimate or fallback).
    pub fee_rate: Option<f64>,
}

/// `walletcreatefundedpsbt` naming every one of `inputs` (`"add_inputs":
/// false`) and paying one output to `dest` with `"subtractFeeFromOutputs":
/// [0]`, so there is no change.
pub fn sweep_psbt(core: &Core, wallet: &str, inputs: &[Value], dest: &str, locks: Locks) -> String {
    try_sweep_psbt(core, wallet, inputs, dest, locks).unwrap_or_else(|e| panic!("{e}"))
}

/// [`sweep_psbt`], returning Core's refusal.
pub fn try_sweep_psbt(
    core: &Core,
    wallet: &str,
    inputs: &[Value],
    dest: &str,
    locks: Locks,
) -> Result<String, String> {
    let total: f64 = inputs
        .iter()
        .map(|u| u["amount"].as_f64().expect("amount"))
        .sum();
    let ins: Vec<Value> = inputs
        .iter()
        .map(|u| {
            let mut i = json!({"txid": u["txid"], "vout": u["vout"]});
            if let Some(s) = locks.sequence {
                i["sequence"] = json!(s);
            }
            i
        })
        .collect();
    let mut opts = json!({"add_inputs": false, "subtractFeeFromOutputs": [0]});
    if let Some(f) = locks.fee_rate {
        opts["fee_rate"] = json!(f);
    }
    if locks.sequence.is_some_and(|s| s >= 0xffff_fffe) {
        opts["replaceable"] = json!(false);
    }
    let r = core.try_w(
        wallet,
        &[
            "walletcreatefundedpsbt",
            &Value::Array(ins).to_string(),
            &json!([{ dest: format!("{total:.8}") }]).to_string(),
            &locks.locktime.unwrap_or(0).to_string(),
            &opts.to_string(),
        ],
    )?;
    Ok(r["psbt"].as_str().expect("psbt").to_owned())
}

/// Makes signer wallet `name` for `seeds`: each `member` descriptor with
/// every key of these seeds replaced by its account `tprv` (the device that
/// registered the member's policy, §7a (4)). Returns the number of keys
/// replaced.
pub fn signer(core: &Core, name: &str, members: &[&Value], seeds: &[SeedSpec]) -> usize {
    core.wallet(name, false);
    let mut n = 0;
    let mut reqs = Vec::new();
    for m in members {
        for d in m.as_array().expect("array") {
            let (text, k) =
                with_private_keys(strip_checksum(d["desc"].as_str().expect("desc")), seeds);
            n += k;
            if k == 0 {
                continue;
            }
            let ck = core
                .try_rpc_stdin(&["getdescriptorinfo"], &[&text])
                .unwrap_or_else(|e| panic!("getdescriptorinfo: {e}"))["checksum"]
                .as_str()
                .expect("checksum")
                .to_owned();
            reqs.push(json!({
                "desc": format!("{text}#{ck}"),
                "timestamp": "now",
                "active": false,
                "range": d["range"],
            }));
        }
    }
    // A device holding none of these keys registers nothing.
    if n > 0 {
        core.import(name, &Value::Array(reqs));
    }
    n
}

/// `desc` with every `[fp/path]tpub` whose fingerprint is one of `seeds`'
/// (and whose xpub is that seed's at `path`) replaced by the `tprv`.
pub fn with_private_keys(desc: &str, seeds: &[SeedSpec]) -> (String, usize) {
    let mut out = String::new();
    let mut n = 0;
    let mut rest = desc;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let close = rest[open..].find(']').expect("origin") + open;
        let origin = &rest[open + 1..close];
        let after = &rest[close + 1..];
        let klen = after
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(after.len());
        let key = &after[..klen];
        let (fp, path) = origin.split_once('/').unwrap_or((origin, ""));
        let dp: DerivationPath = format!("m/{path}").parse().expect("path");
        let mut replaced = None;
        for s in seeds {
            let seed = s.seed().expect("seed");
            if seed.master_fingerprint().to_string() == fp && same_key(s, &dp, key) {
                replaced = Some(xprv_at(s, &dp, Network::Regtest));
            }
        }
        out.push_str(&rest[open..=close]);
        match replaced {
            Some(x) => {
                out.push_str(&x);
                n += 1;
            }
            None => out.push_str(key),
        }
        rest = &after[klen..];
    }
    out.push_str(rest);
    (out, n)
}

/// A complete §7a sweep of every UTXO of `members` in watch-only wallet
/// `wallet` to `dest`, signed by `signers` (wallet names). Returns the
/// broadcast txid, or the error (an incomplete PSBT or Core's rejection).
pub fn sweep(
    core: &Core,
    wallet: &str,
    members: &[&Value],
    dest: &str,
    signers: &[&str],
    locks: Locks,
) -> Result<String, String> {
    let inputs: Vec<Value> = members
        .iter()
        .flat_map(|m| utxos_of(core, wallet, m))
        .collect();
    assert!(!inputs.is_empty(), "nothing to sweep in {wallet}");
    let p = sweep_psbt(core, wallet, &inputs, dest, locks);
    let hex = core
        .sign_finalize(&p, signers)
        .map_err(|_| "incomplete: the PSBT did not finalize".to_owned())?;
    core.send(&hex)
}
