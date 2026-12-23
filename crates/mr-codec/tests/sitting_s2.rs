use mr_codec::sitting::{closing, payload, plan};
const PLAN_ROOT: &str = include_str!("../../mr-sitting/tests/fixtures/plan-root.txt");

fn plates(extra_from: &str, to: &str) -> String {
    let ms1 = mr_codec::root::entropy_plate_string(&[7u8; 32]).unwrap();
    format!("refugium-plates 1\nnetwork signet\n\nplate key C\ntitle SEED C\nms1 {ms1}\n")
        .replacen(extra_from, to, 1)
}
#[test]
fn probe_payload_green_base() {
    payload::parse(plates("zzzz", "").as_bytes()).expect("base parses");
}
#[test]
fn probe_payload_newer() {
    let e =
        payload::parse(plates("refugium-plates 1", "refugium-plates 2").as_bytes()).unwrap_err();
    assert!(e.to_string().contains("is newer than this release"), "{e}");
}
#[test]
fn probe_payload_root_2_31() {
    assert!(payload::parse(plates("plate key C", "plate root 2147483648").as_bytes()).is_err());
}
#[test]
fn probe_payload_key_q() {
    assert!(payload::parse(plates("plate key C", "plate key Q").as_bytes()).is_err());
}
#[test]
fn probe_payload_ms1_prefix() {
    assert!(payload::parse(plates("ms1 ms1", "ms1 xyz1").as_bytes()).is_err());
}
#[test]
fn probe_closing_newer() {
    let e = closing::parse_i8(b"refugium-closing-in 2\n").unwrap_err();
    assert!(e.to_string().contains("is newer than this release"), "{e}");
}
const PLAN_FULL: &str = include_str!("../../mr-sitting/tests/fixtures/plan-full.txt");
#[test]
fn probe_plan_root_2_31() {
    let with = |k: &str| {
        PLAN_FULL.replacen(
            "hot-holder alice",
            &format!("hot-holder alice\nhot-seat @5 m/270028h/1h/{k}h"),
            1,
        ) + &format!("hot-path m/270028h/1h/{k}h\n")
    };
    plan::parse(with("2147483647").as_bytes()).expect("2147483647 is the last index");
    assert!(plan::parse(with("2147483648").as_bytes()).is_err());
}
#[test]
fn probe_plan_person_space() {
    let t = PLAN_ROOT.replacen("person alice", "person al ice", 1);
    assert!(plan::parse(t.as_bytes()).is_err());
}
#[test]
fn probe_plan_person_65() {
    let t = PLAN_ROOT.replacen("person alice", &format!("person {}", "a".repeat(65)), 1);
    assert!(plan::parse(t.as_bytes()).is_err());
}
#[test]
fn probe_plan_person_64_ok() {
    let t = PLAN_ROOT.replacen("person alice", &format!("person {}", "a".repeat(64)), 1);
    plan::parse(t.as_bytes()).expect("64 bytes is fine");
}
const PLAN_HOTQ: &str = include_str!("../../mr-sitting/tests/fixtures/plan-hotq.txt");
#[test]
fn probe_plan_role_bad() {
    let t = PLAN_ROOT.replacen("role creator", "role wizard", 1);
    assert!(plan::parse(t.as_bytes()).is_err());
}
#[test]
fn probe_plan_hot_plate_no() {
    let t = PLAN_HOTQ.replacen("hot-plate yes", "hot-plate no", 1);
    let p = plan::parse(t.as_bytes()).expect("no parses");
    assert!(!p.hot.as_ref().expect("hot block").plate);
    assert!(
        plan::parse(
            PLAN_HOTQ
                .replacen("hot-plate yes", "hot-plate maybe", 1)
                .as_bytes()
        )
        .is_err()
    );
}
#[test]
fn probe_plan_grown_seed_z() {
    let t = PLAN_ROOT.replacen("make grown root 1", "make grown seed Z", 1);
    let e = plan::parse(t.as_bytes()).unwrap_err();
    assert!(!e.to_string().contains("not built yet"), "{e}");
    let t = PLAN_ROOT.replacen("make grown root 1", "make grown seed B", 1);
    let e = plan::parse(t.as_bytes()).unwrap_err();
    assert!(e.to_string().contains("not built yet"), "{e}");
}
#[test]
fn probe_plan_hot_24() {
    let t = PLAN_FULL.replacen("hot B 12", "hot B 24", 1);
    let p = plan::parse(t.as_bytes()).expect("hot B 24 parses");
    assert!(matches!(
        p.hot.as_ref().expect("hot block").parent,
        plan::HotParent::Letter { words: 24, .. }
    ));
}
#[test]
fn probe_plan_hot_parent_bad_role() {
    let t = PLAN_HOTQ.replacen("hot-parent dave cosigner", "hot-parent dave wizard", 1);
    let e = plan::parse(t.as_bytes()).unwrap_err();
    assert!(
        e.to_string()
            .contains("hot-parent is a person's name and a role"),
        "{e}"
    );
}
#[test]
fn probe_plan_hot_parent_65() {
    let t = PLAN_HOTQ.replacen(
        "hot-parent dave cosigner",
        &format!("hot-parent {} cosigner", "a".repeat(65)),
        1,
    );
    let e = plan::parse(t.as_bytes()).unwrap_err();
    assert!(
        e.to_string()
            .contains("hot-parent is a person's name and a role"),
        "{e}"
    );
}
