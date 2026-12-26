//! `mr` while it waits for a seed: no core file, and no other program of the
//! same user reads its memory.

#![cfg(target_os = "linux")]

use std::io::Write as _;
use std::os::unix::fs::MetadataExt as _;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn process_closed_while_a_seed_is_awaited() {
    let mut c = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(["verify", "--seeds", "-", "--network", "testnet"])
        .arg("mr1qqqq")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("mr runs");
    // Part of a first line: the program waits for its end.
    let mut stdin = c.stdin.take().expect("stdin");
    let _ = stdin.write_all(b"abandon");
    let dir = format!("/proc/{}", c.id());
    // This test's own user, by a file it owns.
    let me = std::fs::metadata("/proc/self/environ").expect("self").uid();
    let end = Instant::now() + Duration::from_secs(20);
    let (mut core, mut owner);
    loop {
        let limits = std::fs::read_to_string(format!("{dir}/limits")).unwrap_or_default();
        core = limits
            .lines()
            .find(|l| l.starts_with("Max core file size"))
            .map(|l| {
                l.split_whitespace()
                    .skip(4)
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        owner = std::fs::metadata(format!("{dir}/environ")).map_or(me, |m| m.uid());
        if (core == "0 0" && (owner != me || me == 0)) || Instant::now() > end {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let running = c.try_wait().expect("a state").is_none();
    drop(stdin);
    let _ = c.kill();
    let _ = c.wait();
    assert!(running, "mr did not wait for the seed");
    assert_eq!(core, "0 0", "core files are on");
    // The kernel gives the files of a closed process to root.
    assert!(owner != me || me == 0, "the process is open to its user");
}
