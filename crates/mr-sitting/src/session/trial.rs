//! The trial of an approved wallet before any seed: seeds made from public words stand in for
//! every seed of the plan, the offline finalizer makes the wallet of them, and its answer is
//! checked as the sitting checks the real one. Nothing is kept and nothing is written.
use super::backups::{both_plates, whole_plates};
use super::recovery_r2;
use crate::offline::Offline;
use mr_codec::Network;
use mr_codec::header::ChildLength;
use mr_codec::seeds::{Seed, SeedLanguage};
use mr_codec::sitting::closing;
use mr_codec::sitting::handback::{self, Child, HandBack, Hot, Key, Record, Root};
use mr_codec::sitting::plan::{self, HotParent, Make, Plan};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// 32 public bytes for stand-in seed `label`, its first word in the block of `letter` (0 to 15).
fn stand_in(seedling: &str, label: &str, letter: Option<u8>) -> [u8; 32] {
    let mut e: [u8; 32] =
        Sha256::digest(format!("mr-sitting trial 1\0{seedling}\0{label}").as_bytes()).into();
    if let Some(l) = letter {
        e[0] = (l << 4) | (e[0] & 0x0f);
    }
    e
}

/// The hand-back of the stand-in seeds of plan `p`, another set for each `round`; `None` when
/// this plan cannot be tried (no free letter for a brought seed or the phone wallet), which is no
/// fault of the wallet.
fn hand_back(p: &Plan, plan_sha256: &str, round: u8) -> Option<HandBack> {
    let from = format!("{plan_sha256} {round}");
    let from = from.as_str();
    let network: Network = p.network.parse().ok()?;
    let nibble = |c: char| {
        u8::try_from(u32::from(c).checked_sub(65)?)
            .ok()
            .filter(|n| *n < 16)
    };
    let mut used: BTreeSet<u8> = p.keys.iter().filter_map(|k| nibble(k.letter?)).collect();
    if let Some(h) = &p.hot {
        used.extend(h.taken.iter().filter_map(|c| nibble(*c)));
    }
    let record = |seed: &Seed, k: &plan::Key| -> Option<Vec<Record>> {
        let fingerprint = seed.master_fingerprint().to_string();
        k.seats
            .iter()
            .map(|s| {
                Some(Record {
                    seat: s.seat,
                    fingerprint: fingerprint.clone(),
                    path: s.path.strip_prefix("m/").unwrap_or(&s.path).to_owned(),
                    xpub: seed
                        .xpub_at(&s.path.parse().ok()?, network)
                        .ok()?
                        .to_string(),
                })
            })
            .collect()
    };
    let seed_of = |e: &[u8]| Seed::from_entropy(SeedLanguage::English, e, "").ok();
    let mut roots = Vec::new();
    let mut grown: Vec<(usize, Seed)> = Vec::new();
    for r in &p.roots {
        let kids: Vec<usize> = (0..p.keys.len())
            .filter(|i| p.keys[*i].make == Make::GrownRoot(r.number))
            .collect();
        // A few roots hold no child of some letter: the next stand-in is then tried.
        let made = (0..64).find_map(|t| {
            let e = stand_in(from, &format!("root {} {t}", r.number), None);
            let master = mr_codec::root::root_master(&e, "").ok()?;
            kids.iter()
                .map(|i| {
                    let l = nibble(p.keys[*i].letter?)?;
                    let link =
                        mr_codec::bip85::grown(&master, mr_codec::root::coin(network), l).ok()?;
                    let e = mr_codec::root::words_entropy(&link.words)?;
                    Some((*i, link.index, seed_of(&e)?))
                })
                .collect::<Option<Vec<_>>>()
        })?;
        let mut children = Vec::new();
        for (i, index, seed) in made {
            children.push(Child {
                letter: p.keys[i].letter?,
                index,
                fingerprint: seed.master_fingerprint().to_string(),
            });
            grown.push((i, seed));
        }
        roots.push(Root {
            number: r.number,
            letters: r.letters.clone(),
            children,
            verified: false,
        });
    }
    let mut seeds: Vec<(char, Seed)> = Vec::new();
    for (i, k) in p.keys.iter().enumerate() {
        let (letter, seed) = match (k.make, k.letter) {
            (Make::GrownRoot(_), Some(c)) => {
                let at = grown.iter().position(|(j, _)| *j == i)?;
                (c, grown.swap_remove(at).1)
            }
            (_, Some(c)) => {
                let e = stand_in(from, &format!("key {i}"), Some(nibble(c)?));
                (c, seed_of(&e)?)
            }
            (_, None) => {
                // A brought seed's letter is known only when it is read: a free one stands in.
                let mut free = (1..16).filter(|l| !used.contains(l));
                let l = if round == 0 {
                    free.next()
                } else {
                    free.next_back()
                }?;
                used.insert(l);
                let e = stand_in(from, &format!("key {i}"), Some(l));
                (char::from(b'A' + l), seed_of(&e)?)
            }
        };
        seeds.push((letter, seed));
    }
    let keys = p
        .keys
        .iter()
        .zip(&seeds)
        .map(|(k, (letter, seed))| {
            Some(Key {
                letter: *letter,
                person: k.person.clone(),
                role: k.role.clone(),
                fingerprint: seed.master_fingerprint().to_string(),
                records: record(seed, k)?,
                verified: false,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let hot = match &p.hot {
        None => None,
        Some(h) => {
            let (at, lengths, floor) = match &h.parent {
                HotParent::Letter {
                    letter,
                    words,
                    floor,
                } => (
                    seeds.iter().position(|(c, _)| c == letter)?,
                    if *words == 12 { [12u8, 24] } else { [24, 12] },
                    floor.map(u32::from),
                ),
                HotParent::Brought { person, role } => (
                    p.keys.iter().position(|k| {
                        k.make == Make::Existing && k.person == *person && k.role == *role
                    })?,
                    if round == 0 { [24, 12] } else { [12, 24] },
                    None,
                ),
            };
            let (parent_letter, parent) = &seeds[at];
            let (words, index, child) = lengths.iter().find_map(|w| {
                let len = if *w == 12 {
                    ChildLength::Words12
                } else {
                    ChildLength::Words24
                };
                let (i, c) = mr_codec::history::search_above(parent, len, &used, floor).ok()?;
                Some((*w, i, c))
            })?;
            let fp = child.master_fingerprint().to_string();
            let keys = h
                .paths
                .iter()
                .map(|x| {
                    let k = child.xpub_at(&x.parse().ok()?, network).ok()?;
                    Some(format!("[{fp}/{}]{k}", x.strip_prefix("m/").unwrap_or(x)))
                })
                .collect::<Option<Vec<_>>>()?;
            Some(Hot {
                letter: *parent_letter,
                words,
                index,
                word1: char::from(b'A' + child.letter()).to_string(),
                parent_passphrase: false,
                seat: h.seat.as_ref().map(|s| s.seat),
                keys,
                verified: h.plate.then_some(false),
            })
        }
    };
    Some(HandBack {
        network: p.network.clone(),
        plan_id: p.plan_id.clone(),
        plan_sha256: plan_sha256.to_owned(),
        made_by_version: env!("CARGO_PKG_VERSION").to_owned(),
        made_by_commit: crate::version::made_by_commit(mr_cli::GIT_COMMIT),
        networked: false,
        roots,
        keys,
        hot,
        practice: false,
    })
}

/// Why the trial stops the sitting.
enum Fault {
    /// The finalizer refused the wallet, with its reason.
    Wallet(String),
    /// The finalizer's answer is not one this mr-sitting can use.
    Programs(String),
    /// The finalizer did not run to an answer: this says nothing of the wallet.
    NotRun(String),
}

impl Fault {
    /// What mr-sitting prints; the sitting then ends with exit 8.
    fn text(&self) -> String {
        match self {
            Fault::Wallet(why) => {
                let why = why.trim();
                let why = if why.is_empty() {
                    "no reason given"
                } else {
                    why
                };
                let options = if why.contains("--") {
                    "An option with -- that this text names cannot be given here. "
                } else {
                    ""
                };
                format!(
                    "mr-sitting: this approval cannot be made into a wallet, so the sitting does not start. No seed was made and nothing was written. mr-sitting first tries the approval with seeds made up for the test, and mr-finalize-sitting refused:\n{why}\n{options}Change the wallet in Refugium Wallet, approve it again, and run mr-sitting sit with the new approval."
                )
            }
            Fault::NotRun(why) => format!(
                "mr-sitting: the approval could not be tried, so the sitting does not start. No seed was made and nothing was written. {why} Close other programs, check that mr-finalize-sitting stands beside mr-sitting, and run this command again."
            ),
            Fault::Programs(why) => format!(
                "mr-sitting: this mr-sitting and the mr-finalize-sitting beside it do not fit together, so the sitting does not start. No seed was made and nothing was written. {why} mr-finalize-sitting comes with Refugium Wallet: install the releases of the two that are made for each other, then run this command again. If they are already, report this."
            ),
        }
    }
}

/// Tries the approved wallet: one line for each way to spend it (none when the plan cannot be
/// tried), or the text that says why the sitting cannot start. A practice's stored wallet is read
/// in place of a trial, and never stops the practice.
pub(crate) fn run(p: &Plan, plan_sha256: &str, o: &Offline) -> Result<Vec<String>, String> {
    if o.is_practice() {
        return Ok(o
            .stored_hand_back()
            .and_then(|t| judge(p, o, t).ok())
            .unwrap_or_default());
    }
    // Two sets of stand-ins: a refusal that both get does not come from the stand-ins.
    let mut fault = None;
    for round in 0..2 {
        let Some(h) = hand_back(p, plan_sha256, round) else {
            return Ok(Vec::new());
        };
        match judge(p, o, &String::from_utf8_lossy(&handback::write(&h))) {
            Ok(lines) => return Ok(lines),
            // A finalizer that did not run says nothing of the wallet, whatever it said before.
            Err(f @ Fault::NotRun(_)) => return Err(f.text()),
            Err(f) => fault = Some(f),
        }
        // (`sit` then says the stop and nothing of the trial.)
        if crate::wipe::stop_requested() {
            break;
        }
    }
    fault.map_or(Ok(Vec::new()), |f| Err(f.text()))
}

/// The finalizer's answer to the hand-back `text`, checked as SI-5 and SI-7 check the real one;
/// the ways to spend the wallet.
fn judge(p: &Plan, o: &Offline, text: &str) -> Result<Vec<String>, Fault> {
    let odd = || Fault::Programs(crate::offline::NO_RECORDS.to_owned());
    let f = o.finalize(text).map_err(|e| {
        if crate::offline::NOT_RUN.iter().any(|t| e.starts_with(t)) {
            Fault::NotRun(e)
        } else if crate::offline::OWN_REFUSALS.contains(&e.as_str()) {
            Fault::Programs(e)
        } else {
            Fault::Wallet(e)
        }
    })?;
    let network: Network = p.network.parse().map_err(|_| odd())?;
    let card: Vec<String> = f.core["card"]
        .as_array()
        .ok_or_else(odd)?
        .iter()
        .filter_map(|c| c.as_str().map(str::to_owned))
        .collect();
    let inventory = f.core["inventory"].as_str().unwrap_or_default();
    let facts = recovery_r2::refuge_facts(
        &card,
        network,
        o.approved_tip(),
        &f.refuges,
        &f.executors,
        &recovery_r2::kit_titles(inventory),
    )
    .map_err(Fault::Programs)?;
    if !plates_known(&f.core, inventory, text, network) {
        return Err(Fault::Programs(
            "The key plates of the wallet made for the test are not plates this mr-sitting makes."
                .to_owned(),
        ));
    }
    let names = seat_names(p, o);
    Ok(recovery_r2::spend_lines(&facts, &|s| {
        names
            .get(&s)
            .cloned()
            .unwrap_or_else(|| format!("seat {s}"))
    }))
}

/// Whether every kit's `mk1` strings are whole key plates as this mr-sitting makes them for the
/// wallet (the check `kit_inventory` makes after the seeds); true when they cannot be compared.
fn plates_known(core: &serde_json::Value, inventory: &str, text: &str, network: Network) -> bool {
    let Ok((_, items, _)) = serde_json::from_str::<super::backups::Inventory>(inventory) else {
        return false;
    };
    let (Ok(i8), Ok(h)) = (
        closing::parse_i8(core["closing"].as_str().unwrap_or_default().as_bytes()),
        handback::parse(text.as_bytes()),
    ) else {
        return false;
    };
    let keys = wallet_keys(&i8.records, &h);
    let Ok(own) = both_plates(&i8.cards, &keys, network) else {
        return true;
    };
    let kits: BTreeSet<&str> = items.iter().map(|(kit, _, _)| kit.as_str()).collect();
    kits.iter().all(|kit| {
        let held: Vec<&str> = items
            .iter()
            .filter(|(k, _, v)| k == kit && v.starts_with("mk1"))
            .map(|(_, _, v)| v.as_str())
            .collect();
        whole_plates(&own, &held)
    })
}

/// The wallet's keys, `@<seat>=[<fp>/<path>]<xpub>` each: `records`, and those of `h`.
fn wallet_keys(records: &[String], h: &HandBack) -> Vec<String> {
    let mut keys = records.to_vec();
    for r in h.keys.iter().flat_map(|k| &k.records) {
        keys.push(format!(
            "@{}=[{}/{}]{}",
            r.seat, r.fingerprint, r.path, r.xpub
        ));
    }
    // The phone wallet's own seat has the last of its keys (ST-PLAN-24).
    if let Some((seat, key)) = h.hot.as_ref().and_then(|t| Some((t.seat?, t.keys.last()?))) {
        keys.push(format!("@{seat}={key}"));
    }
    keys
}

/// Each seat's name before any seed is made.
fn seat_names(p: &Plan, o: &Offline) -> BTreeMap<u8, String> {
    let mut out = BTreeMap::new();
    // Two brought seeds of one person and role are told apart by their number in the plan.
    let brings_more = |person: &str| {
        p.keys
            .iter()
            .filter(|k| k.letter.is_none() && o.name(&k.person) == person)
            .count()
            > 1
    };
    for (ix, k) in p.keys.iter().enumerate() {
        let person = o.name(&k.person);
        for s in &k.seats {
            if let Ok(i) = u8::try_from(s.seat) {
                out.insert(
                    i,
                    match k.letter {
                        Some(l) => format!("seed {l} ({person})"),
                        None if p.seed_number(ix).is_some() => {
                            format!(
                                "brought seed{} ({person}, {})",
                                crate::sit::seed_suffix(p, ix),
                                k.role
                            )
                        }
                        None if brings_more(person) => {
                            format!("the seed {person} brings as {}", k.role)
                        }
                        None => format!("the seed {person} brings"),
                    },
                );
            }
        }
    }
    for r in &p.records {
        let person = o.name(&r.person);
        for s in &r.seats {
            if let Ok(i) = u8::try_from(s.seat) {
                out.insert(i, format!("{person}'s recorded key"));
            }
        }
    }
    if let Some(h) = &p.hot {
        if let Some(i) = h.seat.as_ref().and_then(|s| u8::try_from(s.seat).ok()) {
            out.insert(i, format!("the phone wallet ({})", o.name(&h.holder)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    fn plan(name: &str) -> (Plan, String) {
        let at = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        let bytes = std::fs::read(at).expect("the fixture");
        let p = plan::parse(&bytes).expect("a plan");
        (p, crate::session::sha256_hex(&bytes))
    }

    /// `plan`'s approval, whose finalizer is `script` in a fresh folder.
    fn approval(p: &Plan, script: &str) -> (tempfile::TempDir, Offline) {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("mr-finalize-sitting");
        std::fs::write(&at, script.replace("DIR", dir.path().to_str().unwrap())).unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
        let names: serde_json::Map<String, serde_json::Value> = p
            .keys
            .iter()
            .map(|k| (k.person.clone(), json!(k.person.to_uppercase())))
            .collect();
        let o = Offline::for_test(
            json!({"format":"refugium-offline-sitting-3","network":p.network,
                "height":100,"median_time":1_700_000_000,"names":names}),
            at,
        );
        (dir, o)
    }

    const RELAY: &str = "#!/bin/sh\n/bin/cat > \"DIR/req\"\nexec /bin/cat \"DIR/resp\"\n";

    /// E-SIT-91: the stand-in hand-back of every plan that a sitting runs is taken, by both sets.
    #[test]
    fn ms_trial_every_plan_a_sitting_runs() {
        let mut names: Vec<String> =
            std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"))
                .unwrap()
                .filter_map(|e| e.unwrap().file_name().into_string().ok())
                .filter(|n| n.starts_with("plan-"))
                // The tests' finalizer refuses these two for its own limits.
                .filter(|n| n != "plan-split.txt" && n != "plan-full-hot-seat.txt")
                .collect();
        names.sort();
        assert!(names.len() >= 17, "{names:?}");
        for name in names {
            let (p, sha) = plan(&name);
            let (dir, o) = approval(&p, RELAY);
            let _fin = crate::finalize::Finalizer::serve(dir.path(), None, 1);
            for round in 0..2 {
                let h = hand_back(&p, &sha, round).unwrap_or_else(|| panic!("{name}: not tried"));
                let text = String::from_utf8(handback::write(&h)).unwrap();
                let lines = judge(&p, &o, &text).unwrap_or_else(|f| panic!("{name}: {}", f.text()));
                assert!(
                    lines.iter().all(|l| l.starts_with("- ")),
                    "{name}: {lines:?}"
                );
                assert!(!lines.is_empty(), "{name}");
            }
        }
    }

    /// E-SIT-91: the two sets share no seed, and no seed of a practice stands in.
    #[test]
    fn ms_trial_stand_ins_differ() {
        let (p, sha) = plan("plan-full.txt");
        let prints = |h: &HandBack| -> BTreeSet<String> {
            h.keys.iter().map(|k| k.fingerprint.clone()).collect()
        };
        let (a, b) = (
            hand_back(&p, &sha, 0).unwrap(),
            hand_back(&p, &sha, 1).unwrap(),
        );
        assert!(prints(&a).is_disjoint(&prints(&b)), "{a:?} {b:?}");
        assert_eq!(prints(&a), prints(&hand_back(&p, &sha, 0).unwrap()));
        for case in crate::practice::committed_cases() {
            let v: serde_json::Value = serde_json::from_slice(&case.finalize_response).unwrap();
            let h = handback::parse(v["core"]["handback"].as_str().unwrap().as_bytes()).unwrap();
            assert!(prints(&h).is_disjoint(&prints(&a)), "{}", case.name);
        }
    }

    /// E-SIT-91: a plan whose brought seed has no letter left for a stand-in is not tried.
    #[test]
    fn ms_trial_not_on_a_plan_without_letters() {
        let (mut p, sha) = plan("plan-kc-main.txt");
        let (at, own) = (
            p.keys.iter().position(|k| k.letter.is_none()).unwrap(),
            p.keys.iter().position(|k| k.letter.is_some()).unwrap(),
        );
        let brought = p.keys[at].clone();
        let one = p.keys[own].clone();
        p.keys = ('B'..='P')
            .map(|l| {
                let mut k = one.clone();
                k.letter = Some(l);
                k
            })
            .chain([brought])
            .collect();
        assert!(hand_back(&p, &sha, 0).is_none());
        // No finalizer is there, and none is asked.
        let (_dir, o) = approval(&p, "#!/bin/sh\nexit 9\n");
        assert_eq!(run(&p, &sha, &o), Ok(Vec::new()));
    }

    /// E-SIT-91: a finalizer that does not run to an answer says nothing of the wallet.
    #[test]
    fn ms_trial_finalizer_that_did_not_run() {
        let (p, sha) = plan("plan-c.txt");
        for (script, why) in [
            (
                "#!/bin/sh\nkill -9 $$\n",
                "The offline finalizer did not run to its end: it gave no reason.",
            ),
            (
                "#!/bin/sh\necho 'memory allocation of 9 bytes failed' >&2\nkill -6 $$\n",
                "The offline finalizer did not run to its end: memory allocation of 9 bytes failed.",
            ),
            (
                "#!/bin/sh\necho \"thread 'x' panicked at a.rs:1:2:\" >&2\necho 'Finalizer worker failed.' >&2\nexit 2\n",
                "The offline finalizer did not run to its end: thread 'x' panicked at a.rs:1:2:\nFinalizer worker failed.",
            ),
            (
                "#!/nonexistent/sh\n",
                "Could not start the matching offline finalizer beside mr-sitting: No such file or directory (os error 2).",
            ),
        ] {
            let (_dir, o) = approval(&p, script);
            assert_eq!(
                run(&p, &sha, &o),
                Err(format!(
                    "mr-sitting: the approval could not be tried, so the sitting does not start. No seed was made and nothing was written. {why} Close other programs, check that mr-finalize-sitting stands beside mr-sitting, and run this command again."
                ))
            );
        }
    }

    /// E-SIT-91: how a seat's key is named before its seed is there.
    #[test]
    fn ms_trial_names_the_seats() {
        let (mut p, _) = plan("plan-km.txt");
        let (_dir, o) = approval(&p, RELAY);
        let names: Vec<String> = seat_names(&p, &o).into_values().collect();
        let (a, b) = (
            p.keys[0].person.to_uppercase(),
            p.keys[1].person.to_uppercase(),
        );
        assert_eq!(
            names,
            [
                format!("the seed {a} brings"),
                format!("the seed {b} brings")
            ]
        );
        // One person, two seeds: the role tells them apart.
        p.keys[1].person = p.keys[0].person.clone();
        let names: Vec<String> = seat_names(&p, &o).into_values().collect();
        let (r, t) = (&p.keys[0].role, &p.keys[1].role);
        assert_ne!(r, t);
        assert_eq!(
            names,
            [
                format!("the seed {a} brings as {r}"),
                format!("the seed {a} brings as {t}")
            ]
        );
    }

    /// Two brought seeds of one person and role are told apart too.
    #[test]
    fn ms_trial_names_two_brought_seeds_of_one_role() {
        let (p, _) = plan("plan-two-brought.txt");
        let (_dir, o) = approval(&p, RELAY);
        let names: Vec<String> = seat_names(&p, &o).into_values().collect();
        assert_eq!(
            names,
            [
                "brought seed 1 (CREATOR, creator)",
                "brought seed 2 (CREATOR, creator)",
                "the seed CREATOR brings as creator",
            ]
        );
    }

    /// E-SIT-91: the plate of the phone wallet's own seat is compared too, with that seat's key,
    /// the last of the phone wallet's.
    #[test]
    fn ms_trial_compares_the_phone_seats_plate() {
        let (p, sha) = plan("plan-full-hot-seat.txt");
        let h = hand_back(&p, &sha, 0).unwrap();
        let keys = wallet_keys(&[], &h);
        assert_eq!(keys.len(), 6);
        assert!(keys[5].starts_with("@5=["), "{}", keys[5]);
        assert!(keys[5].contains("/270028h/1h/5h]tpub"), "{}", keys[5]);
    }
}
