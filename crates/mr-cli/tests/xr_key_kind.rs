//! Item U (xr), `create` refuses a key of the other network's kind: rows R1 to R5
//! of design/FIX_create_key_kind.md section 4. Signet fixtures; R4's mainnet run
//! uses public keys only (the signet fixtures' keys, relabelled to the mainnet
//! paths), no test seed.

use std::io::Write;

const REC0: &str = "@0=[9a6a2580/270028h/1h/0h]tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ";
const REC1: &str = "@1=[5d388376/270028h/1h/1h]tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn";
const X0: &str = "@0=[9a6a2580/270028h/1h/0h]xpub6BpwahpMR1UJJULH5h3yvSrvFum7YBQi3TWtLZFL382pzspsSZm1TxPVYzmnxmxJydvzo8bXBp6jECtrF12jcuXLRNgc8HhCPDvrHW73xXv";
const X1: &str = "@1=[5d388376/270028h/1h/1h]xpub6C1FXXU87otEEYxN7XpUH1KE6Ltr5tf8U3KFGiWyfjZM12FcfTmDhXsECst2spGneeWS2tgTrpN2xivwwbHh7Ft9Dmb7jN37TjYGiwzjRXU";
const P1: &str = "@1=mk1qpn9kwpqqsqs464zafwn3qmklcpue0vssqygrqyqsqygrqyqsqyqfz9jrccqhdw0x6u65620g08tmhcu86w4a6jz8xu7jhnhvwadt48367l6 mk1qpn9kwpp9fq27ft6c2shapn4vlvfgzszmv90fvh5r8gzfckx099fg9pwrdc7szuznkqum7msg7m4pgqsmv3ejm8vcs9yysfuq6easva0s";
const OFF0: &str = "@0=[5d388376/270028h/1h/1h]xpub6C1FXXU87otEEYxN7XpUH1KE6Ltr5tf8U3KFGiWyfjZM12FcfTmDhXsECst2spGneeWS2tgTrpN2xivwwbHh7Ft9Dmb7jN37TjYGiwzjRXU";
const OFF1: &str = "@1=[9a6a2580/270028h/1h/0h]tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ";

const TAIL: &str = ", but `--network` is signet: export each key named again with its signer set to a test network (a tpub, at the same path), then rerun";

/// `mr` with `args`: exit code, stdout, stderr.
fn mr(args: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let o = crate::seeds_stdin::run(&args, "");
    (
        o.status.code().unwrap(),
        String::from_utf8(o.stdout).unwrap(),
        String::from_utf8(o.stderr).unwrap(),
    )
}

fn base(keys: &[&str]) -> Vec<String> {
    let mut a: Vec<String> = [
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
        "--seat-map",
        "B,P",
        "--role",
        "owner=creator:B",
        "--role",
        "heir=heir:P",
        "--no-other-cards-on-these-paths",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    a.push("--keys".into());
    a.extend(keys.iter().map(|s| s.to_string()));
    a
}

fn run(a: &[String]) -> (i32, String, String) {
    let v: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    mr(&v)
}

fn last(s: &str) -> &str {
    s.trim_end().lines().last().unwrap_or("")
}

fn refused(r: &(i32, String, String), want: &str) {
    assert_eq!(r.0, 8, "stderr: {}", r.2);
    assert_eq!(last(&r.2), want);
    assert!(
        !r.1.contains("mr1") && !r.1.contains("mk encode"),
        "stdout: {}",
        r.1
    );
}

fn t_r1() -> String {
    format!("mr: seat @1: record 2's xpub is for mainnet{TAIL}")
}

#[test]
fn xrkk_keys_other_kind_refused() {
    refused(&run(&base(&[REC0, X1])), &t_r1());
    refused(
        &run(&base(&[X0, X1])),
        &format!(
            "mr: seat @0: record 1's xpub is for mainnet; seat @1: record 2's xpub is for mainnet{TAIL}"
        ),
    );
    // control, and its printed seat-key line for seat @1 run as printed
    let c = run(&base(&[REC0, REC1]));
    assert_eq!(c.0, 0, "{}", c.2);
    let line =
        c.1.lines()
            .find(|l| l.contains("seat key: seat @1 (letter P)"))
            .expect("seat-key line")
            .trim_start()
            .to_string();
    let z = vec!["zebra"; 24].join(" ");
    let v = mr(&[
        "verify",
        "--network",
        "signet",
        "--seeds",
        &z,
        "--seat-lines",
        &line,
    ]);
    assert_eq!(v.0, 0, "{}{}", v.1, v.2);
    assert!(
        v.1.contains("verify: passed for the seeds these lines name"),
        "{}",
        v.1
    );
}

#[test]
fn xrkk_keys_file_other_kind_refused() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let f = dir.join("xrkk_keys_file.txt");
    let mut h = std::fs::File::create(&f).unwrap();
    writeln!(h, "{REC0}\n{X1}").unwrap();
    let a: Vec<String> = base(&[])
        .into_iter()
        .take(base(&[]).len() - 1)
        .chain(["--keys-file".to_string(), f.to_str().unwrap().to_string()])
        .collect();
    refused(&run(&a), &t_r1());
}

#[test]
fn xrkk_plate_other_kind_refused() {
    refused(
        &run(&base(&[REC0, P1])),
        &format!("mr: seat @1: plate 2's xpub is for mainnet{TAIL}"),
    );
}

#[test]
fn xrkk_keys_tpub_on_main_refused() {
    // Public keys only: the signet fixtures' keys relabelled to m/270028'/0'/..
    // (depth and child number are all the path check reads).
    let relabel = |s: &str, from: &str, to: &str| s.replace(from, to);
    let x0 = relabel(X0, "270028h/1h/0h", "270028h/0h/0h");
    let x1 = relabel(X1, "270028h/1h/1h", "270028h/0h/1h");
    let t1 = relabel(REC1, "270028h/1h/1h", "270028h/0h/1h");
    let mk = |k1: &str| -> Vec<String> {
        let mut a: Vec<String> = [
            "--network",
            "main",
            "create",
            "--scheme",
            "owner-heir",
            "--preset",
            "none",
            "--delta-blocks",
            "52560",
            "--accept-tip",
            "--height",
            "924700",
            "--time",
            "1790985704",
            "--seat-map",
            "B,P",
            "--role",
            "owner=creator:B",
            "--role",
            "heir=heir:P",
            "--no-other-cards-on-these-paths",
            "--keys",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        a.push(x0.clone());
        a.push(k1.to_string());
        a
    };
    let c = run(&mk(&x1));
    assert_eq!(c.0, 0, "control: {}", c.2);
    refused(
        &run(&mk(&t1)),
        "mr: seat @1: record 2's xpub is for signet, testnet and regtest, but `--network` is main: export each key named again with its signer set to mainnet (an xpub, at the same path), then rerun",
    );
}

#[test]
fn xrkk_off_path_before_kind() {
    let r = run(&base(&[OFF0, OFF1]));
    assert_eq!(r.0, 2, "{}", r.2);
    assert_eq!(
        last(&r.2),
        "mr: seat @0: record 1 is at m/270028'/1'/1', not at this seat's path m/270028'/1'/0'; seat @1: record 2 is at m/270028'/1'/0', not at this seat's path m/270028'/1'/1'; see \"If a seat's key is in doubt\" in `mr --help`"
    );
    assert!(!r.2.contains("xpub is for"));
}
