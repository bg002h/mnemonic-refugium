//! The step list (spec §T5.1, §T5.2, §T7.2): one row per step and sub-step, in
//! base §8.1's order, drawn with a mark each (ST-T-22): `>` current, `+` done,
//! `!` to do again, a space not yet reached; which rows the holder may go to.

use crate::tui::StepRow;
use mr_codec::sitting::plan::{Make, Plan};

/// Resolve the phone wallet parent on the parsed plan, before display name substitution.
pub(crate) fn hot_parent_index(plan: &Plan) -> Option<usize> {
    use mr_codec::sitting::plan::HotParent;
    let h = plan.hot.as_ref()?;
    match &h.parent {
        HotParent::Letter { letter, .. } => {
            plan.keys.iter().position(|k| k.letter == Some(*letter))
        }
        HotParent::Brought { person, role } => plan
            .keys
            .iter()
            .position(|k| k.make == Make::Existing && k.person == *person && k.role == *role),
    }
}

/// A row of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Start,
    Brought(usize),
    BWords(usize),
    BPass(usize),
    Root(u32),
    RBits(u32),
    RPass(u32),
    Key(usize),
    KBits(usize),
    KPass(usize),
    Hot,
    PlatesPw,
    /// K7: the `Steel plates` row (a sitting; practice from S3 G6).
    SteelPlates,
    PlateRoot(u32),
    PlateKey(usize),
    WordsKey(usize),
    PlateHot,
    WordsHot,
    HandBack,
    Wallet,
    /// The approval `-3` route's `Backups` row (spec 3.2).
    Backups,
    /// The approval `-3` route's `Who can recover` row.
    Who,
    End,
}

struct Row {
    id: Id,
    label: String,
    sub: bool,
    /// Its answers were taken (the row was left, or `taken` said so).
    done: bool,
    /// Done, then made stale by a change (§T7.2): `!`.
    stale: bool,
}

/// The list and where the sitting is in it.
pub struct Steps {
    rows: Vec<Row>,
    cur: Option<usize>,
    /// Each plan key's letter once known (a brought key's is read).
    letters: Vec<Option<char>>,
    plan: Plan,
    /// The sitting went to another row before the current one was left
    /// normally: the current row is not done by that.
    abandoned: bool,
    /// §T5.3: the hand-back waits for a result, the rows before `Wallet check` are locked.
    locked: bool,
    /// K7.6: the device may hold the payload, so going back to most rows erases first.
    erase: bool,
    /// K7.6: a going back is pending, so Enter on `Steel plates` drops it.
    pending: bool,
    /// The seeds are wiped: every row but the current one is locked for good.
    closed: bool,
}

fn row(id: Id, label: String, sub: bool) -> Row {
    Row {
        id,
        label,
        sub,
        done: false,
        stale: false,
    }
}

impl Steps {
    /// The list of `plan` (§T5.1), before any screen.
    pub fn new(plan: &Plan, ram: bool) -> Steps {
        let letters: Vec<Option<char>> = plan.keys.iter().map(|k| k.letter).collect();
        let mut s = Steps {
            rows: Vec::new(),
            cur: None,
            letters,
            plan: plan.clone(),
            abandoned: false,
            locked: false,
            erase: false,
            pending: false,
            closed: false,
        };
        s.build(plan, ram);
        s
    }

    fn build(&mut self, plan: &Plan, ram: bool) {
        let mut rows = vec![row(Id::Start, "Start".to_owned(), false)];
        for (ix, k) in plan.keys.iter().enumerate() {
            if k.make == Make::Existing {
                rows.push(row(Id::Brought(ix), self.brought_label(ix), false));
                rows.push(row(Id::BWords(ix), "words".to_owned(), true));
                rows.push(row(Id::BPass(ix), "passphrase".to_owned(), true));
            }
        }
        for r in &plan.roots {
            let n = r.number;
            rows.push(row(Id::Root(n), format!("Root {n}"), false));
            rows.push(row(Id::RBits(n), "random bits".to_owned(), true));
            rows.push(row(Id::RPass(n), "passphrase".to_owned(), true));
        }
        for (ix, k) in plan.keys.iter().enumerate() {
            let l = self.letter(ix);
            match k.make {
                Make::Existing => {}
                Make::Draws => {
                    rows.push(row(Id::Key(ix), format!("Seed {l}"), false));
                    rows.push(row(Id::KBits(ix), "random bits".to_owned(), true));
                    rows.push(row(Id::KPass(ix), "passphrase".to_owned(), true));
                }
                Make::GrownRoot(n) => {
                    rows.push(row(Id::Key(ix), format!("Seed {l}"), false));
                    let root_person = plan
                        .roots
                        .iter()
                        .find(|r| r.number == n)
                        .map_or("", |r| r.person.as_str());
                    if grown_asks(&k.role, &k.person, root_person) {
                        rows.push(row(Id::KPass(ix), "passphrase".to_owned(), true));
                    }
                }
            }
        }
        if plan.hot.is_some() {
            rows.push(row(Id::Hot, "Phone wallet".to_owned(), false));
        }
        // K6, K7.1: `Plates password` and `Steel plates` are listed iff the RAM
        // folder is usable and a `Plate …` row exists (a practice too, K7.8).
        let listed = ram && has_plate_row(plan);
        for r in &plan.roots {
            rows.push(row(
                Id::PlateRoot(r.number),
                format!("Plate root {}", r.number),
                false,
            ));
        }
        for (ix, k) in plan.keys.iter().enumerate() {
            let l = self.letter(ix);
            if matches!(k.make, Make::GrownRoot(_)) && k.role == "creator" {
                rows.push(row(Id::WordsKey(ix), format!("Words seed {l}"), false));
            } else {
                // §T5.1: `Plate brought seed` until the letter is read.
                let label = match (k.make, self.letters.get(ix).copied().flatten()) {
                    (Make::Existing, None) => {
                        format!("Plate brought seed{}", crate::sit::seed_suffix(plan, ix))
                    }
                    _ => format!("Plate seed {l}"),
                };
                rows.push(row(Id::PlateKey(ix), label, false));
            }
        }
        if let Some(h) = &plan.hot {
            if h.plate {
                rows.push(row(Id::PlateHot, "Plate phone wallet".to_owned(), false));
            } else {
                rows.push(row(Id::WordsHot, "Words phone wallet".to_owned(), false));
            }
        }
        rows.push(row(Id::HandBack, "Hand-back".to_owned(), false));
        rows.push(row(Id::Wallet, "Wallet check".to_owned(), false));
        if listed {
            rows.push(row(Id::PlatesPw, "Plates password".to_owned(), false));
            rows.push(row(Id::SteelPlates, "Steel plates".to_owned(), false));
        }
        rows.push(row(Id::End, "End".to_owned(), false));
        self.rows = rows;
    }

    /// The list of an approval `-3` sitting (spec 3.2): `Start`, the per-seed rows, `Wallet`,
    /// `Backups`, `Who can recover`, `Hand-back`, `End`.
    pub fn new_r2(plan: &Plan, ram: bool) -> Steps {
        let _ = ram;
        let mut s = Steps::new(plan, false);
        s.rows.retain(|r| {
            !matches!(
                r.id,
                Id::PlateRoot(_)
                    | Id::PlateKey(_)
                    | Id::WordsKey(_)
                    | Id::PlateHot
                    | Id::WordsHot
                    | Id::HandBack
                    | Id::Wallet
                    | Id::End
            )
        });
        s.rows.push(row(Id::Wallet, "Wallet".to_owned(), false));
        s.rows.push(row(Id::Backups, "Backups".to_owned(), false));
        s.rows
            .push(row(Id::Who, "Who can recover".to_owned(), false));
        s.rows
            .push(row(Id::HandBack, "Hand-back".to_owned(), false));
        s.rows.push(row(Id::End, "End".to_owned(), false));
        s
    }

    /// A steel copy was chosen at SI-7c: `Backups` gets the sub-rows `Plates password` and
    /// `Steel plates`.
    pub fn add_steel_rows(&mut self) {
        if self.pos(Id::PlatesPw).is_some() {
            return;
        }
        if let Some(b) = self.pos(Id::Backups) {
            self.rows
                .insert(b + 1, row(Id::PlatesPw, "Plates password".to_owned(), true));
            self.rows
                .insert(b + 2, row(Id::SteelPlates, "Steel plates".to_owned(), true));
        }
    }

    /// The labels of the rows, in list order.
    #[cfg(test)]
    pub fn labels(&self) -> Vec<String> {
        self.rows.iter().map(|r| r.label.clone()).collect()
    }

    fn letter(&self, ix: usize) -> char {
        self.letters.get(ix).copied().flatten().unwrap_or('?')
    }

    fn brought_label(&self, ix: usize) -> String {
        match self.letters.get(ix).copied().flatten() {
            Some(l) => format!("Seed {l} (brought)"),
            None => format!("Brought seed{}", crate::sit::seed_suffix(&self.plan, ix)),
        }
    }

    /// A brought key's letter is read: its rows are labelled with it.
    pub fn set_letter(&mut self, ix: usize, letter: char) {
        if let Some(slot) = self.letters.get_mut(ix) {
            *slot = Some(letter);
        }
        let (b, p, w) = (
            self.brought_label(ix),
            format!("Plate seed {letter}"),
            format!("Words seed {letter}"),
        );
        for r in &mut self.rows {
            match r.id {
                Id::Brought(i) if i == ix => r.label.clone_from(&b),
                Id::PlateKey(i) if i == ix => r.label.clone_from(&p),
                Id::WordsKey(i) if i == ix => r.label.clone_from(&w),
                _ => {}
            }
        }
    }

    /// The sitting is at `id`: the row it was at is done, unless the sitting
    /// went away from it (a goto).
    pub fn at(&mut self, id: Id) {
        if let Some(i) = self.rows.iter().position(|r| r.id == id) {
            if let Some(c) = self.cur {
                if !self.abandoned && c != i {
                    self.rows[c].done = true;
                    self.rows[c].stale = false;
                }
            }
            self.abandoned = false;
            self.cur = Some(i);
        }
    }

    /// The sitting leaves the current row for another one by a goto: its
    /// answers are not taken by that.
    pub fn abandon(&mut self) {
        self.abandoned = true;
    }

    /// The current row's answers are taken (§T5.2).
    pub fn taken(&mut self) {
        if let Some(c) = self.cur {
            self.rows[c].done = true;
            self.rows[c].stale = false;
        }
    }

    /// ST-BK-01's `<row>`: the row's label, a sub-step's as `<step>, <sub-step>`.
    pub fn row_label(&self, id: Id) -> String {
        let Some(i) = self.pos(id) else {
            return String::new();
        };
        if self.rows[i].sub {
            if let Some(p) = (0..i).rev().find(|&j| !self.rows[j].sub) {
                return format!("{}, {}", self.rows[p].label, self.rows[i].label);
            }
        }
        self.rows[i].label.clone()
    }

    /// Whether row `id` is marked `!`.
    pub fn is_stale(&self, id: Id) -> bool {
        self.pos(id).is_some_and(|i| self.rows[i].stale)
    }

    /// A row's place in the list.
    pub fn pos(&self, id: Id) -> Option<usize> {
        self.rows.iter().position(|r| r.id == id)
    }

    /// Where going to `id` lands (§T5.2): a step row goes to its first
    /// sub-step.
    pub fn first_leaf(&self, id: Id) -> Id {
        // §T6: going to a step goes to its first sub-step.
        match self.pos(id) {
            Some(i) if !self.rows[i].sub && self.rows.get(i + 1).is_some_and(|r| r.sub) => {
                self.rows[i + 1].id
            }
            _ => id,
        }
    }

    fn is_done(&self, i: usize) -> bool {
        self.rows[i].done || self.rows[i].stale
    }

    /// Whether step row `i` has sub-steps, and the range of them.
    fn subs(&self, i: usize) -> std::ops::Range<usize> {
        let mut j = i + 1;
        while !self.rows[i].sub && self.rows.get(j).is_some_and(|r| r.sub) {
            j += 1;
        }
        i + 1..j
    }

    /// §T5.2: where Enter on row `i` goes, or `None` (ST-T-07).
    fn target_of(&self, i: usize) -> Option<Id> {
        let go = |j: usize| Some(self.first_leaf(self.rows[j].id));
        // §T5.2 (build readings 5, C-1): no row past the first `!` leaf is gone to.
        let leaf = self.pos(self.first_leaf(self.rows[i].id)).unwrap_or(i);
        if let Some(f) =
            (0..self.rows.len()).find(|&j| self.subs(j).is_empty() && self.rows[j].stale)
        {
            if leaf > f && self.cur != Some(i) {
                return None;
            }
        }
        if self.cur == Some(i) || self.is_done(i) {
            return go(i);
        }
        // A step row whose first sub-step is done or current, or a step row
        // with sub-steps is the parent of the current one.
        let subs = self.subs(i);
        if self.cur.is_some_and(|c| subs.contains(&c)) {
            return go(i);
        }
        // The first row marked a space, when every row before it is done.
        let before_done = (0..i).all(|j| {
            let subs = self.subs(j);
            if subs.is_empty() {
                self.is_done(j)
            } else {
                // A step row: its sub-steps before row `i` are done.
                subs.filter(|s| *s < i).all(|s| self.is_done(s))
            }
        });
        if before_done && self.cur.is_none_or(|c| c != i) {
            return go(i);
        }
        None
    }

    /// §T5.3: the lock of the rows before `Wallet check` begins or ends.
    pub fn lock(&mut self, on: bool) {
        self.locked = on;
    }

    /// K7.6: whether the device may hold the payload (`erase`) and a going back is pending.
    pub fn set_back(&mut self, erase: bool, pending: bool) {
        self.erase = erase;
        self.pending = pending;
    }

    /// K7.6 / E-KD-7: a steel-set plate's copy stopped being current: `Steel plates` is
    /// marked `!` when it is done.
    pub fn stale_steel(&mut self) {
        self.stale(Id::SteelPlates);
    }

    /// The seeds are wiped: nothing goes back any more.
    pub fn close(&mut self) {
        self.closed = true;
    }

    /// The rows with their marks (ST-T-22) and where Enter on each goes.
    pub fn marks(&self) -> Vec<StepRow> {
        let wallet = self.pos(Id::Wallet).unwrap_or(0);
        (0..self.rows.len())
            .map(|i| {
                let r = &self.rows[i];
                let subs = self.subs(i);
                let shut = self.closed && self.cur != Some(i);
                let locked = shut || (self.locked && i < wallet);
                let mark = if locked {
                    '='
                } else if subs.is_empty() {
                    if r.stale {
                        // `!` before `>`, as a step row's rule has it (§T5.1): the
                        // build readings 5 spec row `ms_w1t_back_words_shown_confirm`.
                        '!'
                    } else if self.cur == Some(i) {
                        '>'
                    } else if r.done {
                        '+'
                    } else {
                        ' '
                    }
                } else if subs.clone().any(|s| self.rows[s].stale) {
                    '!'
                } else if self.cur == Some(i) || self.cur.is_some_and(|c| subs.contains(&c)) {
                    '>'
                } else if subs.clone().all(|s| self.rows[s].done) {
                    '+'
                } else {
                    ' '
                };
                StepRow {
                    mark,
                    label: r.label.clone(),
                    sub: r.sub,
                    id: r.id,
                    go: if locked { None } else { self.target_of(i) },
                    cur: self.cur == Some(i),
                    locked,
                    shut,
                    erase: self.erase && !matches!(r.id, Id::PlatesPw | Id::SteelPlates | Id::End),
                    drops: self.pending && r.id == Id::SteelPlates,
                }
            })
            .collect()
    }

    // ---- §T7.2: what a change makes stale ----

    /// §T7.4: with ST-BK-04 carried out, `Hand-back`, `Wallet check` and `End`
    /// are marked `!` (done or not).
    pub fn replaced(&mut self) {
        for id in [Id::HandBack, Id::Wallet, Id::End] {
            if let Some(r) = self.rows.iter_mut().find(|r| r.id == id) {
                r.stale = true;
            }
        }
    }

    fn stale(&mut self, id: Id) {
        if let Some(r) = self.rows.iter_mut().find(|r| r.id == id) {
            if r.done {
                r.stale = true;
            }
        }
    }

    /// The row an answer of key `ix`'s own screens ends in: its `passphrase`
    /// sub-step when it has one, else its row.
    pub fn leaf_of_key(&self, ix: usize) -> Id {
        if self.pos(Id::KPass(ix)).is_some() {
            Id::KPass(ix)
        } else {
            Id::Key(ix)
        }
    }

    fn plate_row_of_key(&self, ix: usize) -> Id {
        if self.pos(Id::WordsKey(ix)).is_some() {
            Id::WordsKey(ix)
        } else {
            Id::PlateKey(ix)
        }
    }

    /// The plan key the phone wallet seed grows from.
    pub fn hot_parent(&self) -> Option<usize> {
        hot_parent_index(&self.plan)
    }

    fn hot_rows(&mut self) {
        self.stale(Id::PlateHot);
        self.stale(Id::WordsHot);
    }

    /// The phone wallet seed's row, when `Phone wallet` is marked.
    fn hot_rows_if_marked(&mut self) {
        if self.rows.iter().any(|r| r.id == Id::Hot && r.stale) {
            self.hot_rows();
        }
    }

    fn tail(&mut self) {
        for id in [Id::HandBack, Id::Wallet, Id::End] {
            self.stale(id);
        }
    }

    fn root_changed(&mut self, n: u32, own_pass: bool) {
        if own_pass {
            self.stale(Id::RPass(n));
        }
        let grown: Vec<usize> = self
            .plan
            .keys
            .iter()
            .enumerate()
            .filter(|(_, k)| k.make == Make::GrownRoot(n))
            .map(|(ix, _)| ix)
            .collect();
        for ix in &grown {
            let leaf = self.leaf_of_key(*ix);
            self.stale(leaf);
            let plate = self.plate_row_of_key(*ix);
            self.stale(plate);
        }
        self.stale(Id::PlateRoot(n));
        if self.hot_parent().is_some_and(|p| grown.contains(&p)) {
            self.stale(Id::Hot);
        }
        self.hot_rows_if_marked();
    }

    /// An answer changed at row `id` (§T7.2's table): the rows it names that
    /// are done are marked `!`.
    pub fn changed(&mut self, id: Id) {
        match id {
            Id::RBits(n) => self.root_changed(n, true),
            Id::RPass(n) => self.root_changed(n, false),
            Id::KBits(ix) | Id::KPass(ix) | Id::BWords(ix) | Id::BPass(ix) => {
                if matches!(id, Id::KBits(_)) {
                    self.stale(Id::KPass(ix));
                }
                if matches!(id, Id::BWords(_)) {
                    self.stale(Id::BPass(ix));
                }
                if self.hot_parent() == Some(ix) || matches!(id, Id::BWords(_)) {
                    self.stale(Id::Hot);
                }
                let plate = self.plate_row_of_key(ix);
                self.stale(plate);
                if let Make::GrownRoot(n) = self.plan.keys[ix].make {
                    self.stale(Id::PlateRoot(n));
                }
                self.hot_rows_if_marked();
            }
            Id::Hot => self.hot_rows(),
            _ => {}
        }
        self.tail();
    }
}

/// Whether the plan has a `Plate …` row (base §11.1): a root, a key with a
/// plate, or a phone wallet seed with `hot-plate yes`.
pub fn has_plate_row(plan: &Plan) -> bool {
    !plan.roots.is_empty()
        || plan
            .keys
            .iter()
            .any(|k| !(matches!(k.make, Make::GrownRoot(_)) && k.role == "creator"))
        || plan.hot.as_ref().is_some_and(|h| h.plate)
}

/// §8.4, §10 (B51, E-W2-9): whether a grown key asks its own passphrase.
pub fn grown_asks(role: &str, person: &str, root_person: &str) -> bool {
    role == "creator" && (person == root_person || person == format!("{root_person}-emergency"))
}
