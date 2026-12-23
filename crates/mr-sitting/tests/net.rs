//! The network test on the host's real devices (plan S6; spec §3.4, §15
//! ST-NET-*): these rows run unwrapped, so the host must have a network
//! device besides `lo`; a host with only `lo` FAILS them.

use crate::common::{self, Opts, RuntimeDir};

const NET_03: &str = "I understand creating private key material on a networked computer is unwise and has an unnecessarily high probability of causing loss of funds";
const NET_04: &str = "type the sentence above exactly to go on, or anything else to stop:";
const NET_06: &str = "mr-sitting: stopped: no mainnet key is made on a networked computer";

fn sit_main(stdin: &str) -> common::Run {
    let rt = RuntimeDir::new();
    let o = Opts {
        env: vec![(
            "XDG_STATE_HOME",
            rt.0.join("state").to_str().unwrap().to_owned(),
        )],
        runtime: Some(&rt.0),
        wrapped: false,
        memlock_8m: false,
    };
    common::sit_approval_in(
        &rt,
        "plan-c-main.txt",
        stdin,
        &common::drive::approval_drive("plan-c-main.txt"),
        &o,
    )
    .1
}

fn net_02() -> String {
    format!(
        "this computer has a network ({}): making mainnet keys here is refused. To go on anyway, type this sentence:",
        common::host_netnames()
    )
}

#[test]
fn ms_net_main_refused() {
    let r = sit_main("no\n");
    assert_eq!(r.code, 130, "{r:?}");
    assert_eq!(
        r.err_lines(),
        [net_02().as_str(), NET_03, NET_04, NET_06],
        "{r:?}"
    );
}

#[test]
fn ms_net_main_wrong_sentence() {
    let missing_last = NET_03.rsplit_once(' ').unwrap().0;
    let r = sit_main(&format!("{missing_last}\n"));
    assert_eq!(r.code, 130, "{r:?}");
    assert_eq!(
        r.err_lines(),
        [net_02().as_str(), NET_03, NET_04, NET_06],
        "{r:?}"
    );
}

/// §3.4: on `lo` alone nothing is printed about a network and I2 says
/// `networked no`.
#[test]
fn ms_net_none_silent() {
    let s = common::sit_approval("plan-c.txt", "");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    assert!(
        !s.run
            .err_lines()
            .iter()
            .any(|l| l.contains("has a network")),
        "{:?}",
        s.run
    );
    let h = mr_codec::sitting::handback::parse(&std::fs::read(&s.hb).expect("hand-back"))
        .expect("parse");
    assert!(!h.networked);
}

/// §3.4 M3: on a test network with the host's devices, ST-NET-01 names
/// them, once for the session, and I2 says `networked yes`.
#[test]
fn ms_net_signet_warns() {
    let rt = RuntimeDir::new();
    let o = Opts {
        env: vec![(
            "XDG_STATE_HOME",
            rt.0.join("state").to_str().unwrap().to_owned(),
        )],
        runtime: Some(&rt.0),
        wrapped: false,
        memlock_8m: false,
    };
    let (hb, r) = common::sit_approval_in(
        &rt,
        "plan-c.txt",
        "\n",
        &common::drive::approval_drive("plan-c.txt"),
        &o,
    );
    assert_eq!(r.code, 0, "{r:?}");
    let st_net_01 = format!(
        "warning: this computer has a network ({}): it is not offline. On signet this is a test run, so mr-sitting goes on; for real funds use the mr-sitting-stick, or an offline computer with its network hardware removed",
        common::host_netnames()
    );
    let lines = r.err_lines();
    assert_eq!(lines.first(), Some(&st_net_01), "{r:?}");
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.starts_with("warning: this computer has a network"))
            .count(),
        1,
        "{r:?}"
    );
    let h =
        mr_codec::sitting::handback::parse(&std::fs::read(&hb).expect("hand-back")).expect("parse");
    assert!(h.networked);
}

/// §3.4 M5: ST-NET-03 typed in upper case with doubled spaces, then `YES`:
/// ST-NET-05, then the session; I2 says `networked yes`.
#[test]
fn ms_net_main_override() {
    let rt = RuntimeDir::new();
    let o = Opts {
        env: vec![(
            "XDG_STATE_HOME",
            rt.0.join("state").to_str().unwrap().to_owned(),
        )],
        runtime: Some(&rt.0),
        wrapped: false,
        memlock_8m: false,
    };
    let sentence = NET_03.to_uppercase().replace(' ', "  ");
    let stdin = format!("{sentence}\nYES\n");
    let (hb, r) = common::sit_approval_in(
        &rt,
        "plan-kc-main.txt",
        &stdin,
        &common::drive::approval_drive("plan-kc-main.txt"),
        &o,
    );
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        net_02(),
        NET_04.to_owned(),
        "are you sure? The better way: run mr-sitting on the mr-sitting-stick, or on an offline computer with its network hardware removed. Type yes to go on here anyway, or anything else to stop:".to_owned(),
        "plan 0000000c on main: this sitting makes or reads, in this order:".to_owned(),
    ];
    assert_eq!(common::in_order(&r.err_lines(), &want), Ok(()), "{r:?}");
    let h =
        mr_codec::sitting::handback::parse(&std::fs::read(&hb).expect("hand-back")).expect("parse");
    assert!(h.networked);
    assert_eq!(h.network, "main");
}

/// §3.7, E-SIT-12: end of input at ST-NET-01's ST-UI-01 is the stop of
/// §3.5: ST-END-03, exit 1, no start screen.
#[test]
fn ms_net_eof_at_warning_stops() {
    let rt = RuntimeDir::new();
    let o = Opts {
        env: vec![(
            "XDG_STATE_HOME",
            rt.0.join("state").to_str().unwrap().to_owned(),
        )],
        runtime: Some(&rt.0),
        wrapped: false,
        memlock_8m: false,
    };
    // End of input on a terminal is Ctrl-D at the start of a line.
    let (_hb, r) = common::sit_approval_in(
        &rt,
        "plan-c.txt",
        "\x04",
        &common::drive::approval_drive("plan-c.txt"),
        &o,
    );
    assert_eq!(r.code, 2, "{r:?}");
    let st_net_01 = format!(
        "warning: this computer has a network ({}): it is not offline. On signet this is a test run, so mr-sitting goes on; for real funds use the mr-sitting-stick, or an offline computer with its network hardware removed",
        common::host_netnames()
    );
    assert_eq!(
        r.err_lines(),
        [
            st_net_01.as_str(),
            "press Enter to go on",
            common::SI_STOP_A,
            common::ST_END_19,
        ],
        "{r:?}"
    );
}

/// Errata E105 (R10, review I1): a signal while ST-NET-04 waits for the
/// sentence ends the run by that signal, not as an end of input (2) or a
/// typed stop (130), and the session lock is released.
#[test]
fn ms_net_main_signal_at_sentence() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-c-main.txt", &rt.0);
    let seam = common::seam();
    let hb = rt.0.join("hb");
    let o = Opts {
        env: vec![(
            "XDG_STATE_HOME",
            rt.0.join("state").to_str().unwrap().to_owned(),
        )],
        runtime: Some(&rt.0),
        wrapped: false,
        memlock_8m: false,
    };
    let mut l = common::Pty::start(
        &seam.bin(),
        &[
            "sit",
            "--plan",
            approval.to_str().unwrap(),
            "--hand-back",
            hb.to_str().unwrap(),
        ],
        &o,
    );
    l.wait_for(NET_04);
    // SAFETY: a signal to the child this test started.
    let k = unsafe { libc::kill(i32::try_from(l.pid()).expect("pid"), libc::SIGINT) };
    assert_eq!(k, 0);
    let code = l.finish();
    let r = common::drive::run_of(&l, code, &[], &[]);
    assert_eq!(r.code, -1, "{r:?}");
    assert_eq!(r.signal, Some(libc::SIGINT), "{r:?}");
    assert!(
        !r.err.contains(NET_06),
        "a signal is not the holder's refusal: {r:?}"
    );
    assert!(
        common::before_19(&r.err_lines())
            .is_some_and(|l| l.starts_with("mr-sitting: the sitting stopped before")),
        "ST-END-03 is not the last line: {r:?}"
    );
    // The lock file is never unlinked (spec §3.5); the session's `flock` is
    // released, so this takes it (`Lock::take` panics if it is still held).
    let _lock = common::Lock::take(&rt.0.join("refugium-sitting.lock"));
    assert!(!hb.exists(), "a hand-back: {r:?}");
}
