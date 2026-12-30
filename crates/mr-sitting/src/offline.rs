//! Only public approved settings and I2 records cross the headless finalizer pipe.
use mr_codec::sitting::plan::Plan;
use serde_json::{Value, json};
use std::os::unix::process::CommandExt;
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// The refusal of an approval name outside the desktop's rule.
const NAME_REFUSAL: &str = "The authorization has a participant name that is not up to 64 letters, numbers, spaces or ordinary name punctuation. Approve the wallet again on the desktop.";
/// SI-2 (spec 3.2): the blanks line after "Public kit assignments", not shown under the skip.
pub(crate) const SI_2_BLANKS: &str = "Each kit above gets its seed backups, its Refugium card and its key plates (mk1), made and checked in this sitting, on paper or steel. Have enough blank paper or steel plates for all of them before you go on. If you do not, type stop now: no seed has been made yet.";
/// RF-M9: `stop` at SI-2.
pub(crate) const RF_M9: &str = "mr-sitting: stopped before any seed was made: nothing is kept. Run the sitting again from the same approval when you have the blanks. If the wallet is not what you want, change it in Refugium Wallet and approve it again first.";
/// The refusals that this program makes of a finalizer's answer.
pub(crate) const NO_RECORDS: &str = "The offline finalizer returned invalid public records.";
const OTHER_APPROVAL: &str = "Finalized wallet belongs to another approval.";
pub(crate) const OWN_REFUSALS: [&str; 2] = [NO_RECORDS, OTHER_APPROVAL];
/// How each error of [`Offline::request`] begins when the finalizer gave no answer at all.
pub(crate) const NOT_RUN: [&str; 3] = [
    "Could not start the matching offline finalizer",
    "Finalizer input unavailable.",
    "The offline finalizer did not run to its end",
];
/// After the approval's hash in the review (the approval route).
const NO_SLEEP: &str = "Do not let this computer sleep or hibernate until the sitting has ended: hibernation writes its memory, with the seeds in it, to the disk.";
/// Before the ways to spend in the review.
const WHO_CAN_SPEND: &str = "Who can spend this wallet, and when:";
/// After them (not in a practice, which has no wallet to change).
const NOT_WHAT_YOU_WANT: &str = "If that is not what you want, type stop at the end of this review: no seed has been made yet. Then change the wallet in Refugium Wallet and approve it again.";
/// SI-2: the question that ends the review.
pub(crate) const SI_2_ASK: &str = "Type stop to end the sitting here, or press Enter to go on.";
/// The same, where the review has said who can spend: at 80 x 24 those lines are above the screen.
pub(crate) const SI_2_ASK_WAYS: &str = "Read above who can spend this wallet (PgUp if it is not on this screen). Type stop to end the sitting here, or press Enter to go on.";

/// The desktop's participant-name rule (refugium-view `allowed_name`).
fn allowed_name(s: &str) -> bool {
    !s.trim().is_empty()
        && s.chars().count() <= 64
        && s.chars()
            .all(|c| c.is_alphanumeric() || " .,'-\u{2019}_()".contains(c))
}

#[derive(Clone)]
pub(crate) struct Offline {
    value: Value,
    id: String,
    companion: PathBuf,
    delivery: Option<(PathBuf, PathBuf, PathBuf)>,
    /// SI-SKIP: the holder typed `skip` on a test network (the approval route only).
    skip: bool,
    /// Practice: the stored `finalize-response.json` of the case, in place of a finalizer process.
    practice: Option<Value>,
    /// A state folder in place of `$XDG_STATE_HOME` (a seam for the in-process tests).
    state: Option<PathBuf>,
    /// The ways to spend, from the trial (`session::trial`); empty: not said.
    ways: Vec<String>,
}

/// The text of the practice refusal at SI-5 when this run's hand-back is not the stored one.
pub(crate) const PRACTICE_CHANGED: &str =
    "practice: this run changed, so no stored wallet fits its hand-back.";

/// A hand-back's lines but `made-by ` and `networked `.
fn stable_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| !l.starts_with("made-by ") && !l.starts_with("networked "))
        .collect()
}

/// The finalizer's answer (4.3).
pub(crate) struct Finalized {
    pub core: Value,
    pub labels: Value,
    pub refuges: Value,
    pub executors: Value,
}

impl Offline {
    /// A test approval whose finalizer is `companion` (no file is read, nothing is run here).
    #[cfg(test)]
    pub(crate) fn for_test(value: Value, companion: PathBuf) -> Self {
        Self {
            id: crate::session::sha256_hex(value.to_string().as_bytes()),
            value,
            companion,
            delivery: None,
            skip: false,
            practice: None,
            state: None,
            ways: Vec::new(),
        }
    }
    /// This approval with the state folder `dir` in place of `$XDG_STATE_HOME`.
    #[cfg(test)]
    pub(crate) fn with_state(mut self, dir: PathBuf) -> Self {
        self.state = Some(dir);
        self
    }
    pub(crate) fn is_practice(&self) -> bool {
        self.practice.is_some()
    }

    /// Practice: the hand-back of the stored wallet.
    pub(crate) fn stored_hand_back(&self) -> Option<&str> {
        self.practice.as_ref()?["core"]["handback"].as_str()
    }
    /// The ways to spend, for the review.
    pub(crate) fn set_ways(&mut self, ways: Vec<String>) {
        self.ways = ways;
    }
    /// SI-2's last question.
    pub(crate) fn si_2_ask(&self) -> &'static str {
        if self.ways.is_empty() {
            SI_2_ASK
        } else {
            SI_2_ASK_WAYS
        }
    }

    /// The power-loss note's path (`marker::path`, or under the seam's state folder).
    pub(crate) fn marker_path(&self) -> Option<PathBuf> {
        if self.is_practice() {
            return None;
        }
        match &self.state {
            Some(dir) => crate::marker::path_in(Some(dir.as_os_str()), None, &self.id),
            None => crate::marker::path(&self.id),
        }
    }
    pub(crate) fn load(path: &Path, bytes: &[u8]) -> Result<Self, String> {
        Self::load_with(path, bytes, true)
    }
    /// `verify --plan` (PARK-3): the approval read for its embedded plan alone; no finalizer is asked.
    pub(crate) fn load_plan(path: &Path, bytes: &[u8]) -> Result<Self, String> {
        Self::load_with(path, bytes, false)
    }
    /// A practice case's approval: its ready check is the approval check alone, and the finalizer
    /// is the case's stored `finalize-response.json` (`stored`).
    pub(crate) fn load_practice(path: &Path, bytes: &[u8], stored: &[u8]) -> Result<Self, String> {
        let mut this = Self::load_with(path, bytes, false)?;
        this.practice = Some(
            serde_json::from_slice(stored)
                .map_err(|_| "The stored practice wallet cannot be read.")?,
        );
        Ok(this)
    }
    fn load_with(path: &Path, bytes: &[u8], ready: bool) -> Result<Self, String> {
        let value: Value =
            serde_json::from_slice(bytes).map_err(|_| "Invalid offline authorization.")?;
        let id = crate::session::sha256_hex(bytes);
        if value["format"].as_str() != Some("refugium-offline-sitting-3")
            || path.file_name().and_then(|p| p.to_str())
                != Some(&format!("refugium-approval-{id}.json"))
        {
            return Err("The authorization does not match its approved filename. Copy the original file with its complete name.".into());
        }
        if let Some(names) = value.get("names") {
            let shown = names
                .as_object()
                .is_some_and(|m| m.values().all(|v| v.as_str().is_some_and(allowed_name)));
            if !shown {
                return Err(NAME_REFUSAL.into());
            }
        }
        let companion = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("mr-finalize-sitting");
        let this = Self {
            value,
            id,
            companion,
            delivery: None,
            skip: false,
            practice: None,
            state: None,
            ways: Vec::new(),
        };
        if ready && this.request(None)? != json!("ready") {
            return Err("Incompatible offline finalizer.".into());
        }
        Ok(this)
    }
    pub(crate) fn approved_tip(&self) -> Option<mr_codec::eval::Tip> {
        Some(mr_codec::eval::Tip {
            height: self.value["height"].as_i64()?,
            time: self.value["median_time"].as_i64()?,
        })
    }

    /// Whether the approval runs the minimal owner-heir route. Without the `owner_heir` mark it
    /// keeps the route it was approved with: any line `preset owner-heir`. With it, the mark is
    /// true and the policy has exactly one `preset` or `template` line, the owner-and-heir one.
    pub(crate) fn moh(&self) -> bool {
        self.value["policy"].as_str().is_some_and(|p| {
            let Some(mark) = self.value.get("owner_heir") else {
                return p.lines().any(|l| l.trim() == "preset owner-heir");
            };
            let mut declarations = p.lines().map(str::trim).filter(|l| {
                matches!(
                    l.split_whitespace().next(),
                    Some("preset") | Some("template")
                )
            });
            let (Some(l), None) = (declarations.next(), declarations.next()) else {
                return false;
            };
            *mark == true && is_owner_heir_line(l)
        })
    }
    /// Whether the approval's `configuration.sitting.words_qr` is true (A4: a seed's page and B10
    /// and B11 also carry its CompactSeedQR).
    pub(crate) fn words_qr(&self) -> bool {
        self.value["configuration"]["sitting"]["words_qr"] == true
    }
    /// Whether the approval's `configuration.sitting.make` entry of the seed of kind `role` has
    /// its passphrase switch on. rw writes `seed.person` as its own row id (refugium-view
    /// draft.rs `seed_value`), which the plan does not carry; the owner-heir route has one
    /// seed per kind (D1), so the kind names the seed.
    pub(crate) fn passphrase_on(&self, role: &str) -> bool {
        self.value["configuration"]["sitting"]["make"]
            .as_array()
            .is_some_and(|m| {
                m.iter()
                    .any(|e| e["seed"]["kind"] == role && e["passphrase"] == true)
            })
    }
    /// Whether this is an approval `refugium-offline-sitting-3` (the new route, `route2.rs`).
    pub(crate) fn route2(&self) -> bool {
        self.value["format"] == "refugium-offline-sitting-3"
    }
    /// BW 4.1 `receipt_states` (D28): the Refugium Wallet that wrote this approval takes a receipt
    /// item in state "printed-not-read-back", so SI-7d may offer the printed read-back skip. An
    /// approval without it (an older Refugium Wallet) gets no skip.
    pub(crate) fn takes_printed_not_read_back(&self) -> bool {
        self.value["receipt_states"]
            .as_array()
            .is_some_and(|s| s.iter().any(|v| v == "printed-not-read-back"))
    }
    /// SI-SKIP: the holder skipped making and checking backups (a test network, route `-3`).
    pub(crate) fn skip(&self) -> bool {
        self.skip
    }
    /// Records the answer to SI-SKIP.
    pub(crate) fn set_skip(&mut self, skip: bool) {
        self.skip = skip;
    }
    /// The approval's digest (the `<id>` of its file name).
    pub(crate) fn id(&self) -> &str {
        &self.id
    }
    pub(crate) fn plan_bytes(&self) -> Result<&[u8], String> {
        self.value["plan"]
            .as_str()
            .map(str::as_bytes)
            .ok_or_else(|| "Missing sitting plan.".into())
    }
    pub(crate) fn name<'a>(&'a self, token: &'a str) -> &'a str {
        self.value["names"]
            .get(token.strip_suffix("-emergency").unwrap_or(token))
            .and_then(Value::as_str)
            .unwrap_or(token)
    }
    pub(crate) fn display_plan(&self, p: &Plan) -> Plan {
        let mut d = p.clone();
        for k in &mut d.keys {
            k.person = self.name(&k.person).into();
        }
        for r in &mut d.roots {
            r.person = self.name(&r.person).into();
        }
        for r in &mut d.records {
            r.person = self.name(&r.person).into();
        }
        if let Some(h) = &mut d.hot {
            h.holder = self.name(&h.holder).into();
            if let mr_codec::sitting::plan::HotParent::Brought { person, .. } = &mut h.parent {
                *person = self.name(person).into();
            }
        }
        d
    }
    /// The approval's text for the holder, then the chain-tip step when the policy has an absolute
    /// lock. A stopped review has already printed its final text and returns its exit code.
    pub(crate) fn review(&self, ui: &mut dyn crate::net::Ui) -> Result<(), u8> {
        ui.task_heading("Review the approved wallet");
        // D11: both times as dates (UTC), never a Unix time.
        let date = |key: &str| {
            self.value[key]
                .as_i64()
                .map_or_else(|| self.value[key].to_string(), mr_codec::tip::format_date)
        };
        ui.say(&format!(
            "Approved wallet on {} · height {} · median block time {} · wallet clock {}.",
            self.value["network"],
            self.value["height"],
            date("median_time"),
            date("clock")
        ));
        // JSON escaping keeps terminal control characters in user-defined labels inert; `plain`
        // does the same for the characters that JSON leaves as they are and nobody sees.
        let raw = |key: &str| crate::net::plain(&self.value[key].to_string());
        if !self.ways.is_empty() {
            ui.say(WHO_CAN_SPEND);
            for l in &self.ways {
                ui.say(l);
            }
            if !self.is_practice() {
                ui.say(NOT_WHAT_YOU_WANT);
            }
        }
        ui.say(&format!("Policy: {}", raw("policy")));
        ui.say(&format!("Public kit assignments: {}", raw("kits")));
        if self.route2() && !self.skip() && !self.moh() {
            // SI-2: the blanks line (not shown under the skip).
            ui.say(SI_2_BLANKS);
        }
        ui.say(&format!("Approval SHA-256: {}", self.id));
        if self.route2() {
            ui.say(NO_SLEEP);
        }
        let policy = self.value["policy"].as_str().unwrap_or_default();
        if crate::tipcheck::absolute_locks(policy).is_empty() {
            return Ok(());
        }
        let (Some(height), Some(median_time)) = (
            self.value["height"].as_i64(),
            self.value["median_time"].as_i64(),
        ) else {
            crate::wipe::mark_end_printed();
            ui.say_final("The approval has no readable block height and median block time, so the chain tip cannot be checked. Approve the wallet again on the desktop.");
            ui.say_final(crate::wipe::ST_END_19);
            return Err(mr_cli::exit_codes::INVALID);
        };
        crate::tipcheck::confirm(
            ui,
            &crate::tipcheck::Approved {
                height,
                median_time,
                typed: self.value["tip_source"].as_str() == Some("typed"),
            },
            policy,
        )
        .ok_or_else(|| crate::sit::end_of_input_stop(ui))
    }
    pub(crate) fn request(&self, handback: Option<&str>) -> Result<Value, String> {
        let mut cmd = Command::new(&self.companion);
        // A group of its own: the terminal's Ctrl-C reaches mr-sitting alone, which stops, and is
        // not told as a finalizer that failed.
        cmd.process_group(0)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Mark inherited descriptors close-on-exec, including any supplied by a launcher.
        unsafe {
            cmd.pre_exec(|| {
                if libc::syscall(
                    libc::SYS_close_range,
                    3u32,
                    u32::MAX,
                    libc::CLOSE_RANGE_CLOEXEC,
                ) != 0
                {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = cmd.spawn().map_err(|e| {
            format!("Could not start the matching offline finalizer beside mr-sitting: {e}.")
        })?;
        // `owner_heir`: this mr-sitting knows the approval's mark of that name; the finalizer
        // refuses a marked approval from one that does not say so.
        let input = json!({"approval":self.value,"handback":handback,"owner_heir":true});
        let write = serde_json::to_writer(
            child.stdin.take().ok_or("Finalizer input unavailable.")?,
            &input,
        );
        let not_run = |why: String| format!("{}: {why}.", NOT_RUN[2]);
        let out = child
            .wait_with_output()
            .map_err(|e| not_run(e.to_string()))?;
        if !out.status.success() {
            let why: String = String::from_utf8_lossy(&out.stderr)
                .chars()
                .filter(|c| !c.is_control() || *c == '\n')
                .take(2048)
                .collect();
            let said = why.trim().trim_end_matches('.');
            // It ended by a signal (no memory, for one), or says that its worker did not run (a
            // panic's own text comes before that): no refusal.
            let failed = out.status.code().is_none() || said.ends_with("Finalizer worker failed");
            return Err(if said.is_empty() {
                not_run("it gave no reason".to_owned())
            } else if failed {
                not_run(said.to_owned())
            } else {
                why
            });
        }
        write.map_err(|e| not_run(e.to_string()))?;
        serde_json::from_slice(&out.stdout).map_err(|_| NO_RECORDS.into())
    }
    /// Spec 4.3: the version-2 finalizer's answer to the hand-back, `{core, labels, refuges,
    /// executors}`; the core must name this approval. `refuges` and `executors` stay in memory
    /// (they are checked against the card by `session::recovery_r2` and never written).
    pub(crate) fn finalize(&self, handback: &str) -> Result<Finalized, String> {
        let mut answer = match &self.practice {
            // The generator (`practice_gen`): a null store, the reference finalizer in this process.
            #[cfg(test)]
            Some(Value::Null) => crate::finalize::reference(&self.value, handback),
            Some(stored) => Self::fit_practice(stored, handback)?,
            None => self.request(Some(handback))?,
        };
        let mut take = |k: &str| answer.get_mut(k).map(Value::take);
        let (Some(core), Some(labels), Some(refuges), Some(executors)) = (
            take("core"),
            take("labels"),
            take("refuges"),
            take("executors"),
        ) else {
            return Err(NO_RECORDS.into());
        };
        if core["approval"] != self.id {
            return Err(OTHER_APPROVAL.into());
        }
        if !labels.is_array() || !refuges.is_array() || !executors.is_array() {
            return Err(NO_RECORDS.into());
        }
        Ok(Finalized {
            core,
            labels,
            refuges,
            executors,
        })
    }
    /// Practice (plan section 6, group D): the stored answer fitted to this run's hand-back when
    /// it equals the stored one apart from the `made-by ` and `networked ` lines. `core.handback`
    /// becomes this hand-back, the I8's `handback-sha256 ` line its sha256, and the binding
    /// (sha256 of the rewritten I8) replaces the first element of the inventory and the holders.
    fn fit_practice(stored: &Value, handback: &str) -> Result<Value, String> {
        let mut answer = stored.clone();
        let old = answer["core"]["handback"].as_str().unwrap_or_default();
        if stable_lines(old) != stable_lines(handback) {
            return Err(PRACTICE_CHANGED.into());
        }
        let hb_sha = crate::session::sha256_hex(handback.as_bytes());
        let closing: String = answer["core"]["closing"]
            .as_str()
            .unwrap_or_default()
            .lines()
            .map(|l| {
                if l.starts_with("handback-sha256 ") {
                    format!("handback-sha256 {hb_sha}\n")
                } else {
                    format!("{l}\n")
                }
            })
            .collect();
        let binding = crate::session::sha256_hex(closing.as_bytes());
        for k in ["inventory", "holders"] {
            let mut parts: Value = serde_json::from_str(answer["core"][k].as_str().unwrap_or("[]"))
                .map_err(|_| "The stored practice wallet cannot be read.")?;
            if let Some(first) = parts.get_mut(0) {
                *first = Value::String(binding.clone());
            }
            answer["core"][k] = Value::String(parts.to_string());
        }
        answer["core"]["handback"] = Value::String(handback.to_owned());
        answer["core"]["closing"] = Value::String(closing);
        Ok(answer)
    }
    /// Spec 4.1: the result file's bytes: exactly `{core, format, receipt}`, keys sorted.
    pub(crate) fn result_file_v2(core: &Value, receipt: &Value) -> Vec<u8> {
        json!({"core": core, "format": "refugium-offline-result-2", "receipt": receipt})
            .to_string()
            .into_bytes()
    }
    #[allow(deprecated)] // Linux-only; the Unix fallback also works for an env-cleared launcher.
    pub(crate) fn begin_workspace(
        &mut self,
        hb: &Path,
        cin: &Path,
        cout: &Path,
    ) -> Result<PathBuf, String> {
        let base = self
            .state
            .clone()
            .or_else(|| std::env::var_os("XDG_STATE_HOME").map(PathBuf::from))
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::home_dir().map(|p| p.join(".local/state")))
            .ok_or("No local folder for the public result.")?
            .join("refugium/sittings");
        std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
        let dir = tempfile::Builder::new()
            .prefix("public-")
            .tempdir_in(&base)
            .map_err(|e| e.to_string())?
            .keep();
        self.delivery = Some((hb.into(), cin.into(), cout.into()));
        Ok(dir)
    }

    pub(crate) fn deliver(
        &self,
        local_hb: &Path,
        local_cin: &Path,
        local_cout: &Path,
    ) -> Result<(), String> {
        let run = crate::wipe::runtime_dir();
        self.deliver_marking(local_hb, local_cin, local_cout, run.as_deref())
    }

    /// [`Self::deliver`] with the session's RAM folder `run` (a seam: a test makes no tmpfs).
    /// The result is first marked there as delivered on this computer: the desktop on this
    /// computer then imports exactly this result with no comparison, while a result that crossed
    /// from another computer has no mark there and is compared (architect-handback-c1-1208).
    pub(crate) fn deliver_marking(
        &self,
        local_hb: &Path,
        local_cin: &Path,
        local_cout: &Path,
        run: Option<&Path>,
    ) -> Result<(), String> {
        let (hb, cin, cout) = self.delivery.as_ref().ok_or("No transfer folder.")?;
        let packet = format!("refugium-result-{}.json", self.id);
        if let (Some(run), Ok(bytes)) = (run, std::fs::read(local_cin.with_file_name(&packet))) {
            // The mark is the result's hash: on the `-3` route the hash of its `core` (4.1).
            let hashed = if self.route2() {
                serde_json::from_slice::<Value>(&bytes)
                    .ok()
                    .map(|v| crate::session::sha256_hex(v["core"].to_string().as_bytes()))
            } else {
                Some(crate::session::sha256_hex(&bytes))
            };
            // A mark that cannot be written costs the holder one comparison, nothing else.
            if let Some(h) = hashed {
                let _ = Self::mark(&run.join(format!("refugium-result-{}.sha256", self.id)), &h);
            }
        }
        let mut files = vec![
            (local_hb.to_owned(), hb.clone()),
            (local_cin.to_owned(), cin.clone()),
            (local_cout.to_owned(), cout.clone()),
            (
                local_cin.with_extension("kits.json"),
                cin.with_extension("kits.json"),
            ),
            (
                local_cin.with_extension("holder-kits.json"),
                cin.with_extension("holder-kits.json"),
            ),
        ];
        // 4.5: `.creator-check.json` only when a creator sheet was made, `.backups.json` never,
        // on the `-3` route; the legacy route always sends the first and the second when it exists.
        let check = local_cout.with_extension("creator-check.json");
        if !self.route2() || check.exists() {
            files.push((check, cout.with_extension("creator-check.json")));
        }
        let receipts = local_cout.with_extension("backups.json");
        if !self.route2() && receipts.exists() {
            files.push((receipts, cout.with_extension("backups.json")));
        }
        files.push((
            local_cin.with_file_name(&packet),
            cin.with_file_name(packet),
        ));
        for (from, to) in files {
            let bytes = std::fs::read(&from).map_err(|e| format!("{}: {e}", from.display()))?;
            Self::write(&to, &bytes)?;
        }
        Ok(())
    }
    /// `<id>` and a newline at `path`, replacing an earlier mark (the folder is this user's alone).
    fn mark(path: &Path, id: &str) -> std::io::Result<()> {
        let parent = path.parent().unwrap_or(Path::new("."));
        use std::os::unix::fs::MetadataExt;
        let meta = std::fs::symlink_metadata(parent)?;
        // SAFETY: geteuid has no preconditions.
        let uid = unsafe { libc::geteuid() };
        if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o022 != 0 {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        let mut f = tempfile::NamedTempFile::new_in(parent)?;
        f.write_all(format!("{id}\n").as_bytes())?;
        f.persist(path).map(|_| ()).map_err(|e| e.error)
    }
    fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut f = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
        f.write_all(bytes)
            .and_then(|_| f.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        #[cfg(test)]
        tests::publication_probe(path, f.path());
        if let Err(e) = f.persist_noclobber(path) {
            if e.error.kind() != std::io::ErrorKind::AlreadyExists
                || read_regular(path, bytes.len()).ok().as_deref() != Some(bytes)
            {
                return Err(format!(
                    "Conflicting public file at {}: {}",
                    path.display(),
                    e.error
                ));
            }
        }
        std::fs::File::open(parent)
            .and_then(|p| p.sync_all())
            .map_err(|e| e.to_string())
    }
    /// SI-9: the version-2 result file `{core, format, receipt}` beside `cin` (noclobber, synced).
    pub(crate) fn save_result_v2(
        &self,
        core: &Value,
        receipt: &Value,
        cin: &Path,
    ) -> Result<PathBuf, String> {
        let result = cin.with_file_name(format!("refugium-result-{}.json", self.id));
        Self::write(&result, &Self::result_file_v2(core, receipt))?;
        Ok(result)
    }
    pub(crate) fn save_result(&self, packet: &Value, cin: &Path) -> Result<PathBuf, String> {
        self.save_kits(packet, cin)?;
        let result = cin.with_file_name(format!("refugium-result-{}.json", self.id));
        Self::write(&result, packet.to_string().as_bytes())?;
        Ok(result)
    }
    /// The closing-in, `.kits.json` and `.holder-kits.json` files of a finalized `packet` (on the
    /// `-3` route its `core`) beside `cin`; no result file.
    pub(crate) fn save_kits(&self, packet: &Value, cin: &Path) -> Result<(), String> {
        if packet["approval"] != self.id {
            return Err(OTHER_APPROVAL.into());
        }
        for (k, path) in [
            ("inventory", cin.with_extension("kits.json")),
            ("holders", cin.with_extension("holder-kits.json")),
            ("closing", cin.to_owned()),
        ] {
            Self::write(
                &path,
                packet[k]
                    .as_str()
                    .ok_or("Incomplete offline kit records.")?
                    .as_bytes(),
            )?;
        }
        Ok(())
    }
}

/// The result check both screens show: the first 16 hex of the result's SHA-256, in four groups.
pub(crate) fn result_check(packet: &Value) -> String {
    group(&crate::session::sha256_hex(packet.to_string().as_bytes()))
}

/// The first 16 of 64 hex digits, as `xxxx xxxx xxxx xxxx`.
pub(crate) fn group(id: &str) -> String {
    format!("{} {} {} {}", &id[0..4], &id[4..8], &id[8..12], &id[12..16])
}

/// Read a bounded regular transfer file without following a link or waiting on a pipe.
pub(crate) fn read_regular(path: &Path, limit: usize) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let f = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)?;
    let m = f.metadata()?;
    if m.is_dir() {
        return Err(std::io::Error::from_raw_os_error(libc::EISDIR));
    }
    if !m.is_file() || m.len() > limit as u64 {
        return Err(std::io::Error::other(
            "not a regular file of the expected size",
        ));
    }
    let mut out = Vec::new();
    f.take(limit as u64 + 1).read_to_end(&mut out)?;
    if out.len() > limit {
        return Err(std::io::Error::other("file exceeded size limit"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        static EXPECT_STAGING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    pub(super) fn publication_probe(target: &Path, staged: &Path) {
        if EXPECT_STAGING.replace(false) {
            assert_eq!(staged.parent(), target.parent());
            assert!(!target.exists());
            assert_eq!(std::fs::read(staged).unwrap(), b"complete");
        }
    }

    #[test]
    fn complete_public_file_precedes_publication() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("transfer");
        EXPECT_STAGING.set(true);
        Offline::write(&target, b"complete").unwrap();
        assert!(!EXPECT_STAGING.get());
        assert_eq!(std::fs::read(&target).unwrap(), b"complete");
        assert!(Offline::write(&target, b"conflict").is_err());
        assert_eq!(std::fs::read(target).unwrap(), b"complete");
    }

    /// architect-handback-no-typed-hash-1208 MR-1: the result check the desktop also shows:
    /// the first 16 hex of SHA-256 of the result JSON, in four groups of four.
    #[test]
    fn ms_offline_result_check_is_16_hex_in_four_groups() {
        let packet = json!({"approval":"x","digest":"y"});
        assert_eq!(result_check(&packet), "c4b5 1483 a463 564b");
        assert_eq!(
            group("c4b51483a463564b44184f2fa11664a2ff9da01e9d237ab3e87026760289586e"),
            "c4b5 1483 a463 564b"
        );
    }
    use std::os::unix::fs::PermissionsExt;

    fn name_load(names: Value) -> Result<Offline, String> {
        let bytes =
            serde_json::to_vec(&json!({"format":"refugium-offline-sitting-3","names":names}))
                .unwrap();
        let id = crate::session::sha256_hex(&bytes);
        Offline::load(
            Path::new(&format!("/nonexistent/refugium-approval-{id}.json")),
            &bytes,
        )
    }

    const NAME_REFUSAL_TEXT: &str = "The authorization has a participant name that is not up to 64 letters, numbers, spaces or ordinary name punctuation. Approve the wallet again on the desktop.";

    #[test]
    fn ms_offline_name_control_refused() {
        assert_eq!(
            name_load(json!({"dave":"dave\u{1b}[2JPWNED"}))
                .err()
                .as_deref(),
            Some(NAME_REFUSAL_TEXT)
        );
    }

    #[test]
    fn ms_offline_name_rule_matches_desktop() {
        let long = "a".repeat(65);
        for bad in [
            "",
            "   ",
            long.as_str(),
            "a\tb",
            "a\u{202e}b",
            "a<b",
            "a&b",
            "a\u{85}b",
        ] {
            assert_eq!(
                name_load(json!({ "dave": bad })).err().as_deref(),
                Some(NAME_REFUSAL_TEXT),
                "{bad:?}"
            );
        }
        assert_eq!(
            name_load(json!({"dave":5})).err().as_deref(),
            Some(NAME_REFUSAL_TEXT)
        );
        assert_eq!(
            name_load(json!("dave")).err().as_deref(),
            Some(NAME_REFUSAL_TEXT)
        );
        let max = "a".repeat(64);
        for good in ["Ann-Marie O\u{2019}Neil (Jr.)", "Jos\u{e9}_2", max.as_str()] {
            let e = name_load(json!({ "dave": good })).err().unwrap_or_default();
            assert!(
                e.starts_with("Could not start the matching offline finalizer"),
                "{good:?}: {e}"
            );
        }
    }

    #[test]
    fn offline_names_validate_display_values_only() {
        let e = name_load(json!({"not\na label":"Dave"}))
            .err()
            .unwrap_or_default();
        assert!(
            e.starts_with("Could not start the matching offline finalizer"),
            "{e}"
        );
    }

    #[test]
    fn ms_offline_names_absent_not_refused() {
        let bytes = serde_json::to_vec(&json!({"format":"refugium-offline-sitting-3"})).unwrap();
        let id = crate::session::sha256_hex(&bytes);
        let path = format!("/nonexistent/refugium-approval-{id}.json");
        let e = Offline::load(Path::new(&path), &bytes)
            .err()
            .unwrap_or_default();
        assert!(
            e.starts_with("Could not start the matching offline finalizer"),
            "{e}"
        );
    }

    /// mr#278 review s2 I9 (mr's part): the finalizer receives the approved height, median time
    /// and clock unchanged. Whether the minted locks equal the approval's is pinned in rw#257.
    #[test]
    fn rv_the_finalizer_receives_the_approved_height_and_median_time_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let seen = dir.path().join("stdin.json");
        let script = dir.path().join("mr-finalize-sitting");
        std::fs::write(
            &script,
            format!("#!/bin/sh\ncat > '{}'\necho '\"ready\"'\n", seen.display()),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let approved = json!({"format":"refugium-offline-sitting-1","network":"signet",
            "height":850_000,"median_time":1_900_000_000,"clock":1_900_000_600});
        let offline = Offline::for_test(approved.clone(), script);
        offline.request(Some("handback")).unwrap();
        let sent: Value = serde_json::from_slice(&std::fs::read(&seen).unwrap()).unwrap();
        for k in ["height", "median_time", "clock"] {
            assert_eq!(sent["approval"][k], approved[k], "{k} was changed");
        }
        assert_eq!(sent["approval"], approved);
        assert_eq!(sent["owner_heir"], true);
    }

    /// MR-2 (architect-handback-c1-1208): delivering marks the result in the session's RAM folder
    /// first, as `refugium-result-<approval>.sha256` holding the result's SHA-256, so the desktop on
    /// this computer imports exactly that result with no comparison; the mark is written even when
    /// the delivery then fails.
    #[test]
    fn ms_offline_delivery_marks_the_result_here_first() {
        let (local, out, run) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let mut o = approval("template wsh(pk(@0))\nname F");
        let at = |d: &tempfile::TempDir, n: &str| d.path().join(n);
        let (hb, cin, cout) = ("hb.txt", "closing-in.txt", "closing-out.txt");
        o.delivery = Some((at(&out, hb), at(&out, cin), at(&out, cout)));
        let (lhb, lcin, lcout) = (at(&local, hb), at(&local, cin), at(&local, cout));
        for p in [
            lhb.clone(),
            lcin.clone(),
            lcout.clone(),
            lcin.with_extension("kits.json"),
            lcin.with_extension("holder-kits.json"),
            lcout.with_extension("creator-check.json"),
        ] {
            std::fs::write(p, "x").unwrap();
        }
        let result = format!("refugium-result-{}.json", o.id);
        let packet = br#"{"approval":"x","digest":"y"}"#;
        std::fs::write(at(&local, &result), packet).unwrap();
        let mark = at(&run, &format!("refugium-result-{}.sha256", o.id));
        let want = format!("{}\n", crate::session::sha256_hex(packet));
        o.deliver_marking(&lhb, &lcin, &lcout, Some(run.path()))
            .unwrap();
        assert!(at(&out, &result).is_file());
        assert_eq!(
            std::fs::read_to_string(&mark).ok().as_deref(),
            Some(want.as_str())
        );
        std::fs::remove_file(&mark).unwrap();
        std::fs::write(at(&out, &result), "conflicting").unwrap();
        assert!(
            o.deliver_marking(&lhb, &lcin, &lcout, Some(run.path()))
                .is_err()
        );
        assert_eq!(
            std::fs::read_to_string(&mark).ok().as_deref(),
            Some(want.as_str()),
            "the mark is written before the result"
        );
    }

    #[test]
    fn practice_has_no_delivery_marker() {
        // SI-2's last question, without and with the ways to spend.
        let mut asked = approval2();
        assert_eq!(asked.si_2_ask(), SI_2_ASK);
        asked.set_ways(vec!["- a way".to_owned()]);
        assert_eq!(asked.si_2_ask(), SI_2_ASK_WAYS);
        let mut approval = approval2().with_state(std::env::current_dir().unwrap());
        assert!(approval.marker_path().is_some());
        approval.practice = Some(json!({}));
        assert!(approval.marker_path().is_none());
    }

    fn approval2() -> Offline {
        Offline::for_test(
            json!({"format":"refugium-offline-sitting-3","network":"signet","names":{"dave":"Dave"}}),
            PathBuf::from("/nonexistent/mr-finalize-sitting"),
        )
    }

    /// A hand-back of one brought key at seat 4 on signet, as `write_hand_back` writes it.
    fn handback_text() -> String {
        use mr_codec::seeds::{Seed, SeedLanguage};
        use mr_codec::sitting::handback as hb;
        let seed = Seed::from_entropy(SeedLanguage::English, &[7u8; 16], "").unwrap();
        let path = "270028h/1h/4h";
        let x = seed
            .xpub_at(
                &format!("m/{path}").parse().unwrap(),
                mr_codec::Network::Signet,
            )
            .unwrap();
        let fp = seed.master_fingerprint().to_string();
        let h = hb::HandBack {
            network: "signet".into(),
            plan_id: "0000001a".into(),
            plan_sha256: "0".repeat(64),
            made_by_version: "1.0.0".into(),
            made_by_commit: "0".repeat(8),
            networked: false,
            roots: vec![],
            keys: vec![hb::Key {
                letter: char::from(b'A' + seed.letter()),
                person: "dave".into(),
                role: "heir".into(),
                fingerprint: fp.clone(),
                records: vec![hb::Record {
                    seat: 4,
                    fingerprint: fp,
                    path: path.into(),
                    xpub: x.to_string(),
                }],
                verified: false,
            }],
            hot: None,
            practice: false,
        };
        String::from_utf8(hb::write(&h)).unwrap()
    }

    /// MR-1 R15 (spec 4.1, 4.4): the result file's keys are exactly {core, format, receipt}; the
    /// result check the End screen shows, the mark delivery writes and the sheet's hash are all the
    /// first 16 hex / the whole of SHA-256 of `core`, never of the file.
    #[test]
    fn ms_result_v2_core_hash_is_the_check() {
        let core =
            json!({"format":"refugium-offline-result-1","approval":"a","digest":"d","z":"y"});
        let receipt = json!({"format":"refugium-sitting-receipt-1","core_sha256":"x"});
        let bytes = Offline::result_file_v2(&core, &receipt);
        let text = String::from_utf8(bytes.clone()).unwrap();
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, ["core", "format", "receipt"], "{text}");
        let at = |k: &str| text.find(&format!("\"{k}\":")).unwrap();
        assert!(
            at("core") < at("format") && at("format") < at("receipt"),
            "{text}"
        );
        assert_eq!(v["format"], "refugium-offline-result-2");
        assert_eq!(v["core"], core);
        assert_eq!(v["receipt"], receipt);
        let h = crate::session::sha256_hex(core.to_string().as_bytes());
        assert_eq!(result_check(&core), group(&h));
        assert_ne!(
            h,
            crate::session::sha256_hex(&bytes),
            "the file hash is not the check"
        );
        // Delivery marks the core's hash, read back out of the file.
        let (local, out, run) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let mut o = approval2();
        let at = |d: &tempfile::TempDir, n: &str| d.path().join(n);
        let (hb, cin, cout) = ("hb.txt", "closing-in.txt", "closing-out.txt");
        o.delivery = Some((at(&out, hb), at(&out, cin), at(&out, cout)));
        let (lhb, lcin, lcout) = (at(&local, hb), at(&local, cin), at(&local, cout));
        for p in [
            lhb.clone(),
            lcin.clone(),
            lcout.clone(),
            lcin.with_extension("kits.json"),
            lcin.with_extension("holder-kits.json"),
            lcout.with_extension("creator-check.json"),
        ] {
            std::fs::write(p, "x").unwrap();
        }
        let result = format!("refugium-result-{}.json", o.id);
        std::fs::write(at(&local, &result), &bytes).unwrap();
        o.deliver_marking(&lhb, &lcin, &lcout, Some(run.path()))
            .unwrap();
        let mark = at(&run, &format!("refugium-result-{}.sha256", o.id));
        assert_eq!(
            std::fs::read_to_string(&mark).ok().as_deref(),
            Some(format!("{h}\n").as_str())
        );
        assert_eq!(std::fs::read(at(&out, &result)).unwrap(), bytes);
    }

    /// The reference finalizer behind the relay script: its folder, the script and the thread.
    fn relay() -> (tempfile::TempDir, PathBuf, crate::finalize::Finalizer) {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().to_str().unwrap().to_owned();
        let script = dir.path().join("mr-finalize-sitting");
        std::fs::write(
            &script,
            format!("#!/bin/sh\n/bin/cat > \"{d}/req\"\nexec /bin/cat \"{d}/resp\"\n"),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let fin = crate::finalize::Finalizer::serve(dir.path(), None, 1);
        (dir, script, fin)
    }

    /// MR-1 Pm11 (spec 4.3): the finalizer answers `{core, labels, refuges, executors}`; `core` is what the result
    /// file holds, unaltered; `labels` stays in memory and is never written to the file.
    #[test]
    fn ms_finalizer_v2_response_core_and_labels() {
        let (_dir, script, _fin) = relay();
        let approved = json!({"format":"refugium-offline-sitting-3","network":"signet"});
        let o = Offline::for_test(approved, script);
        let hb = handback_text();
        let f = o.finalize(&hb).unwrap();
        let (core, labels) = (f.core, f.labels);
        assert_eq!(labels, json!([]));
        assert!(!f.refuges.as_array().unwrap().is_empty());
        assert_eq!(f.executors, json!([]));
        assert_eq!(core["format"], "refugium-offline-result-1");
        assert_eq!(core["approval"], o.id());
        assert_eq!(core["handback"], hb.as_str());
        let keys: Vec<&str> = core
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            [
                "approval",
                "card",
                "closing",
                "digest",
                "format",
                "handback",
                "holders",
                "inventory"
            ]
        );
        let receipt = json!({"format":"refugium-sitting-receipt-1"});
        let file = Offline::result_file_v2(&core, &receipt);
        let v: Value = serde_json::from_slice(&file).unwrap();
        let text = String::from_utf8(file).unwrap();
        for field in ["labels", "refuges", "executors"] {
            assert!(v.get(field).is_none() && !text.contains(field), "{field}");
        }
        assert_eq!(
            v["core"], core,
            "the file's core is the finalizer's, unaltered"
        );
    }

    /// A `Ui` that answers from a script, then the end of input.
    struct Script(Vec<String>, std::collections::VecDeque<String>);

    impl crate::net::Ui for Script {
        fn say(&mut self, text: &str) {
            self.0.push(text.to_owned());
        }
        fn ask(&mut self) -> Option<String> {
            self.1.pop_front()
        }
    }

    #[test]
    fn printed_skip_needs_the_specific_receipt_state() {
        let mut o = approval("template wsh(pk(@0))");
        o.value["receipt_states"] = json!(["verified"]);
        assert!(!o.takes_printed_not_read_back());
        o.value["receipt_states"] = json!(["verified", "printed-not-read-back"]);
        assert!(o.takes_printed_not_read_back());
    }

    fn approval(policy: &str) -> Offline {
        Offline::for_test(
            json!({"format":"refugium-offline-sitting-1","network":"signet",
            "height":850_000,"median_time":1_899_979_200_i64,"clock":1_899_979_800_i64,
            "policy":policy,"kits":[]}),
            PathBuf::from("/nonexistent/mr-finalize-sitting"),
        )
    }

    #[test]
    fn unreadable_tip_ends_with_approval_remedy_without_eof_text() {
        let mut a = approval("template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(870000))))\nname F");
        a.value["height"] = Value::Null;
        let mut ui = Script(Vec::new(), ["unused".to_owned()].into());
        assert_eq!(a.review(&mut ui), Err(2));
        assert_eq!(ui.1.len(), 1);
        assert!(ui.0.iter().any(|l| l.contains("Approve the wallet again")));
        assert_eq!(ui.0.last().unwrap(), crate::wipe::ST_END_19);
        assert!(!ui.0.iter().any(|l| l.contains(crate::wipe::ST_END_03)));
    }

    /// mr#278 review s1 I1, D11: the approval's own review is the chain-tip step's call site: a
    /// policy with an absolute lock shows B3 (Enter confirms the approval's tip), and one without
    /// asks nothing.
    #[test]
    fn rv_review_asks_the_chain_tip_only_for_a_policy_with_an_absolute_lock() {
        let locked = "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(870000))))\nname F";
        let mut ui = Script(Vec::new(), ["".to_owned()].into());
        assert_eq!(approval(locked).review(&mut ui), Ok(()));
        assert!(ui.1.is_empty(), "Enter answered B3");
        let said = ui.0.join("\n");
        assert!(
            said.contains(
                "Block 850,000 \u{b7} 2030-03-17. From the desktop's node when you approved."
            ),
            "{said}"
        );
        // End of input inside the step stops the review.
        let mut ui = Script(Vec::new(), std::collections::VecDeque::new());
        assert_eq!(approval(locked).review(&mut ui), Err(2));
        assert!(ui.0.iter().any(|l| l.contains(crate::wipe::ST_END_03)));
        // No absolute lock: the review shows the approval and asks nothing.
        let plain = "template wsh(pk(@0))\nname F";
        let mut ui = Script(Vec::new(), std::collections::VecDeque::new());
        assert_eq!(approval(plain).review(&mut ui), Ok(()));
        assert!(!ui.0.join("\n").contains("Block 850,000"));
    }

    /// 4.6: the marker is `<state>/refugium/sittings/<digest>.marker`, `<state>` the absolute
    /// `XDG_STATE_HOME` only; lines are appended and kept.
    #[test]
    fn ms_marker_file_location_and_lines() {
        use std::ffi::OsStr;
        let home = Path::new("/home/h");
        let id = "ab".repeat(32);
        assert_eq!(
            crate::marker::path_in(Some(OsStr::new("/state")), Some(home), &id),
            Some(PathBuf::from(format!(
                "/state/refugium/sittings/{id}.marker"
            )))
        );
        // A relative XDG_STATE_HOME is not honoured: the home's `.local/state` is.
        assert_eq!(
            crate::marker::path_in(Some(OsStr::new("rel")), Some(home), &id),
            Some(PathBuf::from(format!(
                "/home/h/.local/state/refugium/sittings/{id}.marker"
            )))
        );
        assert_eq!(crate::marker::path_in(None, None, &id), None);
        let dir = tempfile::tempdir().unwrap();
        let m = dir.path().join("a/b/x.marker");
        crate::marker::append(&m, "started").unwrap();
        crate::marker::append(&m, "delivering").unwrap();
        assert_eq!(
            std::fs::read_to_string(&m).unwrap(),
            "started\ndelivering\n"
        );
        let got = crate::marker::read(&m);
        assert_eq!(got.len(), 2);
        assert_eq!(got[1].kind, "delivering");
        // The first word is the kind; the rest of a line is ignored; other lines are skipped.
        std::fs::write(&m, "started 2026-01-01\nnoise\ndelivered\n").unwrap();
        assert_eq!(crate::marker::read(&m).len(), 2);
    }
}

#[cfg(test)]
mod review_s1_probe {
    /// Review s1 probe: the approval's `configuration.sitting.make[]` as rw writes it
    /// (refugium-view draft.rs `seed_value`: `person` is the row id, a number).
    #[test]
    fn review_s1_switch_read_from_rw_shape() {
        let a = super::Offline::for_test(
            serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet",
                "policy":"preset owner-heir",
                "configuration":{"sitting":{"make":[
                    {"seed":{"person":0,"kind":"creator"},"make":"grown","passphrase":false},
                    {"seed":{"person":1,"kind":"heir"},"make":"grown","passphrase":true}]}}}),
            std::path::PathBuf::from("/nonexistent/mr-finalize-sitting"),
        );
        assert!(a.passphrase_on("heir"), "heir switch on, as rw writes it");
        assert!(!a.passphrase_on("creator"));
    }
}

/// Whether a policy line is the owner-heir preset, by name or with another heir date.
pub(crate) fn is_owner_heir_line(line: &str) -> bool {
    line == "preset owner-heir"
        || line
            .strip_prefix("template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(")
            .and_then(|r| r.strip_suffix("))))"))
            .is_some_and(|n| {
                n.bytes().all(|b| b.is_ascii_digit())
                    && !n.starts_with('0')
                    && n.parse::<u64>()
                        .is_ok_and(|n| (1..500_000_000).contains(&n))
            })
}

#[test]
fn result_mark_requires_private_directory() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mark");
    for mode in [0o720, 0o702] {
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(mode)).unwrap();
        assert!(Offline::mark(&path, "fixture").is_err());
        assert!(!path.exists());
    }
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    Offline::mark(&path, "fixture").unwrap();
}
