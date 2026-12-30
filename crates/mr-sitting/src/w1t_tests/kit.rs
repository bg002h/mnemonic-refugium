//! S3 kit-day rows run in process (spec K13): the TUI frame rows of the `Steel plates` row,
//! with the fake picotool behind the runner's unit seam (K12a).

use super::Driver;

pub fn body(d: &Driver) -> String {
    d.rows()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

// ---- G6: practice against the emulator file (K7.8) ----

mod g6 {
    use super::super::Driver;
    use super::super::pline::{Bot, PW6, emu_dir, emu_folder, free_port, practice_line};
    use mr_codec::sitting::blob;
    use std::io::{Read, Write};
    use std::net::{Shutdown, TcpStream};
    use std::path::Path;

    const UI_01: &str = "press Enter to go on";
    const HEAD_30: &str = "payload 1 of 1: practice writes it to a file for the SeedHammer emulator, never to a SeedHammer.";
    const ST_SH_38: &str = "mr-sitting cannot serve the SeedHammer emulator here. Type f to make this payload's backups on paper instead";
    const ST_SH_37_TAIL: &str = ")";

    fn st_sh_30(port: u16) -> String {
        format!(
            "{HEAD_30} Open http://127.0.0.1:{port}/ in a browser on this computer: mr-sitting serves the SeedHammer emulator there until this practice ends. Press Enter when it is open"
        )
    }

    fn st_sh_30_not_served() -> String {
        format!("{HEAD_30} {ST_SH_38}")
    }

    /// One plain HTTP exchange: the request, then everything up to the close.
    fn http(port: u16, req: &str) -> (String, Vec<u8>) {
        let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        s.set_read_timeout(Some(std::time::Duration::from_secs(10)))
            .expect("timeout");
        s.write_all(req.as_bytes()).expect("send");
        let _ = s.shutdown(Shutdown::Write);
        let mut all = Vec::new();
        let _ = s.read_to_end(&mut all);
        let at = all
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .map_or(all.len(), |p| p + 4);
        (
            String::from_utf8_lossy(&all[..at]).into_owned(),
            all[at..].to_vec(),
        )
    }

    fn get(port: u16, path: &str) -> (String, Vec<u8>) {
        http(port, &format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n"))
    }

    fn port_of(line: &str) -> u16 {
        let rest = line.split("http://127.0.0.1:").nth(1).expect("an address");
        rest.split('/')
            .next()
            .expect("port")
            .parse()
            .expect("decimal")
    }

    fn is_30(last: &str) -> bool {
        last.starts_with(HEAD_30)
    }

    fn last(said: &[String]) -> &str {
        said.last().map_or("", String::as_str)
    }

    fn pos(lines: &[String], pred: impl Fn(&str) -> bool, from: usize) -> usize {
        lines[from..]
            .iter()
            .position(|l| pred(l))
            .map(|p| p + from)
            .unwrap_or_else(|| panic!("no such line after {from}: {lines:#?}"))
    }

    fn assert_clean(r: &super::super::pline::PLine) {
        assert!(!r.ctx.emu().exists(), "the emulator file is left behind");
        assert!(!r.ctx.ram.exists(), "the RAM folder is left behind");
        let left: Vec<_> = std::fs::read_dir(&r.ctx.dir)
            .expect("the practice folder")
            .filter_map(Result::ok)
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("refugium-emulator-")
            })
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn ms_kit_practice_emulator() {
        let folder = emu_folder("e1");
        let port = free_port();
        let mut bot = Bot::new();
        let (mut at_read, mut at_done): (Option<Vec<u8>>, Option<Vec<u8>>) = (None, None);
        let r = practice_line("one-seed", Some((folder, port)), &mut |ctx, said| {
            let l = last(said);
            if l.contains("type it from the steel itself, not from your paper copy or from memory")
                && at_read.is_none()
            {
                at_read = Some(std::fs::read(ctx.emu()).expect("the emulator file"));
            }
            if l == UI_01
                && said
                    .iter()
                    .rev()
                    .nth(1)
                    .is_some_and(|p| p.starts_with("steel plates: checked on steel"))
            {
                at_done = Some(std::fs::read(ctx.emu()).expect("the emulator file"));
            }
            Some(bot.answer(ctx, said))
        });
        let t = r.text();
        assert_eq!(r.code, 0, "{t}");
        assert!(
            !t.contains("picotool, the program that writes the SeedHammer"),
            "no ST-SH-20, ST-SH-05, ST-SH-07, ST-SH-17 or ST-SH-18 in practice: {t}"
        );
        assert!(
            r.fake_log().is_empty(),
            "no picotool call: {:?}",
            r.fake_log()
        );
        let emu = r.ctx.emu().display().to_string();
        assert!(
            emu.ends_with("/refugium-sitting/refugium-emulator-70000007.bin"),
            "{emu}"
        );
        assert!(emu.starts_with('/'), "an absolute path: {emu}");
        let l = &r.lines;
        let i_pw1 = pos(
            l,
            |x| x.starts_with("plates password. The SeedHammer cuts"),
            0,
        );
        let i_pw9 = pos(
            l,
            |x| x.starts_with("plates password set: the sealed payload for the SeedHammer"),
            i_pw1,
        );
        let i_01 = pos(
            l,
            |x| x.starts_with("steel plates: the SeedHammer can cut"),
            i_pw9,
        );
        assert!(
            !l.iter()
                .any(|x| x.contains("warning: mr-sitting cannot serve")),
            "no ST-SH-37"
        );
        let i_30 = pos(l, |x| x.starts_with(HEAD_30), i_01);
        // The printed port (P's closed bind can be taken first; `_served` checks P itself).
        let want30 = st_sh_30(port_of(&l[i_30]));
        assert!(l[i_30].starts_with(&want30), "{}", l[i_30]);
        let want32 = format!(
            "payload 1 of 1 is written to the emulator file {emu} and read back the same. In the SeedHammer emulator, load that file with Load sealed region. If asked to load a systemwide payload after restart, choose SKIP. Open Sealed Payload and type the 6 words of the plates password; it then works for about 80 seconds. Cut the plates it offers, in this order: \"SEED C: DEVICE\"; the emulator draws each plate beside its screen. Type each plate here from that drawing once all of them are cut."
        );
        let i_32 = pos(l, |x| x == want32, i_30);
        let i_08 = pos(l, |x| x.starts_with("steel plate 1 of 1,"), i_32);
        assert!(!l[i_08].contains(" [practice:"), "no pre-fill: {}", l[i_08]);
        let i_11 = pos(l, |x| x.ends_with("on steel is checked: it matches"), i_08);
        let want33 = format!(
            "erase the practice payload: press the SeedHammer emulator's Erase sealed region button, then press Enter here; mr-sitting then erases the emulator file {emu}; the practice cannot end before this is done"
        );
        let i_33 = pos(l, |x| x.starts_with(&want33), i_11);
        let want35 = format!(
            "the emulator file {emu} is erased and reads back blank: no practice payload is left in it"
        );
        let i_35 = pos(l, |x| x == want35, i_33);
        let i_19 = pos(
            l,
            |x| x == "steel plates: checked on steel: \"SEED C: DEVICE\"",
            i_35,
        );
        let i_02 = pos(
            l,
            |x| x.starts_with("Close the emulator's browser tab now"),
            i_19,
        );
        assert!(i_02 > i_19);
        for x in l.iter().filter(|x| {
            x.starts_with("payload 1 of 1")
                || x.starts_with("steel plate ")
                || x.starts_with("erase the practice")
        }) {
            assert!(
                !x.contains(" [practice:"),
                "no prompt of the row has a pre-fill: {x}"
            );
        }
        assert!(
            !l[i_02].contains("erase-sealed") && !l[i_02].contains("exposed"),
            "{}",
            l[i_02]
        );
        let img = at_read.expect("the emulator file while ST-SH-08 waits");
        assert_eq!(img.len(), 65_536);
        let o = blob::open(&img, PW6).expect("opens with PW6");
        assert_eq!(
            o.titles.as_deref(),
            Some(&["SEED C: DEVICE".to_owned()][..])
        );
        assert_eq!(o.secret.len(), 1);
        assert!(o.secret[0].starts_with("ms1"), "{}", o.secret[0]);
        let done = at_done.expect("the emulator file while ST-SH-19's ST-UI-01 waits");
        assert_eq!(done, vec![0xFFu8; 65_536]);
        assert_clean(&r);
    }

    /// mr#272 s1 I-2: ST-SH-08 is the spec's text (SPEC_sitting_kit_day.md, ST-SH-08). The
    /// SeedHammer's plate carries a Standard SeedQR or none, so the prompt names the ms1 string
    /// only and no CompactSeedQR. On the approval route the prompt has no `skip` (SI-7e: the
    /// read-back menu has no skip, `ms_readback_menu_has_no_skip`).
    #[test]
    fn ms_kit_steel_prompt_is_st_sh_08() {
        let folder = emu_folder("p08");
        let port = free_port();
        let mut bot = Bot::new();
        let r = practice_line("one-seed", Some((folder, port)), &mut |ctx, said| {
            Some(bot.answer(ctx, said))
        });
        let t = r.text();
        assert_eq!(r.code, 0, "{t}");
        let want = "steel plate 1 of 1, seed C's plate \"SEED C: DEVICE\": once the SeedHammer has cut it, type its ms1 string from the steel (spaces and capitals do not matter), then an empty line.";
        assert!(
            r.lines.iter().any(|x| x.starts_with(want)),
            "no ST-SH-08: {t}"
        );
        assert!(!t.contains("CompactSeedQR"), "{t}");
    }

    #[test]
    fn ms_kit_practice_emulator_file_errors() {
        // Leg 1: the write.
        let folder = emu_folder("f1");
        let port = free_port();
        let mut bot = Bot::new();
        let mut n30 = 0;
        let r = practice_line("one-seed", Some((folder, port)), &mut |ctx, said| {
            let tmp = ctx.ram.join("refugium-emulator-70000007.bin.tmp");
            if is_30(last(said)) {
                n30 += 1;
                match n30 {
                    1 => std::fs::create_dir(&tmp).expect("the folder"),
                    2 => std::fs::remove_dir(&tmp).expect("remove the folder"),
                    _ => {}
                }
            }
            Some(bot.answer(ctx, said))
        });
        let t = r.text();
        assert_eq!(r.code, 0, "{t}");
        let emu = r.ctx.emu().display().to_string();
        let want31 =
            format!("warning: the emulator file {emu} was not written ({emu}.tmp is a folder)");
        let l = &r.lines;
        let i_31 = pos(l, |x| x == want31, 0);
        assert!(is_30(&l[i_31 + 1]), "ST-SH-30 again: {}", l[i_31 + 1]);
        // Route 2 offers no `none` here either: every steel plate is cut.
        assert!(!l[i_31 + 1].contains("type none"), "{}", l[i_31 + 1]);
        assert!(
            !l[..i_31]
                .iter()
                .any(|x| x.contains("is written to the emulator file")),
            "no ST-SH-32 until the retry"
        );
        pos(l, |x| x.contains("is written to the emulator file"), i_31);
        assert_clean(&r);
        // Leg 2: the erase.
        let folder = emu_folder("f2");
        let port = free_port();
        let mut bot = Bot::new();
        let mut n33 = 0;
        let mut phase = 0;
        let r = practice_line("one-seed", Some((folder, port)), &mut |ctx, said| {
            let tmp = ctx.ram.join("refugium-emulator-70000007.bin.tmp");
            let l = last(said);
            if l.starts_with("erase the practice payload") {
                n33 += 1;
                match n33 {
                    1 => {
                        std::fs::create_dir(&tmp).expect("the folder");
                        return Some(String::new());
                    }
                    2 => return Some("leave the payload on the SeedHammer".to_owned()),
                    _ => {}
                }
            }
            if l == UI_01 && n33 == 2 && phase == 0 {
                phase = 1;
                std::fs::remove_dir(&tmp).expect("remove the folder");
            }
            Some(bot.answer(ctx, said))
        });
        let t = r.text();
        assert_eq!(r.code, 0, "{t}");
        let emu = r.ctx.emu().display().to_string();
        let l = &r.lines;
        let want34 = format!("the emulator file {emu} was not erased ({emu}.tmp is a folder)");
        let i_34 = pos(l, |x| x == want34, 0);
        let i_33 = pos(l, |x| x.starts_with("erase the practice payload"), i_34);
        assert!(
            l[i_33].ends_with(". If it cannot be erased, type leave the payload on the SeedHammer to go on without erasing it"),
            "{}",
            l[i_33]
        );
        let want36 = format!(
            "the emulator file {emu} was not erased and may still hold the practice payload; mr-sitting goes on without erasing it and wipes the file when this practice ends. In a real sitting this step tells you how to keep the SeedHammer and erase it later."
        );
        let i_36 = pos(l, |x| x == want36, i_33);
        // K11 ST-SH-19's practice `<left>` part.
        pos(
            l,
            |x| {
                x == "steel plates: checked on steel: \"SEED C: DEVICE\"; the emulator file was not erased at this step. mr-sitting will try to wipe it when practice ends"
            },
            i_36,
        );
        assert!(!t.contains("exposed"), "{t}");
        assert_clean(&r);
    }

    #[test]
    fn ms_kit_practice_emulator_served() {
        // The seam's port P comes from a closed bind: a parallel test can take it first, and the
        // server then listens on another port (ST-SH-30 prints it). Such a run is run again, at most
        // 3 runs; every request goes to the printed port.
        for attempt in 1..=3 {
            if served_once(attempt) {
                return;
            }
        }
        panic!("the seam's first port was taken in each of 3 runs");
    }

    /// One run of `ms_kit_practice_emulator_served`: `false` when the server did not listen at the
    /// seam's port (taken by another test), and nothing was checked.
    fn served_once(attempt: u32) -> bool {
        let folder = emu_folder(&format!("s{attempt}"));
        let port = free_port();
        let mut bot = Bot::new();
        let mut seen = false;
        let mut lost = false;
        let r = practice_line("one-seed", Some((folder, port)), &mut |ctx, said| {
            if is_30(last(said)) && !seen {
                seen = true;
                if port_of(last(said)) != port {
                    lost = true;
                    return Some(bot.answer(ctx, said));
                }
                let ok = |p: &str, ct: &str, body: &[u8]| {
                    let (h, b) = get(port, p);
                    assert!(h.starts_with("HTTP/1.1 200 OK\r\n"), "{p}: {h}");
                    assert!(h.contains(&format!("Content-Type: {ct}\r\n")), "{p}: {h}");
                    assert!(
                        h.contains(&format!("Content-Length: {}\r\n", body.len())),
                        "{p}: {h}"
                    );
                    assert!(h.contains("Cache-Control: no-store\r\n"), "{p}: {h}");
                    assert!(h.contains("Connection: close\r\n"), "{p}: {h}");
                    assert_eq!(b, body, "{p}");
                };
                ok("/", "text/html; charset=utf-8", b"<p>emu</p>");
                ok("/index.html", "text/html; charset=utf-8", b"<p>emu</p>");
                ok("/wasm_exec.js", "text/javascript; charset=utf-8", b"//js");
                ok(
                    "/emu.wasm",
                    "application/wasm",
                    &[0x00, 0x61, 0x73, 0x6d, 1, 0, 0, 0],
                );
                for p in [
                    "/refugium-emulator-70000007.bin",
                    "/../index.html",
                    "/emu.wasm/",
                    "/x",
                    "/?a=1",
                ] {
                    let (h, b) = get(port, p);
                    assert!(h.starts_with("HTTP/1.1 404 Not Found\r\n"), "{p}: {h}");
                    assert!(h.contains("Content-Length: 0\r\n"), "{p}: {h}");
                    assert!(h.contains("Connection: close\r\n"), "{p}: {h}");
                    assert!(b.is_empty(), "{p}");
                }
                for req in [
                    "HEAD / HTTP/1.1\r\nHost: x\r\n\r\n",
                    "POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 0\r\n\r\n",
                ] {
                    let (h, b) = http(port, req);
                    assert!(h.starts_with("HTTP/1.1 404 Not Found\r\n"), "{req}: {h}");
                    assert!(h.contains("Content-Length: 0\r\n"), "{req}: {h}");
                    assert!(b.is_empty(), "{req}");
                }
            }
            Some(bot.answer(ctx, said))
        });
        assert!(seen);
        let t = r.text();
        assert_eq!(r.code, 0, "{t}");
        if lost {
            return false;
        }
        let i = pos(&r.lines, is_30, 0);
        assert_eq!(r.lines[i], st_sh_30(port));
        assert!(
            !t.contains("warning: mr-sitting cannot serve"),
            "no ST-SH-37"
        );
        assert!(
            !r.lines
                .iter()
                .any(|x| x.contains("HTTP/1.1") || x.starts_with("GET ")),
            "the session's output holds no line from the server"
        );
        // The binary's defaults.
        assert_eq!(crate::emulator::DIR, "/usr/share/mr-sitting/emulator");
        assert_eq!(crate::emulator::PORT, 8270);
        assert_eq!(
            crate::emulator::folder_and_port(),
            (Path::new("/usr/share/mr-sitting/emulator").to_owned(), 8270)
        );
        true
    }

    #[test]
    fn ms_kit_practice_emulator_port_busy() {
        let folder = emu_folder("b1");
        // Held from its bind: no other test can take P between the choice and the hold.
        let busy = std::net::TcpListener::bind("127.0.0.1:0").expect("hold a port");
        let port = busy.local_addr().expect("addr").port();
        busy.set_nonblocking(true).expect("nonblocking");
        let mut bot = Bot::new();
        let mut q = 0u16;
        let r = practice_line("one-seed", Some((folder, port)), &mut |ctx, said| {
            if is_30(last(said)) && q == 0 {
                q = port_of(last(said));
                assert_ne!(q, port, "another port serves");
                let (h, b) = get(q, "/");
                assert!(h.starts_with("HTTP/1.1 200 OK\r\n"), "{h}");
                assert_eq!(b, b"<p>emu</p>");
            }
            Some(bot.answer(ctx, said))
        });
        assert_ne!(q, 0);
        let t = r.text();
        assert_eq!(r.code, 0, "{t}");
        assert!(
            !t.contains("warning: mr-sitting cannot serve"),
            "no ST-SH-37"
        );
        let e = busy.accept().expect_err("no connection is waiting");
        assert_eq!(e.kind(), std::io::ErrorKind::WouldBlock);
    }

    /// K7.8: the server listens on `127.0.0.1` only, and a request head over
    /// 8,192 bytes or not whole within 5 seconds is closed with no response.
    #[test]
    fn ms_kit_practice_emulator_head_limits() {
        let folder = emu_folder("h1");
        let port = free_port();
        let mut bot = Bot::new();
        let mut seen = false;
        let r = practice_line("one-seed", Some((folder, port)), &mut |ctx, said| {
            if is_30(last(said)) && !seen {
                seen = true;
                let p = port_of(last(said));
                // Listening on 127.0.0.1 only (state 0A = LISTEN).
                let tcp = std::fs::read_to_string("/proc/net/tcp").expect("proc");
                let want = format!(":{p:04X}");
                let mine: Vec<&str> = tcp
                    .lines()
                    .skip(1)
                    .filter_map(|l| {
                        let f: Vec<&str> = l.split_whitespace().collect();
                        (f[1].ends_with(&want) && f[3] == "0A").then_some(f[1])
                    })
                    .collect();
                assert_eq!(mine.len(), 1, "{mine:?}");
                assert!(mine[0].starts_with("0100007F:"), "{mine:?}");
                // A head of 8,000 bytes is served; one of 9,000 with no
                // empty line is closed at once, with no response.
                let pad = "a".repeat(7_900);
                let (h, _) = http(p, &format!("GET / HTTP/1.1\r\nX: {pad}\r\n\r\n"));
                assert!(h.starts_with("HTTP/1.1 200 OK\r\n"), "{h}");
                let mut s = TcpStream::connect(("127.0.0.1", p)).expect("connect");
                s.set_read_timeout(Some(std::time::Duration::from_secs(2)))
                    .expect("timeout");
                s.write_all(format!("GET / HTTP/1.1\r\nX: {}", "a".repeat(9_000)).as_bytes())
                    .expect("send");
                let mut buf = Vec::new();
                let n = s
                    .read_to_end(&mut buf)
                    .expect("closed within 2 s, not timed out");
                assert_eq!(n, 0, "no response to an over-long head");
                // A whole head of 8,223 bytes (its empty line past byte 8,192): closed, no response.
                let mut s = TcpStream::connect(("127.0.0.1", p)).expect("connect");
                s.set_read_timeout(Some(std::time::Duration::from_secs(2)))
                    .expect("timeout");
                s.write_all(
                    format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(8_200)).as_bytes(),
                )
                .expect("send");
                let mut buf = Vec::new();
                let n = s
                    .read_to_end(&mut buf)
                    .expect("closed within 2 s, not timed out");
                assert_eq!(
                    String::from_utf8_lossy(&buf[..n.min(40)]),
                    "",
                    "no response to a whole head over 8,192 bytes"
                );
                // A head never finished: closed after about 5 seconds, no response.
                // (No clock read: a reader thread and `recv_timeout` bound it.
                // Still open at 4 s, closed by 7 s.)
                let mut s = TcpStream::connect(("127.0.0.1", p)).expect("connect");
                s.write_all(b"GET / HTTP/1.1\r\n").expect("send");
                let (tx, rx) = std::sync::mpsc::channel();
                let reader = std::thread::spawn(move || {
                    let mut buf = Vec::new();
                    let n = s.read_to_end(&mut buf).expect("closed by the server");
                    tx.send(n).expect("send the length");
                });
                assert_eq!(
                    rx.recv_timeout(std::time::Duration::from_secs(4)),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout),
                    "the unfinished head is still open at 4 s"
                );
                let n = rx
                    .recv_timeout(std::time::Duration::from_secs(3))
                    .expect("closed by 7 s");
                assert_eq!(n, 0, "no response to a head never finished");
                reader.join().expect("reader");
            }
            Some(bot.answer(ctx, said))
        });
        assert!(seen);
        assert_eq!(r.code, 0, "{}", r.text());
    }

    /// The response to `req` on a new connection, read for at most `secs` seconds: `None` when
    /// the read timed out, else what came before the close (a reset is a close).
    fn http_within(port: u16, req: &[u8], secs: u64) -> Option<Vec<u8>> {
        let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        s.set_read_timeout(Some(std::time::Duration::from_secs(secs)))
            .expect("timeout");
        let _ = s.write_all(req);
        let mut all = Vec::new();
        match s.read_to_end(&mut all) {
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                None
            }
            _ => Some(all),
        }
    }

    /// K7.8 (R2): a connection that sends nothing does not hold up another one, each
    /// connection is served on its own, and a ninth while 8 are open is closed at once.
    #[test]
    fn ms_kit_practice_emulator_connections() {
        let folder = emu_folder("c1");
        let port = free_port();
        let mut bot = Bot::new();
        let mut seen = false;
        let r = practice_line("one-seed", Some((folder, port)), &mut |ctx, said| {
            if is_30(last(said)) && !seen {
                seen = true;
                let p = port_of(last(said));
                // One idle connection (a browser's speculative one): a GET is answered at once.
                let idle = TcpStream::connect(("127.0.0.1", p)).expect("idle");
                // Under 4 s: a server that served one at a time would take the idle
                // connection's 5 s head timeout first.
                let get = b"GET / HTTP/1.1\r\nHost: x\r\n\r\n";
                let got = http_within(p, get, 4).expect("answered beside an idle connection");
                assert!(got.starts_with(b"HTTP/1.1 200 OK\r\n"), "{got:?}");
                drop(idle);
                // 8 idle connections: a ninth is closed at once with no response. The server
                // notices a closed connection only after a while, so one of the 8 may be
                // refused while it still counts the two above: replace it, until the server
                // holds all 8. No clock read: a thread says when 40 s are over.
                let late = || {
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_secs(40));
                        let _ = tx.send(());
                    });
                    rx
                };
                let connect = || {
                    let s = TcpStream::connect(("127.0.0.1", p)).expect("idle");
                    s.set_nonblocking(true).expect("nonblocking");
                    s
                };
                // Open: nothing to read yet, and not closed.
                let open = |s: &TcpStream| matches!(s.peek(&mut [0u8]), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock);
                let mut eight: Vec<TcpStream> = (0..8).map(|_| connect()).collect();
                let give_up = late();
                loop {
                    let ninth = http_within(p, get, 3)
                        .expect("the ninth is closed or answered, not left waiting");
                    // The server accepts in order, so by now it has taken or refused each
                    // of the 8. All 8 still open means it holds them.
                    let held = eight.iter().filter(|s| open(s)).count();
                    if held == 8 {
                        assert!(
                            ninth.is_empty(),
                            "a ninth beside 8 open connections is closed with no response"
                        );
                        break;
                    }
                    assert!(
                        give_up.try_recv().is_err(),
                        "the server never held 8 connections ({held} at the last try)"
                    );
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    for s in &mut eight {
                        if !open(s) {
                            *s = connect();
                        }
                    }
                }
                drop(eight);
                // Answered once the server has noticed that the 8 are closed.
                let give_up = late();
                loop {
                    let got = http_within(p, get, 30).expect("answered or closed");
                    if got.starts_with(b"HTTP/1.1 200 OK\r\n") {
                        break;
                    }
                    assert!(
                        got.is_empty() && give_up.try_recv().is_err(),
                        "answered once the 8 are closed: {got:?}"
                    );
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
            Some(bot.answer(ctx, said))
        });
        assert!(seen);
        assert_eq!(r.code, 0, "{}", r.text());
    }

    /// K7.8 (R4): the 5 seconds count from the accept, not in reads: a head sent one byte
    /// at a time over about 1.5 s, in more than 100 segments, is served.
    #[test]
    fn ms_kit_practice_emulator_head_trickle() {
        let folder = emu_folder("t1");
        let port = free_port();
        let mut bot = Bot::new();
        let mut seen = false;
        let r = practice_line("one-seed", Some((folder, port)), &mut |ctx, said| {
            if is_30(last(said)) && !seen {
                seen = true;
                let p = port_of(last(said));
                let mut s = TcpStream::connect(("127.0.0.1", p)).expect("connect");
                s.set_nodelay(true).expect("nodelay");
                s.set_read_timeout(Some(std::time::Duration::from_secs(10)))
                    .expect("timeout");
                s.write_all(b"GET / HTTP/1.1\r\nX: ").expect("send");
                for _ in 0..150 {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                    if s.write_all(b"a").is_err() {
                        break;
                    }
                }
                let _ = s.write_all(b"\r\n\r\n");
                let mut all = Vec::new();
                let _ = s.read_to_end(&mut all);
                assert!(
                    all.starts_with(b"HTTP/1.1 200 OK\r\n"),
                    "a head in 150 segments over about 1.5 s is served: {:?}",
                    String::from_utf8_lossy(&all)
                );
            }
            Some(bot.answer(ctx, said))
        });
        assert!(seen);
        assert_eq!(r.code, 0, "{}", r.text());
    }

    /// No TCP socket of this process listens (K7.8's not-served form serves nothing): the
    /// LISTEN rows of `/proc/net/tcp` whose inode is one of this process's sockets.
    /// Run with nextest only. A concurrent test in this process could own a listener.
    fn no_listener() {
        let mine: Vec<String> = std::fs::read_dir("/proc/self/fd")
            .expect("fds")
            .filter_map(Result::ok)
            .filter_map(|e| std::fs::read_link(e.path()).ok())
            .filter_map(|l| {
                l.to_string_lossy()
                    .strip_prefix("socket:[")
                    .and_then(|r| r.strip_suffix(']'))
                    .map(str::to_owned)
            })
            .collect();
        let tcp = std::fs::read_to_string("/proc/net/tcp").expect("proc");
        let listening: Vec<&str> = tcp
            .lines()
            .skip(1)
            .filter_map(|l| {
                let f: Vec<&str> = l.split_whitespace().collect();
                (f[3] == "0A" && mine.iter().any(|m| m == f[9])).then_some(f[1])
            })
            .collect();
        assert!(listening.is_empty(), "this process listens: {listening:?}");
    }

    fn refused(port: u16) {
        let e = TcpStream::connect(("127.0.0.1", port)).expect_err("nothing listens");
        assert_eq!(e.kind(), std::io::ErrorKind::ConnectionRefused, "{e}");
    }

    /// archs3m3-m1-browser-region-memory (R13, architect-secmn-stops-mr-1206): a practice
    /// that served the emulator page and wrote the emulator file ends with ST-SH-39.
    #[test]
    fn ms_kit_practice_close_tab_line() {
        let folder = emu_folder("tab");
        let port = free_port();
        let mut bot = Bot::new();
        let r = practice_line("one-seed", Some((folder, port)), &mut |ctx, said| {
            Some(bot.answer(ctx, said))
        });
        let t = r.text();
        assert_eq!(r.code, 0, "{t}");
        assert!(
            t.contains("is written to the emulator file"),
            "a write ran: {t}"
        );
        let want = "Close the emulator's browser tab now: it keeps this practice's payload until it is closed.";
        assert_eq!(r.lines.iter().filter(|l| *l == want).count(), 1, "{t}");
    }

    #[test]
    fn ms_kit_practice_emulator_server_stops() {
        for leg in 1..=2 {
            let folder = emu_folder(&format!("v{leg}"));
            let port = free_port();
            let mut bot = Bot::new();
            let mut served = false;
            // The printed port: P's closed bind can be taken by a parallel test first.
            let mut q = 0u16;
            let r = practice_line("one-seed", Some((folder, port)), &mut |ctx, said| {
                if is_30(last(said)) && q == 0 {
                    q = port_of(last(said));
                }
                if last(said).contains(
                    "type it from the steel itself, not from your paper copy or from memory",
                ) {
                    let (h, b) = get(q, "/");
                    assert!(h.starts_with("HTTP/1.1 200 OK\r\n"), "leg {leg}: {h}");
                    assert_eq!(b, b"<p>emu</p>", "leg {leg}");
                    served = true;
                    if leg == 2 {
                        return None;
                    }
                }
                Some(bot.answer(ctx, said))
            });
            assert!(served, "leg {leg}");
            assert_eq!(
                r.code,
                if leg == 2 { 2 } else { 0 },
                "leg {leg}: {}",
                r.text()
            );
            refused(q);
        }
    }

    #[test]
    fn ms_kit_practice_emulator_not_served() {
        for leg in 1..=2 {
            let folder = if leg == 1 {
                emu_dir("n1")
            } else {
                let d = emu_dir("n2");
                std::fs::write(d.join("index.html"), b"<p>emu</p>").expect("index");
                std::fs::write(d.join("wasm_exec.js"), b"//js").expect("js");
                d
            };
            let port = free_port();
            let fname = if leg == 1 { "index.html" } else { "emu.wasm" };
            let mut n30 = 0;
            let mut bot = Bot::new();
            let r = practice_line(
                "one-seed",
                Some((folder.clone(), port)),
                &mut |ctx, said| {
                    if is_30(last(said)) {
                        assert!(!ctx.ram.join("plates").exists(), "no plates file");
                        assert!(!ctx.emu().exists(), "no emulator file");
                        no_listener();
                        n30 += 1;
                        // Route 2 has no `none`: Enter and `x` are refused, then input ends.
                        return match n30 {
                            1 => Some(String::new()),
                            2 => Some("x".to_owned()),
                            _ => None,
                        };
                    }
                    Some(bot.answer(ctx, said))
                },
            );
            let t = r.text();
            assert_eq!(r.code, 2, "leg {leg}: {t}");
            let l = &r.lines;
            let want37 = format!(
                "warning: mr-sitting cannot serve the SeedHammer emulator on this computer ({}/{fname}: No such file or directory (os error 2){ST_SH_37_TAIL}",
                folder.display()
            );
            assert_eq!(
                l.iter()
                    .filter(|x| x.contains("warning: mr-sitting cannot serve"))
                    .count(),
                1,
                "leg {leg}: ST-SH-37 once"
            );
            let i_37 = pos(l, |x| x == want37, 0);
            assert!(is_30(&l[i_37 + 1]), "just before the first ST-SH-30");
            for x in l.iter().filter(|x| is_30(x)) {
                assert_eq!(*x, st_sh_30_not_served(), "leg {leg}");
            }
            let i_30 = i_37 + 1;
            assert_eq!(l[i_30 + 1], ST_SH_38, "after the empty line");
            assert!(is_30(&l[i_30 + 2]));
            assert_eq!(l[i_30 + 3], ST_SH_38, "after x");
            assert!(is_30(&l[i_30 + 4]));
            assert!(
                l.iter().any(|x| x.starts_with(
                    "mr-sitting: the sitting stopped before every backup was checked"
                )),
                "leg {leg}: the stop text"
            );
            for bad in [
                "press Enter, or type none",
                "warning: the emulator file",
                "is written to the emulator file",
                "erase the practice payload",
            ] {
                assert!(!t.contains(bad), "leg {leg}: {bad}");
            }
            no_listener();
            assert_clean(&r);
        }
        // Leg 3: the TUI, Enter at the first ST-SH-30.
        let folder = emu_dir("n3");
        let port = free_port();
        crate::emulator::set_seam(Some((folder, port)));
        let mut d = Driver::practice("one-seed");
        d.size(80, 40);
        let flat = |d: &Driver| {
            d.rows()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        for _ in 0..200 {
            if flat(&d).contains(HEAD_30) {
                break;
            }
            d.keys(b"\r");
        }
        let before = flat(&d);
        assert!(before.contains(HEAD_30), "{before}");
        assert_eq!(before.matches(ST_SH_38).count(), 1, "{before}");
        d.keys(b"\r");
        let after = flat(&d);
        assert_eq!(after.matches(ST_SH_38).count(), 2, "{after}");
        let ram = d.plates_file().parent().expect("ram").to_owned();
        assert!(
            !std::fs::read_dir(&ram)
                .expect("the RAM folder")
                .filter_map(Result::ok)
                .any(|e| e
                    .file_name()
                    .to_string_lossy()
                    .starts_with("refugium-emulator-")),
            "no emulator file exists"
        );
        drop(d);
        crate::emulator::set_seam(None);
    }

    /// D1 (architect-bw-mr2b-decisions-1211): a route-2 practice that serves no emulator offers
    /// `f` and no `none`; `f` at ST-SH-30 makes the payload's backups on paper (SI-SF's `f`, no
    /// SI-SF line: no write ran) and the practice ends (exit 0).
    #[test]
    fn ms_r2_practice_not_served_f_makes_paper() {
        let folder = emu_dir("nf2");
        let port = free_port();
        let (mut n, mut n30) = (0, 0);
        let mut bot = Bot::new();
        let r = practice_line(
            "one-seed",
            Some((folder.clone(), port)),
            &mut |ctx, said| {
                n += 1;
                if n > 500 {
                    return None;
                }
                if is_30(last(said)) {
                    n30 += 1;
                    return Some("f".to_owned());
                }
                Some(bot.answer(ctx, said))
            },
        );
        let t = r.text();
        assert_eq!(r.code, 0, "{t}");
        assert_eq!(n30, 1, "one ST-SH-30: {t}");
        let want37 = format!(
            "warning: mr-sitting cannot serve the SeedHammer emulator on this computer ({}/index.html: No such file or directory (os error 2))",
            folder.display()
        );
        assert_eq!(r.lines.iter().filter(|x| **x == want37).count(), 1, "{t}");
        assert!(r.lines.iter().any(|x| *x == st_sh_30_not_served()), "{t}");
        assert!(
            r.lines
                .iter()
                .any(|x| x.contains("type it from the paper, not from memory")),
            "{t}"
        );
        for bad in [
            "type none",
            "Type none",
            "The SeedHammer write or its readback failed",
            "the sitting stopped",
        ] {
            assert!(!t.contains(bad), "{bad}: {t}");
        }
        assert_clean(&r);
    }

    /// E-SIT-87: practice fills in nothing at a steel plate: an empty entry checks nothing, and the
    /// string typed from the emulator's plate does.
    #[test]
    fn ms_steel_practice_fills_in_nothing() {
        let folder = emu_folder("nofill");
        let port = free_port();
        let mut bot = Bot::new();
        let mut asked = 0;
        let r = practice_line("one-seed", Some((folder, port)), &mut |ctx, said| {
            if last(said)
                .contains("type it from the steel itself, not from your paper copy or from memory")
            {
                asked += 1;
                if asked == 1 {
                    assert!(!last(said).contains("[practice:"), "{}", last(said));
                    bot.push("a"); // the menu, after the empty entry
                    return Some(String::new());
                }
            }
            Some(bot.answer(ctx, said))
        });
        let t = r.text();
        assert_eq!(r.code, 0, "{t}");
        let refused = "was not read: the steel plate's string begins with ms1, and this does not";
        assert_eq!(t.matches(refused).count(), 1, "{t}");
        assert_eq!(t.matches("on steel is checked: it matches").count(), 1);
        assert_eq!(bot.typed.len(), 1, "{:?}", bot.typed);
    }

    /// ST-SH-30 in practice (route 2) offers no `none`: every steel plate is cut. (Route 2 has no
    /// going back to a finished step, so the legacy second and third fills do not exist.)
    #[test]
    fn ms_kit_practice_none_fill() {
        let folder = emu_folder("nf");
        let port = free_port();
        crate::emulator::set_seam(Some((folder, port)));
        let mut d = Driver::practice("one-seed");
        d.size(80, 60);
        for _ in 0..200 {
            if super::body(&d).contains(HEAD_30) {
                break;
            }
            d.keys(b"\r");
        }
        assert!(
            super::body(&d).contains("Press Enter when it is open")
                && !super::body(&d).contains("type none"),
            "{}",
            d.rows_text()
        );
        // Enter: the emulator file is written (K7.2 step 4), then the plate check.
        d.keys(b"\r");
        assert!(
            super::body(&d).contains("Wait here until every plate listed above is cut; mr-sitting then asks for each one."),
            "{}",
            d.rows_text()
        );
        // The instructions are still there beside the wait.
        assert!(
            super::body(&d).contains("Cut the plates it offers, in this order"),
            "{}",
            d.rows_text()
        );
        d.keys(b"\r");
        assert!(
            super::body(&d).contains("Check seed C from its steel plate"),
            "{}",
            d.rows_text()
        );
        assert!(
            !super::body(&d).contains("Enter accepts the practice input."),
            "{}",
            d.rows_text()
        );
        drop(d);
        crate::emulator::set_seam(None);
    }

    #[test]
    fn ms_kit_practice_emulator_wiped() {
        // Leg 1: the end of input at ST-SH-08, after the write.
        let folder = emu_folder("w1");
        let port = free_port();
        let mut bot = Bot::new();
        let mut link = None;
        let r = practice_line("one-seed", Some((folder, port)), &mut |ctx, said| {
            if last(said)
                .contains("type it from the steel itself, not from your paper copy or from memory")
            {
                let to = ctx.ram.parent().expect("runtime").join("ms-kit-emu-link");
                std::fs::hard_link(ctx.emu(), &to).expect("hard link");
                link = Some(to);
                return None;
            }
            Some(bot.answer(ctx, said))
        });
        assert_eq!(r.code, 2, "{}", r.text());
        assert!(
            r.lines.iter().any(|x| x
                .starts_with("mr-sitting: the sitting stopped before every backup was checked")),
            "the stop text before delivery: {}",
            r.text()
        );
        assert_clean(&r);
        let link = link.expect("the link");
        assert_eq!(
            std::fs::read(&link).expect("the link reads"),
            vec![0u8; 65_536]
        );
        // Leg 2: the binary, a killed practice's leftover.
        let root = emu_dir("w2");
        let xdg = root.join("xdg");
        let ram = xdg.join("refugium-sitting");
        {
            use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(&xdg)
                .expect("xdg");
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(&ram)
                .expect("ram");
            let f = ram.join("refugium-emulator-70000007.bin");
            std::fs::write(&f, vec![0x5Au8; 65_536]).expect("stale file");
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).expect("mode");
            std::fs::hard_link(&f, xdg.join("ms-kit-stale-link")).expect("link");
        }
        let dir = root.join("practice");
        std::fs::create_dir(&dir).expect("practice folder");
        let bin = std::env::current_exe()
            .expect("exe")
            .parent()
            .and_then(Path::parent)
            .expect("target dir")
            .join("mr-sitting");
        let out = std::process::Command::new("unshare")
            .args([
                "-rnm",
                "sh",
                "-c",
                "mount -t sysfs sysfs /sys && exec \"$0\" \"$@\"",
            ])
            .arg(&bin)
            .args(["practice", "one-seed", "--dir"])
            .arg(&dir)
            .env("XDG_RUNTIME_DIR", &xdg)
            .env_remove("TMUX")
            .env_remove("STY")
            .stdin(std::process::Stdio::null())
            .output()
            .expect("run the binary");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains("a session that did not finish left its plates file"),
            "ST-START-01: {err}"
        );
        assert!(!ram.exists(), "the stale folder is gone");
        assert_eq!(
            std::fs::read(xdg.join("ms-kit-stale-link")).expect("the link reads"),
            vec![0u8; 65_536]
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
