//! The library API's tests (design/SPEC_mr_codec_api.md section 8.1, T1 to
//! T11; T12 is the doc tests of `api.rs`'s module doc), plus W14S2API.
//! Published test fixtures on signet only.

use mr_codec::api::typed as tv;
use mr_codec::api::{
    self, AddressRequest, CreateRequest, ExportRequest, Failure, Io, KeyRequest, MintedCard,
    NO_HEIR_FILE, Network, Outcome, Report, ScriptedIo, SeatCheckRequest, Stream, TipRequest,
    VerifyRequest,
};
use mr_codec::seatcheck;
use zeroize::Zeroizing;

// W14S2API acceptance tests. Every input is published test material on signet;
// the report grammar below is an independent test oracle, never a GUI parser.
const TYPED_Q_A: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const TYPED_Q_H: &str =
    "legal winner thank year wave sausage worth useful legal winner thank yellow";
const TYPED_Q_K0: &str = "@0=[73c5da0a/270028'/1'/0']tpubDCmd3DF5NCwVU66Y91PuGZPQTX2syRoWJ7uKava8bwmUEQii1FbxG3A15or8SqKqRL46RRd2jdy95CkoUNXFZ5e7bqHh4nMQvefXGQ8hC39";
const TYPED_Q_K1: &str = "@1=[b8688df1/270028'/1'/1']tpubDDBaBg1mkcLSAHWW7W3VH5hHaXpugFPDdvbYM1hXFgsyxsw8HJsuDWaTGkk8JthcLHojk6CZwxoMWq2KfNRcgsctVFjXeh4BoVv4h3YveNa";
const TYPED_QMS: &str = "name Family\ntemplate wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))\nslots none\ndelta-blocks 52560\n\nname Bob's\ntemplate wsh(and_v(v:pk(@1),after(1260000)))\nslots none\ndelta-blocks 52560\n";

struct TypedShapes(std::path::PathBuf);

impl TypedShapes {
    fn new(text: &str) -> Self {
        use std::io::Write;
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("w14s2-api");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!(
            "{}-{}.shapes",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        file.write_all(text.as_bytes()).unwrap();
        Self(path)
    }
}

impl Drop for TypedShapes {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

struct TypedIo {
    inner: ScriptedIo,
    events: Vec<&'static str>,
    kits: Vec<Vec<tv::KitView>>,
    failures: Vec<tv::FailureKind>,
    others: Vec<Vec<String>>,
    closing: Vec<Vec<String>>,
}

impl TypedIo {
    fn new(input: &str) -> Self {
        Self {
            inner: ScriptedIo::new(input),
            events: Vec::new(),
            kits: Vec::new(),
            failures: Vec::new(),
            others: Vec::new(),
            closing: Vec::new(),
        }
    }
}

impl Io for TypedIo {
    fn ask(&mut self, q: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        self.inner.ask(q)
    }
    fn ask_until_empty(&mut self, q: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        self.inner.ask_until_empty(q)
    }
    fn ask_secret(&mut self, q: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        self.inner.ask_secret(q)
    }
    fn stderr_line(&mut self, s: &str) {
        self.inner.stderr_line(s);
    }
    fn stdout_is_terminal(&self) -> bool {
        self.inner.stdout_is_terminal()
    }
    fn heir_file_check(&mut self, p: &std::path::Path) -> Result<(), Failure> {
        self.inner.heir_file_check(p)
    }
    fn heir_file_write(&mut self, p: &std::path::Path, b: &[u8]) -> Result<bool, Failure> {
        self.inner.heir_file_write(p, b)
    }
    fn record_minted(&mut self, _: &MintedCard) {
        self.events.push("minted");
    }
    fn record_kits(&mut self, kits: &[tv::KitView]) {
        self.events.push("kits");
        self.kits.push(kits.to_vec());
    }
    fn record_failure(&mut self, failure: &tv::FailureKind) {
        self.events.push("failure");
        self.failures.push(failure.clone());
    }
    fn record_other_plate_lines(&mut self, lines: &[String]) {
        self.events.push("other");
        self.others.push(lines.to_vec());
    }
    fn record_closing_checklist(&mut self, lines: &[String]) {
        self.events.push("closing");
        self.closing.push(lines.to_vec());
    }
}

fn typed_qoh() -> CreateRequest {
    let mut r = CreateRequest::default();
    r.template_preset = Some("owner-heir".into());
    r.preset = Some("none".into());
    r.height = Some(973_352);
    r.time = Some(1_793_000_000);
    r.no_other_cards_on_these_paths = true;
    r.keys.keys = s(&[TYPED_Q_K0, TYPED_Q_K1]);
    r.seeds.seeds = s(&[TYPED_Q_A, TYPED_Q_H]);
    r.accept_12_word = vec![1, 2];
    r.role = s(&["alice=creator:A", "bob=heir:H"]);
    r
}

fn typed_qms(file: &TypedShapes) -> CreateRequest {
    let mut r = typed_qoh();
    r.template_preset = None;
    r.preset = None;
    r.shapes = Some(file.0.clone());
    r.role = s(&["alice=creator:A", "bob=cosigner:H"]);
    r
}

/// QMSF: QMS with alice also holding letter H, so no refuge is refused.
fn typed_qmsf(file: &TypedShapes) -> CreateRequest {
    let mut r = typed_qms(file);
    r.role = s(&["alice=creator:A,H", "bob=cosigner:H"]);
    r
}

fn typed_record(seed: &mr_codec::seeds::Seed, seat: u8) -> String {
    let path = format!("m/270028'/1'/{seat}'");
    let xpub = seed
        .xpub_at(&path.parse().unwrap(), Network::Signet)
        .unwrap();
    format!(
        "@{seat}=[{}/{}]{xpub}",
        seed.master_fingerprint(),
        &path[2..]
    )
}

fn typed_x(roles: &[&str]) -> CreateRequest {
    use mr_codec::seeds::{Seed, SeedLanguage};
    let mut r = CreateRequest::default();
    r.template = Some("wsh(multi(2,@0,@1,@2))".into());
    r.preset = Some("none".into());
    r.height = Some(323_000);
    r.time = Some(1_793_000_000);
    r.no_other_cards_on_these_paths = true;
    for (i, byte) in [0x00, 0x7f, 0x80].into_iter().enumerate() {
        let seed = Seed::from_entropy(SeedLanguage::English, &[byte; 32], "").unwrap();
        r.keys.keys.push(typed_record(&seed, i as u8));
        r.seeds.seeds.push(seed.words_text().to_string());
    }
    r.role = s(roles);
    if roles.contains(&"carol=heir:I") {
        r.heir_card = s(&["carol=open"]);
    }
    r
}

fn typed_qualified(both: bool) -> CreateRequest {
    let mut r = create_req();
    r.template_preset = None;
    r.template = Some("wsh(multi(2,@0,@1))".into());
    r.preset = Some("none".into());
    r.keys.keys[0] = REC0.replace("9a6a2580", "00000000");
    r.seat_map = Some("B,B".into());
    r.accept_typed_letter = s(&["@0", "@1"]);
    r.same_seed = true;
    r.role = if both {
        s(&[
            "alice=creator:B#00000000,B#5d388376",
            "bob=cosigner:B#5d388376",
        ])
    } else {
        s(&["alice=creator:B#00000000", "bob=cosigner:B#5d388376"])
    };
    r
}

// Published root fixtures shared with the historical CLI journeys.
const TYPED_ROOT1: &str = "anxiety ability own sphere oyster original advance lottery borrow vehicle wrong damage above vault spread sphere defense adult genius match reflect round crucial blanket";
const TYPED_ROOT3: &str = "attack above wash net ugly fade gallery cattle join define bounce offer hollow eternal crop unique knee citizen situate clinic uniform swear soft puzzle";
const TYPED_ROOT4: &str = "account above theory drastic three once before comfort that attend eye bomb minor world swallow april board pull debate achieve huge clump distance alarm";
const TYPED_ROOT5: &str = "amount absent bar tower business hand jeans aisle dove mango outdoor sausage lady casual kind drama soda sight cushion current save figure someone extend";

const TYPED_RG2: &str = "template wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(52560))))\nslots none\n\ntemplate wsh(or_d(multi(3,@0,@1,@2,@4,@5),and_v(v:pkh(@6),older(52560))))\nslots none\n\ntemplate wsh(or_d(multi(2,@4,@5),and_v(v:pkh(@3),older(52560))))\nslots none\n";

fn typed_child(words: &str, letter: char) -> mr_codec::seeds::Seed {
    let entropy = mr_codec::root::read_root(1, words).unwrap();
    let master = mr_codec::root::root_master(&entropy, "").unwrap();
    let child = mr_codec::bip85::grown(
        &master,
        mr_codec::root::coin(Network::Signet),
        letter as u8 - b'A',
    )
    .unwrap();
    mr_codec::seeds::Seed::from_entropy(
        mr_codec::seeds::SeedLanguage::English,
        &mr_codec::root::words_entropy(&child.words).unwrap(),
        "",
    )
    .unwrap()
}

fn typed_root_input(which: &str) -> String {
    let roots = match which {
        "RN" => vec![TYPED_ROOT1],
        "RG1" => vec![TYPED_ROOT5],
        "RG2" => vec![TYPED_ROOT3, TYPED_ROOT4],
        _ => panic!("unknown published root case"),
    };
    let mut input = String::new();
    for words in roots {
        input.push_str(words);
        input.push_str("\n\n\n\n");
    }
    input
}

fn typed_root(which: &str, shapes: Option<&TypedShapes>) -> CreateRequest {
    let mut r = CreateRequest::default();
    r.preset = Some("none".into());
    r.height = Some(1_000_000);
    r.time = Some(1_900_000_000);
    r.no_other_cards_on_these_paths = true;
    r.root_first_card = true;
    let (letters, roots) = match which {
        "RN" => {
            r.template = Some("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))".into());
            r.role = s(&["alice=creator:B,D", "bob=heir:D"]);
            ("BD", vec![("BD", TYPED_ROOT1)])
        }
        "RG1" => {
            r.template = Some(
                "wsh(or_i(and_v(v:pk(@0),after(1260000)),and_v(v:pkh(@1),after(1312560))))".into(),
            );
            r.delta_blocks = Some(52_560);
            r.role = s(&["alice=creator", "bob=cosigner:D", "dana=heir:B"]);
            ("BD", vec![("B", TYPED_ROOT5)])
        }
        "RG2" => {
            r.preset = None;
            r.shapes = Some(shapes.unwrap().0.clone());
            r.role = s(&[
                "alice=creator:B,C,E",
                "bob=heir:D",
                "carol=heir:G",
                "dana=heir:F",
                "erin=heir:H",
            ]);
            ("BCEDFHG", vec![("BCDGH", TYPED_ROOT3), ("EF", TYPED_ROOT4)])
        }
        _ => panic!("unknown root case"),
    };
    r.root = roots.iter().map(|_| "-".into()).collect();
    r.seat_map = Some(
        letters
            .chars()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(","),
    );
    for (i, letter) in letters.chars().enumerate() {
        let root = roots
            .iter()
            .find(|(ls, _)| ls.contains(letter))
            .map_or(TYPED_ROOT1, |r| r.1);
        r.keys
            .keys
            .push(typed_record(&typed_child(root, letter), i as u8));
    }
    r
}

fn typed_ra(base: &MintedCard, file: &TypedShapes) -> CreateRequest {
    use bitcoin::hashes::{Hash, sha256};
    let mut entropy = sha256::Hash::hash(b"root_fixtures own seed G @2").to_byte_array();
    entropy[0] = (entropy[0] & 0x0f) | 0x60;
    let g =
        mr_codec::seeds::Seed::from_entropy(mr_codec::seeds::SeedLanguage::English, &entropy, "")
            .unwrap();
    let mut r = CreateRequest::default();
    r.addendum_to = Some(base.strings.join(" "));
    r.shapes = Some(file.0.clone());
    r.height = Some(1_000_000);
    r.time = Some(1_900_000_000);
    r.no_other_addenda = true;
    r.no_other_cards_on_these_paths = true;
    r.root_letters = vec![(None, [1, 3].into_iter().collect())];
    r.role = s(&["alice=creator:B,D", "bob=heir:D", "gina=cosigner:G"]);
    // @0 spends alone on the base card and sits in a quorum here.
    r.hot_cold_seed = true;
    r.keys.keys = vec![
        typed_record(&typed_child(TYPED_ROOT1, 'B'), 0),
        typed_record(&g, 2),
    ];
    r.word1 = vec![format!(
        "@2={}",
        g.words_text().split_whitespace().next().unwrap()
    )];
    r
}

fn typed_hc() -> CreateRequest {
    let mut r = create_req();
    r.preset = Some("none".into());
    r.seat_map = None;
    r.keys.keys = s(&[REC1]);
    r.role = s(&["alice=creator:B", "bob=heir:P"]);
    r.hot = Some("@0".into());
    r.hot_child = Some("B:24".into());
    r.first_hot_child = s(&["B"]);
    // The existing API/CLI public bacon and zebra fixtures.
    for (word, last) in [("bacon", "bacon"), ("zebra", "zebra")] {
        r.seeds.seeds.push(
            std::iter::repeat_n(word, 23)
                .chain([last])
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    r
}

fn typed_qt() -> CreateRequest {
    let mut r = typed_qoh();
    r.template_preset = None;
    r.template = Some("wsh(or_d(pk(@0/**),and_v(v:pkh(@1/**),after(1900000000))))".into());
    r.delta_seconds = Some(31_536_000);
    r
}

fn typed_qgfh() -> CreateRequest {
    let mut r = typed_qoh();
    r.template_preset = None;
    r.template =
        Some("wsh(or_i(and_v(v:pk(@0),after(1260000)),and_v(v:pkh(@1),after(1312560))))".into());
    r.delta_blocks = Some(52_560);
    r.role = s(&[
        "alice=creator:H",
        "dana=heir:A",
        "erin=executor:H",
        "frank=executor",
    ]);
    r.heir_card = s(&["dana=executor:frank"]);
    r
}

fn typed_x_shape(grouped: bool) -> CreateRequest {
    let mut r = typed_x(&[
        "alice=creator:A",
        "bob=cosigner:H",
        "carol=cosigner:I",
        "dave=cosigner:P",
    ]);
    r.template = Some(
        if grouped {
            "wsh(and_v(v:multi(1,@0,@1),multi(1,@2,@3)))"
        } else {
            "wsh(and_v(v:pk(@0),multi(2,@1,@2,@3)))"
        }
        .into(),
    );
    let seed = mr_codec::seeds::Seed::from_entropy(
        mr_codec::seeds::SeedLanguage::English,
        &[0xff; 32],
        "",
    )
    .unwrap();
    r.keys.keys.push(typed_record(&seed, 3));
    r.seeds.seeds.push(seed.words_text().to_string());
    r
}

fn typed_parity(make: impl Fn() -> CreateRequest, input: &str) -> (api::TypedOutcome, TypedIo) {
    let mut observed = TypedIo::new(input);
    let typed = api::create_typed(make(), Network::Signet, &mut observed);
    let mut old_io = TypedIo::new(input);
    let old = api::create(make(), Network::Signet, &mut old_io);
    assert_eq!(typed.outcome.code(), old.code());
    assert_eq!(typed.outcome.stdout(), old.stdout());
    assert_eq!(typed.outcome.stderr(), old.stderr());
    assert_eq!(observed.inner.stderr(), old_io.inner.stderr());
    match (&typed.outcome.result, &old.result) {
        (Ok(a), Ok(b)) => assert_eq!(a, b),
        (Err(a), Err(b)) => assert_eq!(
            (&a.code, &a.message, &a.keep),
            (&b.code, &b.message, &b.keep)
        ),
        _ => panic!("typed and existing result variants differ"),
    }
    assert_eq!(observed.events, old_io.events);
    assert_eq!(observed.kits, old_io.kits);
    assert_eq!(observed.failures, old_io.failures);
    assert_eq!(observed.others, old_io.others);
    assert_eq!(observed.closing, old_io.closing);
    if typed.outcome.code() == 0 {
        assert!(
            !typed.kits.is_empty(),
            "an admitted fixture must actually exercise kits"
        );
        assert!(typed.outcome.result.as_ref().unwrap().1.is_some());
    }
    (typed, observed)
}

fn typed_role_text(role: tv::RoleKind) -> &'static str {
    match role {
        tv::RoleKind::Creator => "creator",
        tv::RoleKind::Heir => "heir",
        tv::RoleKind::Cosigner => "co-signer",
        tv::RoleKind::Executor { .. } => "executor",
        tv::RoleKind::Helper => "helper",
    }
}

// Independent text-boundary oracle, used only in tests. This reads actual stdout;
// no production view builder or wallet-authority calculation is reused.
fn typed_public_strings(out: &api::TypedOutcome) {
    let stdout = out.outcome.stdout();
    let lines: Vec<String> = stdout.lines().map(str::to_owned).collect();
    let headers: Vec<String> = lines
        .iter()
        .filter(|l| l.starts_with("kit ") && l.ends_with("):"))
        .cloned()
        .collect();
    assert_eq!(
        headers,
        out.kits
            .iter()
            .map(|k| format!("kit {} ({}):", k.name, typed_role_text(k.role)))
            .collect::<Vec<_>>()
    );
    let mut last_notes_end = 0;
    let mut labels = Vec::new();
    for kit in &out.kits {
        let role = typed_role_text(kit.role);
        let header = format!("kit {} ({role}):", kit.name);
        let begin = lines.iter().position(|l| l == &header).unwrap();
        let notes = begin
            + 1
            + lines[begin + 1..]
                .iter()
                .position(|l| l == "  notes:")
                .unwrap();
        let end = notes
            + 1
            + lines[notes + 1..]
                .iter()
                .take_while(|l| l.starts_with("    "))
                .count();
        assert_eq!(kit.lines, lines[begin + 1..notes]);
        assert_eq!(kit.notes, lines[notes + 1..end]);
        last_notes_end = end;
        labels.push(
            if out.kits.iter().filter(|k| k.name == kit.name).count() > 1 {
                format!("{} ({role})", kit.name)
            } else {
                kit.name.clone()
            },
        );
    }
    assert!(
        !out.kits.is_empty(),
        "this oracle needs an admitted kit report"
    );
    let end = last_notes_end
        + lines[last_notes_end..]
            .iter()
            .position(|l| {
                l.starts_with("if this set replaces another, keep the old set's extra plates")
            })
            .unwrap()
        + 1;
    let plate_lines = &lines[last_notes_end..end];
    let owns = |line: &str, label: &str| {
        line.starts_with(&format!("kit {label}, "))
            || line.starts_with(&format!("kit {label}: "))
            || line.starts_with(&format!("for {label}'s kit: "))
            || line.contains(&format!("(kit {label})"))
            || line
                .split_once("(kits ")
                .and_then(|(_, names)| names.strip_suffix(": one plate each)"))
                .is_some_and(|names| names.split(", ").any(|n| n == label))
    };
    for (kit, label) in out.kits.iter().zip(&labels) {
        let expected: Vec<String> = plate_lines
            .iter()
            .filter(|l| owns(l, label))
            .cloned()
            .collect();
        assert_eq!(kit.plate_lines, expected);
        let mut engraved: Vec<char> = expected
            .iter()
            .filter(|l| {
                l.starts_with(&format!("kit {label}, ms1 plate of "))
                    && l.contains(": engrave letter ")
            })
            .map(|l| {
                l.split_once(": engrave letter ")
                    .unwrap()
                    .1
                    .chars()
                    .next()
                    .unwrap()
            })
            .collect();
        engraved.sort_unstable();
        assert_eq!(kit.ms1_plates, engraved);
    }
    let other: Vec<String> = plate_lines
        .iter()
        .filter(|l| !labels.iter().any(|name| owns(l, name)))
        .cloned()
        .collect();
    assert_eq!(out.other_plate_lines, other);
    let close = lines
        .iter()
        .position(|l| l == "closing checklist:")
        .unwrap();
    let checklist: Vec<String> = lines[close + 1..]
        .iter()
        .take_while(|l| l.starts_with("  - "))
        .cloned()
        .collect();
    assert!(!checklist.is_empty());
    assert_eq!(out.closing_checklist, checklist);
    typed_semantic_strings(out);
}

// A test-side reading of the published report grammar. This deliberately does
// not call the production refuge builders, numbering or table formatters.
fn typed_stored_text(text: &str) -> String {
    let mut s = text.to_owned();
    while let Some(i) = s.find(" (typed @") {
        let digits = i + " (typed @".len();
        let end = digits + s[digits..].find(|c: char| !c.is_ascii_digit()).unwrap();
        if s[end..].starts_with(", ") {
            // Numbering shares an existing parenthesis with the holder:
            // @0 (typed @2, carol) retains (carol) for the semantic comparison.
            s.replace_range(i..end + 2, " (");
        } else {
            assert!(s[end..].starts_with(')'));
            s.replace_range(i..end + 1, "");
        }
    }
    s
}

fn typed_list(items: &[String]) -> String {
    if items.len() < 2 {
        return items.join("");
    }
    format!(
        "{} and {}",
        items[..items.len() - 1].join(", "),
        items.last().unwrap()
    )
}

fn typed_int(n: impl ToString) -> String {
    let s = n.to_string();
    s.chars()
        .enumerate()
        .map(|(i, c)| {
            if i > 0 && (s.len() - i) % 3 == 0 {
                format!(",{c}")
            } else {
                c.to_string()
            }
        })
        .collect()
}

fn typed_when(opens: &[tv::Opens]) -> String {
    if opens.is_empty() {
        return "any time".into();
    }
    opens
        .iter()
        .map(|o| match o {
            tv::Opens::Band { block, early, late } => format!(
                "estimated to open between {early} and {late} (block {})",
                typed_int(block)
            ),
            tv::Opens::TimeLock(date) => format!("from {date} (time lock)"),
            tv::Opens::AfterEachDeposit(wait) => format!("{wait} after each deposit"),
        })
        .collect::<Vec<_>>()
        .join(", and ")
}

fn typed_semantic_strings(out: &api::TypedOutcome) {
    let stderr = out.outcome.stderr();
    for kit in &out.kits {
        let body: Vec<String> = kit.lines.iter().map(|l| typed_stored_text(l)).collect();
        let mk = body
            .iter()
            .find(|l| l.starts_with("  mk1 plates: "))
            .unwrap()
            .trim_start_matches("  mk1 plates: ");
        let mk: Vec<u8> = if mk == "none" {
            vec![]
        } else {
            mk.trim_start_matches("seats ")
                .trim_start_matches("seat ")
                .split(", ")
                .map(|seat| seat.strip_prefix('@').unwrap().parse().unwrap())
                .collect()
        };
        assert_eq!(kit.mk1_plates, mk);
        let roots: Vec<usize> = body
            .iter()
            .find(|l| l.starts_with("  root plates: "))
            .map(|l| {
                l.trim_start_matches("  root plates: ")
                    .split_once(" (kept apart")
                    .unwrap()
                    .0
                    .split(", ")
                    .map(|n| n.strip_prefix("root ").unwrap().parse().unwrap())
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(kit.root_plates, roots);
        let mode = if matches!(kit.role, tv::RoleKind::Heir) {
            if body
                .iter()
                .any(|l| l.starts_with("  sealed in a tamper-evident bag:"))
            {
                Some(tv::CardModeView::Sealed)
            } else if let Some(line) = body.iter().find(|l| l.starts_with("  card: none (")) {
                Some(tv::CardModeView::Executor(
                    line.split_once("with executor ")
                        .unwrap()
                        .1
                        .strip_suffix(')')
                        .unwrap()
                        .into(),
                ))
            } else {
                Some(tv::CardModeView::Open)
            }
        } else {
            None
        };
        assert_eq!(kit.card_mode, mode);
        let notes: Vec<String> = kit
            .notes
            .iter()
            .map(|l| typed_stored_text(l.strip_prefix("    ").unwrap()))
            .collect();
        let headers: Vec<usize> = notes
            .iter()
            .enumerate()
            .filter(|(_, l)| l.starts_with("refuge ") && l.contains(" (shape "))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(kit.refuges.len(), headers.len());
        assert_eq!(kit.refuges, out.kits[0].refuges);
        for (ri, refuge) in kit.refuges.iter().enumerate() {
            let chunk = &notes[headers[ri]..*headers.get(ri + 1).unwrap_or(&notes.len())];
            let q = refuge
                .name
                .as_ref()
                .map(|n| format!(" \"{n}\""))
                .unwrap_or_default();
            let count = refuge.paths.len();
            assert_eq!(
                chunk[0],
                format!(
                    "refuge {}{q} (shape {}, id {}): {count} spending path{}",
                    refuge.shape,
                    refuge.shape,
                    refuge.display_id,
                    if count == 1 { "" } else { "s" }
                )
            );
            assert_eq!(refuge.shape, ri);
            assert!(!refuge.display_id.is_empty());
            let actual_paths: Vec<&str> = chunk
                .iter()
                .filter(|l| l.starts_with("  spending path ") && !l.contains(" of refuge "))
                .map(String::as_str)
                .collect();
            assert_eq!(actual_paths.len(), refuge.paths.len());
            for (pi, path) in refuge.paths.iter().enumerate() {
                assert_eq!(path.number, pi + 1);
                let seats: Vec<String> = path
                    .seats
                    .iter()
                    .map(|(i, holders)| {
                        format!(
                            "@{i} ({})",
                            if holders.is_empty() {
                                "no role lists it".into()
                            } else {
                                holders.join(" and ")
                            }
                        )
                    })
                    .collect();
                let who = match &path.who {
                    tv::Who::Alone => {
                        assert_eq!(path.quorum, 1);
                        assert_eq!(seats.len(), 1);
                        format!("{} alone", seats[0])
                    }
                    tv::Who::Together => {
                        assert_eq!(path.quorum, seats.len());
                        format!("{} together", typed_list(&seats))
                    }
                    tv::Who::AnyOf => format!("{} of {}", path.quorum, typed_list(&seats)),
                    tv::Who::RequiredWith { required, of } => {
                        assert_eq!(path.quorum, required.len() + of);
                        let required_names: Vec<String> = path
                            .seats
                            .iter()
                            .zip(&seats)
                            .filter(|((i, _), _)| required.contains(i))
                            .map(|(_, s)| s.clone())
                            .collect();
                        let other_names: Vec<String> = path
                            .seats
                            .iter()
                            .zip(&seats)
                            .filter(|((i, _), _)| !required.contains(i))
                            .map(|(_, s)| s.clone())
                            .collect();
                        assert_eq!(required_names.len(), required.len());
                        format!(
                            "{} with {of} of {}",
                            typed_list(&required_names),
                            typed_list(&other_names)
                        )
                    }
                    tv::Who::AtLeast => format!(
                        "{}, at least {} of them as its script requires (the alone-spend table below gives who signs it with whom)",
                        typed_list(&seats),
                        path.quorum
                    ),
                };
                assert_eq!(
                    actual_paths[pi],
                    format!(
                        "  spending path {}: {who}, {}",
                        path.number,
                        typed_when(&path.opens)
                    )
                );
            }
            let seat_heading = chunk
                .iter()
                .position(|l| l == &format!("  who holds each key of refuge {}{q}:", refuge.shape))
                .unwrap();
            let alone_heading = chunk.iter().position(|l| l == &format!("  who can spend refuge {}{q} alone, counting every seed a person holds or can regrow from a plate they hold (epoch {}):", refuge.shape, refuge.epoch)).unwrap();
            // The report calls both executor forms "executor". A holder row
            // necessarily lists a seed/hot child, and must retain letters=true.
            // Cross-check its role against the corresponding declared kit too.
            for seat in &refuge.seats {
                if let Some((name, role)) = &seat.holder {
                    if let tv::RoleKind::Executor { letters } = role {
                        assert!(*letters, "an executor holder must list seed material");
                    }
                    assert!(out.kits.iter().any(|k| k.name == *name && k.role == *role));
                }
            }
            let seat_rows: Vec<String> = refuge
                .seats
                .iter()
                .map(|seat| {
                    let (person, role) = seat
                        .holder
                        .as_ref()
                        .map(|(p, r)| {
                            (
                                p.as_str(),
                                if *r == tv::RoleKind::Cosigner {
                                    "cosigner"
                                } else {
                                    typed_role_text(*r)
                                },
                            )
                        })
                        .unwrap_or(("(no role lists it)", "-"));
                    let named = |letter| {
                        seat.seed_fingerprint
                            .map(|fp| format!("{letter}#{fp}"))
                            .unwrap_or_else(|| format!("{letter}"))
                    };
                    let seed = match seat.seed {
                        tv::SeedForm::Own(letter) => format!("{} (own)", named(letter)),
                        tv::SeedForm::Root {
                            letter,
                            root,
                            index: Some(index),
                        } => format!(
                            "{} (grown from root {root}, index {})",
                            named(letter),
                            typed_int(index)
                        ),
                        tv::SeedForm::Root {
                            letter,
                            root,
                            index: None,
                        } => format!(
                            "{} (grown from root {root} on an earlier card)",
                            named(letter)
                        ),
                        tv::SeedForm::Hot { parent, len, index } => {
                            assert_eq!(seat.seed_fingerprint, None);
                            format!("hot (seed {parent}'s hot child {len}/{index})")
                        }
                    };
                    let paths = if seat.paths.is_empty() {
                        "none".into()
                    } else {
                        seat.paths
                            .iter()
                            .map(usize::to_string)
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    format!("    {person} | {role} | {seed} | @{} | {paths}", seat.seat)
                })
                .collect();
            assert_eq!(seat_rows, chunk[seat_heading + 2..alone_heading]);
            let alone_rows: Vec<String> = refuge
                .alone
                .iter()
                .map(|row| {
                    let cells = if row.cells.is_empty() {
                        "signs nothing".into()
                    } else {
                        assert_eq!(row.cells.len(), refuge.paths.len());
                        row.cells
                            .iter()
                            .zip(&refuge.paths)
                            .map(|(cell, path)| match cell {
                                tv::AloneCell::Alone => {
                                    format!("alone, {}", typed_when(&path.opens))
                                }
                                tv::AloneCell::With(names) => format!(
                                    "with {}, {}",
                                    typed_list(names),
                                    typed_when(&path.opens)
                                ),
                                tv::AloneCell::Never => "never".into(),
                            })
                            .collect::<Vec<_>>()
                            .join(" | ")
                    };
                    format!("    {} | {cells}", row.person)
                })
                .collect();
            let actual_alone: Vec<String> = chunk[alone_heading + 2..]
                .iter()
                .take_while(|l| l.starts_with("    "))
                .cloned()
                .collect();
            assert_eq!(alone_rows, actual_alone);
            let needs: Vec<String> = refuge.needs.iter().map(|need| {
                let letters = |ls: &[char]| { let v: Vec<String> = ls.iter().map(char::to_string).collect(); format!("seed{} {}", if v.len() == 1 { "" } else { "s" }, typed_list(&v)) };
                let mut parts = Vec::new();
                if !need.held.is_empty() { parts.push(format!("{} holds {}", need.person, letters(&need.held))); }
                for (root, ls) in &need.from_roots { parts.push(format!("{} holds root {root}'s plate, which regrows {}", need.person, letters(ls))); }
                format!("  spending path {} of refuge {}{q} needs {} keys, yet {} alone can spend it: {}", need.path, refuge.shape, need.keys, need.person, parts.join("; "))
            }).collect();
            let actual_needs: Vec<String> = chunk
                .iter()
                .filter(|l| l.starts_with("  spending path ") && l.contains(" of refuge "))
                // The typed view has no row for these lines.
                .filter(|l| !l.contains(" can be spent without "))
                .cloned()
                .collect();
            assert_eq!(needs, actual_needs);
            let warning = stderr.lines().find(|l| {
                l.starts_with(&format!("warning: refuge {}{q}", refuge.shape))
                    && (l.contains("has no seat of creator ")
                        || l.contains("can never spend it or take it back"))
            });
            match &refuge.creator {
                tv::CreatorVerdict::Holds => assert_eq!(warning, None),
                tv::CreatorVerdict::Never => assert!(
                    warning
                        .unwrap()
                        .contains("can never spend it or take it back")
                ),
                tv::CreatorVerdict::Regrow {
                    path,
                    letters_per_root,
                } => {
                    let line = warning.unwrap();
                    let printed_path: usize = line
                        .split_once("spending path ")
                        .unwrap()
                        .1
                        .split_whitespace()
                        .next()
                        .unwrap()
                        .parse()
                        .unwrap();
                    assert_eq!(*path, printed_path);
                    let pairs: Vec<(usize, String)> = line
                        .split("`mr child --network signet --letters ")
                        .skip(1)
                        .map(|part| {
                            let (letters, rest) = part.split_once(" MR1_CARD`").unwrap();
                            let root: usize = rest
                                .split_once("root ")
                                .unwrap()
                                .1
                                .split_once("'s plate")
                                .unwrap()
                                .0
                                .parse()
                                .unwrap();
                            (root, letters.into())
                        })
                        .collect();
                    assert_eq!(*letters_per_root, pairs);
                }
            }
        }
    }
}

#[test]
fn w14s2_typed_kitview_refuges() {
    on_stack(|| {
        let file = TypedShapes::new(TYPED_QMS);
        let (o, _) = typed_parity(|| typed_qmsf(&file), "");
        assert_eq!(o.outcome.code(), 0, "{}", o.outcome.stderr().as_str());
        assert_eq!(o.kits.len(), 2);
        assert_eq!(o.kits[0].role, tv::RoleKind::Creator);
        assert_eq!(o.kits[1].role, tv::RoleKind::Cosigner);
        for kit in &o.kits {
            assert_eq!(kit.refuges.len(), 2);
            assert_eq!(kit.refuges[0].shape, 0);
            assert_eq!(kit.refuges[0].name.as_deref(), Some("Family"));
            assert_eq!(kit.refuges[1].shape, 1);
            assert_eq!(kit.refuges[1].name.as_deref(), Some("Bob's"));
            assert_eq!(kit.refuges[0].epoch, 0);
            assert_eq!(kit.refuges[0].paths.len(), 2);
            assert_eq!(kit.refuges[1].paths.len(), 1);
            assert_eq!(
                kit.refuges[0].seats,
                vec![
                    tv::SeatView {
                        seat: 0,
                        holder: Some(("alice".into(), tv::RoleKind::Creator)),
                        seed: tv::SeedForm::Own('A'),
                        seed_fingerprint: None,
                        paths: vec![1]
                    },
                    tv::SeatView {
                        seat: 1,
                        holder: Some(("alice".into(), tv::RoleKind::Creator)),
                        seed: tv::SeedForm::Own('H'),
                        seed_fingerprint: None,
                        paths: vec![2]
                    },
                    tv::SeatView {
                        seat: 1,
                        holder: Some(("bob".into(), tv::RoleKind::Cosigner)),
                        seed: tv::SeedForm::Own('H'),
                        seed_fingerprint: None,
                        paths: vec![2]
                    },
                ]
            );
            assert_eq!(
                kit.refuges[1].seats,
                vec![
                    tv::SeatView {
                        seat: 1,
                        holder: Some(("alice".into(), tv::RoleKind::Creator)),
                        seed: tv::SeedForm::Own('H'),
                        seed_fingerprint: None,
                        paths: vec![1]
                    },
                    tv::SeatView {
                        seat: 1,
                        holder: Some(("bob".into(), tv::RoleKind::Cosigner)),
                        seed: tv::SeedForm::Own('H'),
                        seed_fingerprint: None,
                        paths: vec![1]
                    },
                ]
            );
            for refuge in &kit.refuges {
                assert!(!refuge.display_id.is_empty());
                for (i, path) in refuge.paths.iter().enumerate() {
                    assert_eq!(path.number, i + 1);
                    assert_eq!(path.quorum, 1);
                    assert_eq!(path.who, tv::Who::Alone);
                }
            }
            assert_eq!(
                kit.refuges[0].paths[0].seats,
                vec![(0, vec!["alice".into()])]
            );
            assert_eq!(
                kit.refuges[0].paths[1].seats,
                vec![(1, vec!["alice".into(), "bob".into()])]
            );
            assert_eq!(
                kit.refuges[1].paths[0].seats,
                vec![(1, vec!["alice".into(), "bob".into()])]
            );
        }
        typed_public_strings(&o);
    });
}

#[test]
fn w14s2_typed_alone_spend() {
    on_stack(|| {
        let (q, _) = typed_parity(typed_qoh, "");
        for kit in &q.kits {
            assert_eq!(
                kit.refuges[0].alone,
                vec![
                    tv::AloneRow {
                        person: "alice".into(),
                        cells: vec![tv::AloneCell::Alone, tv::AloneCell::Never]
                    },
                    tv::AloneRow {
                        person: "bob".into(),
                        cells: vec![tv::AloneCell::Never, tv::AloneCell::Alone]
                    },
                ]
            );
        }
        let (x, _) = typed_parity(
            || {
                typed_x(&[
                    "alice=creator:A",
                    "bob=cosigner:H",
                    "carol=heir:I",
                    "dave=helper",
                ])
            },
            "",
        );
        assert_eq!(x.outcome.code(), 0, "{}", x.outcome.stderr().as_str());
        for kit in &x.kits {
            assert_eq!(
                kit.refuges[0].alone,
                vec![
                    tv::AloneRow {
                        person: "alice".into(),
                        cells: vec![tv::AloneCell::With(vec!["bob".into()])]
                    },
                    tv::AloneRow {
                        person: "bob".into(),
                        cells: vec![tv::AloneCell::With(vec!["alice".into()])]
                    },
                    tv::AloneRow {
                        person: "carol".into(),
                        cells: vec![tv::AloneCell::With(vec!["alice".into()])]
                    },
                    tv::AloneRow {
                        person: "dave".into(),
                        cells: vec![]
                    },
                ]
            );
        }
        let (plain, _) = typed_parity(
            || typed_x(&["alice=creator:A", "bob=cosigner:H", "carol=heir:I"]),
            "",
        );
        assert_eq!(plain.outcome.code(), 0);
        for kit in &plain.kits {
            assert_eq!(kit.refuges[0].alone, x.kits[0].refuges[0].alone[..3]);
            assert!(kit.refuges[0].needs.is_empty());
        }
        let (ts, _) = typed_parity(
            || typed_x(&["alice=creator:A", "bob=heir:H", "bob=cosigner:I"]),
            "",
        );
        assert_eq!(ts.outcome.code(), 0, "{}", ts.outcome.stderr().as_str());
        for kit in &ts.kits {
            assert_eq!(
                kit.refuges[0].alone[1],
                tv::AloneRow {
                    person: "bob".into(),
                    cells: vec![tv::AloneCell::Alone]
                }
            );
            assert_eq!(
                kit.refuges[0].needs,
                vec![tv::NeedsLine {
                    path: 1,
                    keys: 2,
                    person: "bob".into(),
                    held: vec!['H', 'I'],
                    from_roots: vec![]
                }]
            );
        }
    });
}

#[test]
fn w14s2_typed_creator_verdict() {
    on_stack(|| {
        let (x, _) = typed_parity(
            || typed_x(&["alice=creator:A", "bob=cosigner:H", "carol=heir:I"]),
            "",
        );
        assert_eq!(x.outcome.code(), 0);
        assert!(
            x.kits
                .iter()
                .all(|k| k.refuges[0].creator == tv::CreatorVerdict::Holds)
        );
        let file = TypedShapes::new(TYPED_QMS);
        let (q, _) = typed_parity(|| typed_qmsf(&file), "");
        assert_eq!(q.outcome.code(), 0);
        for kit in &q.kits {
            assert_eq!(kit.refuges[0].creator, tv::CreatorVerdict::Holds);
            assert_eq!(kit.refuges[1].creator, tv::CreatorVerdict::Holds);
        }
        let rg2 = TypedShapes::new(TYPED_RG2);
        for (name, shape, expected) in [
            (
                "RG1",
                0,
                tv::CreatorVerdict::Regrow {
                    path: 1,
                    letters_per_root: vec![(1, "B".into())],
                },
            ),
            (
                "RG2",
                2,
                tv::CreatorVerdict::Regrow {
                    path: 1,
                    letters_per_root: vec![(1, "H".into()), (2, "F".into())],
                },
            ),
        ] {
            let (out, _) = typed_parity(|| typed_root(name, Some(&rg2)), &typed_root_input(name));
            assert_eq!(out.outcome.code(), 0, "{}", out.outcome.stderr().as_str());
            for kit in &out.kits {
                assert_eq!(kit.refuges[shape].creator, expected);
            }
        }
    });
}

#[test]
fn w14s2_typed_failure_kind() {
    on_stack(|| {
        for extra in [false, true] {
            let body = if extra {
                format!(
                    "{TYPED_QMS}\ntemplate wsh(and_v(v:pk(@1),after(1312560)))\nslots none\ndelta-blocks 52560\n"
                )
            } else {
                TYPED_QMS.into()
            };
            let file = TypedShapes::new(&body);
            let (o, io) = typed_parity(|| typed_qms(&file), "");
            let q = "refuge 1 \"Bob's\" has no seat of creator alice's, and no spending path of it has only seeds alice can regrow from a plate in alice's kit: once it is funded, alice can never spend it or take it back";
            let q2 = "refuge 2 has no seat of creator alice's, and no spending path of it has only seeds alice can regrow from a plate in alice's kit: once it is funded, alice can never spend it or take it back";
            assert_eq!(o.outcome.code(), 0, "{}", o.outcome.stderr().as_str());
            assert_eq!(o.failure_kind, None);
            assert!(io.failures.is_empty());
            assert!(!o.kits.is_empty());
            let e = o.outcome.stderr().as_str().to_owned();
            assert_eq!(
                e.lines().filter(|l| *l == format!("warning: {q}")).count(),
                1
            );
            assert_eq!(
                e.lines().filter(|l| *l == format!("warning: {q2}")).count(),
                usize::from(extra)
            );
            assert!(!e.contains("why: there is no legitimate use"), "{e}");
            let (accepted, accepted_io) = typed_parity(|| typed_qmsf(&file), "");
            assert_eq!(
                accepted.outcome.code(),
                0,
                "{}",
                accepted.outcome.stderr().as_str()
            );
            assert_eq!(accepted.failure_kind, None);
            assert!(accepted_io.failures.is_empty());
        }
    });
}

#[test]
fn w14s2_typed_band() {
    on_stack(|| {
        let (o, _) = typed_parity(typed_qoh, "");
        assert_eq!(o.outcome.code(), 0);
        for kit in &o.kits {
            assert!(kit.refuges[0].paths[0].opens.is_empty());
            assert_eq!(
                kit.refuges[0].paths[1].opens,
                vec![tv::Opens::Band {
                    block: 1_260_000,
                    early: "2031-12-30".into(),
                    late: "2032-07-16".into()
                }]
            );
        }
    });
}

#[test]
fn w14s2_typed_matches_print() {
    on_stack(|| {
        struct Case<'a> {
            name: &'static str,
            make: Box<dyn Fn() -> CreateRequest + 'a>,
            input: &'a str,
            code: u8,
            failure: Option<tv::FailureKind>,
        }
        let qms = TypedShapes::new(TYPED_QMS);
        let long = TypedShapes::new(&TYPED_QMS.replacen(
            "name Family",
            &format!("name {}", "x".repeat(41)),
            1,
        ));
        let rg2 = TypedShapes::new(TYPED_RG2);
        let ra = TypedShapes::new("template wsh(multi(2,@0,@2))\nslots none\n");
        let rn_input = typed_root_input("RN");
        let rg1_input = typed_root_input("RG1");
        let rg2_input = typed_root_input("RG2");
        let baseline = api::create(
            typed_root("RN", None),
            Network::Signet,
            &mut ScriptedIo::new(&rn_input),
        );
        assert_eq!(baseline.code(), 0, "{}", baseline.stderr().as_str());
        let base = baseline.result.unwrap().1.unwrap();
        let x_roles = ["alice=creator:A", "bob=cosigner:H", "carol=heir:I"];
        let cases = vec![
            Case {
                name: "X",
                make: Box::new(|| typed_x(&x_roles)),
                input: "",
                code: 0,
                failure: None,
            },
            Case {
                name: "X-helper",
                make: Box::new(|| {
                    typed_x(&[
                        "alice=creator:A",
                        "bob=cosigner:H",
                        "carol=heir:I",
                        "dave=helper",
                    ])
                }),
                input: "",
                code: 0,
                failure: None,
            },
            Case {
                name: "X-boss",
                make: Box::new(|| typed_x(&["alice=creator:A", "bob=cosigner:H", "carol=boss:I"])),
                input: "",
                code: 2,
                failure: None,
            },
            Case {
                name: "QOH",
                make: Box::new(typed_qoh),
                input: "",
                code: 0,
                failure: None,
            },
            Case {
                name: "QT",
                make: Box::new(typed_qt),
                input: "",
                code: 0,
                failure: None,
            },
            Case {
                name: "QMS",
                make: Box::new(|| typed_qms(&qms)),
                input: "",
                code: 0,
                failure: None,
            },
            Case {
                name: "QMSF",
                make: Box::new(|| typed_qmsf(&qms)),
                input: "",
                code: 0,
                failure: None,
            },
            Case {
                name: "QMS-long",
                make: Box::new(|| typed_qms(&long)),
                input: "",
                code: 2,
                failure: Some(tv::FailureKind::ShapesLine { line: 1, block: 0 }),
            },
            Case {
                name: "TS",
                make: Box::new(|| typed_x(&["alice=creator:A", "bob=heir:H", "bob=cosigner:I"])),
                input: "",
                code: 0,
                failure: None,
            },
            Case {
                name: "TS-open",
                make: Box::new(|| {
                    let mut r = typed_x(&["alice=creator:A", "bob=heir:H", "bob=cosigner:I"]);
                    r.heir_card = s(&["bob=open"]);
                    r
                }),
                input: "",
                code: 0,
                failure: None,
            },
            Case {
                name: "RN",
                make: Box::new(|| typed_root("RN", None)),
                input: &rn_input,
                code: 0,
                failure: None,
            },
            Case {
                name: "RA",
                make: Box::new(|| typed_ra(&base, &ra)),
                input: "",
                code: 0,
                failure: None,
            },
            Case {
                name: "RG1",
                make: Box::new(|| typed_root("RG1", None)),
                input: &rg1_input,
                code: 0,
                failure: None,
            },
            Case {
                name: "RG2",
                make: Box::new(|| typed_root("RG2", Some(&rg2))),
                input: &rg2_input,
                code: 0,
                failure: None,
            },
            Case {
                name: "QGFH",
                make: Box::new(typed_qgfh),
                input: "",
                code: 0,
                failure: None,
            },
            Case {
                name: "HC",
                make: Box::new(typed_hc),
                input: "Alice's phone\n",
                code: 0,
                failure: None,
            },
            Case {
                name: "XQ",
                make: Box::new(|| typed_x_shape(false)),
                input: "",
                code: 0,
                failure: None,
            },
            Case {
                name: "XG",
                make: Box::new(|| typed_x_shape(true)),
                input: "",
                code: 0,
                failure: None,
            },
            Case {
                name: "qualified",
                make: Box::new(|| typed_qualified(false)),
                input: "",
                code: 0,
                failure: None,
            },
        ];
        assert_eq!(cases.len(), 19);
        for case in cases {
            eprintln!("typed matrix: {}", case.name);
            let (out, _) = typed_parity(case.make, case.input);
            assert_eq!(
                out.outcome.code(),
                case.code,
                "{}: {}",
                case.name,
                out.outcome.stderr().as_str()
            );
            assert_eq!(out.failure_kind, case.failure, "{}", case.name);
            if case.code != 0 {
                assert!(out.kits.is_empty());
                assert!(out.other_plate_lines.is_empty());
                assert!(out.closing_checklist.is_empty());
                continue;
            }
            typed_public_strings(&out);
            let first = &out.kits[0].refuges[0];
            match case.name {
                "X" => assert_eq!(first.paths[0].who, tv::Who::AnyOf),
                "QT" => assert_eq!(
                    first.paths[1].opens,
                    vec![tv::Opens::TimeLock("2030-03-17".into())]
                ),
                "TS-open" => assert!(
                    out.kits
                        .iter()
                        .filter(|k| k.name == "bob" && k.role == tv::RoleKind::Heir)
                        .all(|k| k.card_mode == Some(tv::CardModeView::Open))
                ),
                "RN" => {
                    assert!(
                        first
                            .seats
                            .iter()
                            .any(|s| matches!(s.seed, tv::SeedForm::Root { index: Some(_), .. }))
                    );
                    assert!(matches!(
                        &first.paths[1].opens[..],
                        [tv::Opens::AfterEachDeposit(_)]
                    ));
                }
                "RA" => {
                    assert!(
                        first
                            .seats
                            .iter()
                            .any(|s| matches!(s.seed, tv::SeedForm::Root { index: None, .. }))
                    );
                    assert_eq!(first.paths[0].who, tv::Who::Together);
                }
                "RG1" => assert_eq!(out.kits[0].root_plates, vec![1]),
                "RG2" => assert!(
                    out.kits[0]
                        .refuges
                        .iter()
                        .any(|r| r.needs.iter().any(|n| !n.from_roots.is_empty()))
                ),
                "QGFH" => {
                    assert_eq!(
                        out.kits.iter().find(|k| k.name == "erin").unwrap().role,
                        tv::RoleKind::Executor { letters: true }
                    );
                    assert_eq!(
                        out.kits.iter().find(|k| k.name == "frank").unwrap().role,
                        tv::RoleKind::Executor { letters: false }
                    );
                    assert_eq!(
                        out.kits
                            .iter()
                            .find(|k| k.name == "dana")
                            .unwrap()
                            .card_mode,
                        Some(tv::CardModeView::Executor("frank".into()))
                    );
                }
                "HC" => assert!(first.seats.iter().any(|s| matches!(
                    s.seed,
                    tv::SeedForm::Hot {
                        parent: 'B',
                        len: 24,
                        ..
                    }
                ))),
                "XQ" => assert_eq!(
                    first.paths[0].who,
                    tv::Who::RequiredWith {
                        required: vec![0],
                        of: 2
                    }
                ),
                "XG" => assert_eq!(first.paths[0].who, tv::Who::AtLeast),
                "qualified" => {
                    let seeds: std::collections::BTreeSet<_> = first
                        .seats
                        .iter()
                        .map(|s| {
                            (
                                match s.seed {
                                    tv::SeedForm::Own(c) => c,
                                    _ => panic!("own seed"),
                                },
                                s.seed_fingerprint,
                            )
                        })
                        .collect();
                    assert_eq!(seeds.len(), 2);
                    assert!(seeds.contains(&('B', Some("00000000".parse().unwrap()))));
                    assert!(seeds.contains(&('B', Some("5d388376".parse().unwrap()))));
                }
                _ => {}
            }
        }
    });
}

#[test]
fn w14s2_typed_callback_order() {
    on_stack(|| {
        let (o, io) = typed_parity(typed_qoh, "");
        assert_eq!(o.outcome.code(), 0);
        assert_eq!(io.events, vec!["minted", "kits", "other", "closing"]);
        assert_eq!(io.kits, vec![o.kits.clone()]);
        assert_eq!(io.others, vec![o.other_plate_lines.clone()]);
        assert_eq!(io.closing, vec![o.closing_checklist.clone()]);
        typed_public_strings(&o);
        let (o, io) = typed_parity(
            || {
                let mut r = create_req();
                r.keys.keys.clear();
                r
            },
            "",
        );
        assert_eq!(o.outcome.code(), 2);
        assert!(
            o.outcome
                .stderr()
                .contains("create needs a key for every seat")
        );
        assert!(io.events.is_empty());
        assert!(
            o.kits.is_empty() && o.other_plate_lines.is_empty() && o.closing_checklist.is_empty()
        );
        assert_eq!(o.failure_kind, None);
        let (out, io) = typed_parity(
            || typed_x(&["alice=creator:A", "bob=cosigner:H", "carol=boss:I"]),
            "",
        );
        assert_eq!(out.outcome.code(), 2);
        assert_eq!(out.failure_kind, None);
        assert!(io.events.is_empty());
        assert!(
            out.kits.is_empty()
                && out.other_plate_lines.is_empty()
                && out.closing_checklist.is_empty()
        );
    });
}

/// The exit of a late-unlock run (errata E105): the late-unlock guardrail
/// refuses (8), the after-2140 limit has no override and is invalid (2).
fn late_code(kind: Option<&tv::FailureKind>) -> u8 {
    match kind {
        None => 0,
        Some(tv::FailureKind::LateUnlock { .. }) => 8,
        Some(_) => 2,
    }
}

#[test]
fn w14s2_typed_late_unlock() {
    on_stack(|| {
        for (height, accepted, expected) in [
            (2_035_417, false, None),
            (
                2_035_418,
                false,
                Some(tv::FailureKind::LateUnlock { shape: 0 }),
            ),
            (2_035_418, true, None),
            (7_294_904, true, None),
            (
                7_294_905,
                false,
                Some(tv::FailureKind::Past2140 { shape: 0 }),
            ),
            (
                7_294_905,
                true,
                Some(tv::FailureKind::Past2140 { shape: 0 }),
            ),
        ] {
            let (o, io) = typed_parity(
                || {
                    let mut r = typed_qoh();
                    r.template_preset = None;
                    r.template = Some(format!("wsh(or_d(pk(@0),and_v(v:pk(@1),after({height}))))"));
                    r.delta_blocks = Some(52_560);
                    r.accept_late_unlock = accepted;
                    r
                },
                "",
            );
            assert_eq!(
                o.outcome.code(),
                late_code(expected.as_ref()),
                "{}",
                o.outcome.stderr().as_str()
            );
            assert_eq!(o.failure_kind, expected);
            assert_eq!(io.failures, expected.into_iter().collect::<Vec<_>>());
        }
        for (first, second, accepted, expected) in [
            (
                1_260_000,
                2_035_418,
                false,
                Some(tv::FailureKind::LateUnlock { shape: 1 }),
            ),
            (1_260_000, 2_035_418, true, None),
            (
                1_260_000,
                7_294_905,
                false,
                Some(tv::FailureKind::Past2140 { shape: 1 }),
            ),
            (
                1_260_000,
                7_294_905,
                true,
                Some(tv::FailureKind::Past2140 { shape: 1 }),
            ),
            (
                2_035_418,
                7_294_905,
                false,
                Some(tv::FailureKind::LateUnlock { shape: 0 }),
            ),
            (
                2_035_418,
                7_294_905,
                true,
                Some(tv::FailureKind::Past2140 { shape: 1 }),
            ),
        ] {
            let file = TypedShapes::new(&[first, second].iter().map(|h| format!("template wsh(or_d(pk(@0),and_v(v:pk(@1),after({h}))))\nslots none\ndelta-blocks 52560\n")).collect::<Vec<_>>().join("\n"));
            let (out, io) = typed_parity(
                || {
                    let mut r = typed_qoh();
                    r.template_preset = None;
                    r.preset = None;
                    r.shapes = Some(file.0.clone());
                    r.accept_late_unlock = accepted;
                    r
                },
                "",
            );
            assert_eq!(
                out.outcome.code(),
                late_code(expected.as_ref()),
                "{}",
                out.outcome.stderr().as_str()
            );
            assert_eq!(out.failure_kind, expected);
            assert_eq!(io.failures, expected.into_iter().collect::<Vec<_>>());
        }
        // Preserve the existing guard order: small-delta precedes the soft
        // tier, while the hard tier precedes small-delta on the same shape.
        for (height, expected) in [
            (2_035_418, None),
            (7_294_905, Some(tv::FailureKind::Past2140 { shape: 0 })),
        ] {
            let (out, io) = typed_parity(
                || {
                    let mut r = typed_qoh();
                    r.template_preset = None;
                    r.template = Some(format!("wsh(or_d(pk(@0),and_v(v:pk(@1),after({height}))))"));
                    r.delta_blocks = Some(1);
                    r
                },
                "",
            );
            assert_eq!(out.outcome.code(), expected.as_ref().map_or(8, |_| 2));
            assert_eq!(out.failure_kind, expected);
            assert_eq!(
                io.failures,
                expected.clone().into_iter().collect::<Vec<_>>()
            );
            if expected.is_none() {
                assert!(out.outcome.stderr().contains("override: --small-delta"));
            }
        }
    });
}

#[test]
fn w14s2_typed_shapes_errors() {
    on_stack(|| {
        for (body, line, block) in [
            (
                format!("name {}\ntemplate wsh(pk(@0))\n", "x".repeat(41)),
                1,
                0,
            ),
            ("name  Leading\ntemplate wsh(pk(@0))\n".into(), 1, 0),
            ("name Trailing \ntemplate wsh(pk(@0))\n".into(), 1, 0),
            ("name Control\tName\ntemplate wsh(pk(@0))\n".into(), 1, 0),
            ("name One\ntemplate wsh(pk(@0))\nslots none\n\nname One\ntemplate wsh(pk(@1))\nslots none\n".into(), 5, 1),
            ("name One\nname Two\ntemplate wsh(pk(@0))\n".into(), 2, 0),
            (
                format!(
                    "# heading\r\n\r\nname {}\r\ntemplate wsh(pk(@0))\r\n",
                    "x".repeat(41)
                ),
                3,
                0,
            ),
            (
                "template wsh(pk(@0))\nslots none\n\n# later\nname One\nslots none\nname Two\ntemplate wsh(pk(@1))\n"
                    .into(),
                7,
                1,
            ),
        ] {
            let file = TypedShapes::new(&body);
            let (o, io) = typed_parity(|| typed_qms(&file), "");
            let kind = tv::FailureKind::ShapesLine { line, block };
            assert_eq!(o.outcome.code(), 2);
            assert_eq!(o.failure_kind, Some(kind.clone()));
            assert_eq!(io.failures, vec![kind]);
            assert!(o.kits.is_empty());
        }
        // Other shape-file errors have no kind; `fixed` is no block key now.
        for text in [
            "unknown option\ntemplate wsh(pk(@0))\n",
            "fixed\ntemplate wsh(pk(@0))\n",
        ] {
            let file = TypedShapes::new(text);
            let (o, io) = typed_parity(|| typed_qms(&file), "");
            assert_eq!(o.outcome.code(), 2);
            assert_eq!(o.failure_kind, None);
            assert!(io.failures.is_empty());
        }
    });
}

#[test]
fn w14s2_typed_stdout_fields() {
    on_stack(|| {
        let (o, _) = typed_parity(
            || typed_x(&["alice=creator:A", "bob=heir:H", "bob=cosigner:I"]),
            "",
        );
        assert_eq!(o.outcome.code(), 0);
        typed_public_strings(&o);
        assert_eq!(o.kits.iter().filter(|k| k.name == "bob").count(), 2);
        assert_ne!(o.kits[1].plate_lines, o.kits[2].plate_lines);
        let (o, _) = typed_parity(|| typed_qualified(true), "");
        assert_eq!(o.outcome.code(), 0, "{}", o.outcome.stderr().as_str());
        typed_public_strings(&o);
        assert_eq!(o.kits[0].ms1_plates, vec!['B', 'B']);
        let (hidden, _) = typed_parity(
            || {
                let mut r = typed_x(&["alice=creator:A", "bob=cosigner:H", "carol=heir:I"]);
                let seed = mr_codec::seeds::Seed::from_entropy(
                    mr_codec::seeds::SeedLanguage::Spanish,
                    &[0; 32],
                    "",
                )
                .unwrap();
                r.keys.keys[0] = typed_record(&seed, 0);
                r.seeds.seeds[0] = seed.words_text().to_string();
                r.seeds.seed_language = vec![(1, mr_codec::seeds::SeedLanguage::Spanish)];
                r.seeds.accept_seed_language = vec![1];
                r
            },
            "",
        );
        assert_eq!(
            hidden.outcome.code(),
            0,
            "{}",
            hidden.outcome.stderr().as_str()
        );
        let language = hidden
            .closing_items
            .iter()
            .filter(|i| i.source == tv::ChecklistSource::SeedLanguageConsent)
            .collect::<Vec<_>>();
        assert_eq!(language.len(), 1);
        assert!(
            language[0]
                .text
                .contains("some signers take English words only")
        );
        typed_public_strings(&hidden);
        let placeholder = "    (a letter line naming a seed's word 1: printed on stderr)";
        assert!(
            hidden
                .kits
                .iter()
                .any(|k| k.notes.iter().any(|l| l == placeholder))
        );
        let word = mr_codec::seeds::Seed::from_entropy(
            mr_codec::seeds::SeedLanguage::Spanish,
            &[0; 32],
            "",
        )
        .unwrap()
        .words_text()
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned();
        assert!(hidden.outcome.stderr().contains(&word));
        assert!(!format!("{:?}", hidden.kits).contains(&word));
        let (renumbered, _) = typed_parity(
            || {
                let mut r = typed_x(&["alice=creator:A", "bob=cosigner:H", "carol=heir:I"]);
                r.template = Some("wsh(multi(2,@2,@0,@1))".into());
                // Records are addressed by typed seat, but convention paths use
                // the resulting stored seat. Supply the real keys for that mapping.
                r.keys.keys = [(0, 1, 0x00), (1, 2, 0x7f), (2, 0, 0x80)]
                    .into_iter()
                    .map(|(typed, stored, byte)| {
                        let seed = mr_codec::seeds::Seed::from_entropy(
                            mr_codec::seeds::SeedLanguage::English,
                            &[byte; 32],
                            "",
                        )
                        .unwrap();
                        typed_record(&seed, stored).replacen(
                            &format!("@{stored}="),
                            &format!("@{typed}="),
                            1,
                        )
                    })
                    .collect();
                r
            },
            "",
        );
        assert_eq!(
            renumbered.outcome.code(),
            0,
            "{}",
            renumbered.outcome.stderr().as_str()
        );
        assert!(renumbered.outcome.stdout().contains("(typed @2)"));
        assert!(
            renumbered
                .kits
                .iter()
                .any(|k| k.notes.iter().any(|l| l.contains("(typed @2)")))
        );
        typed_public_strings(&renumbered);
        let (hot, _) = typed_parity(
            || {
                let mut r = typed_hc();
                r.role = s(&["alice=creator:B,hot", "bob=heir:P"]);
                r
            },
            "Alice's phone\n",
        );
        assert_eq!(hot.outcome.code(), 0);
        let checks = hot
            .closing_items
            .iter()
            .filter(|i| i.source == tv::ChecklistSource::HotCheck)
            .collect::<Vec<_>>();
        assert_eq!(checks.len(), 1);
        assert!(
            checks[0]
                .text
                .starts_with("before the first deposit to the cheap hot wallet")
        );
        typed_public_strings(&hot);
        // HC itself keeps the parent plate. Listing hot as well exercises
        // an actual child plate, whose engraved letter differs from B.
        assert_eq!(hot.kits[0].ms1_plates.len(), 2);
        assert!(hot.kits[0].ms1_plates.iter().any(|l| *l != 'B'));
    });
}

const REC0: &str = "@0=[9a6a2580/270028h/1h/0h]tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ";
const REC1: &str = "@1=[5d388376/270028h/1h/1h]tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn";
const CARD: &str = "mr1ppgpq30xqqzpgyy0l27ejqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmk8ftvxvvlyll7l";

/// The card `create_req()` makes since W-14 stage 2 (a preset run without
/// `--delta-blocks` makes a card of Δ 52,560, tag d); `CARD`, the card the
/// other requests read, is the one made at Δ 65,536.
const CREATED_CARD: &str =
    "mr1ppgpq30yd2rzsggl74anyqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmkg9yptw4vm6mac";
const PLATE0: &str = "mk1ppftf6pqpjdx5fvqlcpue0vssqygrqyqsqygpqyqsqyqgdv8eutaeecz7qknq3hrhwuhnmh73lskjz9v2ghy7sunj7vf7rlrrece3ewtw3r0 mk1ppftf6ppqnymu87dk285xpcr597g4eyzh29tyvrw9ejqgqhkrlw43s0dmzrjhavp078mwhgwft5545atav44dek2qrxugr48k";
const PLATE1: &str = "mk1ppys35pqp3wn3qmklcpue0vssqygrqyqsqygrqyqsqyqgdv8eucqhdw0x6u65620g08tmhcu86w4a6jz8xu7j2jq4ujh5zq5mwuqjcx7faql mk1ppys35ppc2shapn4vlvfgzszmv90fvh5r8gzfckx099fg9pwrdc7szuznkqum7msg7m4pgqsmv3jgg6wf52zy0s8apt506v4d";
const SC0: &str = "52f7710efc8c50c5:@0=sc:c0f3-5a95-fdc4-ec4b-442a-5ae6-1848-91e8";
const SC1: &str = "52f7710efc8c50c5:@1=sc:c6f0-01a3-fdf9-223b-2add-585d-e558-1757";
const DESC0: &str = "wsh(or_d(pk([9a6a2580/270028h/1h/0h]tpubDC2Q4xK4XH72JKVBAK3TByTBZaHs6VMAtazc5UGtnz8zz3RfFngGQx7NYUd1Tvu373KsA469TZntaq858s3xiL2VTps6cT78Z8GXaPXYXNR/0/*),and_v(v:pkh([5d388376/270028h/1h/1h]tpubDC2Q4xK4XH72K2DzzKR2Doj973o13cDUp8PDy7iJtmdnHkSERXiYW2SEAhJ3nT3znNqThDPrijiWgEa7G44FXYE5zEpGfuopv4ZYaJfRU4N/0/*),after(1260000))))#pgrskta0";

/// Runs `f` on a thread of `mr_codec::par::STACK_BYTES`, as section 2.5 asks.
fn on_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap()
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

/// PAR-1's request (`CreateRequest` has a `Drop`, so no `..Default::default()`).
fn create_req() -> CreateRequest {
    let mut a = CreateRequest::default();
    a.template_preset = Some("owner-heir".into());
    a.preset = Some("classic".into());
    a.height = Some(324_700);
    a.time = Some(1_790_985_704);
    a.keys = KeyRequest {
        keys: s(&[REC0, REC1]),
        ..Default::default()
    };
    a.role = s(&["owner=creator:B", "heir=heir:P"]);
    a.seat_map = Some("B,P".into());
    a.no_other_cards_on_these_paths = true;
    a
}

fn restore_keys() -> (KeyRequest, SeatCheckRequest) {
    (
        KeyRequest {
            keys: vec![format!("@0={PLATE0}"), format!("@1={PLATE1}")],
            ..Default::default()
        },
        SeatCheckRequest {
            seat_check: vec![
                seatcheck::parse(SC0).unwrap(),
                seatcheck::parse(SC1).unwrap(),
            ],
        },
    )
}

/// PAR-3's request.
fn export_req() -> ExportRequest {
    let (keys, seat_checks) = restore_keys();
    ExportRequest {
        card: s(&[CARD]),
        keys,
        seat_checks,
        height: Some(324_700),
        time: Some(1_790_985_704),
        ..Default::default()
    }
}

/// PAR-4's request.
fn address_req() -> AddressRequest {
    let (keys, seat_checks) = restore_keys();
    AddressRequest {
        card: s(&[CARD]),
        keys,
        seat_checks,
        epoch: 0,
        slot: 0,
        index: 0,
        tip: TipRequest {
            height: 324_700,
            time: 1_790_985_704,
            accept_tip: false,
        },
        ..Default::default()
    }
}

#[test]
fn api_scripted_ask_reads_one_line() {
    let mut io = ScriptedIo::new("Alice's phone\nrest\n");
    assert_eq!(
        io.ask("name:").unwrap().as_deref().map(String::as_str),
        Some("Alice's phone")
    );
    assert_eq!(io.stderr(), "name: \n");
    assert_eq!(
        io.ask("q:").unwrap().as_deref().map(String::as_str),
        Some("rest")
    );
    assert_eq!(io.ask("q2:").unwrap(), None);
    assert_eq!(io.stderr(), "name: \nq: \nq2: ");
}

#[test]
fn api_scripted_ask_until_empty() {
    let mut io = ScriptedIo::new("a b\nc\n\nnext\n");
    assert_eq!(
        io.ask_until_empty("root 1:")
            .unwrap()
            .as_deref()
            .map(String::as_str),
        Some("a b\nc\n")
    );
    assert_eq!(io.stderr(), "root 1: \n");
    assert_eq!(
        io.ask("x").unwrap().as_deref().map(String::as_str),
        Some("next")
    );
}

#[test]
fn api_scripted_ask_until_empty_at_end() {
    let mut io = ScriptedIo::new("");
    assert_eq!(io.ask_until_empty("r:").unwrap(), None);
    assert_eq!(io.stderr(), "r: \n");
}

#[test]
fn api_scripted_ask_secret_is_ask() {
    let mut io = ScriptedIo::new("pw\n");
    assert_eq!(
        io.ask_secret("p:").unwrap().as_deref().map(String::as_str),
        Some("pw")
    );
    assert_eq!(io.stderr(), "p: \n");
}

#[test]
fn api_scripted_heir_file_refused() {
    let mut io = ScriptedIo::new("");
    let e = io.heir_file_check(std::path::Path::new("x")).unwrap_err();
    assert_eq!((e.code, e.message.as_str()), (32, NO_HEIR_FILE));
    let e = io
        .heir_file_write(std::path::Path::new("x"), b"y")
        .unwrap_err();
    assert_eq!((e.code, e.message.as_str()), (32, NO_HEIR_FILE));
}

fn report() -> Report {
    let mut r = Report::default();
    r.take_seed_prints(Zeroizing::new(vec!["s".to_owned()]));
    r.notes.push("n".into());
    r.warnings.push("w".into());
    r.out.push("o".into());
    r.trailer.push("t".into());
    r
}

#[test]
fn api_report_printed_order() {
    let r = report();
    let p = r.printed();
    let texts: Vec<&str> = p.iter().map(|x| x.text.as_ref()).collect();
    assert_eq!(texts, ["s", "n", "warning: w", "o", "t"]);
    let streams: Vec<Stream> = p.iter().map(|x| x.stream).collect();
    assert_eq!(
        streams,
        [
            Stream::Stderr,
            Stream::Stderr,
            Stream::Stderr,
            Stream::Stdout,
            Stream::Stderr
        ]
    );
    let seed: Vec<bool> = p.iter().map(|x| x.seed_print).collect();
    assert_eq!(seed, [true, false, false, false, false]);
}

#[test]
fn api_outcome_renders_failure() {
    let o: Outcome<()> = Outcome {
        report: report(),
        result: Err(Failure::no("no")),
    };
    assert_eq!(o.stdout(), "o\n");
    assert_eq!(o.stderr().as_str(), "s\nn\nwarning: w\nt\nmr: no\n");
    assert_eq!(o.code(), 1);
}

#[test]
fn api_create_owner_heir() {
    let (code, v) = on_stack(|| {
        let o = api::create(create_req(), Network::Signet, &mut ScriptedIo::new(""));
        (o.code(), o.result.ok().and_then(|(_, v)| v))
    });
    assert_eq!(code, 0);
    assert_eq!(
        v,
        Some(MintedCard {
            strings: vec![CREATED_CARD.to_owned()],
            set_id: "eacef72a84913ab7".into(),
            digest: "56f815161d05da0a".into(),
        })
    );
}

#[test]
fn api_export_owner_heir() {
    let d = on_stack(|| {
        let o = api::export(export_req(), Network::Signet, &mut ScriptedIo::new(""));
        assert_eq!(o.code(), 0);
        o.result.unwrap().1
    });
    assert_eq!(d.len(), 34);
    assert_eq!(d.iter().filter(|x| !x.change).count(), 17);
    assert_eq!(d[0].descriptor, DESC0);
    assert_eq!(
        d[0].label,
        "member (0, 0) [card 0af3092e]: chain 0, change chain 1; @0 any time; @1 from height 1,260,000 (estimated between 2043-08-25 and 2045-06-04); shape 0 (id 41a87051)"
    );
    assert!(!d[0].change);
    assert_eq!(d[1].label, "");
    assert!(d[1].change);
}

#[test]
fn api_address_owner_heir() {
    let v = on_stack(|| {
        let o = api::address(address_req(), Network::Signet, &mut ScriptedIo::new(""));
        o.result.unwrap().1
    });
    assert_eq!(
        v.as_deref(),
        Some("tb1qpa9tgjmjwlauwrnny0c5g5am9xgxmcznk4pgyx5pav2gavml3tlstfsw2n")
    );
}

/// Spec section 18 item 8 (row `pp_rv_lib_entry_without_flag_names_passphrase`): a
/// `passphrase` entry with no `passphrase_flag` entry names `--passphrase`; with
/// one, the flag that gave it.
#[test]
fn pp_rv_lib_entry_without_flag_names_passphrase() {
    const A: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";
    const Z: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo vote";
    for (flags, want) in [
        (Vec::new(), "`--passphrase 3`: there is no seed 3 (2 given)"),
        (
            vec!["--passphrase-file"],
            "`--passphrase-file 3`: there is no seed 3 (2 given)",
        ),
    ] {
        let (code, msg) = on_stack(move || {
            let mut req = address_req();
            req.seeds.seeds = vec![format!("{A},{Z}")];
            req.passphrase = vec![Zeroizing::new("3=TREZOR".to_owned())];
            req.passphrase_flag = flags;
            let o = api::address(req, Network::Signet, &mut ScriptedIo::new(""));
            let msg = o.result.as_ref().err().map(|f| f.message.clone());
            (o.code(), msg)
        });
        assert_eq!(code, 2);
        assert_eq!(msg.as_deref(), Some(want));
    }
}

#[test]
fn api_export_heir_file_refused() {
    let (code, msg, out) = on_stack(|| {
        let req = ExportRequest {
            heir_file: Some("x".into()),
            ..export_req()
        };
        let o = api::export(req, Network::Signet, &mut ScriptedIo::new(""));
        let msg = o.result.as_ref().err().map(|f| f.message.clone());
        (o.code(), msg, o.stdout())
    });
    assert_eq!(code, 32);
    assert_eq!(msg.as_deref(), Some(NO_HEIR_FILE));
    assert_eq!(out, "");
}

#[test]
fn api_verify_digest_upper_case() {
    let (code, out) = on_stack(|| {
        let (keys, seat_checks) = restore_keys();
        let mut a = VerifyRequest::default();
        a.card = s(&[CARD]);
        a.keys = keys;
        a.seat_checks = seat_checks;
        a.digest = Some("0AF3092ECC3E776C".into());
        let o = api::verify(a, Network::Signet, &mut ScriptedIo::new(""));
        (o.code(), o.stdout())
    });
    assert_eq!(code, 0);
    assert_eq!(out.lines().last(), Some("verify: passed"));
}

#[test]
fn api_kit_views_shapes_file_lines_as_given() {
    // FIX xr create shapes item 3: `kit_views` notes print the re-mint
    // sheet's shapes file as given, as `print_kits` does.
    on_stack(|| {
        let text = "template wsh(or_d(pk(@1),and_v(v:pkh(@0),after(1260000))))\nslots none\ndelta-blocks 52560\n";
        let file = TypedShapes::new(text);
        let make = || {
            let mut r = typed_qoh();
            r.template_preset = None;
            r.preset = None;
            r.shapes = Some(file.0.clone());
            r.keys.keys = s(&[
                &TYPED_Q_K0.replacen("@0=", "@1=", 1),
                &TYPED_Q_K1.replacen("@1=", "@0=", 1),
            ]);
            r
        };
        let (o, _) = typed_parity(make, "");
        assert_eq!(o.outcome.code(), 0, "{}", o.outcome.stderr().as_str());
        let mut seen = 0;
        for kit in &o.kits {
            let Some(at) = kit
                .notes
                .iter()
                .position(|n| n.trim_start().starts_with("the shapes file, in full"))
            else {
                continue;
            };
            seen += 1;
            assert_eq!(
                kit.notes[at + 1].trim_start(),
                "template wsh(or_d(pk(@1),and_v(v:pkh(@0),after(1260000))))",
                "{:?}",
                kit.notes
            );
        }
        assert!(seen > 0, "no kit prints the re-mint sheet's shapes file");
    });
}
