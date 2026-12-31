//! Parity of the library API with `mr` (design/SPEC_mr_codec_api.md section
//! 8.2, PAR-1 to PAR-9): the same inputs give the same exit code and the same
//! stdout and stderr bytes. Signet test wallets bacon and zebra only.

use mr_codec::api::{
    self, AddressRequest, CreateRequest, ExportRequest, GuardRequest, KeyRequest, MemberRequest,
    MintedCard, Network, Outcome, RegistrationPolicy, ScriptedIo, SeatCheckRequest, TipRequest,
    VerifyRequest,
};
use mr_codec::seatcheck;

const REC0: &str = "@0=[9a6a2580/270028h/1h/0h]tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ";
const REC1: &str = "@1=[5d388376/270028h/1h/1h]tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn";
const CARD: &str = "mr1ppgpq30xqqzpgyy0l27ejqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmk8ftvxvvlyll7l";

/// The card `create_owner_heir()` makes since W-14 stage 2 (a preset run
/// without `--delta-blocks` makes a card of Δ 52,560, tag d); `CARD`, the
/// card the export requests read, is the one made at Δ 65,536.
const CREATED_CARD: &str =
    "mr1ppgpq30yd2rzsggl74anyqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmkg9yptw4vm6mac";
const PLATE0: &str = "mk1ppftf6pqpjdx5fvqlcpue0vssqygrqyqsqygpqyqsqyqgdv8eutaeecz7qknq3hrhwuhnmh73lskjz9v2ghy7sunj7vf7rlrrece3ewtw3r0 mk1ppftf6ppqnymu87dk285xpcr597g4eyzh29tyvrw9ejqgqhkrlw43s0dmzrjhavp078mwhgwft5545atav44dek2qrxugr48k";
const PLATE1: &str = "mk1ppys35pqp3wn3qmklcpue0vssqygrqyqsqygrqyqsqyqgdv8eucqhdw0x6u65620g08tmhcu86w4a6jz8xu7j2jq4ujh5zq5mwuqjcx7faql mk1ppys35ppc2shapn4vlvfgzszmv90fvh5r8gzfckx099fg9pwrdc7szuznkqum7msg7m4pgqsmv3jgg6wf52zy0s8apt506v4d";
const SC0: &str = "52f7710efc8c50c5:@0=sc:c0f3-5a95-fdc4-ec4b-442a-5ae6-1848-91e8";
const SC1: &str = "52f7710efc8c50c5:@1=sc:c6f0-01a3-fdf9-223b-2add-585d-e558-1757";
const ADDR: &str = "tb1qpa9tgjmjwlauwrnny0c5g5am9xgxmcznk4pgyx5pav2gavml3tlstfsw2n";
const DESC0: &str = "wsh(or_d(pk([9a6a2580/270028h/1h/0h]tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ/0/*),and_v(v:pkh([5d388376/270028h/1h/1h]tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn/0/*),after(1260000))))#fzpap682";

fn words(w: &str) -> String {
    vec![w; 24].join(" ")
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

fn plates() -> Vec<String> {
    vec![format!("@0={PLATE0}"), format!("@1={PLATE1}")]
}

fn checks() -> SeatCheckRequest {
    SeatCheckRequest {
        seat_check: vec![
            seatcheck::parse(SC0).unwrap(),
            seatcheck::parse(SC1).unwrap(),
        ],
    }
}

/// `mr` with `argv` and `stdin`: its exit code, stdout, stderr.
fn mr(argv: &[String], stdin: Option<&str>) -> (u8, String, String) {
    // `--seeds` values go to stdin, as `mr` takes them (errata E92); the
    // prompt's line is left out of stderr (the library call prints none).
    let o = crate::seeds_stdin::run(argv, stdin.unwrap_or(""));
    (
        o.status.code().unwrap() as u8,
        String::from_utf8(o.stdout).unwrap(),
        String::from_utf8(o.stderr).unwrap(),
    )
}

/// Runs `call` on a thread of `STACK_BYTES` with `ScriptedIo::new(stdin)`, runs
/// `mr` with `argv` and the same stdin, asserts parity, and gives the outcome
/// and `mr`'s stderr.
fn parity<T: Send + 'static>(
    argv: &[String],
    stdin: Option<&str>,
    call: impl FnOnce(&mut ScriptedIo) -> Outcome<T> + Send + 'static,
) -> (Outcome<T>, String) {
    let text = stdin.unwrap_or("").to_owned();
    let (o, said) = std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || {
            let mut io = ScriptedIo::new(&text);
            let o = call(&mut io);
            (o, io.stderr().to_owned())
        })
        .unwrap()
        .join()
        .unwrap();
    let (code, out, err) = mr(argv, stdin);
    assert_eq!(code, o.code(), "exit code");
    assert_eq!(
        crate::m11_common::without_commit(&out),
        o.stdout(),
        "stdout"
    );
    // FIX stdio contract D1: `mr` ran off a terminal, so it prints no
    // question label; the scripted terminal's own echo of the questions
    // (each a line ending in a space) is taken out of `said`.
    let said: String = said
        .split_inclusive('\n')
        .filter(|l| !l.ends_with(" \n"))
        .collect();
    assert_eq!(err, format!("{said}{}", o.stderr().as_str()), "stderr");
    (o, err)
}

fn argv(v: &[&str]) -> Vec<String> {
    s(v)
}

const TIP: [&str; 4] = ["--height", "324700", "--time", "1790985704"];

fn create_owner_heir() -> CreateRequest {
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

#[test]
fn plan_analysis_cli_parity() {
    use mr_codec::api::plan::*;
    let request = PlanRequest {
        id: PlanId(0),
        context: PlanInput::Declared(PlanContext::FirstCard),
        tip: PlanInput::Declared(PlanTip {
            id: PlanId(900),
            height: 324_700,
            median_time: 1_790_985_704,
        }),
        policy: PlanInput::Declared(PlanPolicy {
            room: None,
            horizon: None,
            min_lead_days: 30,
            accept_tip: false,
        }),
        refuges: vec![PlanRefuge {
            id: PlanId(1_000),
            name: PlanInput::Declared(None),
            template: PlanInput::Declared(PlanTemplate::Catalogue(PlanCatalogue::OwnerHeir)),
            slots: PlanInput::Declared(PlanSlots::None),
            axis: PlanInput::Declared(PlanAxis {
                delta_blocks: None,
                delta_seconds: None,
                anchor_height: None,
                anchor_time: None,
                epochs: false,
            }),
            own_wallet: PlanInput::Declared(vec![]),
        }],
        seats: PlanInput::Declared(vec![
            PlanSeat {
                id: PlanId(100),
                typed: 0,
                group: PlanInput::Declared(PlanId(200)),
            },
            PlanSeat {
                id: PlanId(101),
                typed: 1,
                group: PlanInput::Declared(PlanId(201)),
            },
        ]),
        groups: PlanInput::Declared(vec![
            PlanGroup {
                id: PlanId(200),
                letter: PlanInput::Declared(Some('B')),
                origin: PlanInput::Declared(PlanSeedOrigin::Independent),
            },
            PlanGroup {
                id: PlanId(201),
                letter: PlanInput::Declared(Some('P')),
                origin: PlanInput::Declared(PlanSeedOrigin::Independent),
            },
        ]),
        people: PlanInput::Declared(vec![
            PlanPerson {
                id: PlanId(300),
                name: "owner".into(),
            },
            PlanPerson {
                id: PlanId(301),
                name: "heir".into(),
            },
        ]),
        roles: PlanInput::Declared(vec![
            PlanRole {
                person: PlanId(300),
                kind: PlanRoleKind::Creator,
                held_groups: PlanInput::Declared(vec![PlanId(200)]),
            },
            PlanRole {
                person: PlanId(301),
                kind: PlanRoleKind::Heir,
                held_groups: PlanInput::Declared(vec![PlanId(201)]),
            },
        ]),
    };
    let plan = std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || api::analyze_create_plan(&request, Network::Signet))
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(
        plan.counts.paths,
        PlanFact::KnownUnderPlan(2),
        "assertion failed: supported public plan must expose two paths before actual create"
    );
    assert_eq!(
        plan.refuges[0].creator,
        PlanFact::KnownUnderPlan(PlanCreator::Holds)
    );
    let args = argv(&[
        "--network",
        "signet",
        "create",
        "--scheme",
        "owner-heir",
        "--preset",
        "none",
        "--height",
        "324700",
        "--time",
        "1790985704",
        "--keys",
        REC0,
        REC1,
        "--seat-map",
        "B,P",
        "--role",
        "owner=creator:B",
        "--role",
        "heir=heir:P",
        "--no-other-cards-on-these-paths",
    ]);
    let (code, stdout, stderr) = mr(&args, None);
    assert_eq!(code, 0, "actual CLI positive control: {stderr}");
    let (raw, raw_said, typed, typed_said) = std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(|| {
            let make = || {
                let mut r = create_owner_heir();
                r.preset = Some("none".into());
                r
            };
            let mut raw_io = ScriptedIo::new("");
            let raw = api::create(make(), Network::Signet, &mut raw_io);
            let mut typed_io = ScriptedIo::new("");
            let typed = api::create_typed(make(), Network::Signet, &mut typed_io);
            (
                raw,
                raw_io.stderr().to_owned(),
                typed,
                typed_io.stderr().to_owned(),
            )
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(raw.code(), 0);
    assert_eq!(typed.outcome.code(), 0);
    let stdout = crate::m11_common::without_commit(&stdout);
    assert_eq!(stdout, raw.stdout());
    assert_eq!(stdout, typed.outcome.stdout());
    assert_eq!(stderr, format!("{raw_said}{}", raw.stderr().as_str()));
    assert_eq!(
        stderr,
        format!("{typed_said}{}", typed.outcome.stderr().as_str())
    );
    assert_eq!(typed.kits.len(), 2);
    let PlanFact::KnownUnderPlan(paths) = &plan.refuges[0].paths else {
        panic!("assertion failed: complete plan paths unavailable");
    };
    assert_eq!(
        paths
            .iter()
            .map(|p| (&p.seats, p.quorum))
            .collect::<Vec<_>>(),
        vec![(&vec![PlanId(100)], 1), (&vec![PlanId(101)], 1)]
    );
    for kit in &typed.kits {
        assert_eq!(kit.refuges.len(), 1);
        assert_eq!(kit.refuges[0].paths.len(), 2);
        for (actual, planned) in kit.refuges[0].paths.iter().zip(paths) {
            assert_eq!(actual.number, planned.number);
            assert_eq!(actual.quorum, planned.quorum);
            assert_eq!(actual.who, planned.who);
            assert_eq!(actual.opens, planned.opens);
        }
        assert_eq!(kit.refuges[0], typed.kits[0].refuges[0]);
    }
}

#[test]
fn api_parity_create_owner_heir() {
    let mut v = argv(&[
        "--network",
        "signet",
        "create",
        "--scheme",
        "owner-heir",
        "--preset",
        "classic",
    ]);
    v.extend(argv(&TIP));
    v.extend(argv(&[
        "--keys",
        REC0,
        REC1,
        "--role",
        "owner=creator:B",
        "--role",
        "heir=heir:P",
        "--seat-map",
        "B,P",
        "--no-other-cards-on-these-paths",
    ]));
    let (o, _) = parity(&v, None, |io| {
        api::create(create_owner_heir(), Network::Signet, io)
    });
    assert_eq!(o.code(), 0);
    assert_eq!(
        o.result.unwrap().1,
        Some(MintedCard {
            strings: vec![CREATED_CARD.to_owned()],
            set_id: "eacef72a84913ab7".into(),
            digest: "56f815161d05da0a".into()
        })
    );
}

fn verify_card() -> VerifyRequest {
    let mut a = VerifyRequest::default();
    a.card = s(&[CARD]);
    a
}

#[test]
fn api_parity_verify_restore() {
    let mut v = argv(&["--network", "signet", "verify", CARD, "--keys"]);
    v.extend(plates());
    v.extend(argv(&["--seat-check", SC0, "--seat-check", SC1]));
    let (o, _) = parity(&v, None, |io| {
        let mut a = verify_card();
        a.keys = KeyRequest {
            keys: plates(),
            ..Default::default()
        };
        a.seat_checks = checks();
        api::verify(a, Network::Signet, io)
    });
    assert_eq!(o.code(), 0);
    assert_eq!(o.stdout().lines().last(), Some("verify: passed"));
}

fn export_restore() -> ExportRequest {
    ExportRequest {
        card: s(&[CARD]),
        keys: KeyRequest {
            keys: plates(),
            ..Default::default()
        },
        seat_checks: checks(),
        height: Some(324_700),
        time: Some(1_790_985_704),
        ..Default::default()
    }
}

#[test]
fn api_parity_export_restore() {
    let mut v = argv(&["--network", "signet", "export", CARD, "--keys"]);
    v.extend(plates());
    v.extend(argv(&["--seat-check", SC0, "--seat-check", SC1]));
    v.extend(argv(&TIP));
    let (o, _) = parity(&v, None, |io| {
        api::export(export_restore(), Network::Signet, io)
    });
    assert_eq!(o.code(), 0);
    let d = o.result.unwrap().1;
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
fn api_parity_address_restore() {
    let mut v = argv(&["--network", "signet", "address", CARD, "--keys"]);
    v.extend(plates());
    v.extend(argv(&[
        "--seat-check",
        SC0,
        "--seat-check",
        SC1,
        "--epoch",
        "0",
        "--slot",
        "0",
        "--index",
        "0",
    ]));
    v.extend(argv(&TIP));
    let (o, _) = parity(&v, None, |io| {
        let a = AddressRequest {
            card: s(&[CARD]),
            keys: KeyRequest {
                keys: plates(),
                ..Default::default()
            },
            seat_checks: checks(),
            tip: TipRequest {
                height: 324_700,
                time: 1_790_985_704,
                accept_tip: false,
            },
            ..Default::default()
        };
        api::address(a, Network::Signet, io)
    });
    assert_eq!(o.code(), 0);
    assert!(o.stdout().contains(&format!(
        "address (receive, index 0, shape 0 (id 41a87051)): {ADDR}\n"
    )));
    assert_eq!(o.result.unwrap().1.as_deref(), Some(ADDR));
}

#[test]
fn api_parity_create_hot_child() {
    let seeds = format!("{},{}", words("bacon"), words("zebra"));
    let mut v = argv(&["create", "--scheme", "owner-heir", "--network", "signet"]);
    v.extend(argv(&TIP));
    v.extend(argv(&[
        "--keys",
        REC1,
        "--preset",
        "none",
        "--no-other-cards-on-these-paths",
        "--role",
        "alice=creator:B",
        "--role",
        "bob=heir:P",
        "--hot",
        "@0",
        "--hot-child",
        "B:24",
        "--first-hot-child",
        "B",
        "--seeds",
        &seeds,
    ]));
    let (o, err) = parity(&v, Some("Alice's phone\n"), move |io| {
        let mut a = CreateRequest::default();
        a.template_preset = Some("owner-heir".into());
        a.height = Some(324_700);
        a.time = Some(1_790_985_704);
        a.keys = KeyRequest {
            keys: s(&[REC1]),
            ..Default::default()
        };
        a.preset = Some("none".into());
        a.no_other_cards_on_these_paths = true;
        a.role = s(&["alice=creator:B", "bob=heir:P"]);
        a.hot = Some("@0".into());
        a.hot_child = Some("B:24".into());
        a.first_hot_child = s(&["B"]);
        a.seeds.seeds = vec![seeds];
        api::create(a, Network::Signet, io)
    });
    assert_eq!(o.code(), 0);
    // `parity` asserted that `mr`'s stderr is `io.stderr()` less its question
    // lines, then `outcome.stderr()`: this pins `io.stderr()` as the prompt
    // alone, which `mr` does not print off a terminal (FIX stdio contract D1).
    assert_eq!(err, o.stderr().as_str());
    let m = o.result.unwrap().1.unwrap();
    assert_eq!(
        (m.set_id.as_str(), m.digest.as_str()),
        ("8cb7e9698b2658a4", "89994a842d7d0cc7")
    );
}

#[test]
fn api_parity_create_needs_keys() {
    let seeds = format!("{},{}", words("bacon"), words("zebra"));
    let mut v = argv(&[
        "--network",
        "signet",
        "create",
        "--scheme",
        "owner-heir",
        "--preset",
        "classic",
    ]);
    v.extend(argv(&TIP));
    v.extend(argv(&[
        "--seeds",
        &seeds,
        "--role",
        "owner=creator:B",
        "--role",
        "heir=heir:P",
        "--no-other-cards-on-these-paths",
    ]));
    let (o, err) = parity(&v, None, move |io| {
        let mut a = CreateRequest::default();
        a.template_preset = Some("owner-heir".into());
        a.preset = Some("classic".into());
        a.height = Some(324_700);
        a.time = Some(1_790_985_704);
        a.seeds.seeds = vec![seeds];
        a.role = s(&["owner=creator:B", "heir=heir:P"]);
        a.no_other_cards_on_these_paths = true;
        api::create(a, Network::Signet, io)
    });
    assert_eq!(o.code(), 2);
    assert!(
        err.lines()
            .last()
            .unwrap()
            .starts_with("mr: create needs a key for every seat: --keys @j=KEY")
    );
}

#[test]
fn api_parity_verify_against_empty() {
    let v = argv(&["--network", "signet", "verify", CARD, "--against", ""]);
    let (o, err) = parity(&v, None, |io| {
        let mut a = verify_card();
        a.against = Some(String::new());
        api::verify(a, Network::Signet, io)
    });
    assert_eq!(o.code(), 2);
    assert!(err.ends_with("mr: --against needs an md1 card\n"));
}

#[test]
fn api_parity_verify_plates_swapped() {
    let v = argv(&[
        "--network",
        "signet",
        "verify",
        CARD,
        "--keys",
        &format!("@0={PLATE1}"),
        &format!("@1={PLATE0}"),
    ]);
    let (o, err) = parity(&v, None, |io| {
        let mut a = verify_card();
        a.keys = KeyRequest {
            keys: vec![format!("@0={PLATE1}"), format!("@1={PLATE0}")],
            ..Default::default()
        };
        api::verify(a, Network::Signet, io)
    });
    assert_eq!(o.code(), 2);
    assert!(
        err.lines()
            .last()
            .unwrap()
            .starts_with("mr: `@0=`: plate 1 is at m/270028'/1'/1', not at seat @0's path")
    );
}

#[test]
fn api_parity_verify_wrong_digest() {
    let v = argv(&[
        "--network",
        "signet",
        "verify",
        CARD,
        "--digest",
        "0000000000000000",
    ]);
    let (o, err) = parity(&v, None, |io| {
        let mut a = verify_card();
        a.digest = Some("0000000000000000".into());
        api::verify(a, Network::Signet, io)
    });
    assert_eq!(o.code(), 1);
    assert!(err.ends_with("mr: the card digest is 0af3092ecc3e776c, not 0000000000000000: this is not that engraving\n"));
}

const GCARD: &str = "mr1ppgqs30yd2rzqqgl74anyqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmkjra00f9wjrukv";
const GSC0: &str = "d4b55973d663a7a1:@0=sc:8c9f-1fd4-c9cf-b12d-3f25-c97f-8c2e-fde1";
const GSC1: &str = "d4b55973d663a7a1:@1=sc:a63b-8905-6a60-0b1a-aad8-f6b0-3712-bd7f";
const V1_TEMPLATE: &str = "wsh(or_d(pk(@0/<0;1>/*),and_v(v:pkh(@1/<0;1>/*),after(1260000))))";
const V1_KEY0: &str = "[9a6a2580/270028'/1'/0']tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ";
const V1_KEY1: &str = "[5d388376/270028'/1'/1']tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn";

/// `mr member` on the GCARD Mint at `height`/`time`, `--min-lead 180`, `--as policy`.
fn member_policy_argv(height: &str, time: &str) -> Vec<String> {
    let mut v = argv(&["--network", "signet", "member", GCARD, "--keys"]);
    v.extend(plates());
    v.extend(argv(&[
        "--seat-check",
        GSC0,
        "--seat-check",
        GSC1,
        "--epoch",
        "0",
        "--slot",
        "0",
        "--height",
        height,
        "--time",
        time,
        "--min-lead",
        "180",
        "--as",
        "policy",
    ]));
    v
}

fn member_policy_r1(height: u32, time: u32) -> MemberRequest {
    MemberRequest {
        card: s(&[GCARD]),
        keys: KeyRequest {
            keys: plates(),
            ..Default::default()
        },
        seat_checks: SeatCheckRequest {
            seat_check: vec![
                seatcheck::parse(GSC0).unwrap(),
                seatcheck::parse(GSC1).unwrap(),
            ],
        },
        tip: TipRequest {
            height,
            time,
            accept_tip: false,
        },
        guards: GuardRequest {
            min_lead: 180,
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn api_parity_member_policy() {
    let v = member_policy_argv("324700", "1790985704");
    let (o, _) = parity(&v, None, |io| {
        api::member_policy(
            member_policy_r1(324_700, 1_790_985_704),
            Network::Signet,
            io,
        )
    });
    assert_eq!(o.code(), 0);
    assert_eq!(
        o.result.unwrap().1,
        Some(RegistrationPolicy {
            desc_template: V1_TEMPLATE.to_owned(),
            keys_info: s(&[V1_KEY0, V1_KEY1]),
        })
    );
}

#[test]
fn api_parity_member_policy_deadline_refused() {
    let v = member_policy_argv("1245000", "2343165704");
    let (o, _) = parity(&v, None, |io| {
        api::member_policy(
            member_policy_r1(1_245_000, 2_343_165_704),
            Network::Signet,
            io,
        )
    });
    assert_eq!(o.code(), 8);
    assert!(o.result.is_err());
}

/// `mr member --as policy` and `api::member_policy` on the fj3 `m_rvr` card
/// `m` at `--shape 1 --epoch 1 --slot 1`, with the consent flags `on` given
/// (to both): both refuse (exit 1), with equal stderr holding `needle`, and
/// the value is `None`. The consents in `on` are every other consent the
/// card's rows refuse on, so the one under test is the only one left false.
fn member_policy_fj3_refused(m: &crate::fj1_common::Made, on: &[&str], needle: &str) {
    let (h, t) = crate::m11_common::TIP;
    let mut v = argv(&["member"]);
    v.extend(m.strings.iter().cloned());
    v.extend(argv(&[
        "--network",
        "testnet",
        "--shape",
        "1",
        "--epoch",
        "1",
        "--slot",
        "1",
    ]));
    v.extend(argv(on));
    let seeds = [
        crate::fj1_common::words('B', 0),
        crate::fj1_common::words('C', 1),
        crate::fj1_common::words('F', 2),
    ];
    v.push("--seeds".to_owned());
    v.extend(seeds.iter().cloned());
    v.extend(argv(&[
        "--height",
        &h.to_string(),
        "--time",
        &t.to_string(),
        "--as",
        "policy",
    ]));
    let mut g = GuardRequest::default();
    for f in on {
        match *f {
            "--open-slot" => g.open_slot = true,
            "--accept-clamped" => g.accept_clamped = true,
            "--reorder-slot" => g.reorder_slot = true,
            "--lockup-slot" => g.lockup_slot = true,
            "--lockup-no-window" => g.lockup_no_window = true,
            "--accept-deadline" => g.accept_deadline = true,
            other => panic!("not a consent flag: {other}"),
        }
    }
    let card = m.strings.clone();
    let (o, err) = parity(&v, None, move |io| {
        let mut r = MemberRequest {
            card,
            epoch: 1,
            shape: Some(1),
            slot: 1,
            guards: g,
            ..Default::default()
        };
        r.tip = TipRequest {
            height: h as u32,
            time: t as u32,
            accept_tip: false,
        };
        r.seeds.seeds = seeds.to_vec();
        api::member_policy(r, Network::Testnet, io)
    });
    assert_eq!(o.code(), 8, "{err}");
    assert!(err.contains(needle), "{err}");
    assert!(o.result.is_err(), "the value is None on a refusal");
}

#[test]
fn api_parity_member_policy_refuses_open_slot() {
    let m = crate::fj3_common::m_rvr("keep open", "", &[]);
    member_policy_fj3_refused(
        &m,
        &["--accept-deadline"],
        "the @1 path opens within the short-delay threshold of the deposit",
    );
}

#[test]
fn api_parity_member_policy_refuses_accept_clamped() {
    let m = crate::fj3_common::m_rvr("keep shift:-30", "", &["--accept-deadline"]);
    member_policy_fj3_refused(
        &m,
        &["--open-slot", "--accept-deadline"],
        "the @1 path has a lock clamped at its minimum",
    );
}

#[test]
fn api_parity_member_policy_refuses_reorder_slot() {
    let m = crate::fj3_common::m_rvr("off keep", "", &["--reorder-slot", "--lockup-slot"]);
    member_policy_fj3_refused(
        &m,
        &["--lockup-slot"],
        "the row removes every path opening before the @1 path at slot 0",
    );
}

#[test]
fn api_parity_member_policy_refuses_lockup_slot() {
    let m = crate::fj3_common::m_rvr("off keep", "", &["--reorder-slot", "--lockup-slot"]);
    member_policy_fj3_refused(
        &m,
        &["--reorder-slot"],
        "the @1 path is estimated to open between",
    );
}

#[test]
fn api_parity_member_policy_refuses_lockup_no_window() {
    let m = crate::fj3_common::m_rvr(
        "add-deadline-height:0 keep",
        "",
        &["--lockup-slot", "--lockup-no-window", "--reorder-slot"],
    );
    member_policy_fj3_refused(
        &m,
        &["--lockup-slot", "--reorder-slot"],
        "does not open --min-lead before the @1 path for a deposit at the tip",
    );
}
