//! `mr-sitting sit` and `verify`: the start (spec §3.3 steps 2 to 8).

use crate::cli::{SitArgs, VerifyArgs};
use crate::{net, start, wipe};
use mr_cli::exit_codes as X;
use mr_codec::sitting::plan::{self, Make, Plan};
use mr_codec::sitting::{FileError, handback};
use std::io::IsTerminal;
use std::path::Path;

/// A refusal that ends the run before any secret: the text and the exit
/// code.
pub struct Refusal(pub String, pub u8);

/// ST-FILE-…: `mr-sitting: <file> <path> line <n>: <reason>`.
fn file_refusal(file: &str, path: &Path, e: &FileError) -> Refusal {
    Refusal(
        format!(
            "mr-sitting: {file} {} line {}: {}",
            path.display(),
            e.line,
            e
        ),
        2,
    )
}

/// Who reads I1: `sit` (RF-M1 and RF-M2 apply), `practice` (its case's own approval, finalized by
/// the stored response) or `verify` (PARK-3: an approval's embedded plan or a text plan).
#[derive(Clone, Copy, PartialEq)]
enum Reader {
    Sit,
    Practice,
    Verify,
}

/// RF-M1: `sit` on a text plan.
fn rf_m1(path: &Path) -> Refusal {
    Refusal(
        format!(
            "mr-sitting: plan {} is a text plan: this mr-sitting runs only an approval from Refugium Wallet (refugium-approval-<id>.json). Make the Refugium again in Refugium Wallet, approve it, and start the sitting from there.",
            path.display()
        ),
        X::REFUSED,
    )
}

/// RF-M2: an approval of any format other than `refugium-offline-sitting-3`. The text names the
/// number the format gives, or the format itself where it gives none, and never says which side is
/// older.
fn rf_m2(path: &Path, format: &serde_json::Value) -> Refusal {
    const APPROVE: &str = "Approve the Refugium in the Refugium Wallet that belongs to this mr-sitting, and start the sitting from there.";
    let path = path.display();
    // The format is the file's own text.
    use crate::net::shown;
    let text = match format.as_str() {
        Some(f) => match f
            .strip_prefix("refugium-offline-sitting-")
            .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        {
            Some(n) => format!(
                "mr-sitting: {path}: refugium-offline-sitting version {} is not one this release reads (it reads 3). {APPROVE}",
                shown(n)
            ),
            None => format!(
                "mr-sitting: {path}: format \"{}\" is not one this release reads (it reads refugium-offline-sitting-3). {APPROVE}",
                shown(f)
            ),
        },
        // No `format` string at all: the text of before.
        None => format!(
            "mr-sitting: {path} uses an unsupported Refugium Wallet approval format. Approve the Refugium again in this version and start the sitting from there."
        ),
    };
    Refusal(text, X::REFUSED)
}

/// Reads and parses I1; the plan and the SHA-256 of its bytes.
fn read_plan(
    path: &Path,
    who: Reader,
    stored: Option<&[u8]>,
) -> Result<(Plan, String, Option<crate::offline::Offline>), Refusal> {
    use sha2::{Digest, Sha256};
    let bytes = crate::offline::read_regular(path, 1_048_576).map_err(|e| {
        Refusal(
            format!(
                "mr-sitting: plan {}: cannot read the file: {e}",
                path.display()
            ),
            X::IO,
        )
    })?;
    if who == Reader::Sit && bytes.first() != Some(&b'{') {
        return Err(rf_m1(path));
    }
    let approval = if bytes.first() == Some(&b'{') {
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) {
            if v["format"] != "refugium-offline-sitting-3" {
                return Err(rf_m2(path, &v["format"]));
            }
        }
        let loaded = if who == Reader::Verify {
            crate::offline::Offline::load_plan(path, &bytes)
        } else if let (Reader::Practice, Some(stored)) = (who, stored) {
            crate::offline::Offline::load_practice(path, &bytes, stored)
        } else {
            crate::offline::Offline::load(path, &bytes)
        };
        Some(loaded.map_err(|e| Refusal(e, X::REFUSED))?)
    } else {
        None
    };
    let payload = match &approval {
        Some(a) => a.plan_bytes().map_err(|e| Refusal(e, X::REFUSED))?,
        None => &bytes,
    };
    let p = plan::parse(payload).map_err(|e| file_refusal("plan", path, &e))?;
    if approval
        .as_ref()
        .is_some_and(crate::offline::Offline::route2)
    {
        crate::route2::check_plan(path, &p)?;
    }
    Ok((p, format!("{:x}", Sha256::digest(payload)), approval))
}

/// The start screen: the banner and step list in the TUI, then ST-START-06.
/// `ram`: the RAM folder is usable (the `Plates password` row, §T5.1);
/// `warnings`: the kept ST-HARD-01 lines (§T9.1; empty in line mode, which
/// printed them to stderr).
#[cfg(test)]
pub fn start_screen(ui: &mut dyn net::Ui, p: &Plan, ram: bool, warnings: &[String]) {
    start_screen_p(ui, p, ram, warnings, None);
}

/// End of input at the start screen: the stop of §3.5, before the hand-back
/// is written (ST-END-03; marked printed so the 5 s fallback does not print a
/// second end text). Its code is [`wipe::stop_code`]'s (errata E105: 2 the
/// end of input, 130 a typed stop, 128+N signal N).
pub(crate) fn end_of_input_stop(ui: &mut dyn net::Ui) -> u8 {
    wipe::mark_end_printed();
    ui.say_final(&wipe::pre_session_stop_text());
    ui.say_final(wipe::ST_END_19);
    wipe::stop_code()
}

/// [`start_screen`] with ST-PR-08 (practice, §T9.1) before ST-START-06.
#[cfg(test)]
pub fn start_screen_p(
    ui: &mut dyn net::Ui,
    p: &Plan,
    ram: bool,
    warnings: &[String],
    st_pr_08: Option<&str>,
) {
    start_screen_go(ui, p, ram, warnings, st_pr_08, true, None);
}

/// Start screen with the parsed plan and optional holder names. `go_on` is whether ST-UI-01 ends it (the approval route ends a test
/// network's start screen with SI-SKIP instead).
pub fn start_screen_go(
    ui: &mut dyn net::Ui,
    p: &Plan,
    ram: bool,
    warnings: &[String],
    st_pr_08: Option<&str>,
    go_on: bool,
    approval: Option<&crate::offline::Offline>,
) {
    // Display names can coincide, especially for the creator and emergency key.
    // Only the original plan defines which keys share a person and role.
    let display = approval.map(|a| a.display_plan(p));
    let shown = display.as_ref().unwrap_or(p);
    start_header(ui, p, shown, ram, warnings);
    if let Some(t) = st_pr_08 {
        ui.say(t);
    }
    start_list(ui, p, shown, ram, st_pr_08.is_some());
    if go_on {
        ui.say(net::UI_GO_ON);
    }
}

/// The banner, step list and host warnings above the first screen.
fn start_header(ui: &mut dyn net::Ui, p: &Plan, shown: &Plan, ram: bool, warnings: &[String]) {
    ui.banner(&format!("mr-sitting: plan {} on {}", p.plan_id, p.network));
    if ui.is_tui() {
        ui.people(
            shown
                .keys
                .iter()
                .map(|k| crate::session::display_person(&k.person))
                .collect(),
        );
        let mut steps = crate::steps::Steps::new(p, ram);
        steps.at(crate::steps::Id::Start);
        ui.steps(steps.marks());
    }
    for w in warnings {
        ui.say(w);
        ui.say("");
    }
    if warnings.iter().any(|w| w != crate::hardening::ST_HARD_10) {
        ui.say(ST_T_12);
        ui.say("");
    }
}

/// ST-START-06's list of what the sitting makes or reads, with its warnings.
fn start_list(ui: &mut dyn net::Ui, p: &Plan, shown: &Plan, ram: bool, practice: bool) {
    ui.say(&format!(
        "plan {} on {}: this sitting makes or reads, in this order:",
        p.plan_id, p.network
    ));
    for n in start_names(p, shown) {
        ui.say(&n);
    }
    if let Some(t) = start_12(p) {
        ui.say("");
        ui.say(&t);
    }
    // K7.1: a sitting's Start screen warns when the steel rows are listed and
    // picotool cannot be used (never in a practice, which runs no picotool).
    if !practice && ram && crate::steps::has_plate_row(p) {
        if let Err(why) = crate::picotool::Runner::current().usable() {
            ui.say(&format!(
                "warning: picotool, the program that writes the SeedHammer, cannot be used: {why}. The steel plates step after the wallet check needs it: install picotool 2.0 or later before then, or make the steel plates by typing their words on the SeedHammer"
            ));
            ui.say("");
        }
    }
}

/// B2 (the owner-heir route): the start list and its instruction, one line each.
pub(crate) fn moh_b2(p: &Plan, name: &dyn Fn(&str) -> String) -> Vec<String> {
    let grown = p.keys.iter().any(|k| matches!(k.make, Make::GrownRoot(_)));
    let mut items: Vec<String> = Vec::new();
    if grown {
        for r in &p.roots {
            items.push(format!("root {}'s, for {}", r.number, name(&r.person)));
        }
    }
    for k in &p.keys {
        let listed = k.make == Make::Draws || k.role == "heir";
        if let (true, Some(l)) = (listed, k.letter) {
            items.push(format!("seed {l}'s, for {}", name(&k.person)));
        }
    }
    let k = items.len();
    let last = items.len().saturating_sub(1);
    let noun = if k == 1 { "backup" } else { "backups" };
    let mut lines = vec![format!("This sitting makes {k} seed {noun}:")];
    for (i, it) in items.into_iter().enumerate() {
        lines.push(format!("{it}{}", if i == last { "." } else { ";" }));
    }
    let later = p
        .keys
        .iter()
        .find(|k| k.role != "heir" && matches!(k.make, Make::GrownRoot(_)))
        .and_then(|k| k.letter);
    lines.push(match later {
        Some(l) => format!(
            "Have paper or plates for {k} {noun} ready, one more to load seed {l} later, then press Enter."
        ),
        None => format!("Have paper or plates for {k} {noun} ready, then press Enter to start."),
    });
    lines
}

/// The owner-heir route's first screens (B3 before B2, W-7): the banner and host warnings, the
/// approval review with the tip check, then B2's list. `None` is the end of input.
pub(crate) fn moh_first_screens(
    ui: &mut dyn net::Ui,
    p: &Plan,
    approval: &crate::offline::Offline,
    ram: bool,
    warnings: &[String],
) -> Result<(), u8> {
    start_header(ui, p, p, ram, warnings);
    approval.review(ui)?;
    for l in moh_b2(p, &|t| approval.name(t).to_owned()) {
        ui.say(&l);
    }
    Ok(())
}

/// ST-T-12 (§T9.1).
const ST_T_12: &str = "read the warning above before any seed is made: for real funds, quit now (Ctrl-Q) and run mr-sitting from the mr-sitting-stick on an offline computer";

/// ST-START-12 (§T9.1), iff the plan has a `record-seed` block.
fn start_12(p: &Plan) -> Option<String> {
    let mut seats: Vec<(u32, &str, &str)> = p
        .records
        .iter()
        .flat_map(|r| {
            r.seats
                .iter()
                .map(|s| (s.seat, r.person.as_str(), r.role.as_str()))
        })
        .collect();
    if seats.is_empty() {
        return None;
    }
    seats.sort_by_key(|s| s.0);
    let list: Vec<String> = seats
        .iter()
        .map(|(j, n, r)| format!("seat @{j} ({n}, {r})"))
        .collect();
    Some(format!(
        "not seen here: {}. Each is filled from a key record typed in mr-gui, so its seed never comes to this sitting: no plate is made for it here, and the wallet check cannot prove it. Filling a seat from a key record is less well tested and is not recommended. Its holder backs up its words and passphrase, checks the fingerprint on their Coldcard and registers the wallet there with Skip Checks off before any deposit, as mr-gui listed when the record was typed. To make one of these seeds here instead, quit now (Ctrl-C) and choose another way to make it in mr-gui.",
        list.join(", ")
    ))
}

/// The ST-NAME lines of ST-START-06, in §8.1 order: brought keys first.
pub fn start_names(parsed: &Plan, p: &Plan) -> Vec<String> {
    let mut v = Vec::new();
    for (ix, k) in p.keys.iter().enumerate() {
        if k.make == Make::Existing {
            v.push(brought_name(parsed, ix, &k.person));
        }
    }
    for r in &p.roots {
        v.push(format!("Root {} ({}, {})", r.number, r.person, r.role));
    }
    for k in &p.keys {
        let l = k.letter.map(String::from).unwrap_or_default();
        match k.make {
            Make::Existing => {}
            Make::Draws => v.push(format!("Seed {l} ({}, {})", k.person, k.role)),
            Make::GrownRoot(n) => v.push(format!(
                "Seed {l} ({}, {}), grown from root {n}",
                k.person, k.role
            )),
        }
    }
    if let Some(h) = &p.hot {
        match &h.parent {
            plan::HotParent::Letter { letter, .. } => {
                v.push(format!(
                    "Phone wallet seed ({}), from seed {letter}",
                    h.holder
                ));
            }
            plan::HotParent::Brought { person, role } => {
                // Resolve the parent before display names are substituted.
                let n = crate::steps::hot_parent_index(parsed)
                    .map(|ix| seed_suffix(parsed, ix))
                    .unwrap_or_default();
                v.push(format!(
                    "Phone wallet seed ({}), from brought seed{n} ({person}, {role})",
                    h.holder
                ));
            }
        }
    }
    v
}

pub(crate) fn seed_suffix(p: &Plan, ix: usize) -> String {
    p.seed_number(ix)
        .map(|n| format!(" {n}"))
        .unwrap_or_default()
}

pub(crate) fn brought_name(p: &Plan, ix: usize, person: &str) -> String {
    format!(
        "Brought seed{} ({person}, {})",
        seed_suffix(p, ix),
        p.keys[ix].role
    )
}

/// One refusal on stderr. A refusal can hold text from a file or a path, so no control character
/// but the line end reaches the terminal.
fn say(text: &str) {
    let _ = crate::net::say_to(&mut std::io::stderr().lock(), text);
}

/// `practice [<case>] [--dir <folder>]` (§T12.1); the exit code.
pub fn practice(a: &crate::cli::PracticeArgs) -> u8 {
    let Some(name) = &a.case else {
        return crate::stdout_text(&crate::practice::list_text(), 0);
    };
    let (run, folder) = match crate::practice::start(name, a.dir.as_deref()) {
        Ok(r) => r,
        Err(Refusal(text, code)) => {
            say(&text);
            return code;
        }
    };
    let args = SitArgs {
        plan: folder.join(run.approval_name()),
        hand_back: folder.join(run.file_name("handback")),
        closing_in: Some(folder.join(run.file_name("closing-in"))),
        closing_out: Some(folder.join(run.file_name("closing-out"))),
        best_effort_memory: a.best_effort_memory,
        passphrase_exact: false,
    };
    match sit_start(&args, Some(&run)) {
        Ok(code) => code,
        Err(Refusal(text, code)) => {
            say(&text);
            code
        }
    }
}

/// Runs `sit` as far as the start screen; the exit code.
pub fn sit(a: &SitArgs) -> u8 {
    crate::session::PASSPHRASE_EXACT
        .store(a.passphrase_exact, std::sync::atomic::Ordering::Relaxed);
    match sit_start(a, None) {
        Ok(code) => code,
        Err(Refusal(text, code)) => {
            if !text.is_empty() {
                say(&text);
            }
            code
        }
    }
}

/// The lock part of a sitting's start (step 3), shared with `kit-seed`: the
/// session lock in the RAM folder, and, with it held, the wipe of what a killed
/// run left. `None`: there is no usable RAM folder. Each link or file removed is
/// added to `found` (E-SIT-45: ST-LINK-01), for the caller to show.
pub(crate) fn session_lock(found: &mut Vec<String>) -> Result<Option<wipe::Lock>, Refusal> {
    let Some(dir) = wipe::runtime_dir() else {
        return Ok(None);
    };
    let lock_path = dir.join("refugium-sitting.lock");
    let cannot = |e: &dyn std::fmt::Display| {
        Refusal(
            format!(
                "mr-sitting: the session lock {} cannot be taken: {e}",
                lock_path.display()
            ),
            X::IO,
        )
    };
    match wipe::remove_link(&lock_path) {
        Ok(Some(w)) => found.push(w),
        Ok(None) => {}
        Err(e) => return Err(cannot(&e)),
    }
    match wipe::Lock::take(&dir) {
        Ok(l) => {
            // The stale wipe (§3.5), with the lock held, before any input file
            // is read.
            let stale = dir.join(wipe::Ram::NAME);
            match wipe::wipe_stale(&stale, &mut say) {
                wipe::Stale::None => {}
                wipe::Stale::Folder => say(
                    "a session that did not finish left its plates file: it is now wiped (overwritten, then deleted). That session cannot be resumed: run a sitting's plan again with new draws, or start a kit sitting (kit-seed) again",
                ),
                wipe::Stale::Removed(w) => found.push(w),
            }
            Ok(Some(l))
        }
        Err(wipe::LockError::Held) => Err(Refusal(
            "mr-sitting: another mr-sitting session is running on this computer: finish or stop it first".into(),
            // A system state, the exit-code spec's §7h (test 2 before test
            // 5): 32 (errata E105).
            X::IO,
        )),
        Err(wipe::LockError::Io(e)) => Err(cannot(&e)),
    }
}

fn sit_start(a: &SitArgs, pr: Option<&crate::practice::Run>) -> Result<u8, Refusal> {
    // Step 3: the lock (only with a usable RAM folder).
    wipe::install_signals();
    // E-SIT-45: ST-LINK-01 for each link or file removed at step 3.
    let mut found: Vec<String> = Vec::new();
    let lock = session_lock(&mut found)?;
    // E-SIT-45: the texts, then ST-UI-01 and one line in either mode; the
    // end of input there is the stop (§3.7), before any input file is read.
    let acked = found.is_empty() || {
        for w in &found {
            say(w);
        }
        say(net::UI_GO_ON);
        net::ask_line().is_some()
    };
    let result = if acked {
        sit_after_lock(a, pr)
    } else {
        Err(Refusal(
            format!("{}\n{}", wipe::ST_END_03, wipe::ST_END_19),
            wipe::stop_code(),
        ))
    };
    // The lock file stays (spec 3.5); dropping the lock releases the flock.
    drop(lock);
    result
}

fn sit_after_lock(a: &SitArgs, pr: Option<&crate::practice::Run>) -> Result<u8, Refusal> {
    // Step 4: the plan, then the refusals about the paths.
    let (p, plan_sha256, mut offline) = read_plan(
        &a.plan,
        if pr.is_some() {
            Reader::Practice
        } else {
            Reader::Sit
        },
        pr.map(|r| r.case.finalize_response.as_slice()),
    )?;
    // A stop from here on is spec 3.2's stage A (architect-bw-mr2b-quit-custody-1211).
    if offline
        .as_ref()
        .is_some_and(crate::offline::Offline::route2)
    {
        crate::wipe::register_r2(Some(crate::wipe::Stage::A));
    }
    if let Some(n) = p.key_a_line {
        // §4.3 item 4: ST-PLAN-W1, then go on.
        say(&format!(
            "warning: plan {} line {n}: key A: letter A is a root's by convention; this seed's plate is titled SEED A: SIGNING DEVICE ONLY, a root's ROOT 1: OFFLINE COMPUTER ONLY",
            a.plan.display()
        ));
    }
    // §T10.3: both closing paths are optional for every plan; the defaults
    // are the hand-back's path with its last component replaced.
    let closing_in = a.closing_in.clone().unwrap_or_else(|| {
        a.hand_back
            .with_file_name(format!("refugium-closing-in-{}.txt", p.plan_id))
    });
    let closing_out = a.closing_out.clone().unwrap_or_else(|| {
        a.hand_back
            .with_file_name(format!("refugium-closing-out-{}.txt", p.plan_id))
    });
    let route2 = offline.as_ref().filter(|o| o.route2());
    if std::fs::symlink_metadata(&a.hand_back).is_ok() {
        if let Some(o) = route2 {
            return Err(crate::route2::handback_refusal(&a.hand_back, o));
        }
        return Err(Refusal(
            format!(
                "mr-sitting: the hand-back {} already exists: mr-sitting never overwrites one; give a new path",
                a.hand_back.display()
            ),
            X::REFUSED,
        ));
    }
    let dir = match a.hand_back.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    if !dir.is_dir() {
        return Err(Refusal(
            format!(
                "mr-sitting: the hand-back's folder {} does not exist",
                dir.display()
            ),
            X::IO,
        ));
    }
    if std::fs::symlink_metadata(&closing_out).is_ok() {
        let out = &closing_out;
        return Err(Refusal(
            format!(
                "mr-sitting: {} already exists: give a new --closing-out path",
                out.display()
            ),
            X::REFUSED,
        ));
    }
    // Steps 5 and 6: the network test, the logging terminal.
    let mut ui = net::LineUi;
    // §3.7 and §T9.1: the TUI when stdin and stderr are both terminals, else
    // line mode; decided before step 4 so the TUI keeps ST-HARD-01.
    let tui_mode = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    // The terminal refusal of every approval route (SI-0 kept): line mode would print seed words
    // and ms1 strings to a redirected stderr. It comes before the marker: a refused run appends
    // nothing and shows no SI-0 screen.
    // A practice shows only public values, so its line mode is allowed.
    if offline.is_some() && !tui_mode && pr.is_none() {
        const NOTICE: &str =
            "Use a terminal for approved wallet creation and creator-sheet verification.";
        // When only stderr is redirected, show this fixed notice on the terminal too.
        if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
            let _ = crate::net::say_to(&mut std::io::stdout().lock(), NOTICE);
        }
        return Err(Refusal(NOTICE.into(), X::REFUSED));
    }
    // The approval is tried with made-up seeds, so that a wallet that cannot be made is refused
    // before the first question and not after the last seed.
    let ways = match route2 {
        Some(o) => {
            let tried = crate::session::trial::run(&p, &plan_sha256, o);
            if wipe::stop_requested() {
                return Err(Refusal(
                    format!("{}\n{}", wipe::pre_session_stop_text(), wipe::ST_END_19),
                    wipe::stop_code(),
                ));
            }
            tried.map_err(|t| Refusal(t, X::REFUSED))?
        }
        None => Vec::new(),
    };
    // A practice keeps no power-loss note: it delivers nothing a desktop imports.
    if let (Some(o), None) = (route2, pr) {
        crate::route2::start_marker(o)?;
    }
    // (The owner-heir route says who can spend at B2.)
    if let Some(o) = offline.as_mut().filter(|o| !o.moh()) {
        o.set_ways(ways);
    }
    if tui_mode {
        crate::hardening::keep_for_tui();
    }
    let mut preflight = net::HostPrompts::new(tui_mode);
    let checked = match start::host_checks_sit(&p.network, &mut preflight) {
        Ok(c) => c,
        Err(start::Stop::Refused(code)) => {
            return Err(Refusal(start::refused_text().into(), code));
        }
        Err(start::Stop::EndOfInput) => {
            return Err(Refusal(
                format!("{}\n{}", wipe::pre_session_stop_text(), wipe::ST_END_19),
                wipe::stop_code(),
            ));
        }
    };
    // Step 7 (§3.7): `tui_mode` was decided before step 4.
    if !tui_mode && std::io::stdin().is_terminal() {
        say(mr_codec::error::HISTORY_OFF_LINE);
    }
    // Step 8: the RAM folder (ST-RAM-01 when there is none), the start
    // screen.
    let runtime = wipe::runtime_dir();
    let go = |ui: &mut dyn net::Ui| -> u8 {
        let mut pui;
        let ui: &mut dyn net::Ui = match pr {
            Some(r) => {
                pui = crate::practice_ui::PracticeUi::new(ui, r);
                if net::Ui::is_tui(&pui) {
                    let f = crate::practice_ui::fill(r, &crate::practice_ui::Hint::Start);
                    net::Ui::fill(&mut pui, f);
                }
                &mut pui
            }
            None => ui,
        };
        if runtime.is_none() {
            let why = match std::env::var_os("XDG_RUNTIME_DIR") {
                None => "is not set",
                // SAFETY: `geteuid` has no preconditions.
                Some(x) if wipe::foreign_folder(Path::new(&x), unsafe { libc::geteuid() }) => {
                    "holds refugium-sitting, a folder of another user"
                }
                Some(_) => "is not on tmpfs or ramfs",
            };
            ui.say(&format!(
                "warning: no RAM-only folder was found (XDG_RUNTIME_DIR {why}): no plates file is written; engrave or write each plate from the screen"
            ));
        }
        let warnings = if tui_mode {
            crate::hardening::kept()
        } else {
            Vec::new()
        };
        let pr08 = pr.map(crate::practice::Run::st_pr_08);
        // SI-SKIP: only on the approval route, and only for the exact test networks of the parsed
        // plan (never `!is_mainnet()`: that is false until `note_network`).
        let offer_skip = offline.as_ref().is_some_and(|o| o.route2())
            && matches!(p.network.as_str(), "signet" | "testnet" | "regtest");
        let moh = offline.as_ref().is_some_and(|o| o.moh());
        if let (true, Some(a)) = (moh, &offline) {
            if let Err(code) = moh_first_screens(ui, &p, a, runtime.is_some(), &warnings) {
                return code;
            }
        } else {
            start_screen_go(
                ui,
                &p,
                runtime.is_some(),
                &warnings,
                pr08.as_deref(),
                !offer_skip,
                offline.as_ref(),
            );
        }
        if offer_skip {
            let line = format!(
                "This is a {} test sitting. You may skip making and checking backups: this wallet then has no checked backup, and Refugium Wallet marks every seat \"skipped (test network)\". Type skip to skip them, or press Enter to make and check every backup.",
                p.network
            );
            loop {
                ui.say(&line);
                let Some(a) = ui.ask() else {
                    return end_of_input_stop(ui);
                };
                match a.trim().to_ascii_lowercase().as_str() {
                    "skip" => {
                        if let Some(o) = &mut offline {
                            o.set_skip(true);
                        }
                        break;
                    }
                    "" => break,
                    _ => {}
                }
            }
        }
        if let (false, Some(a)) = (moh, &offline) {
            if let Err(code) = a.review(ui) {
                return code;
            }
        }
        if moh {
            // B2's Enter (the skip question's answer on a test network): B3 ran before it, and
            // `stop` is B3w's.
            // `?` shows today's preamble (ST-START-06), then B2 again; Enter goes on.
            if !offer_skip {
                loop {
                    let Some(a) = ui.ask() else {
                        return end_of_input_stop(ui);
                    };
                    match a.trim() {
                        "" => break,
                        "?" => {
                            start_screen_go(
                                ui,
                                &p,
                                runtime.is_some(),
                                &warnings,
                                None,
                                true,
                                offline.as_ref(),
                            );
                            if let Some(o) = &offline {
                                for l in moh_b2(&p, &|t| o.name(t).to_owned()) {
                                    ui.say(&l);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        } else if let Some(o) = offline.as_ref().filter(|o| o.route2()) {
            // SI-2: `stop` exits 130 with RF-M9; Enter goes on; anything else repeats (SI-LOOP).
            loop {
                ui.say(o.si_2_ask());
                let Some(a) = ui.ask() else {
                    return end_of_input_stop(ui);
                };
                match a.trim().to_ascii_lowercase().as_str() {
                    "stop" => {
                        ui.say_final(crate::offline::RF_M9);
                        return 130;
                    }
                    "" => break,
                    _ => {}
                }
            }
        } else if ui.ask().is_none() {
            return end_of_input_stop(ui);
        }
        let (hand_back, closing_in, closing_out) = if let Some(o) = &mut offline {
            let dir = match o.begin_workspace(&a.hand_back, &closing_in, &closing_out) {
                Ok(p) => p,
                Err(e) => {
                    ui.say_final(&format!("Cannot retain the public wallet locally: {e}"));
                    return X::IO;
                }
            };
            ui.say(&format!(
                "Local copy of the public wallet and kits: {}",
                dir.display()
            ));
            (
                dir.join("handback.txt"),
                dir.join("closing-in.txt"),
                dir.join("closing-out.txt"),
            )
        } else {
            (a.hand_back.clone(), closing_in, closing_out)
        };
        let inp = crate::session::Inputs {
            plan: &p,
            plan_sha256,
            hand_back: &hand_back,
            networked: checked.networked,
            retest: checked.retest,
            network: p.network.clone(),
            runtime: runtime.clone(),
            closing_in: Some(closing_in.as_path()),
            closing_out: Some(closing_out.as_path()),
            rng: if pr.is_some() {
                crate::practice::rng
            } else {
                crate::session::os_rng
            },
            start_warnings: &warnings,
            locked: !warnings
                .iter()
                .any(|w| w.contains("lock its memory in RAM")),
            swaps: Path::new("/proc/swaps"),
            rename: &crate::session::os_rename,
            #[cfg(test)]
            hold: None,
        };
        crate::session::run_with_approval(inp, ui, offline)
    };
    if tui_mode {
        let mut tui = crate::tui::Tui::start(false);
        net::Ui::screen(&mut tui);
        let code = go(&mut tui);
        // Dropping the TUI leaves it, then prints the final texts.
        drop(tui);
        residue_hold();
        return Ok(code);
    }
    let code = go(&mut ui);
    residue_hold();
    Ok(code)
}

/// The residue row's hold (E-OS-1.10 item 4; feature `residue-row`, off by
/// default; and only when the test sets `MR_SITTING_RESIDUE_ROW`, so a build
/// with every feature on still ends its runs): parked after the end text is
/// printed, so the test reads the process's memory; the test ends the process.
#[cfg(feature = "residue-row")]
fn residue_hold() {
    if crate::hardening::residue_row() {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
}

#[cfg(not(feature = "residue-row"))]
fn residue_hold() {}

fn finish_verification(r: Result<(u8, String), crate::verify::Stop>) -> Result<u8, Refusal> {
    match r {
        // The run is marked stopping (E-OS-1.3): no result, ST-HARD-11, exit 32.
        _ if crate::valve::stopping() => Err(Refusal(
            crate::valve::st_hard_11_now(false),
            mr_cli::exit_codes::IO,
        )),
        // A signal is the stop (E-SIT-70): ST-V-09, no result.
        Ok(_) if wipe::stop_requested() => {
            Err(Refusal(crate::verify::ST_V_09.into(), wipe::stop_code()))
        }
        Ok((code, out)) => Ok(crate::stdout_text(&out, code)),
        Err(s) => Err(Refusal(s.0, s.1)),
    }
}

#[test]
fn verification_stop_overrides_a_ready_result() {
    wipe::signal_for_test(libc::SIGTERM);
    let result = finish_verification(Ok((0, String::new())));
    wipe::clear_stop_for_test();
    assert!(matches!(result, Err(Refusal(t,143)) if t == crate::verify::ST_V_09));
    crate::valve::mark_stopping_for_test(libc::ENOMEM);
    let result = finish_verification(Ok((0, String::new())));
    crate::valve::clear_stopping_for_test();
    assert!(matches!(result, Err(Refusal(_, 32))));
}

/// `verify`'s start: I1, then I2, the pairing (§12.1), the selector, the
/// network test and the logger check, then the plate (§12).
pub fn verify(a: &VerifyArgs) -> u8 {
    use crate::verify::Selector;
    let run = || -> Result<u8, Refusal> {
        // E-OS-1.5: the signal set is installed before step 4 (E-SIT-70).
        wipe::install_signals_bare();
        let (p, sha, _) = read_plan(&a.plan, Reader::Verify, None)?;
        let bytes = std::fs::read(&a.hand_back).map_err(|e| {
            Refusal(
                format!(
                    "mr-sitting: hand-back {}: cannot read the file: {e}",
                    a.hand_back.display()
                ),
                X::IO,
            )
        })?;
        let h = handback::parse(&bytes).map_err(|e| file_refusal("hand-back", &a.hand_back, &e))?;
        // ST-HB-02: the first of plan-id, plan-sha256, network that differs.
        let differs = if h.plan_id != p.plan_id {
            Some("plan-id")
        } else if h.plan_sha256 != sha {
            Some("plan-sha256")
        } else if h.network != p.network {
            Some("network")
        } else {
            None
        };
        if let Some(what) = differs {
            return Err(Refusal(
                format!(
                    "mr-sitting: the hand-back {} is not this plan's: its {what} differs",
                    a.hand_back.display()
                ),
                X::NO,
            ));
        }
        let sel = match (&a.key, a.root, a.hot) {
            (Some(k), _, _) => k.chars().next().map(Selector::Key),
            (_, Some(n), _) => Some(Selector::Root(n)),
            (_, _, true) => Some(Selector::Hot),
            _ => None,
        };
        crate::verify::check_selector(&h, sel).map_err(|s| Refusal(s.0, s.1))?;
        crate::verify::check_coverage(&p, &h).map_err(|s| Refusal(s.0, s.1))?;
        // Steps 5 and 6: the network test, the logging terminal.
        let mut ui = net::LineUi;
        let terminal = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
        let mut preflight = net::HostPrompts::new(terminal);
        if let Err(code) = start::host_checks_code(&p.network, &mut preflight) {
            if wipe::stop_requested() && !crate::hardening::q7_stopped() {
                // A signal ended the read at a step-4 or step-5 question (E-SIT-70):
                // not ST-HARD-14 or ST-NET-06; the run ends by the signal.
                return Ok(wipe::stop_code());
            }
            return Err(Refusal(start::refused_text().into(), code));
        }
        // Step 7: the mode (§3.7, E-SIT-38): the TUI's results and refusals
        // print after it is left.
        if terminal {
            let mut tui = crate::tui::Tui::start(true);
            net::Ui::screen(&mut tui);
            let r = crate::verify::run(&p, &h, sel, a.passphrase_exact, &mut tui);
            drop(tui);
            return finish_verification(r);
        }
        if std::io::stdin().is_terminal() {
            say(mr_codec::error::HISTORY_OFF_LINE);
        }
        finish_verification(crate::verify::run(&p, &h, sel, a.passphrase_exact, &mut ui))
    };
    match run() {
        Ok(c) => c,
        Err(Refusal(text, code)) => {
            say(&text);
            code
        }
    }
}
