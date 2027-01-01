//! Exercise the real creator and heir rules with several seats held by one person.
use crate::fj2_common::run_create;
use crate::m11_common::{code, err, out};
use crate::root_fixtures::{own_seed, record};
use mr_codec::Network;

#[test]
fn mc_one_person_holds_a_whole_quorum() {
    let run = |template: &str, map: &str, roles: &[&str]| {
        let mut args = [
            "--network",
            "signet",
            "--height",
            "324700",
            "--time",
            "1790985704",
            "--preset",
            "none",
            "--accept-set-end",
            template,
            "--seat-map",
            map,
            "--keys",
        ]
        .map(str::to_owned)
        .to_vec();
        for (seat, letter) in map.split(',').enumerate() {
            let seed = own_seed(letter.chars().next().unwrap(), seat, "");
            args.push(format!("@{seat}={}", record(&seed, seat, Network::Signet)));
        }
        for role in roles {
            args.extend(["--role".to_owned(), (*role).to_owned()]);
        }
        run_create(&args, "")
    };
    let two = run("wsh(sortedmulti(2,@0,@1))", "B,C", &["alice=creator:B,C"]);
    code(&two, 0);
    let text = out(&two).split_whitespace().collect::<Vec<_>>().join(" ");
    for line in [
        "alice | creator | B (own) | @0 | 1",
        "alice | creator | C (own) | @1 | 1",
        "alice | alone, any time",
        "kit alice (creator):",
        "ms1 plates: seed B, seed C",
    ] {
        assert!(text.contains(line), "missing {line}");
    }
    code(
        &run(
            "wsh(sortedmulti(2,@0,@1,@2))",
            "B,C,D",
            &["alice=creator:B,C,D"],
        ),
        0,
    );
    let roles = ["alice=creator:B", "bob=heir:C,D"];
    let early = run("wsh(or_i(pk(@0),multi(2,@1,@2)))", "B,C,D", &roles);
    code(&early, 2);
    assert!(err(&early).contains("heir bob's kit spends today"));
    code(
        &run(
            "wsh(or_i(pk(@0),and_v(v:multi(2,@1,@2),older(26280))))",
            "B,C,D",
            &roles,
        ),
        0,
    );
}
