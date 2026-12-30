//! FIX_pq_protect_v0_1 M1: `create` warns when no path opens for two years.
use std::process::Command;

const REC0: &str = "@0=[9a6a2580/270028h/1h/0h]tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ";
const REC1: &str = "@1=[5d388376/270028h/1h/1h]tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn";
const TIP: i64 = 324_700;
const TIME: i64 = 1_790_985_704;

fn warning(first: &str, second: &str) -> Option<String> {
    let delta = if first.contains("after(1") && first.len() > 16 {
        ["--delta-seconds", "31536000"]
    } else {
        ["--delta-blocks", "52560"]
    };
    let t =
        format!("wsh(or_i(and_v(v:pkh(@0/<0;1>/*),{first}),and_v(v:pkh(@1/<0;1>/*),{second})))");
    let out = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(["--network", "signet", "create", "--height"])
        .args([&TIP.to_string(), "--time", &TIME.to_string()])
        .args(["--keys", REC0, REC1, "--seat-map", "B,P"])
        .args(["--role", "owner=creator:B", "--role", "heir=heir:P"])
        // Some of these sets end before the horizon (E176).
        .args(["--accept-set-end"])
        .args(["--no-other-cards-on-these-paths", "--epochs"])
        .args(delta)
        .args(["--preset", "none", &t])
        .output()
        .expect("mr runs");
    let e = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(out.status.code(), Some(0), "{t}: {e}");
    let n = e.matches("every spending path has an after()").count();
    assert!(n < 2, "{e}");
    e.lines()
        .find(|l| l.contains("every spending path has an after()"))
        .map(str::to_owned)
}

#[test]
fn pqp_m1_every_path_dated_warns() {
    let far = warning("after(1260000)", "after(1312560)");
    assert_eq!(
        far.as_deref(),
        Some(
            "warning: slot 0: every spending path has an after(): nobody can move a coin sent \
             there before height 1,260,000 (estimated between 2043-08-25 and 2045-06-04), not \
             even to a new kind of address; leave one path without an after() if these coins may \
             have to move sooner"
        )
    );
    // The first path to open is named, whichever place it has.
    let near = warning("after(482380)", "after(429820)").expect("warns at 105,120");
    assert!(near.contains("before height 429,820 ("), "{near}");
    // A time lock, two years of 365 days after the tip's time.
    let time = warning("after(1854057704)", "after(1885593704)").expect("warns at 63,072,000 s");
    assert!(
        time.contains("sent there before 2028-10-02, not even"),
        "{time}"
    );
}

#[test]
fn pqp_m1_silent_with_a_way_out() {
    for (a, b) in [
        ("after(429819)", "after(1260000)"),
        ("after(1854057703)", "after(1885593704)"),
        ("older(65535)", "after(1260000)"),
        ("older(144)", "after(1260000)"),
    ] {
        assert_eq!(warning(a, b), None, "{a} {b}");
    }
}

#[test]
fn dated_paths_warn_on_shapes_and_upgrade() {
    let t = "wsh(or_i(and_v(v:pkh(@0),after(1260000)),and_v(v:pkh(@1),after(1312560))))";
    let file = crate::root_fixtures::write_shapes_file(&format!(
        "template {t}\nslots none\ndelta-blocks 52560\n"
    ));
    let create = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(["--network", "signet", "create", "--height"])
        .args([&TIP.to_string(), "--time", &TIME.to_string()])
        .args(["--keys", REC0, REC1, "--seat-map", "B,P"])
        .args(["--role", "owner=creator:B", "--role", "heir=heir:P"])
        .args(["--no-other-cards-on-these-paths", "--shapes", &file])
        .output()
        .unwrap();
    let upgrade = crate::m13b_common::Up::new(t).fully_keyed().run();
    for out in [create, upgrade] {
        let e = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{e}");
        assert_eq!(
            e.matches("every spending path has an after()").count(),
            1,
            "{e}"
        );
        assert!(e.contains("before height 1,260,000"), "{e}");
    }
}

#[test]
fn mixed_relative_units_refused_in_create_and_upgrade() {
    // §4, step D: one path requires both a block and a time older().
    let t = "wsh(or_i(and_v(v:pk(@0),and_v(v:older(144),older(4194448))),pk(@1)))";
    let create = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(["--network", "signet", "create", "--height"])
        .args([&TIP.to_string(), "--time", &TIME.to_string()])
        .args(["--keys", REC0, REC1, "--seat-map", "B,P"])
        .args(["--role", "owner=creator:B", "--role", "heir=heir:P"])
        .args([
            "--no-other-cards-on-these-paths",
            "--preset",
            "none",
            &t.replace("@0", "@0/<0;1>/*").replace("@1", "@1/<0;1>/*"),
        ])
        .output()
        .unwrap();
    let upgrade = crate::m13b_common::Up::new(t).fully_keyed().run();
    for out in [create, upgrade] {
        let e = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success());
        assert!(e.contains("timelock mixing"), "{e}");
    }
}
