//! The SeedHammer emulator page of a practice (spec S3 K7.8): the folder it reads, the port it
//! tries first, and the server (a thread per connection, at most 8 at once, nothing printed).

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The folder of the emulator's three built files (K7.8; W3's stick puts them there).
pub const DIR: &str = "/usr/share/mr-sitting/emulator";
/// The first port tried (K7.8).
pub const PORT: u16 = 8270;

#[cfg(test)]
static SEAM: std::sync::Mutex<Option<(PathBuf, u16)>> = std::sync::Mutex::new(None);

/// The folder and the first port: the unit seam's when a test set one, else the binary's.
pub fn folder_and_port() -> (PathBuf, u16) {
    #[cfg(test)]
    if let Some(s) = SEAM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
    {
        return s;
    }
    (PathBuf::from(DIR), PORT)
}

/// The unit seam (tests only); `None` puts the defaults back.
#[cfg(test)]
pub fn set_seam(seam: Option<(PathBuf, u16)>) {
    *SEAM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = seam;
}

/// The three files, read whole into memory (K7.8), in this order.
const FILES: [(&str, &str); 3] = [
    ("index.html", "text/html; charset=utf-8"),
    ("wasm_exec.js", "text/javascript; charset=utf-8"),
    ("emu.wasm", "application/wasm"),
];

/// The emulator page's server (K7.8): a thread per connection, at most 8, stopped on drop.
pub struct Server {
    port: u16,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Server {
    /// Reads the three files and listens on `127.0.0.1` at the first port, else at port 0.
    /// `Err` is ST-SH-37's `<detail>`.
    pub fn start() -> Result<Server, String> {
        let (dir, first) = folder_and_port();
        let mut files: Vec<Vec<u8>> = Vec::new();
        for (name, _) in FILES {
            let p = dir.join(name);
            match std::fs::read(&p) {
                Ok(b) => files.push(b),
                Err(e) => return Err(format!("{}: {e}", p.display())),
            }
        }
        let listener = match TcpListener::bind(("127.0.0.1", first)) {
            Ok(l) => l,
            Err(_) => {
                TcpListener::bind(("127.0.0.1", 0)).map_err(|e| format!("127.0.0.1:0: {e}"))?
            }
        };
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("127.0.0.1:0: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("127.0.0.1:0: {e}"))?
            .port();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("emulator".to_owned())
            .stack_size(256 * 1024)
            .spawn(move || serve(&listener, &Arc::new(files), &flag))
            .map_err(|e| format!("127.0.0.1:0: {e}"))?;
        Ok(Server {
            port,
            stop,
            thread: Some(thread),
        })
    }

    /// The port it listens on.
    pub fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for Server {
    /// The server stops before the session ends: its port refuses from then on.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// At most this many connections are served at once (K7.8); one more is closed at once.
const MAX_CONNECTIONS: usize = 8;

fn serve(listener: &TcpListener, files: &Arc<Vec<Vec<u8>>>, stop: &Arc<AtomicBool>) {
    let live = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((s, _)) => {
                if live.load(Ordering::SeqCst) >= MAX_CONNECTIONS {
                    // K7.8: a ninth is closed with no response.
                    drop(s);
                    continue;
                }
                live.fetch_add(1, Ordering::SeqCst);
                let (files, stop, gone) = (Arc::clone(files), Arc::clone(stop), Arc::clone(&live));
                let spawned = std::thread::Builder::new()
                    .name("emulator-conn".to_owned())
                    .stack_size(256 * 1024)
                    .spawn(move || {
                        one(s, &files, &stop);
                        gone.fetch_sub(1, Ordering::SeqCst);
                    });
                if spawned.is_err() {
                    live.fetch_sub(1, Ordering::SeqCst);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(5)),
        }
    }
}

/// The request head (to the empty line) within 5 seconds of the accept and 8,192 bytes, else
/// `None`. The repo reads no clock: a watcher thread's `recv_timeout` sets `late` at 5 s.
fn head(s: &mut TcpStream, stop: &AtomicBool) -> Option<Vec<u8>> {
    let late = Arc::new(AtomicBool::new(false));
    let (done, wait) = std::sync::mpsc::channel::<()>();
    let flag = Arc::clone(&late);
    let watcher = std::thread::Builder::new()
        .name("emulator-head".to_owned())
        .stack_size(64 * 1024)
        .spawn(move || {
            if wait.recv_timeout(std::time::Duration::from_secs(5))
                == Err(std::sync::mpsc::RecvTimeoutError::Timeout)
            {
                flag.store(true, Ordering::SeqCst);
            }
        })
        .ok()?;
    let got = head_until(s, stop, &late);
    drop(done);
    let _ = watcher.join();
    got
}

fn head_until(s: &mut TcpStream, stop: &AtomicBool, late: &AtomicBool) -> Option<Vec<u8>> {
    let mut buf: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 1024];
    s.set_nonblocking(false).ok()?;
    s.set_read_timeout(Some(std::time::Duration::from_millis(50)))
        .ok()?;
    loop {
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            return (p + 4 <= 8192).then_some(buf);
        }
        if buf.len() > 8192 || late.load(Ordering::SeqCst) || stop.load(Ordering::SeqCst) {
            return None;
        }
        match s.read(&mut chunk) {
            Ok(0) => return None,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => return None,
        }
    }
}

fn one(mut s: TcpStream, files: &[Vec<u8>], stop: &AtomicBool) {
    let Some(h) = head(&mut s, stop) else {
        return;
    };
    let line = h.split(|b| *b == b'\r').next().unwrap_or(&[]);
    let line = String::from_utf8_lossy(line);
    let mut it = line.split(' ');
    let (method, path) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
    let pick = if method == "GET" {
        match path {
            "/" | "/index.html" => Some(0),
            "/wasm_exec.js" => Some(1),
            "/emu.wasm" => Some(2),
            _ => None,
        }
    } else {
        None
    };
    let mut out: Vec<u8> = Vec::new();
    match pick {
        Some(i) => {
            out.extend_from_slice(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                    FILES[i].1,
                    files[i].len()
                )
                .as_bytes(),
            );
            out.extend_from_slice(&files[i]);
        }
        None => out.extend_from_slice(
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        ),
    }
    // A write with no progress for 5 seconds closes the connection; so does the stop.
    let _ = s.set_write_timeout(Some(std::time::Duration::from_secs(5)));
    let mut at = 0;
    while at < out.len() && !stop.load(Ordering::SeqCst) {
        match s.write(&out[at..]) {
            Ok(0) | Err(_) => return,
            Ok(n) => at += n,
        }
    }
    let _ = s.flush();
}
