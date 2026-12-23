//! The writer (spec S3 K5): `picotool`, run with the fixed arguments of K5.2 and
//! nothing else. `version` before every device step (K5.1), `load --verify`,
//! `erase -r` and `save -r`.

use std::ffi::OsString;
use std::io::Read;
use std::process::{Command, Stdio};

/// The sealed payload region's first address and the address after its end.
pub const SEALED: (&str, &str) = ("0x10E00000", "0x10E10000");
/// The kit payload region's first address.
pub const KIT: &str = "0x10D00000";
/// The length of either region, in bytes.
pub const REGION_LEN: usize = 65_536;

/// What a run of picotool printed and returned.
#[derive(Debug)]
pub struct Outcome {
    /// The exit code (`None`: killed by a signal).
    pub code: Option<i32>,
    /// Stdout.
    pub stdout: String,
    /// Stderr.
    pub stderr: String,
}

impl Outcome {
    /// Exit 0.
    pub fn ok(&self) -> bool {
        self.code == Some(0)
    }

    /// `<last>` of K5.2: the last non-empty line of stdout, else of stderr,
    /// trailing spaces cut, else `no output`.
    pub fn last(&self) -> String {
        for text in [&self.stdout, &self.stderr] {
            if let Some(l) = text.lines().rev().find(|l| !l.trim().is_empty()) {
                return l.trim_end_matches(' ').to_owned();
            }
        }
        "no output".to_owned()
    }

    /// `exit <code>: <last>` (K5.1's `picotool version failed (<detail>)`).
    pub fn exit_detail(&self) -> String {
        format!("exit {}: {}", self.code.map_or(-1, |c| c), self.last())
    }

    /// `picotool exit <code>: <last>` (ST-SH-07, ST-SH-17 (a), ST-KIT-07's parts).
    pub fn exit_and_last(&self) -> String {
        format!(
            "picotool exit {}: {}",
            self.code.map_or(-1, |c| c),
            self.last()
        )
    }
}

/// The program that runs and the extra environment it gets: `picotool` found
/// on `PATH`, in the binary; a unit seam sets both for the in-process rows.
#[derive(Clone, Debug)]
pub struct Runner {
    program: OsString,
    envs: Vec<(String, String)>,
}

#[cfg(test)]
static SEAM: std::sync::Mutex<Option<Runner>> = std::sync::Mutex::new(None);

impl Runner {
    /// `picotool`, looked up on `PATH`, with the inherited environment.
    pub fn system() -> Runner {
        Runner {
            program: OsString::from("picotool"),
            envs: Vec::new(),
        }
    }

    /// The runner a step uses: the seam's when a test set one, else [`Runner::system`].
    pub fn current() -> Runner {
        #[cfg(test)]
        if let Some(r) = SEAM
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
        {
            return r;
        }
        Runner::system()
    }

    /// The unit seam (tests only): `program`, an absolute path, and the extra
    /// environment it gets; `None` puts the default back.
    #[cfg(test)]
    pub fn set_seam(seam: Option<(OsString, Vec<(String, String)>)>) {
        *SEAM
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            seam.map(|(program, envs)| Runner { program, envs });
    }

    /// Runs picotool with `args`: stdin `/dev/null`, stdout and stderr captured,
    /// no timeout, the environment inherited (K5.2).
    pub fn run(&self, args: &[&str]) -> std::io::Result<Outcome> {
        let mut cmd = Command::new(&self.program);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (k, v) in &self.envs {
            cmd.env(k, v);
        }
        // `wait_with_output` reads both pipes with no thread of its own: a thread's stack
        // cannot be locked under a small memlock limit (the W1b valve rows).
        let out = cmd.spawn()?.wait_with_output()?;
        Ok(Outcome {
            code: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }

    /// K5.1: runs `picotool version`; `Ok(())` when usable, else the `<why>` of
    /// ST-SH-05, ST-SH-20 and ST-KIT-09.
    pub fn usable(&self) -> Result<(), String> {
        let o = match self.run(&["version"]) {
            Ok(o) => o,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err("no program named picotool is on this computer's PATH".to_owned());
            }
            Err(e) => return Err(format!("picotool version failed ({e})")),
        };
        if !o.ok() {
            return Err(format!("picotool version failed ({})", o.exit_detail()));
        }
        let first = o.stdout.lines().next().unwrap_or("");
        if let Some(rest) = first.strip_prefix("picotool v") {
            let v = rest.split_whitespace().next().unwrap_or("");
            let major = v.split('.').next().unwrap_or("");
            let dotted = v.contains('.');
            if dotted && !major.is_empty() && major.bytes().all(|b| b.is_ascii_digit()) {
                return match major.parse::<u64>() {
                    Ok(m) if m >= 2 => Ok(()),
                    _ => Err(format!(
                        "it is version {v}, and the SeedHammer needs 2.0 or later"
                    )),
                };
            }
        }
        Err(format!("picotool version failed ({})", o.exit_detail()))
    }

    /// `picotool load --verify <file> -t bin -o <addr>` (K5.2).
    pub fn load(&self, file: &str, addr: &str) -> std::io::Result<Outcome> {
        self.run(&["load", "--verify", file, "-t", "bin", "-o", addr])
    }

    /// `picotool erase -r 0x10E00000 0x10E10000` (K5.2).
    pub fn erase_sealed(&self) -> std::io::Result<Outcome> {
        self.run(&["erase", "-r", SEALED.0, SEALED.1])
    }

    /// `picotool save -r 0x10E00000 0x10E10000 <file> -t bin` (K5.2).
    pub fn save_sealed(&self, file: &str) -> std::io::Result<Outcome> {
        self.run(&["save", "-r", SEALED.0, SEALED.1, file, "-t", "bin"])
    }
}

/// How an erase and its read-back ended (K7.5's try, K9.3).
#[derive(Debug, PartialEq, Eq)]
pub enum Erase {
    /// The region read back as 65,536 `0xFF` bytes.
    Blank,
    /// picotool did not run, or exited not 0: the `<why>` (a), `picotool exit
    /// <code>: <last>` or the spawn's OS error.
    Picotool(String),
    /// The read-back file could not be read, or is not 65,536 bytes: `<detail>`.
    Read(String),
    /// `<b>` bytes of the region are not `0xFF`.
    NotBlank(usize),
}

/// Erases the sealed region and reads it back into `file` (which exists, 0600),
/// then counts its bytes that are not `0xFF`.
pub fn erase_and_check(runner: &Runner, file: &std::path::Path) -> Erase {
    let step = |r: std::io::Result<Outcome>| match r {
        Ok(o) if o.ok() => None,
        Ok(o) => Some(o.exit_and_last()),
        Err(e) => Some(e.to_string()),
    };
    if let Some(why) = step(runner.erase_sealed()) {
        return Erase::Picotool(why);
    }
    if let Some(why) = step(runner.save_sealed(&file.to_string_lossy())) {
        return Erase::Picotool(why);
    }
    match read_region(file) {
        Err(detail) => Erase::Read(detail),
        Ok(bytes) => match bytes.iter().filter(|b| **b != 0xff).count() {
            0 => Erase::Blank,
            b => Erase::NotBlank(b),
        },
    }
}

/// The 65,536 bytes of `file`, opened with `O_NOFOLLOW`; `Err(<detail>)`: the OS
/// error, or `it read back <len> bytes, not 65536`.
pub fn read_region(file: &std::path::Path) -> Result<Vec<u8>, String> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(file)
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() != REGION_LEN {
        return Err(format!(
            "it read back {} bytes, not {REGION_LEN}",
            bytes.len()
        ));
    }
    Ok(bytes)
}
