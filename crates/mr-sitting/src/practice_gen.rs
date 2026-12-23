//! The library generator's session-made files (§T12.6, §T12.7): each case's
//! hand-back (a line-mode run with every pre-fill taken), the card minted
//! from it by `mr_codec::api::create` and the closing files.

use crate::net::Ui;
use crate::practice::{Case, Spec, values};
use mr_codec::seeds::{Seed, SeedLanguage};
use mr_codec::sitting::handback;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Line mode over nothing: every ask is an empty line, until the hand-back is
/// on disk (the session then stops at its next ask).
struct GenUi<'a> {
    hb: &'a Path,
    asked: usize,
    /// What the session said last (for the panic when no hand-back is made).
    said: Vec<String>,
}

impl Ui for GenUi<'_> {
    fn say(&mut self, text: &str) {
        self.said.push(text.to_owned());
    }
    fn say_final(&mut self, text: &str) {
        self.said.push(text.to_owned());
    }
    fn ask(&mut self) -> Option<String> {
        self.asked += 1;
        if self.hb.exists() || self.asked > 20_000 {
            None
        } else {
            Some(String::new())
        }
    }
}

fn hex(b: &[u8]) -> String {
    use std::fmt::Write as _;
    b.iter().fold(String::new(), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

/// §T12.6: the least i in 0 to 15 at 24 words whose child's letter is neither
/// the parent's nor taken, for a `hot ?` case.
pub fn hot_index(sp: &Spec) -> Option<u32> {
    use mr_codec::header::ChildLength;
    if !sp.hot_query {
        return None;
    }
    let b = sp.blocks.iter().find(|b| b.label.starts_with("brought "))?;
    let (n, l) = b.words?;
    let words = values::brought_words(&b.label, n, l);
    let entropy = mr_codec::root::words_entropy(&words).expect("the brought words");
    let pass = if b.passphrase == Some(true) {
        values::passphrase(&b.label)
    } else {
        zeroize::Zeroizing::new(String::new())
    };
    let parent = Seed::from_entropy(SeedLanguage::English, &entropy, &pass).expect("a seed");
    let plan = mr_codec::sitting::plan::parse(sp.plan_text().as_bytes()).expect("the plan");
    let taken = crate::hot::taken(&plan, &[l]);
    (0..16).find(|i| {
        let c = parent
            .bip85_child(ChildLength::Words24, *i)
            .expect("a child");
        c.letter() != parent.letter() && !taken.contains(&c.letter())
    })
}

/// The hand-back a practice run of `case` writes, every pre-fill taken (line
/// mode), as the session wrote it, and the case's approval. The finalizer is the PD-7 reference
/// finalizer in this process (a null store: `Offline::load_practice` with `null`).
fn run_session(case: Case) -> (Vec<u8>, Vec<u8>) {
    let name = case.name.clone();
    let dir = PathBuf::from(format!(
        "/dev/shm/mr-practice-gen-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let folder = dir.join("practice");
    std::fs::create_dir_all(&folder).expect("make the generator's folder");
    let plan_bytes = case.plan.clone();
    let (run, folder) = crate::practice::start_case(case, Some(&folder))
        .unwrap_or_else(|r| panic!("case {name}: {}", r.0));
    let plan = mr_codec::sitting::plan::parse(&plan_bytes).expect("the plan");
    let hb = folder.join(run.file_name("handback"));
    let cin = folder.join(run.file_name("closing-in"));
    let cout = folder.join(run.file_name("closing-out"));
    let approval_path = folder.join(run.approval_name());
    let offline = crate::offline::Offline::load_practice(&approval_path, &run.approval, b"null")
        .unwrap_or_else(|e| panic!("case {name}: {e}"));
    let mut gen_ui = GenUi {
        hb: &hb,
        asked: 0,
        said: Vec::new(),
    };
    let mut pui = crate::practice_ui::PracticeUi::new(&mut gen_ui, &run);
    let inp = crate::session::Inputs {
        plan: &plan,
        plan_sha256: hex(&Sha256::digest(&plan_bytes)),
        hand_back: &hb,
        networked: false,
        retest: None,
        network: plan.network.clone(),
        runtime: Some(dir.clone()),
        closing_in: Some(&cin),
        closing_out: Some(&cout),
        rng: crate::practice::rng,
        start_warnings: &[],
        locked: true,
        swaps: Path::new("/proc/swaps"),
        rename: &crate::session::os_rename,
        #[cfg(test)]
        hold: None,
    };
    let code = crate::session::run_with_approval(inp, &mut pui, Some(offline));
    drop(pui);
    let bytes = std::fs::read(&hb).unwrap_or_else(|e| {
        let n = gen_ui.said.len().saturating_sub(6);
        panic!(
            "case {name}: no hand-back (session exit {code}): {e}; last said: {:?}",
            &gen_ui.said[n..]
        )
    });
    let approval = run.approval.clone();
    let _ = std::fs::remove_dir_all(&dir);
    (bytes, approval)
}

/// The two session-made files of `sp` (`hand-back.txt`, `finalize-response.json`), for the case
/// file `case` (§T12.6): the hand-back is a line-mode run with every pre-fill taken, made-by
/// `mr-sitting 0.0.0 (00000000)` and `networked no`; the response is the PD-7 reference
/// finalizer's answer to the case's approval and that hand-back (spec 4.3).
pub fn session_files(sp: &Spec, case: Case) -> [Vec<u8>; 2] {
    let (raw, approval) = run_session(case);
    let mut h = handback::parse(&raw).unwrap_or_else(|e| panic!("case {}: {e:?}", sp.name));
    h.made_by_version = "0.0.0".to_owned();
    h.made_by_commit = "00000000".to_owned();
    h.networked = false;
    let hb = handback::write(&h);
    let approval: serde_json::Value = serde_json::from_slice(&approval).expect("the approval");
    let text = String::from_utf8(hb.clone()).expect("a hand-back is UTF-8");
    let response = crate::finalize::reference(&approval, &text);
    [
        hb,
        serde_json::to_vec(&response).expect("the response is JSON"),
    ]
}
