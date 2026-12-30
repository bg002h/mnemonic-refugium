#![allow(dead_code)]
//! The reference finalizer (plan PD-7): a thread that answers the finalizer relay's requests with
//! `"ready"` when the hand-back is null, else `{core, labels}` as the spec's 4.3 makes them. One
//! file, included by `tests/common/mod.rs` and by `src/main.rs` (unit rows). std, libc, serde_json,
//! sha2 and mr_codec only.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A closure over the computed `{core, labels}` JSON, for rows that need a wrong response.
/// The panic message of a request the reference finalizer could not answer (this process).
pub static FAILED: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// [`FAILED`]'s message, if any.
pub fn failed() -> Option<String> {
    FAILED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

pub type Mutate = Box<dyn Fn(&mut Value) + Send + 'static>;

/// The hex sha256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// `{core, labels}` for `approval` and the received hand-back text `handback` (spec 4.3).
/// Built from `mr_codec` (`create_typed` on the hand-back's records, as `practice_gen::mint`):
/// the seats no key of the hand-back fills are filled by extra seeds named `extra<j>`.
pub fn reference(approval: &Value, handback: &str) -> Value {
    use mr_codec::seeds::{Seed, SeedLanguage};
    use mr_codec::sitting::{closing, handback as hbf};
    use std::collections::BTreeSet;
    let h = hbf::parse(handback.as_bytes()).expect("a hand-back");
    let network: mr_codec::Network = h.network.parse().expect("a network");
    let coin = if h.network == "main" { "0h" } else { "1h" };
    let bits = |label: &str| -> [u8; 32] {
        Sha256::digest(format!("reference finalizer 1\0{label}").as_bytes()).into()
    };
    let n = {
        let top = h
            .keys
            .iter()
            .flat_map(|k| k.records.iter().map(|r| r.seat))
            .chain(h.hot.iter().filter_map(|x| x.seat))
            .max()
            .map_or(0, |m| m + 1);
        top.max(2)
    };
    let mut seats: Vec<(char, String)> = Vec::new();
    let mut used: BTreeSet<char> = h.keys.iter().map(|k| k.letter).collect();
    if let Some(hot) = &h.hot {
        used.extend(hot.word1.chars());
    }
    let creator_in_plan = h.keys.iter().any(|k| k.role == "creator");
    let mut extras: Vec<(u32, char, String)> = Vec::new();
    for j in 0..n {
        let found = h.keys.iter().find_map(|k| {
            k.records.iter().find(|r| r.seat == j).map(|r| {
                (
                    k.letter,
                    format!("[{}/{}]{}", r.fingerprint, r.path, r.xpub),
                )
            })
        });
        if let Some(f) = found {
            seats.push(f);
            continue;
        }
        let mut t = 0u32;
        let (seed, letter) = loop {
            let label = format!("extra {j} {t}");
            let seed =
                Seed::from_entropy(SeedLanguage::English, &bits(&label), "").expect("a seed");
            let letter = char::from(b'A' + seed.letter());
            if !used.contains(&letter) {
                break (seed, letter);
            }
            t += 1;
        };
        used.insert(letter);
        let path = format!("270028h/{coin}/{j}h");
        let x = seed
            .xpub_at(&format!("m/{path}").parse().expect("a path"), network)
            .expect("derives");
        let rec = format!("[{}/{path}]{x}", seed.master_fingerprint());
        extras.push((j, letter, rec.clone()));
        seats.push((letter, rec));
    }
    let owner_heir = approval["owner_heir"] == true
        && approval["policy"] == "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(870000))))";
    let template = if owner_heir {
        assert_eq!(n, 2);
        assert!(extras.is_empty());
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(870000))))".to_owned()
    } else {
        format!(
            "wsh(sortedmulti(2,{}))",
            (0..n)
                .map(|j| format!("@{j}"))
                .collect::<Vec<_>>()
                .join(",")
        )
    };
    let map: Vec<String> = seats.iter().map(|(l, _)| l.to_string()).collect();
    // ARCHITECT Q2 FIX: on main the tip check refuses a tip more than 180 days off the anchor
    // (mr-codec tip.rs check_tip); 840,000 + 160,000 blocks at 600 s from the anchor time.
    let time = if owner_heir {
        "1700000000"
    } else if h.network == "main" {
        "1809571767"
    } else {
        "1900000000"
    };
    let mut a: Vec<String> = [
        "mr",
        "create",
        &template,
        "--network",
        &h.network,
        "--height",
        if owner_heir { "100" } else { "1000000" },
        "--time",
        time,
        "--preset",
        "none",
        "--no-other-cards-on-these-paths",
        "--seat-map",
        &map.join(","),
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    let hb_file =
        std::env::temp_dir().join(format!("reference-finalizer-{}.hb", std::process::id()));
    if !h.roots.is_empty() {
        std::fs::write(&hb_file, handback).expect("write the hand-back");
        for s in [
            "--root-record",
            hb_file.to_str().expect("utf-8"),
            "--root-first-card",
            "--same-seed",
        ] {
            a.push(s.to_owned());
        }
    }
    // A practice key may hold several seats (no seat is left to the finalizer's own extras):
    // one seed then fills them all, which `create` accepts only with `--same-seed`.
    if h.roots.is_empty() && h.keys.iter().any(|k| k.records.len() > 1) {
        a.push("--same-seed".into());
    }
    if owner_heir {
        a.extend(["--delta-blocks".to_owned(), "52560".to_owned()]);
    }
    a.push("--keys".into());
    for (j, (_, r)) in seats.iter().enumerate() {
        a.push(format!("@{j}={r}"));
    }
    let mut roles: Vec<(String, String, Vec<char>)> = Vec::new();
    let creator_name = h
        .keys
        .iter()
        .find(|k| k.role == "creator")
        .map(|k| k.person.clone());
    for k in &h.keys {
        let name = if k.role == "creator" {
            creator_name.as_deref().unwrap_or(&k.person)
        } else {
            k.person.as_str()
        };
        let hot_parent = h.hot.as_ref().is_some_and(|x| x.letter == k.letter);
        let krole = if hot_parent && k.role == "heir" {
            "cosigner".to_owned()
        } else {
            k.role.clone()
        };
        match roles.iter_mut().find(|r| r.0 == name && r.1 == krole) {
            Some(r) => r.2.push(k.letter),
            None => roles.push((name.to_owned(), krole, vec![k.letter])),
        }
    }
    for (name, role, letters) in &roles {
        a.push("--role".into());
        let l: Vec<String> = letters.iter().map(char::to_string).collect();
        a.push(format!("{name}={role}:{}", l.join(",")));
    }
    let mut first_extra = !creator_in_plan;
    for (j, l, _) in &extras {
        a.push("--role".into());
        let role = if first_extra { "creator" } else { "cosigner" };
        first_extra = false;
        a.push(format!("extra{j}={role}:{l}"));
    }
    if let Some(hot) = &h.hot {
        let parent = h
            .keys
            .iter()
            .find(|k| k.letter == hot.letter)
            .expect("the hot parent's key");
        for s in [
            "--hot-child".to_owned(),
            format!("{}:{}", hot.letter, hot.words),
            "--first-hot-child".to_owned(),
            hot.letter.to_string(),
            "--hot-record".to_owned(),
            format!("{}/{}/{}={}", hot.letter, hot.words, hot.index, hot.word1),
            "--hot-key".to_owned(),
        ] {
            a.push(s);
        }
        a.extend(hot.keys.iter().map(|k| {
            let (origin, xpub) = k.split_once(']').expect("a record");
            format!("{}]{xpub}", origin.replace('h', "'"))
        }));
        for s in [
            "--hot-parent-passphrase".to_owned(),
            if hot.parent_passphrase { "yes" } else { "no" }.to_owned(),
            "--hot-parent-fp".to_owned(),
            parent.fingerprint.clone(),
        ] {
            a.push(s);
        }
    }
    let stdin = if h.hot.is_some() {
        "Alice's phone\n"
    } else {
        ""
    };
    let typed = std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || {
            let cli = mr_cli::parse_cli(&a).expect("create arguments");
            let net = cli.network;
            let mr_cli::Command::Create(mut args) = cli.command else {
                panic!("not a create")
            };
            let req = args.take_request();
            let mut io = mr_codec::api::ScriptedIo::new(stdin);
            let t = mr_codec::api::create_typed(req, net, &mut io);
            let text = format!(
                "{}\n{}\n{}",
                t.outcome.stdout(),
                io.stderr(),
                t.outcome.stderr().as_str()
            );
            (t, text)
        })
        .expect("spawn")
        .join()
        .expect("create panicked");
    let _ = std::fs::remove_file(&hb_file);
    let (t, text) = typed;
    assert_eq!(
        t.outcome.code(),
        0,
        "the reference finalizer's create refused:\n{text}"
    );
    let cards: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("mr1"))
        .map(str::to_owned)
        .collect();
    let (set_id, digest) = {
        let m = t
            .outcome
            .result
            .as_ref()
            .ok()
            .and_then(|(_, m)| m.as_ref())
            .expect("a card");
        (m.set_id.clone(), m.digest.clone())
    };
    let args = if h.hot.is_some() {
        parentage_args(&text, &cards, &seats)
    } else {
        Vec::new()
    };
    let hb_sha = sha256_hex(handback.as_bytes());
    let i8 = closing::ClosingIn {
        network: h.network.clone(),
        plan_id: h.plan_id.clone(),
        plan_sha256: h.plan_sha256.clone(),
        handback_sha256: hb_sha,
        cards: cards.clone(),
        records: extras.iter().map(|(j, _, r)| format!("@{j}={r}")).collect(),
        args,
    };
    let i8_bytes = closing::write_i8(&i8);
    let binding = sha256_hex(&i8_bytes);
    // The key plates: every string `record_plates` makes, by seat binding.
    let keys: Vec<String> = seats
        .iter()
        .enumerate()
        .map(|(j, (_, r))| format!("@{j}={r}"))
        .collect();
    let plates =
        mr_codec::api::record_plates(cards.clone(), keys, network, mr_codec::api::PlateUse::Cut)
            .expect("record plates");
    let mk1_of = |seat: u8| -> Vec<String> {
        plates
            .iter()
            .find_map(|p| {
                let (b, s) = p.split_once('=')?;
                (b == format!("@{seat}")).then(|| s.split_whitespace().map(str::to_owned).collect())
            })
            .unwrap_or_default()
    };
    let name_of = |token: &str| -> String {
        approval["names"][token]
            .as_str()
            .unwrap_or(token)
            .to_owned()
    };
    let role_text = |r: mr_codec::api::typed::RoleKind| -> &'static str {
        use mr_codec::api::typed::RoleKind as K;
        match r {
            K::Creator => "creator",
            K::Heir => "heir",
            K::Cosigner => "cosigner",
            K::Executor { .. } => "executor",
            K::Helper => "helper",
        }
    };
    let hot_letter = h.hot.as_ref().and_then(|x| x.word1.chars().next());
    let mut items: Vec<(String, String, String)> = Vec::new();
    let mut holders: Vec<(String, String, Vec<String>, Vec<String>)> = Vec::new();
    for k in &t.kits {
        let same = t.kits.iter().filter(|o| o.name == k.name).count();
        let role = role_text(k.role);
        let title = if same > 1 {
            format!("{} ({role})", name_of(&k.name))
        } else {
            name_of(&k.name)
        };
        let mut slots = Vec::new();
        for l in &k.ms1_plates {
            let (label, value) = if Some(*l) == hot_letter {
                ("Phone wallet".to_owned(), format!("hot {l}"))
            } else {
                (format!("Seed {l}"), format!("seed {l}"))
            };
            slots.push(value.clone());
            items.push((title.clone(), label, value));
        }
        for r in &k.root_plates {
            slots.push(format!("root {r}"));
            items.push((title.clone(), format!("Root {r}"), format!("root {r}")));
        }
        let count = cards.len();
        for (i, s) in cards.iter().enumerate() {
            items.push((
                title.clone(),
                format!("Refugium card (mr1) part {} of {count}", i + 1),
                s.clone(),
            ));
        }
        for seat in &k.mk1_plates {
            let strings = mk1_of(*seat);
            let count = strings.len();
            for (i, s) in strings.into_iter().enumerate() {
                items.push((
                    title.clone(),
                    format!("Key plate (mk1) seat {seat} part {} of {count}", i + 1),
                    s,
                ));
            }
        }
        holders.push((k.name.clone(), role.to_owned(), Vec::new(), slots));
    }
    // RV backup_inventory's phone row (seed_rows `phone`, late.rs:573-581): a phone
    // wallet on no kit's ms1 plates still gets its item, kit "Separate backup".
    if let Some(l) = hot_letter {
        if !t.kits.iter().any(|k| k.ms1_plates.contains(&l)) {
            items.push((
                "Separate backup".to_owned(),
                "Phone wallet".to_owned(),
                format!("hot {l}"),
            ));
        }
    }
    let inventory =
        serde_json::to_string(&(binding.clone(), items, Vec::<String>::new())).expect("json");
    let holder_json = serde_json::to_string(&(binding, holders)).expect("json");
    let id = sha256_hex(approval.to_string().as_bytes());
    let core = json!({
        "format": "refugium-offline-result-1",
        "approval": id,
        "handback": handback,
        "digest": digest,
        "card": cards,
        "closing": String::from_utf8(i8_bytes).expect("utf-8"),
        "inventory": inventory,
        "holders": holder_json,
    });
    let labels: Vec<Value> = h
        .roots
        .iter()
        .map(|r| {
            json!({
                "root": r.number,
                "strings": [mr_codec::error::root_plate_label(r.number as usize, Some(&set_id))],
            })
        })
        .collect();
    // 4.3 (architect-mr1-recovery-1209): the public refuge facts and the executor pairs.
    let refuges: Vec<Value> = t.kits[0]
        .refuges
        .iter()
        .map(|r| {
            use mr_codec::api::typed::Opens;
            json!({
                "shape": r.shape,
                "name": r.name,
                "epoch": r.epoch,
                "paths": r.paths.iter().map(|p| json!({
                    "seats": p.seats.iter().map(|(s, _)| *s).collect::<Vec<u8>>(),
                    "opens": p.opens.iter().map(|o| match o {
                        Opens::Band { block, early, late } =>
                            json!({"band": {"block": block, "early": early, "late": late}}),
                        Opens::TimeLock(d) => json!({"time_lock": d}),
                        Opens::AfterEachDeposit(w) => json!({"after_each_deposit": w}),
                    }).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let title_of = |k: &mr_codec::api::typed::KitView| {
        let same = t.kits.iter().filter(|o| o.name == k.name).count();
        if same > 1 {
            format!("{} ({})", name_of(&k.name), role_text(k.role))
        } else {
            name_of(&k.name)
        }
    };
    let executors: Vec<Value> = t
        .kits
        .iter()
        .filter_map(|k| match &k.card_mode {
            Some(mr_codec::api::typed::CardModeView::Executor(e)) => {
                let ex = t.kits.iter().find(|o| &o.name == e)?;
                Some(json!({"heir": title_of(k), "executor": title_of(ex)}))
            }
            _ => None,
        })
        .collect();
    json!({"core": core, "labels": labels, "refuges": refuges, "executors": executors})
}

/// I8's `arg` words from create's parentage line (as `practice_gen::parentage_args`).
fn parentage_args(text: &str, card: &[String], seats: &[(char, String)]) -> Vec<String> {
    let line = text
        .lines()
        .find(|l| l.contains("'s parentage with seed "))
        .unwrap_or_else(|| panic!("no parentage step:\n{text}"));
    let cmd = line.split('`').nth(1).expect("the command");
    let mut words = Vec::new();
    let (mut w, mut quoted) = (String::new(), false);
    for ch in cmd.chars() {
        match ch {
            '"' => quoted = !quoted,
            ' ' if !quoted => {
                if !w.is_empty() {
                    words.push(std::mem::take(&mut w));
                }
            }
            _ => w.push(ch),
        }
    }
    if !w.is_empty() {
        words.push(w);
    }
    let mut v = Vec::new();
    for w in &words[2..] {
        if w == "MR1_CARD" {
            v.extend(card.iter().cloned());
        } else if let Some(n) = w.strip_prefix("KEY_") {
            let n: usize = n.parse().expect("a number");
            v.push(seats[n - 1].1.clone());
        } else {
            v.push(w.clone());
        }
    }
    v
}

/// The answer to one request `{approval, handback}`.
pub fn answer(request: &Value, mutate: Option<&Mutate>) -> Value {
    if request["handback"].is_null() {
        return json!("ready");
    }
    let hb = request["handback"].as_str().unwrap_or_default();
    let mut v = reference(&request["approval"], hb);
    if let Some(m) = mutate {
        m(&mut v);
    }
    v
}

/// The thread behind `<dir>/req` and `<dir>/resp` (two FIFOs the relay script uses).
pub struct Finalizer {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    req: PathBuf,
}

impl Finalizer {
    /// Serves the FIFOs in `dir` (made here with `mkfifo`) until [`Finalizer::stop`]. `mutate`
    /// changes the answers from the `from`th hand-back on (1: the first): a sitting sends the
    /// trial's first, then its own.
    pub fn serve(dir: &Path, mutate: Option<Mutate>, from: u32) -> Finalizer {
        let (req, resp) = (dir.join("req"), dir.join("resp"));
        for p in [&req, &resp] {
            let c = std::ffi::CString::new(p.to_str().expect("utf-8")).expect("no NUL");
            // SAFETY: a valid NUL-terminated path.
            let r = unsafe { libc::mkfifo(c.as_ptr(), 0o600) };
            assert_eq!(r, 0, "mkfifo {}", p.display());
        }
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let (rq, rs) = (req.clone(), resp);
        let thread = std::thread::spawn(move || {
            let mut asked = 0;
            loop {
                if flag.load(Ordering::SeqCst) {
                    return;
                }
                let mut bytes = Vec::new();
                let Ok(mut f) = std::fs::File::open(&rq) else {
                    return;
                };
                let _ = f.read_to_end(&mut bytes);
                if flag.load(Ordering::SeqCst) {
                    return;
                }
                if bytes.is_empty() {
                    continue;
                }
                let Ok(request) = serde_json::from_slice::<Value>(&bytes) else {
                    continue;
                };
                if !request["handback"].is_null() {
                    asked += 1;
                }
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    answer(&request, mutate.as_ref().filter(|_| asked >= from))
                }));
                let Ok(mut w) = std::fs::OpenOptions::new().write(true).open(&rs) else {
                    return;
                };
                match out {
                    Ok(out) => {
                        let _ = w.write_all(out.to_string().as_bytes());
                    }
                    Err(e) => {
                        let msg = e
                            .downcast_ref::<String>()
                            .cloned()
                            .or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                            .unwrap_or_default();
                        *FAILED
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(msg);
                        // The relay's cat sees end of file: mr-sitting gets an empty answer.
                        drop(w);
                        return;
                    }
                }
            }
        });
        Finalizer {
            stop,
            thread: Some(thread),
            req,
        }
    }

    /// Stops the thread: sets the flag, wakes the blocked reader by opening `req` for writing
    /// without blocking (the reader sees end of file), then joins.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let writer = std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&self.req);
        drop(writer);
        // A child killed mid-request never opens `resp`: the thread would wait for a reader
        // for ever. Opening it for reading, without blocking, lets its open return.
        let resp = self.req.with_file_name("resp");
        let reader = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&resp);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        drop(reader);
    }
}

impl Drop for Finalizer {
    fn drop(&mut self) {
        self.stop();
    }
}
